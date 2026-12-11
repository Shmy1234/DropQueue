use dropqueue_app::{EntryView, Idempotency, JoinRequest, Joined, Refusal, Render, Stored};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::DbError;
use crate::drop_row::{DropRow, lock_drop};
use crate::idempotency::{claim, record};
use crate::settle::{begin_settled, mark_sold_out, settle};

pub async fn count_join(
    pool: &PgPool,
    client: &str,
    minute: OffsetDateTime,
) -> Result<i64, DbError> {
    let count: i32 = sqlx::query_scalar(
        "insert into rate_limits (scope, minute, count) values ($1, $2, 1)
         on conflict (scope, minute) do update set count = rate_limits.count + 1
         returning count",
    )
    .bind(client)
    .bind(minute)
    .fetch_one(pool)
    .await?;
    Ok(i64::from(count))
}

pub async fn join(
    pool: &PgPool,
    idempotency: Idempotency,
    request: JoinRequest,
    now: OffsetDateTime,
    render: Render<Joined>,
) -> Result<Stored, DbError> {
    let mut tx = pool.begin().await?;
    if let Some(prior) = claim(&mut tx, &idempotency, now).await? {
        tx.commit().await?;
        return Ok(prior.resolve(render));
    }
    let result = match lock_drop(&mut tx, &request.drop_id).await? {
        None => Err(Refusal::NotFound),
        Some(mut row) => {
            settle(&mut tx, &mut row, now).await?;
            let placed = place(&mut tx, &row, &request, now).await?;
            mark_sold_out(&mut tx, &row.id).await?;
            placed
        }
    };
    let stored = render(&result);
    record(&mut tx, &idempotency, &stored).await?;
    tx.commit().await?;
    Ok(stored)
}

type Tx = sqlx::Transaction<'static, sqlx::Postgres>;

async fn place(
    tx: &mut Tx,
    row: &DropRow,
    request: &JoinRequest,
    now: OffsetDateTime,
) -> Result<Result<Joined, Refusal>, DbError> {
    if now < row.settings.opens_at {
        return Ok(Err(Refusal::DropNotOpen));
    }
    let taken: bool = sqlx::query_scalar(
        "select exists (select 1 from entries where drop_id = $1 and customer_ref = $2)",
    )
    .bind(&row.id)
    .bind(request.customer_ref.as_str())
    .fetch_one(&mut **tx)
    .await?;
    if taken {
        return Ok(Err(Refusal::AlreadyJoined));
    }
    let lottery = now < row.window_closes_at();
    let arrival = if lottery { "lottery" } else { "fifo" };
    let (position, status, admitted_at) = if lottery {
        (None, "waiting", None)
    } else {
        let next: i32 = sqlx::query_scalar(
            "select coalesce(max(position), 0) + 1 from entries where drop_id = $1",
        )
        .bind(&row.id)
        .fetch_one(&mut **tx)
        .await?;
        if next <= row.frontier {
            (Some(next), "admitted", Some(now))
        } else {
            (Some(next), "waiting", None)
        }
    };
    sqlx::query(
        "insert into entries (id, drop_id, customer_ref, arrival, position, admitted_at, status,
            created_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&request.entry_id)
    .bind(&row.id)
    .bind(request.customer_ref.as_str())
    .bind(arrival)
    .bind(position)
    .bind(admitted_at)
    .bind(status)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(Ok(Joined {
        entry_id: request.entry_id.clone(),
        arrival: if lottery { "lottery" } else { "fifo" },
    }))
}

pub async fn view(
    pool: &PgPool,
    entry_id: &str,
    now: OffsetDateTime,
) -> Result<Result<EntryView, Refusal>, DbError> {
    let Some(drop_id) = drop_of_entry(pool, entry_id).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let Some((mut tx, _)) = begin_settled(pool, &drop_id, now).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let row: Option<EntryRow> = sqlx::query_as(
        "select e.id, e.drop_id, e.arrival, e.position, e.status, e.admitted_at, h.id
         from entries e left join holds h on h.entry_id = e.id where e.id = $1",
    )
    .bind(entry_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row
        .map(
            |(entry_id, drop_id, arrival, position, status, admitted_at, hold_id)| EntryView {
                entry_id,
                drop_id,
                arrival,
                position,
                status,
                admitted_at,
                hold_id,
            },
        )
        .ok_or(Refusal::NotFound))
}

type EntryRow = (
    String,
    String,
    String,
    Option<i32>,
    String,
    Option<OffsetDateTime>,
    Option<String>,
);

pub async fn drop_of_entry(pool: &PgPool, entry_id: &str) -> Result<Option<String>, DbError> {
    let id = sqlx::query_scalar("select drop_id from entries where id = $1")
        .bind(entry_id)
        .fetch_optional(pool)
        .await?;
    Ok(id)
}
