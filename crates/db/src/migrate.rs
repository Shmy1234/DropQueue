use sqlx::PgPool;

use crate::DbError;

const MIGRATION_LOCK_KEY: i64 = 7_243_901_552;

const MIGRATIONS: [(&str, &str); 2] = [
    ("0001_schema", include_str!("../migrations/0001_schema.sql")),
    (
        "0002_hold_quantity",
        include_str!("../migrations/0002_hold_quantity.sql"),
    ),
];

pub async fn migrate(pool: &PgPool) -> Result<(), DbError> {
    let mut transaction = pool.begin().await?;
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("create table if not exists schema_migrations (version text primary key)")
        .execute(&mut *transaction)
        .await?;
    for (version, script) in MIGRATIONS {
        let applied: bool = sqlx::query_scalar(
            "select exists (select 1 from schema_migrations where version = $1)",
        )
        .bind(version)
        .fetch_one(&mut *transaction)
        .await?;
        if !applied {
            sqlx::raw_sql(script).execute(&mut *transaction).await?;
            sqlx::query("insert into schema_migrations (version) values ($1)")
                .bind(version)
                .execute(&mut *transaction)
                .await?;
        }
    }
    transaction.commit().await?;
    Ok(())
}
