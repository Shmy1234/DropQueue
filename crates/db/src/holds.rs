use dropqueue_app::{HoldRequest, HoldView, Idempotency, Refusal, Render, Stored};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::DbError;
use crate::drop_row::{DropRow, lock_drop, unit_counts};
use crate::entries::drop_of_entry;
use crate::idempotency::{claim, record};
use crate::settle::{advance, begin_settled, end_entry, end_hold, mark_sold_out, settle};

type HoldRow = (
    String,
    String,
    i32,
    i64,
    String,
    OffsetDateTime,
    String,
    String,
);

const SELECT_HOLD: &str = "select id, entry_id, quantity, amount_minor, currency, expires_at,
    state, payment from holds";

pub async fn hold_view(conn: &mut PgConnection, row: HoldRow) -> Result<HoldView, DbError> {
    let (hold_id, _, quantity, amount_minor, currency, expires_at, status, payment) = row;
    let unit_ids: Vec<String> =
        sqlx::query_scalar("select id from units where hold_id = $1 order by id")
            .bind(&hold_id)
            .fetch_all(&mut *conn)
            .await?;
    Ok(HoldView {
        hold_id,
        unit_ids,
        quantity,
        amount_minor,
        currency,
        expires_at,
        status,
        payment,
    })
}

pub async fn create(
    pool: &PgPool,
    idempotency: Idempotency,
    request: HoldRequest,
    now: OffsetDateTime,
    render: Render<HoldView>,
) -> Result<Stored, DbError> {
    let Some(drop_id) = drop_of_entry(pool, &request.entry_id).await? else {
        return Ok(render(&Err(Refusal::NotFound)));
    };
    let mut tx = pool.begin().await?;
    if let Some(prior) = claim(&mut tx, &idempotency, now).await? {
        tx.commit().await?;
        return Ok(prior.resolve(render));
    }
    let mut row = lock_drop(&mut tx, &drop_id)
        .await?
        .ok_or(DbError::Corrupt)?;
    settle(&mut tx, &mut row, now).await?;
    let result = place(&mut tx, &row, &request, now).await?;
    mark_sold_out(&mut tx, &row.id).await?;
    let stored = render(&result);
    record(&mut tx, &idempotency, &stored).await?;
    tx.commit().await?;
    Ok(stored)
}

async fn place(
    conn: &mut PgConnection,
    row: &DropRow,
    request: &HoldRequest,
    now: OffsetDateTime,
) -> Result<Result<HoldView, Refusal>, DbError> {
    let status: String = sqlx::query_scalar("select status from entries where id = $1")
        .bind(&request.entry_id)
        .fetch_one(&mut *conn)
        .await?;
    if status == "sold_out" {
        return Ok(Err(Refusal::SoldOut));
    }
    if status != "admitted" {
        let has_hold: bool =
            sqlx::query_scalar("select exists (select 1 from holds where entry_id = $1)")
                .bind(&request.entry_id)
                .fetch_one(&mut *conn)
                .await?;
        return Ok(Err(if has_hold {
            Refusal::HoldExists
        } else {
            Refusal::NotAdmitted
        }));
    }
    let max = i64::from(row.settings.max_units_per_customer);
    if request.quantity < 1 || request.quantity > max {
        return Ok(Err(Refusal::QuantityOutOfRange));
    }
    let unit_ids: Vec<String> = sqlx::query_scalar(
        "select id from units where drop_id = $1 and state = 'available'
         order by id limit $2 for update skip locked",
    )
    .bind(&row.id)
    .bind(request.quantity)
    .fetch_all(&mut *conn)
    .await?;
    if i64::try_from(unit_ids.len()).ok() != Some(request.quantity) {
        let counts = unit_counts(conn, &row.id).await?;
        return Ok(Err(if counts.exhausted() {
            Refusal::SoldOut
        } else {
            Refusal::InsufficientUnits
        }));
    }
    let quantity = i32::try_from(request.quantity).map_err(|_| DbError::Corrupt)?;
    let amount = row.settings.unit_price_minor * request.quantity;
    let expires_at = now + time::Duration::seconds(i64::from(row.settings.hold_ttl_seconds));
    sqlx::query(
        "insert into holds (id, drop_id, entry_id, quantity, amount_minor, currency, state,
            expires_at, created_at)
         values ($1, $2, $3, $4, $5, $6, 'held', $7, $8)",
    )
    .bind(&request.hold_id)
    .bind(&row.id)
    .bind(&request.entry_id)
    .bind(quantity)
    .bind(amount)
    .bind(row.settings.currency.as_str())
    .bind(expires_at)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    sqlx::query("update units set state = 'held', hold_id = $1 where id = any($2)")
        .bind(&request.hold_id)
        .bind(&unit_ids)
        .execute(&mut *conn)
        .await?;
    sqlx::query("update entries set status = 'holding' where id = $1")
        .bind(&request.entry_id)
        .execute(&mut *conn)
        .await?;
    let created = (
        request.hold_id.clone(),
        request.entry_id.clone(),
        quantity,
        amount,
        row.settings.currency.as_str().to_owned(),
        expires_at,
        "held".to_owned(),
        "none".to_owned(),
    );
    Ok(Ok(hold_view(conn, created).await?))
}

async fn drop_of_hold(
    pool: &PgPool,
    entry_id: &str,
    hold_id: &str,
) -> Result<Option<String>, DbError> {
    let id = sqlx::query_scalar("select drop_id from holds where id = $1 and entry_id = $2")
        .bind(hold_id)
        .bind(entry_id)
        .fetch_optional(pool)
        .await?;
    Ok(id)
}

async fn read_hold(
    conn: &mut PgConnection,
    entry_id: &str,
    hold_id: &str,
    lock: bool,
) -> Result<Option<HoldRow>, DbError> {
    let suffix = if lock { " for update" } else { "" };
    let sql = format!("{SELECT_HOLD} where id = $1 and entry_id = $2{suffix}");
    let row = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(hold_id)
        .bind(entry_id)
        .fetch_optional(&mut *conn)
        .await?;
    Ok(row)
}

pub async fn status(
    pool: &PgPool,
    entry_id: &str,
    hold_id: &str,
    now: OffsetDateTime,
) -> Result<Result<HoldView, Refusal>, DbError> {
    let Some(drop_id) = drop_of_hold(pool, entry_id, hold_id).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let Some((mut tx, _)) = begin_settled(pool, &drop_id, now).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let Some(found) = read_hold(&mut tx, entry_id, hold_id, false).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    let view = hold_view(&mut tx, found).await?;
    tx.commit().await?;
    Ok(Ok(view))
}

pub async fn release(
    pool: &PgPool,
    idempotency: Idempotency,
    entry_id: &str,
    hold_id: &str,
    now: OffsetDateTime,
    render: Render<HoldView>,
) -> Result<Stored, DbError> {
    let Some(drop_id) = drop_of_hold(pool, entry_id, hold_id).await? else {
        return Ok(render(&Err(Refusal::NotFound)));
    };
    let mut tx = pool.begin().await?;
    if let Some(prior) = claim(&mut tx, &idempotency, now).await? {
        tx.commit().await?;
        return Ok(prior.resolve(render));
    }
    let mut row = lock_drop(&mut tx, &drop_id)
        .await?
        .ok_or(DbError::Corrupt)?;
    settle(&mut tx, &mut row, now).await?;
    let result = release_held(&mut tx, &mut row, entry_id, hold_id, now).await?;
    mark_sold_out(&mut tx, &row.id).await?;
    let stored = render(&result);
    record(&mut tx, &idempotency, &stored).await?;
    tx.commit().await?;
    Ok(stored)
}

async fn release_held(
    conn: &mut PgConnection,
    row: &mut DropRow,
    entry_id: &str,
    hold_id: &str,
    now: OffsetDateTime,
) -> Result<Result<HoldView, Refusal>, DbError> {
    let Some(found) = read_hold(conn, entry_id, hold_id, true).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    if found.6 != "held" {
        return Ok(Err(Refusal::HoldNotActive));
    }
    end_hold(conn, hold_id, "released").await?;
    end_entry(conn, entry_id).await?;
    advance(conn, row, now).await?;
    let released = read_hold(conn, entry_id, hold_id, false)
        .await?
        .ok_or(DbError::Corrupt)?;
    Ok(Ok(hold_view(conn, released).await?))
}
