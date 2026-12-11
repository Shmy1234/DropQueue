use std::sync::Mutex;

use time::OffsetDateTime;
use time::macros::datetime;

pub trait Clock: Send + Sync {
    fn now(&self) -> OffsetDateTime;
}

pub trait SettableClock: Clock {
    fn advance_to(&self, target: OffsetDateTime) -> Result<(), ClockBackwards>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the clock cannot move backwards")]
pub struct ClockBackwards;

#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
}

#[derive(Debug)]
pub struct ManualClock {
    current: Mutex<OffsetDateTime>,
}

impl ManualClock {
    pub const START: OffsetDateTime = datetime!(2030-01-01 0:00 UTC);

    #[must_use]
    pub fn new() -> Self {
        Self {
            current: Mutex::new(Self::START),
        }
    }
}

impl Default for ManualClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for ManualClock {
    fn now(&self) -> OffsetDateTime {
        *self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl SettableClock for ManualClock {
    fn advance_to(&self, target: OffsetDateTime) -> Result<(), ClockBackwards> {
        let mut current = self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if target < *current {
            return Err(ClockBackwards);
        }
        *current = target;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_clock_starts_at_the_documented_instant() {
        assert_eq!(ManualClock::new().now(), datetime!(2030-01-01 0:00 UTC));
    }

    #[test]
    fn manual_clock_moves_forward_and_refuses_to_go_back() {
        let clock = ManualClock::new();
        assert_eq!(clock.advance_to(datetime!(2030-01-01 0:01:40 UTC)), Ok(()));
        assert_eq!(clock.now(), datetime!(2030-01-01 0:01:40 UTC));
        assert_eq!(
            clock.advance_to(datetime!(2030-01-01 0:00:50 UTC)),
            Err(ClockBackwards)
        );
        assert_eq!(clock.now(), datetime!(2030-01-01 0:01:40 UTC));
    }

    #[test]
    fn staying_at_the_same_instant_is_allowed() {
        let clock = ManualClock::new();
        assert_eq!(clock.advance_to(ManualClock::START), Ok(()));
    }

    #[test]
    fn system_clock_is_after_the_manual_start() {
        assert!(SystemClock.now() > ManualClock::START - time::Duration::days(3650));
    }

    #[test]
    fn default_manual_clock_matches_start_and_advances_monotonically() {
        let clock = ManualClock::default();
        assert_eq!(clock.now(), ManualClock::START);
        let t1 = datetime!(2030-01-01 0:05 UTC);
        let t2 = datetime!(2030-01-01 0:10 UTC);
        assert_eq!(clock.advance_to(t1), Ok(()));
        assert_eq!(clock.advance_to(t2), Ok(()));
        assert_eq!(clock.advance_to(t1), Err(ClockBackwards));
        assert_eq!(clock.now(), t2);
    }
}
