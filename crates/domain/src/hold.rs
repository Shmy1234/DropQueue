use crate::transition::IllegalTransition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldState {
    Held,
    Confirmed,
    Expired,
    Released,
    Failed,
}

impl HoldState {
    pub fn confirm(self) -> Result<Self, IllegalTransition> {
        self.leave_held(Self::Confirmed)
    }

    pub fn expire(self) -> Result<Self, IllegalTransition> {
        self.leave_held(Self::Expired)
    }

    pub fn release(self) -> Result<Self, IllegalTransition> {
        self.leave_held(Self::Released)
    }

    pub fn fail(self) -> Result<Self, IllegalTransition> {
        self.leave_held(Self::Failed)
    }

    #[must_use]
    pub fn returns_units(self) -> bool {
        matches!(self, Self::Expired | Self::Released | Self::Failed)
    }

    fn leave_held(self, to: Self) -> Result<Self, IllegalTransition> {
        if self == Self::Held {
            Ok(to)
        } else {
            Err(IllegalTransition)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [HoldState; 5] = [
        HoldState::Held,
        HoldState::Confirmed,
        HoldState::Expired,
        HoldState::Released,
        HoldState::Failed,
    ];

    #[test]
    fn held_reaches_each_end_state() {
        assert_eq!(HoldState::Held.confirm(), Ok(HoldState::Confirmed));
        assert_eq!(HoldState::Held.expire(), Ok(HoldState::Expired));
        assert_eq!(HoldState::Held.release(), Ok(HoldState::Released));
        assert_eq!(HoldState::Held.fail(), Ok(HoldState::Failed));
    }

    #[test]
    fn only_held_has_outgoing_transitions() {
        for state in ALL.into_iter().filter(|state| *state != HoldState::Held) {
            assert_eq!(state.confirm(), Err(IllegalTransition));
            assert_eq!(state.expire(), Err(IllegalTransition));
            assert_eq!(state.release(), Err(IllegalTransition));
            assert_eq!(state.fail(), Err(IllegalTransition));
        }
    }

    #[test]
    fn expired_released_and_failed_return_units_but_confirmed_does_not() {
        let returning: Vec<_> = ALL
            .into_iter()
            .filter(|state| state.returns_units())
            .collect();
        assert_eq!(
            returning,
            [HoldState::Expired, HoldState::Released, HoldState::Failed]
        );
    }
}
