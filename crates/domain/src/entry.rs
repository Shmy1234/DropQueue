use crate::transition::IllegalTransition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStatus {
    Waiting,
    Admitted,
    Holding,
    Purchased,
    Ended,
    SoldOut,
}

impl EntryStatus {
    pub fn admit(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Waiting, Self::Admitted)
    }

    pub fn place_hold(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Admitted, Self::Holding)
    }

    pub fn purchase(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Holding, Self::Purchased)
    }

    pub fn end_hold(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Holding, Self::Ended)
    }

    pub fn lapse(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Admitted, Self::Ended)
    }

    pub fn mark_sold_out(self) -> Result<Self, IllegalTransition> {
        self.move_from(Self::Waiting, Self::SoldOut)
    }

    #[must_use]
    pub fn occupies_admission_slot(self) -> bool {
        matches!(self, Self::Admitted | Self::Holding)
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

    fn apply(status: EntryStatus, action: u8) -> Result<EntryStatus, IllegalTransition> {
        match action % 6 {
            0 => status.admit(),
            1 => status.place_hold(),
            2 => status.purchase(),
            3 => status.end_hold(),
            4 => status.lapse(),
            _ => status.mark_sold_out(),
        }
    }

    #[test]
    fn purchase_path_and_lapse_path_are_legal() {
        let purchased = EntryStatus::Waiting
            .admit()
            .and_then(EntryStatus::place_hold);
        assert_eq!(
            purchased.and_then(EntryStatus::purchase),
            Ok(EntryStatus::Purchased)
        );
        assert_eq!(
            EntryStatus::Waiting.admit().and_then(EntryStatus::lapse),
            Ok(EntryStatus::Ended)
        );
        assert_eq!(
            EntryStatus::Waiting.mark_sold_out(),
            Ok(EntryStatus::SoldOut)
        );
    }

    #[test]
    fn ended_purchased_and_sold_out_are_final() {
        for status in [
            EntryStatus::Ended,
            EntryStatus::Purchased,
            EntryStatus::SoldOut,
        ] {
            for action in 0..6 {
                assert_eq!(apply(status, action), Err(IllegalTransition));
            }
        }
    }

    #[test]
    fn non_terminal_states_reject_out_of_order_transitions_and_track_slots() {
        assert_eq!(EntryStatus::Waiting.place_hold(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Waiting.purchase(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Waiting.end_hold(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Waiting.lapse(), Err(IllegalTransition));

        assert_eq!(EntryStatus::Admitted.admit(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Admitted.purchase(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Admitted.end_hold(), Err(IllegalTransition));
        assert_eq!(
            EntryStatus::Admitted.mark_sold_out(),
            Err(IllegalTransition)
        );

        assert_eq!(EntryStatus::Holding.admit(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Holding.place_hold(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Holding.lapse(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Holding.mark_sold_out(), Err(IllegalTransition));
        assert_eq!(EntryStatus::Holding.end_hold(), Ok(EntryStatus::Ended));

        assert!(!EntryStatus::Waiting.occupies_admission_slot());
        assert!(EntryStatus::Admitted.occupies_admission_slot());
        assert!(EntryStatus::Holding.occupies_admission_slot());
        assert!(!EntryStatus::Purchased.occupies_admission_slot());
        assert!(!EntryStatus::Ended.occupies_admission_slot());
        assert!(!EntryStatus::SoldOut.occupies_admission_slot());
    }

    proptest! {
        #[test]
        fn an_entry_frees_its_admission_slot_at_most_once(
            actions in prop::collection::vec(any::<u8>(), 0..40)
        ) {
            let mut status = EntryStatus::Waiting;
            let mut freed = 0;
            for action in actions {
                let before = status;
                if let Ok(next) = apply(status, action) {
                    status = next;
                }
                if before.occupies_admission_slot() && !status.occupies_admission_slot() {
                    freed += 1;
                }
            }
            prop_assert!(freed <= 1);
        }
    }
}
