use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const WINDOW_SECONDS: u32 = 120;
const HOLD_TTL_SECONDS: u32 = 180;
const MAX_UNITS_PER_CUSTOMER: u32 = 2;
const LATE_PERCENT: u32 = 10;

#[must_use]
pub fn digest(plan: &Value) -> String {
    hex::encode(Sha256::digest(plan.to_string().as_bytes()))
}

#[must_use]
pub fn plan_line(seed: u64) -> String {
    let plan = generate(seed);
    json!({ "seed": seed, "digest": digest(&plan), "plan": plan }).to_string()
}

#[must_use]
pub fn generate(seed: u64) -> Value {
    let mut rng = StdRng::seed_from_u64(seed);
    let customer_count = rng.random_range(40..=120_u32);
    let units = rng.random_range(5..=40_u32);
    let mut drop_seed = [0_u8; 32];
    rng.fill(&mut drop_seed);
    let customers = customers(&mut rng, customer_count);
    let webhooks = webhooks(&mut rng, seed, &customers);
    json!({
        "drop": {
            "units": units,
            "price_minor": 2500,
            "currency": "USD",
            "lottery_window_seconds": WINDOW_SECONDS,
            "hold_ttl_seconds": HOLD_TTL_SECONDS,
            "admission_ttl_seconds": 120,
            "max_units_per_customer": MAX_UNITS_PER_CUSTOMER,
            "seed": hex::encode(drop_seed),
        },
        "customers": customers.iter().map(|c| c.0.clone()).collect::<Vec<_>>(),
        "webhooks": webhooks,
        "restart_before_first_duplicate": 1,
        "kills": kills(&mut rng, customer_count),
    })
}

struct Planned(Value, Outcome);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Succeed,
    Fail,
    Both,
    Silent,
}

fn customers(rng: &mut StdRng, count: u32) -> Vec<Planned> {
    (0..count)
        .map(|index| {
            let outcome = match rng.random_range(0..100_u32) {
                0..=59 => Outcome::Succeed,
                60..=74 => Outcome::Fail,
                75..=89 => Outcome::Both,
                _ => Outcome::Silent,
            };
            let customer = json!({
                "ref": format!("cust-{index:03}"),
                "join_offset_seconds": rng.random_range(0..WINDOW_SECONDS),
                "quantity": rng.random_range(1..=MAX_UNITS_PER_CUSTOMER),
            });
            Planned(customer, outcome)
        })
        .collect()
}

fn webhooks(rng: &mut StdRng, seed: u64, customers: &[Planned]) -> Vec<Value> {
    let mut events = Vec::new();
    for (index, Planned(_, outcome)) in customers.iter().enumerate() {
        let types: &[&str] = match outcome {
            Outcome::Succeed => &["payment.succeeded"],
            Outcome::Fail => &["payment.failed"],
            Outcome::Both => &["payment.succeeded", "payment.failed"],
            Outcome::Silent => &[],
        };
        for (number, kind) in types.iter().enumerate() {
            events.push(json!({
                "customer": index,
                "event_id": format!("evt-{seed}-{index}-{number}"),
                "type": kind,
                "deliveries": deliveries(rng),
            }));
        }
    }
    events
}

fn deliveries(rng: &mut StdRng) -> Vec<Value> {
    (0..rng.random_range(1..=4_u32))
        .map(|_| {
            let late = rng.random_range(0..100_u32) < LATE_PERCENT;
            let after_hold_seconds = if late {
                HOLD_TTL_SECONDS + rng.random_range(1..=60)
            } else {
                rng.random_range(1..HOLD_TTL_SECONDS - 10)
            };
            json!({ "after_hold_seconds": after_hold_seconds, "late": u32::from(late) })
        })
        .collect()
}

fn kills(rng: &mut StdRng, customer_count: u32) -> Vec<u32> {
    let wanted = rng.random_range(1..=3_usize);
    let first_hold = customer_count + 3;
    let mut points = std::collections::BTreeSet::from([first_hold]);
    while points.len() < wanted {
        points.insert(rng.random_range(10..=customer_count + 1));
    }
    points.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plan_reaches_its_kills_by_the_first_hold() {
        for seed in 1..=200 {
            let plan = generate(seed);
            let last = plan["customers"].as_array().map_or(0, Vec::len) + 3;
            assert!(
                plan["kills"]
                    .as_array()
                    .is_some_and(|points| points.last() == Some(&json!(last))),
                "seed {seed}"
            );
        }
    }

    fn array<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
        value[key]
            .as_array()
            .ok_or_else(|| format!("missing {key}"))
    }

    #[test]
    fn digest_matches_independent_sha256_of_sorted_compact_json() {
        let plan = json!({ "b": 1, "a": [2, "x"] });
        assert_eq!(
            digest(&plan),
            "bbb8e7667558a86d3622dafcc40ea84605d1835a87b06ee47ea8adac48be8d7a"
        );
    }

    #[test]
    fn same_seed_gives_identical_bytes_and_other_seeds_differ() {
        assert_eq!(plan_line(7), plan_line(7));
        assert_ne!(digest(&generate(7)), digest(&generate(8)));
    }

    #[test]
    fn plans_stay_inside_the_protocol_ranges() -> Result<(), String> {
        for seed in 0..50 {
            let plan = generate(seed);
            let customers = array(&plan, "customers")?.len();
            let units = plan["drop"]["units"].as_u64().ok_or("units")?;
            let kills = array(&plan, "kills")?;
            assert!((40..=120).contains(&customers), "customers {customers}");
            assert!((5..=40).contains(&units), "units {units}");
            assert!((1..=3).contains(&kills.len()), "kills {}", kills.len());
            for event in array(&plan, "webhooks")? {
                let copies = array(event, "deliveries")?.len();
                assert!((1..=4).contains(&copies), "deliveries {copies}");
            }
        }
        Ok(())
    }

    #[test]
    fn plans_contain_only_integers_strings_arrays_and_objects() {
        fn plain(value: &Value) -> bool {
            match value {
                Value::Number(number) => number.is_u64() || number.is_i64(),
                Value::String(_) => true,
                Value::Array(items) => items.iter().all(plain),
                Value::Object(map) => map.values().all(plain),
                Value::Bool(_) | Value::Null => false,
            }
        }
        assert!((0..20).all(|seed| plain(&generate(seed))));
    }

    #[test]
    fn about_a_tenth_of_deliveries_arrive_after_the_hold_deadline() -> Result<(), String> {
        let (mut late, mut total) = (0_u32, 0_u32);
        for seed in 0..100 {
            for event in array(&generate(seed), "webhooks")?.clone() {
                for delivery in array(&event, "deliveries")? {
                    total += 1;
                    late += u32::from(delivery["late"] == 1);
                }
            }
        }
        let share = f64::from(late) / f64::from(total);
        assert!((0.07..0.13).contains(&share), "late share {share}");
        Ok(())
    }

    #[test]
    fn plan_line_digest_matches_plan_and_entities_are_unique_and_sorted() -> Result<(), String> {
        let raw = plan_line(42);
        let parsed: Value = serde_json::from_str(&raw).map_err(|err| err.to_string())?;
        assert_eq!(parsed["seed"].as_u64(), Some(42));
        assert_eq!(
            parsed["digest"].as_str(),
            Some(digest(&parsed["plan"]).as_str())
        );

        let seed_hex = parsed["plan"]["drop"]["seed"]
            .as_str()
            .ok_or("missing drop seed")?;
        assert!(dropqueue_domain::Seed::parse(seed_hex).is_ok());

        let kills: Vec<u64> = array(&parsed["plan"], "kills")?
            .iter()
            .filter_map(Value::as_u64)
            .collect();
        for pair in kills.windows(2) {
            assert!(
                pair[0] < pair[1],
                "kills not strictly increasing: {kills:?}"
            );
        }

        let customers = array(&parsed["plan"], "customers")?;
        let refs: std::collections::BTreeSet<&str> = customers
            .iter()
            .filter_map(|customer| customer["ref"].as_str())
            .collect();
        assert_eq!(refs.len(), customers.len());

        let webhooks = array(&parsed["plan"], "webhooks")?;
        let event_ids: std::collections::BTreeSet<&str> = webhooks
            .iter()
            .filter_map(|event| event["event_id"].as_str())
            .collect();
        assert_eq!(event_ids.len(), webhooks.len());
        Ok(())
    }
}
