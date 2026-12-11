use std::future::Future;

use time::OffsetDateTime;

use crate::model::{
    AuditReport, Board, DropCreated, DropStatus, EntryView, HoldRequest, HoldView, JoinRequest,
    Joined, NewDrop, PaymentEvent, Proof, WebhookResult,
};
use crate::outcome::{Answer, Idempotency, Render, StoreError, Stored};

pub trait ReservationStore: Send + Sync + 'static {
    fn is_reachable(&self) -> impl Future<Output = bool> + Send;

    fn create_drop(
        &self,
        idempotency: Idempotency,
        drop: NewDrop,
        now: OffsetDateTime,
        render: Render<DropCreated>,
    ) -> impl Future<Output = Result<Stored, StoreError>> + Send;

    fn drop_status(
        &self,
        drop_id: String,
        now: OffsetDateTime,
    ) -> impl Future<Output = Answer<DropStatus>> + Send;

    fn proof(
        &self,
        drop_id: String,
        now: OffsetDateTime,
    ) -> impl Future<Output = Answer<Proof>> + Send;

    fn audit(
        &self,
        drop_id: String,
        now: OffsetDateTime,
    ) -> impl Future<Output = Answer<AuditReport>> + Send;

    fn board(
        &self,
        drop_id: String,
        now: OffsetDateTime,
    ) -> impl Future<Output = Answer<Board>> + Send;

    fn recent_drops(
        &self,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<(String, String)>, StoreError>> + Send;

    fn count_join(
        &self,
        client: String,
        minute: OffsetDateTime,
    ) -> impl Future<Output = Result<i64, StoreError>> + Send;

    fn join(
        &self,
        idempotency: Idempotency,
        request: JoinRequest,
        now: OffsetDateTime,
        render: Render<Joined>,
    ) -> impl Future<Output = Result<Stored, StoreError>> + Send;

    fn entry(
        &self,
        entry_id: String,
        now: OffsetDateTime,
    ) -> impl Future<Output = Answer<EntryView>> + Send;

    fn hold(
        &self,
        idempotency: Idempotency,
        request: HoldRequest,
        now: OffsetDateTime,
        render: Render<HoldView>,
    ) -> impl Future<Output = Result<Stored, StoreError>> + Send;

    fn hold_status(
        &self,
        entry_id: String,
        hold_id: String,
        now: OffsetDateTime,
    ) -> impl Future<Output = Answer<HoldView>> + Send;

    fn release(
        &self,
        idempotency: Idempotency,
        entry_id: String,
        hold_id: String,
        now: OffsetDateTime,
        render: Render<HoldView>,
    ) -> impl Future<Output = Result<Stored, StoreError>> + Send;

    fn payment(
        &self,
        event: PaymentEvent,
        now: OffsetDateTime,
        render: Render<WebhookResult>,
    ) -> impl Future<Output = Result<Stored, StoreError>> + Send;
}
