use time::OffsetDateTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DueKind {
    WindowClose,
    HoldExpiry,
    Lapse,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Due<K> {
    pub at: OffsetDateTime,
    pub kind: DueKind,
    pub key: K,
}

#[must_use]
pub fn due_in_order<K: Ord>(
    pending: Vec<Due<K>>,
    now: OffsetDateTime,
) -> (Vec<Due<K>>, Vec<Due<K>>) {
    let (mut due, later): (Vec<_>, Vec<_>) = pending.into_iter().partition(|item| item.at <= now);
    due.sort();
    (due, later)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use time::Duration;
    use time::macros::datetime;

    const START: OffsetDateTime = datetime!(2030-01-01 0:00 UTC);

    fn item(seconds: i64, kind: DueKind, key: u8) -> Due<u8> {
        Due {
            at: START + Duration::seconds(seconds),
            kind,
            key,
        }
    }

    #[test]
    fn splits_at_now_inclusive_and_sorts_by_time() {
        let pending = vec![
            item(30, DueKind::Lapse, 1),
            item(10, DueKind::HoldExpiry, 2),
            item(20, DueKind::WindowClose, 3),
        ];
        let (due, later) = due_in_order(pending, START + Duration::seconds(20));
        assert_eq!(
            due,
            vec![
                item(10, DueKind::HoldExpiry, 2),
                item(20, DueKind::WindowClose, 3)
            ]
        );
        assert_eq!(later, vec![item(30, DueKind::Lapse, 1)]);
    }

    #[test]
    fn simultaneous_items_run_window_close_then_expiry_then_lapse() {
        let pending = vec![
            item(5, DueKind::Lapse, 1),
            item(5, DueKind::HoldExpiry, 1),
            item(5, DueKind::WindowClose, 1),
        ];
        let (due, _) = due_in_order(pending, START + Duration::seconds(5));
        let kinds: Vec<_> = due.iter().map(|item| item.kind).collect();
        assert_eq!(
            kinds,
            [DueKind::WindowClose, DueKind::HoldExpiry, DueKind::Lapse]
        );
    }

    #[test]
    fn identical_time_and_kind_break_ties_by_key_and_handle_empty_input() {
        let (due, later) = due_in_order(Vec::<Due<u8>>::new(), START);
        assert_eq!(due, Vec::new());
        assert_eq!(later, Vec::new());

        let pending = vec![
            item(10, DueKind::HoldExpiry, 9),
            item(10, DueKind::HoldExpiry, 2),
            item(10, DueKind::HoldExpiry, 5),
        ];
        let (due, later) = due_in_order(pending, START + Duration::seconds(10));
        let keys: Vec<_> = due.iter().map(|entry| entry.key).collect();
        assert_eq!(keys, [2, 5, 9]);
        assert_eq!(later, Vec::new());
    }

    fn arbitrary_item() -> impl Strategy<Value = Due<u8>> {
        (0_i64..100, 0_u8..3, any::<u8>()).prop_map(|(seconds, kind, key)| {
            let kind =
                [DueKind::WindowClose, DueKind::HoldExpiry, DueKind::Lapse][usize::from(kind)];
            item(seconds, kind, key)
        })
    }

    proptest! {
        #[test]
        fn order_does_not_depend_on_input_order_or_batching(
            items in prop::collection::vec(arbitrary_item(), 0..30),
            split in 0_i64..100,
        ) {
            let now = START + Duration::seconds(100);
            let mut reversed = items.clone();
            reversed.reverse();
            let (whole, _) = due_in_order(items.clone(), now);
            let (from_reversed, _) = due_in_order(reversed, now);
            prop_assert_eq!(&whole, &from_reversed);

            let midpoint = START + Duration::seconds(split);
            let (first, rest) = due_in_order(items, midpoint);
            let (second, _) = due_in_order(rest, now);
            let batched: Vec<_> = first.into_iter().chain(second).collect();
            prop_assert_eq!(batched, whole);
        }
    }
}
