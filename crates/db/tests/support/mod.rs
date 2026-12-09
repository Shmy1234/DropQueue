use std::sync::atomic::{AtomicU32, Ordering};

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

static NEXT_DATABASE: AtomicU32 = AtomicU32::new(0);

pub async fn fresh_database() -> Result<Option<PgPool>, Box<dyn std::error::Error>> {
    let Ok(admin_url) = std::env::var("DATABASE_URL") else {
        if std::env::var("CI").is_ok() {
            return Err("DATABASE_URL must be set in CI".into());
        }
        eprintln!("DATABASE_URL is not set: database test not run locally");
        return Ok(None);
    };
    let name = format!(
        "dq_db_{}_{}",
        std::process::id(),
        NEXT_DATABASE.fetch_add(1, Ordering::Relaxed)
    );
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect(&admin_url)
        .await?;
    sqlx::query(sqlx::AssertSqlSafe(format!("create database {name}")))
        .execute(&admin)
        .await?;
    let (server, _) = admin_url
        .rsplit_once('/')
        .ok_or("DATABASE_URL has no database name")?;
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&format!("{server}/{name}"))
        .await?;
    dropqueue_db::migrate(&pool).await?;
    Ok(Some(pool))
}

pub fn assert_violates<T>(result: Result<T, sqlx::Error>, constraint: &str) -> TestResult {
    match result {
        Err(sqlx::Error::Database(error)) if error.constraint() == Some(constraint) => Ok(()),
        Err(error) => Err(format!("expected {constraint}, got {error}").into()),
        Ok(_) => Err(format!("expected {constraint}, statement succeeded").into()),
    }
}

pub async fn insert_drop(pool: &PgPool, id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into drops (id, name, units, unit_price_minor, currency, opens_at,
            lottery_window_seconds, hold_ttl_seconds, admission_ttl_seconds, max_units_per_customer,
            admission_batch, seed, seed_commitment, admission_frontier, created_at)
         values ($1, 'drop', 5, 2500, 'USD', '2030-01-01T00:00:00Z', 120, 180, 120, 2, 5,
            repeat('00', 32),
            '66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925', 5,
            '2030-01-01T00:00:00Z')",
    )
    .bind(id)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn insert_entry(
    pool: &PgPool,
    id: &str,
    customer_ref: &str,
    position: Option<i32>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into entries (id, drop_id, customer_ref, arrival, position, admitted_at, status, created_at)
         values ($1, 'drop-1', $2, 'lottery', $3, '2030-01-01T00:00:00Z', 'admitted',
            '2030-01-01T00:00:00Z')",
    )
    .bind(id)
    .bind(customer_ref)
    .bind(position)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn insert_hold(pool: &PgPool, id: &str, entry_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into holds (id, drop_id, entry_id, quantity, amount_minor, currency, state,
            expires_at, created_at)
         values ($1, 'drop-1', $2, 1, 2500, 'USD', 'held', '2030-01-01T00:03:00Z',
            '2030-01-01T00:00:00Z')",
    )
    .bind(id)
    .bind(entry_id)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn insert_unit(
    pool: &PgPool,
    id: &str,
    state: &str,
    hold_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("insert into units (id, drop_id, state, hold_id) values ($1, 'drop-1', $2, $3)")
        .bind(id)
        .bind(state)
        .bind(hold_id)
        .execute(pool)
        .await
        .map(|_| ())
}

pub async fn insert_confirmation(
    pool: &PgPool,
    hold_id: &str,
    event_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into confirmations (hold_id, event_id, confirmed_at)
         values ($1, $2, '2030-01-01T00:01:00Z')",
    )
    .bind(hold_id)
    .bind(event_id)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn insert_idempotency(pool: &PgPool, key: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into idempotency (scope, operation, key, request_hash, created_at)
         values ('drop-1', 'join', $1, 'hash', '2030-01-01T00:00:00Z')",
    )
    .bind(key)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn insert_webhook_event(pool: &PgPool, event_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into webhook_events (event_id, type, outcome, response, received_at)
         values ($1, 'payment.succeeded', 'confirmed', '{}', '2030-01-01T00:01:00Z')",
    )
    .bind(event_id)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn insert_confirmed_unit(
    pool: &PgPool,
    id: &str,
    hold_id: &str,
    confirmation_hold_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into units (id, drop_id, state, hold_id, confirmation_hold_id)
         values ($1, 'drop-1', 'confirmed', $2, $3)",
    )
    .bind(id)
    .bind(hold_id)
    .bind(confirmation_hold_id)
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn seed_hold(pool: &PgPool) -> Result<(), sqlx::Error> {
    insert_drop(pool, "drop-1").await?;
    insert_entry(pool, "entry-1", "alice", Some(1)).await?;
    insert_hold(pool, "hold-1", "entry-1").await
}
