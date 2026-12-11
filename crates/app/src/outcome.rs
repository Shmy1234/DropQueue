#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotFound,
    DropNotOpen,
    AlreadyJoined,
    NotAdmitted,
    HoldExists,
    InsufficientUnits,
    SoldOut,
    HoldNotActive,
    WindowOpen,
    IdempotencyKeyReused,
    QuantityOutOfRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub status: u16,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Idempotency {
    pub scope: String,
    pub operation: &'static str,
    pub key: String,
    pub request_hash: String,
}

pub type Render<T> = Box<dyn FnOnce(&Result<T, Refusal>) -> Stored + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the reservation store is unavailable")]
pub struct StoreError;

pub type Answer<T> = Result<Result<T, Refusal>, StoreError>;
