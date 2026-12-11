use time::{Duration, OffsetDateTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionFrontier(u32);

impl AdmissionFrontier {
    #[must_use]
    pub fn new(admission_batch: u32) -> Self {
        Self(admission_batch)
    }

    #[must_use]
    pub fn value(self) -> u32 {
        self.0
    }

    #[must_use]
    pub fn advance(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    #[must_use]
    pub fn admits(self, position: u32) -> bool {
        position >= 1 && position <= self.0
    }
}

#[must_use]
pub fn lapse_deadline(admitted_at: OffsetDateTime, admission_ttl_seconds: u32) -> OffsetDateTime {
    admitted_at + Duration::seconds(i64::from(admission_ttl_seconds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use time::macros::datetime;

    #[test]
    fn starts_at_the_batch_and_admits_positions_up_to_it() {
        let frontier = AdmissionFrontier::new(3);
        assert_eq!(frontier.value(), 3);
        assert!(frontier.admits(1) && frontier.admits(3));
        assert!(!frontier.admits(4) && !frontier.admits(0));
    }

    #[test]
    fn lapse_deadline_adds_whole_seconds() {
        let admitted = datetime!(2030-01-01 0:00 UTC);
        assert_eq!(
            lapse_deadline(admitted, 120),
            datetime!(2030-01-01 0:02 UTC)
        );
        assert_eq!(lapse_deadline(admitted, 0), admitted);
    }

    #[test]
    fn zero_batch_admits_nobody_and_advance_saturates_at_max() {
        let empty = AdmissionFrontier::new(0);
        assert!(!empty.admits(0));
        assert!(!empty.admits(1));
        assert!(empty.advance().admits(1));

        let max = AdmissionFrontier::new(u32::MAX);
        assert_eq!(max.advance().value(), u32::MAX);
        assert!(max.admits(u32::MAX));
    }

    proptest! {
        #[test]
        fn frontier_is_batch_plus_ended_entries(batch in 1_u32..10_000, ended in 0_u32..500) {
            let mut frontier = AdmissionFrontier::new(batch);
            for _ in 0..ended {
                frontier = frontier.advance();
            }
            prop_assert_eq!(frontier.value(), batch + ended);
            prop_assert!(frontier.admits(batch + ended));
            prop_assert!(!frontier.admits(batch + ended + 1));
        }
    }
}
