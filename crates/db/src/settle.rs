use dropqueue_domain::{CustomerRef, Due, DueKind, Seed, due_in_order};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::DbError;
use crate::drop_row::{DropRow, lock_drop, unit_counts};

pub async fn begin_settled(
    pool: &sqlx::PgPool,
    drop_id: &str,
    now: OffsetDateTime,
) -> Result<Option<(sqlx::Transaction<'static, sqlx::Postgres>, DropRow)>, DbError> {
    let mut tx = pool.begin().await?;
    let Some(mut row) = lock_drop(&mut tx, drop_id).await? else {
        return Ok(None);
    };
    settle(&mut tx, &mut row, now).await?;
    Ok(Some((tx, row)))
}

pub async fn settle(
    conn: &mut PgConnection,
    drop: &mut DropRow,
    now: OffsetDateTime,
) -> Result<(), DbError> {
    if !drop.finalized && now >= drop.window_closes_at() {
        finalize(conn, drop).await?;
    }
    if drop.finalized {
        while let Some(due) = next_due(conn, drop, now).await? {
            apply_due(conn, drop, due).await?;
        }
    }
    mark_sold_out(conn, &drop.id).await
}

async fn finalize(conn: &mut PgConnection, drop: &mut DropRow) -> Result<(), DbError> {
    let seed = Seed::parse(&drop.seed).map_err(|_| DbError::Corrupt)?;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select id, customer_ref from entries where drop_id = $1 and arrival = 'lottery'",
    )
    .bind(&drop.id)
    .fetch_all(&mut *conn)
    .await?;
    let mut keyed = Vec::with_capacity(rows.len());
    for (id, reference) in rows {
        let customer = CustomerRef::parse(&reference).map_err(|_| DbError::Corrupt)?;
        keyed.push((id, customer));
    }
    for (index, (id, ticket)) in dropqueue_domain::rank(&seed, keyed).into_iter().enumerate() {
        let position = i32::try_from(index + 1).map_err(|_| DbError::Corrupt)?;
        sqlx::query("update entries set position = $2, ticket = $3 where id = $1")
            .bind(id)
            .bind(position)
            .bind(ticket.to_hex())
            .execute(&mut *conn)
            .await?;
    }
    sqlx::query("update drops set lottery_finalized = true where id = $1")
        .bind(&drop.id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "update entries set status = 'admitted', admitted_at = $2
         where drop_id = $1 and status = 'waiting' and position <= $3",
    )
    .bind(&drop.id)
    .bind(drop.window_closes_at())
    .bind(drop.frontier)
    .execute(&mut *conn)
    .await?;
    drop.finalized = true;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Subject {
    Hold { hold_id: String, entry_id: String },
    Entry { entry_id: String },
}

async fn next_due(
    conn: &mut PgConnection,
    drop: &DropRow,
    now: OffsetDateTime,
) -> Result<Option<Due<Subject>>, DbError> {
    let expiry: Option<(String, String, OffsetDateTime)> = sqlx::query_as(
        "select id, entry_id, expires_at from holds
         where drop_id = $1 and state = 'held' and expires_at <= $2
         order by expires_at, id limit 1",
    )
    .bind(&drop.id)
    .bind(now)
    .fetch_optional(&mut *conn)
    .await?;
    let lapse: Option<(String, OffsetDateTime)> = sqlx::query_as(
        "select id, admitted_at + make_interval(secs => $3::double precision) from entries
         where drop_id = $1 and status = 'admitted'
           and admitted_at + make_interval(secs => $3::double precision) <= $2
         order by admitted_at, id limit 1",
    )
    .bind(&drop.id)
    .bind(now)
    .bind(f64::from(drop.settings.admission_ttl_seconds))
    .fetch_optional(&mut *conn)
    .await?;
    let mut pending = Vec::new();
    if let Some((hold_id, entry_id, at)) = expiry {
        pending.push(Due {
            at,
            kind: DueKind::HoldExpiry,
            key: Subject::Hold { hold_id, entry_id },
        });
    }
    if let Some((entry_id, at)) = lapse {
        pending.push(Due {
            at,
            kind: DueKind::Lapse,
            key: Subject::Entry { entry_id },
        });
    }
    let (due, _) = due_in_order(pending, now);
    Ok(due.into_iter().next())
}

async fn apply_due(
    conn: &mut PgConnection,
    drop: &mut DropRow,
    due: Due<Subject>,
) -> Result<(), DbError> {
    match due.key {
        Subject::Hold { hold_id, entry_id } => {
            end_hold(conn, &hold_id, "expired").await?;
            end_entry(conn, &entry_id).await?;
        }
        Subject::Entry { entry_id } => end_entry(conn, &entry_id).await?,
    }
    advance(conn, drop, due.at).await
}

pub async fn end_hold(
    conn: &mut PgConnection,
    hold_id: &str,
    state: &'static str,
) -> Result<(), DbError> {
    sqlx::query("update units set state = 'available', hold_id = null where hold_id = $1")
        .bind(hold_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("update holds set state = $2 where id = $1")
        .bind(hold_id)
        .bind(state)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn end_entry(conn: &mut PgConnection, entry_id: &str) -> Result<(), DbError> {
    sqlx::query("update entries set status = 'ended' where id = $1")
        .bind(entry_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn advance(
    conn: &mut PgConnection,
    drop: &mut DropRow,
    at: OffsetDateTime,
) -> Result<(), DbError> {
    drop.frontier += 1;
    sqlx::query("update drops set admission_frontier = $2 where id = $1")
        .bind(&drop.id)
        .bind(drop.frontier)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "update entries set status = 'admitted', admitted_at = $3
         where drop_id = $1 and position = $2 and status = 'waiting'",
    )
    .bind(&drop.id)
    .bind(drop.frontier)
    .bind(at)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn mark_sold_out(conn: &mut PgConnection, drop_id: &str) -> Result<(), DbError> {
    if unit_counts(conn, drop_id).await?.exhausted() {
        sqlx::query(
            "update entries set status = 'sold_out' where drop_id = $1 and status = 'waiting'",
        )
        .bind(drop_id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}
