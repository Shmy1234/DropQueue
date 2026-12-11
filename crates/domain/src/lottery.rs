use sha2::{Digest, Sha256};

use crate::{CustomerRef, Seed};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ticket([u8; 32]);

impl Ticket {
    #[must_use]
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
}

#[must_use]
pub fn ticket(seed: &Seed, customer: &CustomerRef) -> Ticket {
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    hasher.update(customer.as_str().as_bytes());
    Ticket(hasher.finalize().into())
}

pub fn rank<K>(
    seed: &Seed,
    entries: impl IntoIterator<Item = (K, CustomerRef)>,
) -> Vec<(K, Ticket)> {
    let mut ranked: Vec<_> = entries
        .into_iter()
        .map(|(key, customer)| (key, ticket(seed, &customer)))
        .collect();
    ranked.sort_by_key(|(_, ticket)| *ticket);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CustomerRef, Seed};
    use proptest::prelude::*;

    const SEED_A: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const SEED_A_RANKING: [(&str, &str); 6] = [
        (
            "bob",
            "1fc2cd2e7ec09cb26ed05f6928ecb3410bfc514097082e954cb3edae5e88aac5",
        ),
        (
            "alice",
            "3dd374340e1f0a5cf4070894c82b9e7253298c0c7be70a7f3a03f024c1dfea17",
        ),
        (
            "frank",
            "46d18733bc783978e91953b79d13babdb73204bb961f8272fdf835c9e6b57d53",
        ),
        (
            "carol",
            "66d6d713b5d35d11de864d237ae05ea481d0cb9151fbffcad5d5a790e2743b6c",
        ),
        (
            "dave",
            "a9c5b8e04ed55e9cc6981a70f6c552998c041277c8bdaebebbb046660b38222c",
        ),
        (
            "erin",
            "ba36626cffe2660ce43a5283a3f51749826d5ea4dfe2d9dc3c71564e920850d1",
        ),
    ];

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn reference(value: &str) -> Result<CustomerRef, crate::CustomerRefError> {
        CustomerRef::parse(value)
    }

    fn seed() -> Result<Seed, crate::SeedError> {
        Seed::parse(SEED_A)
    }

    #[test]
    fn ticket_matches_independent_sha256_vector() -> TestResult {
        let found = ticket(&seed()?, &reference("alice")?);
        assert_eq!(
            found.to_hex(),
            "3dd374340e1f0a5cf4070894c82b9e7253298c0c7be70a7f3a03f024c1dfea17"
        );
        Ok(())
    }

    #[test]
    fn ranking_orders_by_ticket_bytes_ascending() -> TestResult {
        let mut entries = Vec::new();
        for name in ["alice", "bob", "carol", "dave", "erin", "frank"] {
            entries.push((name, reference(name)?));
        }
        let ranked = rank(&seed()?, entries);
        let found: Vec<_> = ranked
            .iter()
            .map(|(name, ticket)| (*name, ticket.to_hex()))
            .collect();
        let expected: Vec<_> = SEED_A_RANKING
            .iter()
            .map(|(name, ticket)| (*name, (*ticket).to_owned()))
            .collect();
        assert_eq!(found, expected);
        Ok(())
    }

    #[test]
    fn empty_and_single_entry_rankings_are_well_defined() -> TestResult {
        let s = seed()?;
        let empty: Vec<(u32, CustomerRef)> = Vec::new();
        assert_eq!(rank(&s, empty), Vec::new());
        let single = vec![(42_u32, reference("solo-user")?)];
        let ranked = rank(&s, single);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].0, 42);
        assert_eq!(ranked[0].1, ticket(&s, &reference("solo-user")?));
        Ok(())
    }

    #[test]
    fn distinct_seeds_change_ticket_for_same_customer() -> TestResult {
        let customer = reference("alice")?;
        let first = Seed::from_bytes([1_u8; 32]);
        let second = Seed::from_bytes([2_u8; 32]);
        assert_ne!(ticket(&first, &customer), ticket(&second, &customer));
        Ok(())
    }

    proptest! {
        #[test]
        fn ranking_ignores_input_order(
            names in prop::collection::hash_set("[a-z0-9]{1,16}", 1..30)
                .prop_map(|set| set.into_iter().collect::<Vec<_>>()),
            seed_bytes in any::<[u8; 32]>(),
        ) {
            let seed = Seed::from_bytes(seed_bytes);
            let mut forward = Vec::new();
            for name in &names {
                let parsed = reference(name).map_err(|e| TestCaseError::fail(e.to_string()))?;
                forward.push((name.clone(), parsed));
            }
            let mut backward = forward.clone();
            backward.reverse();
            prop_assert_eq!(rank(&seed, forward), rank(&seed, backward));
        }

        #[test]
        fn ranking_outputs_monotonically_sorted_tickets_and_preserves_count(
            names in prop::collection::hash_set("[a-z0-9._-]{1,20}", 0..40)
                .prop_map(|set| set.into_iter().collect::<Vec<_>>()),
            seed_bytes in any::<[u8; 32]>(),
        ) {
            let seed = Seed::from_bytes(seed_bytes);
            let mut entries = Vec::new();
            for (index, name) in names.iter().enumerate() {
                let parsed = reference(name).map_err(|e| TestCaseError::fail(e.to_string()))?;
                entries.push((index, parsed));
            }
            let ranked = rank(&seed, entries);
            prop_assert_eq!(ranked.len(), names.len());
            for pair in ranked.windows(2) {
                prop_assert!(pair[0].1 <= pair[1].1);
            }
        }
    }
}
