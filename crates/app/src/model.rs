use dropqueue_domain::{Currency, CustomerRef, Seed};
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropSettings {
    pub name: String,
    pub units: i32,
    pub unit_price_minor: i64,
    pub currency: Currency,
    pub opens_at: OffsetDateTime,
    pub lottery_window_seconds: i32,
    pub hold_ttl_seconds: i32,
    pub admission_ttl_seconds: i32,
    pub max_units_per_customer: i32,
    pub admission_batch: i32,
}

impl DropSettings {
    #[must_use]
    pub fn window_closes_at(&self) -> OffsetDateTime {
        self.opens_at + time::Duration::seconds(i64::from(self.lottery_window_seconds))
    }
}

#[derive(Debug, Clone)]
pub struct NewDrop {
    pub id: String,
    pub settings: DropSettings,
    pub seed: Seed,
    pub unit_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropCreated {
    pub drop_id: String,
    pub settings: DropSettings,
    pub seed_commitment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitCounts {
    pub total: i64,
    pub available: i64,
    pub held: i64,
    pub confirmed: i64,
}

impl UnitCounts {
    #[must_use]
    pub fn exhausted(self) -> bool {
        self.available == 0 && self.held == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropStatus {
    pub created: DropCreated,
    pub seed: Option<String>,
    pub units: UnitCounts,
    pub entries: i64,
    pub admission_frontier: i64,
    pub phase: &'static str,
}

#[derive(Debug, Clone)]
pub struct JoinRequest {
    pub drop_id: String,
    pub entry_id: String,
    pub customer_ref: CustomerRef,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    pub entry_id: String,
    pub arrival: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryView {
    pub entry_id: String,
    pub drop_id: String,
    pub arrival: String,
    pub position: Option<i32>,
    pub status: String,
    pub admitted_at: Option<OffsetDateTime>,
    pub hold_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HoldRequest {
    pub hold_id: String,
    pub entry_id: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldView {
    pub hold_id: String,
    pub unit_ids: Vec<String>,
    pub quantity: i32,
    pub amount_minor: i64,
    pub currency: String,
    pub expires_at: OffsetDateTime,
    pub status: String,
    pub payment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentKind {
    Succeeded,
    Failed,
}

#[derive(Debug, Clone)]
pub struct PaymentEvent {
    pub event_id: String,
    pub kind: PaymentKind,
    pub hold_id: String,
    pub amount_minor: i64,
    pub currency: Currency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookResult {
    pub event_id: String,
    pub outcome: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofLine {
    pub position: i32,
    pub entry_id: String,
    pub ticket: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    pub drop_id: String,
    pub seed: String,
    pub seed_commitment: String,
    pub lottery: Vec<ProofLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub drop_id: String,
    pub units: UnitCounts,
    pub late_payments: i64,
    pub violations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardEntry {
    pub customer_ref: String,
    pub arrival: String,
    pub position: Option<i32>,
    pub status: String,
    pub hold_state: Option<String>,
    pub quantity: Option<i32>,
    pub expires_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub status: DropStatus,
    pub entries: Vec<BoardEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn window_closes_at_adds_lottery_window_seconds() -> Result<(), dropqueue_domain::MoneyError> {
        let base = datetime!(2030-01-01 12:00 UTC);
        let settings = DropSettings {
            name: "test".to_owned(),
            units: 10,
            unit_price_minor: 1000,
            currency: Currency::parse("USD")?,
            opens_at: base,
            lottery_window_seconds: 120,
            hold_ttl_seconds: 180,
            admission_ttl_seconds: 120,
            max_units_per_customer: 2,
            admission_batch: 10,
        };
        assert_eq!(settings.window_closes_at(), datetime!(2030-01-01 12:02 UTC));
        let immediate = DropSettings {
            lottery_window_seconds: 0,
            ..settings
        };
        assert_eq!(immediate.window_closes_at(), base);
        Ok(())
    }

    #[test]
    fn unit_counts_exhausted_only_when_no_available_or_held_remain() {
        let confirmed_all = UnitCounts {
            total: 10,
            available: 0,
            held: 0,
            confirmed: 10,
        };
        assert!(confirmed_all.exhausted());

        let still_held = UnitCounts {
            total: 10,
            available: 0,
            held: 1,
            confirmed: 9,
        };
        assert!(!still_held.exhausted());

        let still_available = UnitCounts {
            total: 10,
            available: 1,
            held: 0,
            confirmed: 9,
        };
        assert!(!still_available.exhausted());
    }
}
