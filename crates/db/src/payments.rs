use dropqueue_app::{PaymentEvent, PaymentKind, Render, Stored, WebhookResult};
use dropqueue_domain::{
    Currency, FailureOutcome, HoldFacts, HoldState, PaymentFacts, SuccessOutcome, decide_failure,
    decide_success,
};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::DbError;
use crate::drop_row::{DropRow, lock_drop};
use crate::settle::{advance, end_entry, end_hold, mark_sold_out, settle};

struct HoldRecord {
    entry_id: String,
    facts: HoldFacts,
}

fn parse_state(value: &str) -> Result<HoldState, DbError> {
    match value {
        "held" => Ok(HoldState::Held),
        "confirmed" => Ok(HoldState::Confirmed),
        "expired" => Ok(HoldState::Expired),
        "released" => Ok(HoldState::Released),
        "failed" => Ok(HoldState::Failed),
        _ => Err(DbError::Corrupt),
    }
}

pub async fn process(
    pool: &PgPool,
    event: PaymentEvent,
    now: OffsetDateTime,
    render: Render<WebhookResult>,
) -> Result<Stored, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtext($1))")
        .bind(&event.event_id)
        .execute(&mut *tx)
        .await?;
    let previous: Option<String> =
        sqlx::query_scalar("select response from webhook_events where event_id = $1")
            .bind(&event.event_id)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(body) = previous {
        tx.commit().await?;
        return Ok(Stored { status: 200, body });
    }
    let outcome = decide(&mut tx, &event, now).await?;
    let stored = render(&Ok(WebhookResult {
        event_id: event.event_id.clone(),
        outcome,
    }));
    sqlx::query(
        "insert into webhook_events (event_id, hold_id, type, outcome, response, received_at)
         values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&event.event_id)
    .bind(&event.hold_id)
    .bind(match event.kind {
        PaymentKind::Succeeded => "payment.succeeded",
        PaymentKind::Failed => "payment.failed",
    })
    .bind(outcome)
    .bind(&stored.body)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(stored)
}

async fn decide(
    tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
    event: &PaymentEvent,
    now: OffsetDateTime,
) -> Result<&'static str, DbError> {
    let drop_id: Option<String> = sqlx::query_scalar("select drop_id from holds where id = $1")
        .bind(&event.hold_id)
        .fetch_optional(&mut **tx)
        .await?;
    let Some(drop_id) = drop_id else {
        return Ok("unknown_hold");
    };
    let mut row = lock_drop(tx, &drop_id).await?.ok_or(DbError::Corrupt)?;
    settle(tx, &mut row, now).await?;
    let record = lock_hold(tx, &event.hold_id).await?;
    let outcome = match event.kind {
        PaymentKind::Succeeded => succeed(tx, &mut row, event, &record, now).await?,
        PaymentKind::Failed => fail(tx, &mut row, event, &record, now).await?,
    };
    mark_sold_out(tx, &row.id).await?;
    Ok(outcome)
}

async fn lock_hold(conn: &mut PgConnection, hold_id: &str) -> Result<HoldRecord, DbError> {
    let (entry_id, state, expires_at, amount_minor, currency): (
        String,
        String,
        OffsetDateTime,
        i64,
        String,
    ) = sqlx::query_as(
        "select entry_id, state, expires_at, amount_minor, currency from holds
         where id = $1 for update",
    )
    .bind(hold_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(HoldRecord {
        entry_id,
        facts: HoldFacts {
            state: parse_state(&state)?,
            expires_at,
            amount_minor,
            currency: Currency::parse(&currency).map_err(|_| DbError::Corrupt)?,
        },
    })
}

async fn succeed(
    conn: &mut PgConnection,
    row: &mut DropRow,
    event: &PaymentEvent,
    record: &HoldRecord,
    now: OffsetDateTime,
) -> Result<&'static str, DbError> {
    let payment = PaymentFacts {
        amount_minor: event.amount_minor,
        currency: event.currency.clone(),
    };
    Ok(match decide_success(&record.facts, &payment, now) {
        SuccessOutcome::Confirmed => {
            confirm(conn, row, event, record, now).await?;
            "confirmed"
        }
        SuccessOutcome::AlreadyConfirmed => "already_confirmed",
        SuccessOutcome::AmountMismatch => "amount_mismatch",
        SuccessOutcome::LatePayment => {
            sqlx::query("update holds set payment = 'late_refund_due' where id = $1")
                .bind(&event.hold_id)
                .execute(&mut *conn)
                .await?;
            "late_payment"
        }
    })
}

async fn confirm(
    conn: &mut PgConnection,
    row: &mut DropRow,
    event: &PaymentEvent,
    record: &HoldRecord,
    now: OffsetDateTime,
) -> Result<(), DbError> {
    sqlx::query("insert into confirmations (hold_id, event_id, confirmed_at) values ($1, $2, $3)")
        .bind(&event.hold_id)
        .bind(&event.event_id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    sqlx::query("update holds set state = 'confirmed', payment = 'paid' where id = $1")
        .bind(&event.hold_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "update units set state = 'confirmed', confirmation_hold_id = $1 where hold_id = $1",
    )
    .bind(&event.hold_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("update entries set status = 'purchased' where id = $1")
        .bind(&record.entry_id)
        .execute(&mut *conn)
        .await?;
    advance(conn, row, now).await
}

async fn fail(
    conn: &mut PgConnection,
    row: &mut DropRow,
    event: &PaymentEvent,
    record: &HoldRecord,
    now: OffsetDateTime,
) -> Result<&'static str, DbError> {
    Ok(match decide_failure(record.facts.state) {
        FailureOutcome::Ignored => "ignored",
        FailureOutcome::Failed => {
            end_hold(conn, &event.hold_id, "failed").await?;
            sqlx::query("update holds set payment = 'failed' where id = $1")
                .bind(&event.hold_id)
                .execute(&mut *conn)
                .await?;
            end_entry(conn, &record.entry_id).await?;
            advance(conn, row, now).await?;
            "failed"
        }
    })
}
