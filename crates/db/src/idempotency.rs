use dropqueue_app::{Idempotency, Refusal, Render, Stored};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::DbError;

pub enum Prior {
    Stored(Stored),
    Reused,
}

impl Prior {
    pub fn resolve<T>(self, render: Render<T>) -> Stored {
        match self {
            Self::Stored(stored) => stored,
            Self::Reused => render(&Err(Refusal::IdempotencyKeyReused)),
        }
    }
}

pub async fn claim(
    conn: &mut PgConnection,
    key: &Idempotency,
    now: OffsetDateTime,
) -> Result<Option<Prior>, DbError> {
    let inserted = sqlx::query(
        "insert into idempotency (scope, operation, key, request_hash, created_at)
         values ($1, $2, $3, $4, $5) on conflict do nothing",
    )
    .bind(&key.scope)
    .bind(key.operation)
    .bind(&key.key)
    .bind(&key.request_hash)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    if inserted.rows_affected() == 1 {
        return Ok(None);
    }
    let (hash, status, body): (String, Option<i32>, Option<String>) = sqlx::query_as(
        "select request_hash, status, body from idempotency
         where scope = $1 and operation = $2 and key = $3",
    )
    .bind(&key.scope)
    .bind(key.operation)
    .bind(&key.key)
    .fetch_one(&mut *conn)
    .await?;
    if hash != key.request_hash {
        return Ok(Some(Prior::Reused));
    }
    let status = status.and_then(|code| u16::try_from(code).ok());
    match (status, body) {
        (Some(status), Some(body)) => Ok(Some(Prior::Stored(Stored { status, body }))),
        _ => Err(DbError::Corrupt),
    }
}

pub async fn record(
    conn: &mut PgConnection,
    key: &Idempotency,
    stored: &Stored,
) -> Result<(), DbError> {
    sqlx::query(
        "update idempotency set status = $4, body = $5
         where scope = $1 and operation = $2 and key = $3",
    )
    .bind(&key.scope)
    .bind(key.operation)
    .bind(&key.key)
    .bind(i32::from(stored.status))
    .bind(&stored.body)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
