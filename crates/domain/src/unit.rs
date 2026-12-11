use crate::transition::IllegalTransition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitState {
    Available,
    Held,
    Confirmed,
}

impl UnitState {
    pub fn hold(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Available, Self::Held)
    }

    pub fn confirm(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Held, Self::Confirmed)
    }

    pub fn give_back(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Held, Self::Available)
    }

    fn move_from(self, from: Self, to: Self) -> Result<Self, IllegalTransition> {
        if self == from {
            Ok(to)
        } else {
            Err(IllegalTransition)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn follows_the_documented_cycle() {
        assert_eq!(UnitState::Available.hold(), Ok(UnitState::Held));
        assert_eq!(UnitState::Held.confirm(), Ok(UnitState::Confirmed));
        assert_eq!(UnitState::Held.give_back(), Ok(UnitState::Available));
    }

    #[test]
    fn confirmed_is_final_and_available_cannot_confirm() {
        assert_eq!(UnitState::Confirmed.give_back(), Err(IllegalTransition));
        assert_eq!(UnitState::Confirmed.hold(), Err(IllegalTransition));
        assert_eq!(UnitState::Confirmed.confirm(), Err(IllegalTransition));
        assert_eq!(UnitState::Available.confirm(), Err(IllegalTransition));
        assert_eq!(UnitState::Available.give_back(), Err(IllegalTransition));
        assert_eq!(UnitState::Held.hold(), Err(IllegalTransition));
    }

    proptest! {
        #[test]
        fn once_confirmed_a_unit_never_leaves_confirmed(actions in prop::collection::vec(0_u8..3, 0..40)) {
            let mut state = UnitState::Available;
            let mut ever_confirmed = false;
            for action in actions {
                let next = match action {
                    0 => state.hold(),
                    1 => state.confirm(),
                    _ => state.give_back(),
                };
                if let Ok(updated) = next {
                    state = updated;
                }
                if ever_confirmed {
                    prop_assert_eq!(state, UnitState::Confirmed);
                }
                if state == UnitState::Confirmed {
                    ever_confirmed = true;
                }
            }
        }
    }
}
