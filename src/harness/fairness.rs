use dropqueue_domain::{CustomerRef, Seed, rank};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde_json::{Value, json};

const GROUPS: [(&str, u32); 3] = [("fast", 10_000), ("medium", 60_000), ("slow", 250_000)];
const REACTION_MAX_MICROS: u32 = 200_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shares([f64; 3]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub fifo: Shares,
    pub lottery: Shares,
}

#[must_use]
pub fn simulate(seed: u64, customers: u32, units: u32) -> Outcome {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut arrivals: Vec<(u32, usize)> = (0..customers)
        .map(|index| {
            let group = index as usize % GROUPS.len();
            let reaction = rng.random_range(0..=REACTION_MAX_MICROS);
            (GROUPS[group].1 + reaction, index as usize)
        })
        .collect();
    arrivals.sort_unstable();
    let fifo_order = arrivals.into_iter().map(|(_, index)| index);
    let mut lottery_seed = [0_u8; 32];
    rng.fill(&mut lottery_seed);
    Outcome {
        fifo: win_shares(fifo_order, units),
        lottery: win_shares(lottery_order(&lottery_seed, customers), units),
    }
}

fn lottery_order(seed_bytes: &[u8; 32], customers: u32) -> impl Iterator<Item = usize> {
    let seed = Seed::from_bytes(*seed_bytes);
    let entries = (0..customers).filter_map(|index| {
        let reference = CustomerRef::parse(&format!("sim-{index}")).ok()?;
        Some((index as usize, reference))
    });
    rank(&seed, entries).into_iter().map(|(index, _)| index)
}

fn win_shares(order: impl Iterator<Item = usize>, units: u32) -> Shares {
    let mut wins = [0_u32; 3];
    for index in order.take(units as usize) {
        wins[index % GROUPS.len()] += 1;
    }
    Shares(wins.map(|count| f64::from(count) / f64::from(units.max(1))))
}

#[must_use]
pub fn report_parameters(customers: u32, units: u32) -> Value {
    json!({
        "customers": customers,
        "units": units,
        "one_way_latency_ms": { "fast": 10, "medium": 60, "slow": 250 },
        "reaction_delay_ms": "uniform 0-200 after opening",
    })
}

#[must_use]
pub fn mean_shares(per_seed: &[Shares]) -> Shares {
    let count = f64::from(u32::try_from(per_seed.len()).unwrap_or(u32::MAX).max(1));
    let mut total = [0.0; 3];
    for shares in per_seed {
        for (sum, share) in total.iter_mut().zip(shares.0) {
            *sum += share;
        }
    }
    Shares(total.map(|sum| sum / count))
}

#[must_use]
pub fn shares_json(shares: Shares) -> Value {
    json!({ "fast": shares.0[0], "medium": shares.0[1], "slow": shares.0[2] })
}

#[must_use]
pub fn population_json(customers: u32) -> Value {
    let size = |group: u32| f64::from((customers + 2 - group) / 3);
    let total = f64::from(customers.max(1));
    json!({ "fast": size(0) / total, "medium": size(1) / total, "slow": size(2) / total })
}

#[must_use]
pub fn win_share_json(outcomes: &[Outcome]) -> Value {
    let fifo: Vec<_> = outcomes.iter().map(|outcome| outcome.fifo).collect();
    let lottery: Vec<_> = outcomes.iter().map(|outcome| outcome.lottery).collect();
    json!({
        "fifo": shares_json(mean_shares(&fifo)),
        "lottery": shares_json(mean_shares(&lottery)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn many(seeds: std::ops::RangeInclusive<u64>) -> Vec<Outcome> {
        seeds.map(|seed| simulate(seed, 2000, 200)).collect()
    }

    #[test]
    fn same_seed_gives_the_same_outcome() {
        assert_eq!(simulate(3, 300, 30), simulate(3, 300, 30));
    }

    #[test]
    fn shares_sum_to_one_under_both_policies() {
        let outcome = simulate(5, 600, 60);
        for shares in [outcome.fifo, outcome.lottery] {
            assert!((shares.0.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn fifo_favours_the_fastest_group_on_the_protocol_setup() {
        let fifo: Vec<_> = many(1..=30).iter().map(|outcome| outcome.fifo).collect();
        assert!(mean_shares(&fifo).0[0] > 0.6, "{:?}", mean_shares(&fifo));
    }

    #[test]
    fn lottery_shares_are_within_five_points_of_a_third_on_the_protocol_setup() {
        let lottery: Vec<_> = many(1..=30).iter().map(|outcome| outcome.lottery).collect();
        for share in mean_shares(&lottery).0 {
            assert!((share - 1.0 / 3.0).abs() < 0.05, "{share}");
        }
    }

    #[test]
    fn population_is_split_into_equal_thirds() {
        let population = population_json(2000);
        for group in ["fast", "medium", "slow"] {
            let share = population[group].as_f64().unwrap_or(0.0);
            assert!((share - 1.0 / 3.0).abs() < 0.001, "{group} {share}");
        }
    }

    #[test]
    fn mean_shares_and_report_helpers_handle_empty_and_multi_seed_inputs() {
        assert_eq!(mean_shares(&[]), Shares([0.0, 0.0, 0.0]));
        let pair = [Shares([0.9, 0.1, 0.0]), Shares([0.3, 0.4, 0.3])];
        let averaged = mean_shares(&pair);
        assert!((averaged.0[0] - 0.6).abs() < 1e-9);
        assert!((averaged.0[1] - 0.25).abs() < 1e-9);
        assert!((averaged.0[2] - 0.15).abs() < 1e-9);

        let outcomes = [simulate(1, 300, 30), simulate(2, 300, 30)];
        let json = win_share_json(&outcomes);
        for policy in ["fifo", "lottery"] {
            let sum: f64 = ["fast", "medium", "slow"]
                .iter()
                .map(|group| json[policy][group].as_f64().unwrap_or(0.0))
                .sum();
            assert!((sum - 1.0).abs() < 1e-9, "{policy} sum {sum}");
        }

        let single = population_json(1);
        assert_eq!(single["fast"].as_f64(), Some(1.0));
        assert_eq!(single["medium"].as_f64(), Some(0.0));
        assert_eq!(single["slow"].as_f64(), Some(0.0));

        let params = report_parameters(2000, 200);
        assert_eq!(params["customers"].as_u64(), Some(2000));
        assert_eq!(params["units"].as_u64(), Some(200));
        assert_eq!(params["one_way_latency_ms"]["fast"].as_u64(), Some(10));
    }
}
