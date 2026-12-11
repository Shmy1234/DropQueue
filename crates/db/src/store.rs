use dropqueue_app::{
    Answer, AuditReport, Board, DropCreated, DropStatus, EntryView, HoldRequest, HoldView,
    Idempotency, JoinRequest, Joined, NewDrop, PaymentEvent, Proof, Render, ReservationStore,
    StoreError, Stored, WebhookResult,
};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use time::OffsetDateTime;

use crate::{DbError, drops, entries, holds, payments};

#[derive(Clone)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn lift<T>(result: Result<T, DbError>) -> Result<T, StoreError> {
    result.map_err(StoreError::from)
}

impl ReservationStore for PgStore {
    async fn is_reachable(&self) -> bool {
        sqlx::query("select 1").execute(&self.pool).await.is_ok()
    }

    async fn create_drop(
        &self,
        idempotency: Idempotency,
        drop: NewDrop,
        now: OffsetDateTime,
        render: Render<DropCreated>,
    ) -> Result<Stored, StoreError> {
        lift(drops::create(&self.pool, idempotency, drop, now, render).await)
    }

    async fn drop_status(&self, drop_id: String, now: OffsetDateTime) -> Answer<DropStatus> {
        lift(drops::status(&self.pool, &drop_id, now).await)
    }

    async fn proof(&self, drop_id: String, now: OffsetDateTime) -> Answer<Proof> {
        lift(drops::proof(&self.pool, &drop_id, now).await)
    }

    async fn audit(&self, drop_id: String, now: OffsetDateTime) -> Answer<AuditReport> {
        lift(drops::audit(&self.pool, &drop_id, now).await)
    }

    async fn board(&self, drop_id: String, now: OffsetDateTime) -> Answer<Board> {
        lift(drops::board(&self.pool, &drop_id, now).await)
    }

    async fn recent_drops(&self, limit: i64) -> Result<Vec<(String, String)>, StoreError> {
        lift(drops::recent(&self.pool, limit).await)
    }

    async fn count_join(&self, client: String, minute: OffsetDateTime) -> Result<i64, StoreError> {
        lift(entries::count_join(&self.pool, &client, minute).await)
    }

    async fn join(
        &self,
        idempotency: Idempotency,
        request: JoinRequest,
        now: OffsetDateTime,
        render: Render<Joined>,
    ) -> Result<Stored, StoreError> {
        lift(entries::join(&self.pool, idempotency, request, now, render).await)
    }

    async fn entry(&self, entry_id: String, now: OffsetDateTime) -> Answer<EntryView> {
        lift(entries::view(&self.pool, &entry_id, now).await)
    }

    async fn hold(
        &self,
        idempotency: Idempotency,
        request: HoldRequest,
        now: OffsetDateTime,
        render: Render<HoldView>,
    ) -> Result<Stored, StoreError> {
        lift(holds::create(&self.pool, idempotency, request, now, render).await)
    }

    async fn hold_status(
        &self,
        entry_id: String,
        hold_id: String,
        now: OffsetDateTime,
    ) -> Answer<HoldView> {
        lift(holds::status(&self.pool, &entry_id, &hold_id, now).await)
    }

    async fn release(
        &self,
        idempotency: Idempotency,
        entry_id: String,
        hold_id: String,
        now: OffsetDateTime,
        render: Render<HoldView>,
    ) -> Result<Stored, StoreError> {
        lift(holds::release(&self.pool, idempotency, &entry_id, &hold_id, now, render).await)
    }

    async fn payment(
        &self,
        event: PaymentEvent,
        now: OffsetDateTime,
        render: Render<WebhookResult>,
    ) -> Result<Stored, StoreError> {
        lift(payments::process(&self.pool, event, now, render).await)
    }
}

pub async fn connect(database_url: &str, max_connections: u32) -> Result<PgPool, DbError> {
    let pool = PgPoolOptions::new()
        .max_connections(max_connections)
        .connect(database_url)
        .await?;
    Ok(pool)
}
