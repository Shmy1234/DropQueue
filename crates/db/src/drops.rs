use dropqueue_app::{
    Answer, AuditReport, Board, BoardEntry, DropStatus, Idempotency, NewDrop, Proof, ProofLine,
    Refusal, Render, StoreError, Stored,
};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::DbError;
use crate::drop_row::{DropRow, unit_counts};
use crate::idempotency::{claim, record};
use crate::settle::begin_settled;

pub async fn create(
    pool: &PgPool,
    idempotency: Idempotency,
    new: NewDrop,
    now: OffsetDateTime,
    render: Render<dropqueue_app::DropCreated>,
) -> Result<Stored, DbError> {
    let mut tx = pool.begin().await?;
    if let Some(prior) = claim(&mut tx, &idempotency, now).await? {
        tx.commit().await?;
        return Ok(prior.resolve(render));
    }
    let settings = &new.settings;
    sqlx::query(
        "insert into drops (id, name, units, unit_price_minor, currency, opens_at,
            lottery_window_seconds, hold_ttl_seconds, admission_ttl_seconds,
            max_units_per_customer, admission_batch, seed, seed_commitment,
            admission_frontier, created_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $11, $14)",
    )
    .bind(&new.id)
    .bind(&settings.name)
    .bind(settings.units)
    .bind(settings.unit_price_minor)
    .bind(settings.currency.as_str())
    .bind(settings.opens_at)
    .bind(settings.lottery_window_seconds)
    .bind(settings.hold_ttl_seconds)
    .bind(settings.admission_ttl_seconds)
    .bind(settings.max_units_per_customer)
    .bind(settings.admission_batch)
    .bind(new.seed.to_hex())
    .bind(new.seed.commitment().to_hex())
    .bind(now)
    .execute(&mut *tx)
    .await?;
    sqlx::query("insert into units (id, drop_id, state) select unnest($1::text[]), $2::text, 'available'")
        .bind(&new.unit_ids)
        .bind(&new.id)
        .execute(&mut *tx)
        .await?;
    let created = dropqueue_app::DropCreated {
        drop_id: new.id.clone(),
        settings: new.settings.clone(),
        seed_commitment: new.seed.commitment().to_hex(),
    };
    let stored = render(&Ok(created));
    record(&mut tx, &idempotency, &stored).await?;
    tx.commit().await?;
    Ok(stored)
}

pub async fn status(
    pool: &PgPool,
    drop_id: &str,
    now: OffsetDateTime,
) -> Result<Result<DropStatus, Refusal>, DbError> {
    let Some((mut tx, row)) = begin_settled(pool, drop_id, now).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let status = build_status(&mut tx, &row, now).await?;
    tx.commit().await?;
    Ok(Ok(status))
}

async fn build_status(
    conn: &mut PgConnection,
    row: &DropRow,
    now: OffsetDateTime,
) -> Result<DropStatus, DbError> {
    let units = unit_counts(conn, &row.id).await?;
    let entries: i64 = sqlx::query_scalar("select count(*) from entries where drop_id = $1")
        .bind(&row.id)
        .fetch_one(&mut *conn)
        .await?;
    let phase = if now < row.settings.opens_at {
        "scheduled"
    } else if units.exhausted() {
        "sold_out"
    } else if now < row.window_closes_at() {
        "lottery"
    } else {
        "fifo"
    };
    Ok(DropStatus {
        created: row.created(),
        seed: row.finalized.then(|| row.seed.clone()),
        units,
        entries,
        admission_frontier: i64::from(row.frontier),
        phase,
    })
}

pub async fn proof(
    pool: &PgPool,
    drop_id: &str,
    now: OffsetDateTime,
) -> Result<Result<Proof, Refusal>, DbError> {
    let Some((mut tx, row)) = begin_settled(pool, drop_id, now).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    if !row.finalized {
        tx.commit().await?;
        return Ok(Err(Refusal::WindowOpen));
    }
    let lines: Vec<(i32, String, String)> = sqlx::query_as(
        "select position, id, ticket from entries
         where drop_id = $1 and arrival = 'lottery' order by position",
    )
    .bind(drop_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Ok(Proof {
        drop_id: row.id,
        seed: row.seed,
        seed_commitment: row.seed_commitment,
        lottery: lines
            .into_iter()
            .map(|(position, entry_id, ticket)| ProofLine {
                position,
                entry_id,
                ticket,
            })
            .collect(),
    }))
}

pub async fn audit(
    pool: &PgPool,
    drop_id: &str,
    now: OffsetDateTime,
) -> Result<Result<AuditReport, Refusal>, DbError> {
    let Some((mut tx, row)) = begin_settled(pool, drop_id, now).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let units = unit_counts(&mut tx, drop_id).await?;
    let late_payments: i64 = sqlx::query_scalar(
        "select count(*) from holds where drop_id = $1 and payment = 'late_refund_due'",
    )
    .bind(drop_id)
    .fetch_one(&mut *tx)
    .await?;
    let mut violations = Vec::new();
    if units.total != i64::from(row.settings.units) {
        violations.push("unit_count_mismatch".to_owned());
    }
    if units.confirmed + units.held > units.total {
        violations.push("oversell".to_owned());
    }
    violations.extend(hold_violations(&mut tx, drop_id).await?);
    tx.commit().await?;
    Ok(Ok(AuditReport {
        drop_id: row.id,
        units,
        late_payments,
        violations,
    }))
}

async fn hold_violations(conn: &mut PgConnection, drop_id: &str) -> Result<Vec<String>, DbError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select 'double_confirmation', hold_id from audit_holds
          where drop_id = $1 and confirmations > 1
         union all
         select 'lost_or_unbacked_confirmation', hold_id from audit_holds
          where drop_id = $1 and (state = 'confirmed') <> (confirmations = 1)
         union all
         select 'unit_hold_mismatch', h.hold_id from audit_holds h
          where h.drop_id = $1 and h.state in ('held', 'confirmed')
            and h.quantity <> (select count(*) from audit_units u where u.hold_id = h.hold_id)
         union all
         select 'returned_hold_keeps_units', h.hold_id from audit_holds h
          where h.drop_id = $1 and h.state in ('expired', 'released', 'failed')
            and exists (select 1 from audit_units u where u.hold_id = h.hold_id)",
    )
    .bind(drop_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(kind, hold_id)| format!("{kind}:{hold_id}"))
        .collect())
}

const BOARD_LIMIT: i64 = 200;

pub async fn board(
    pool: &PgPool,
    drop_id: &str,
    now: OffsetDateTime,
) -> Result<Result<Board, Refusal>, DbError> {
    let Some((mut tx, row)) = begin_settled(pool, drop_id, now).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let status = build_status(&mut tx, &row, now).await?;
    let rows: Vec<BoardRow> = sqlx::query_as(
        "select e.customer_ref, e.arrival, e.position, e.status,
                h.state, h.quantity, h.expires_at
         from entries e left join holds h on h.entry_id = e.id
         where e.drop_id = $1
         order by e.position nulls last, e.join_seq
         limit $2",
    )
    .bind(drop_id)
    .bind(BOARD_LIMIT)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let entries = rows
        .into_iter()
        .map(|(customer_ref, arrival, position, status, hold_state, quantity, expires_at)| {
            BoardEntry {
                customer_ref,
                arrival,
                position,
                status,
                hold_state,
                quantity,
                expires_at,
            }
        })
        .collect();
    Ok(Ok(Board { status, entries }))
}

type BoardRow = (
    String,
    String,
    Option<i32>,
    String,
    Option<String>,
    Option<i32>,
    Option<OffsetDateTime>,
);

pub async fn recent(pool: &PgPool, limit: i64) -> Result<Vec<(String, String)>, DbError> {
    let rows = sqlx::query_as("select id, name from drops order by created_at desc, id limit $1")
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

pub fn unavailable<T>(result: Result<Result<T, Refusal>, DbError>) -> Answer<T> {
    result.map_err(|_| StoreError)
}
