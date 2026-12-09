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
