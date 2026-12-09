use serde_json::json;

use crate::support::{TestResult, assert_zero_violations, number, run_report, share};

const GROUPS: [&str; 3] = ["fast", "medium", "slow"];
const EQUAL_SHARE: f64 = 1.0 / 3.0;

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn load_smoke_confirms_every_unit() -> TestResult {
    let options = ["--customers", "200", "--units", "50", "--concurrency", "16"];
    let report = run_report("load", &options, true).await?;
    assert_eq!(
        (&report["kind"], &report["label"]),
        (&json!("load"), &json!("measured"))
    );
    assert_eq!(number(&report, "customers")?, 200);
    assert_eq!(number(&report, "concurrency")?, 16);
    assert_eq!(number(&report, "confirmed_units")?, 50);
    assert_zero_violations(&report)?;
    let goodput = report["goodput_units_per_second"]
        .as_f64()
        .ok_or("missing goodput")?;
    assert!(goodput > 0.0);
    let hold = &report["latency_ms"]["hold"];
    let percentiles = ["p50", "p95", "p99"].map(|name| hold[name].as_f64().unwrap_or(-1.0));
    assert!(
        percentiles[0] >= 0.0,
        "missing hold latency percentiles: {hold}"
    );
    assert!(percentiles[0] <= percentiles[1] && percentiles[1] <= percentiles[2]);
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn fairness_simulation_removes_latency_advantage() -> TestResult {
    let options = ["--seeds", "1-30", "--customers", "2000", "--units", "200"];
    let report = run_report("fairness", &options, false).await?;
    assert_eq!(
        (&report["kind"], &report["label"]),
        (&json!("fairness"), &json!("simulated"))
    );
    assert_eq!(report["seeds"].as_array().map(Vec::len), Some(30));
    for group in GROUPS {
        let population = report["population_share"][group]
            .as_f64()
            .ok_or("missing share")?;
        assert!(
            (population - EQUAL_SHARE).abs() < 0.001,
            "population share of {group}"
        );
        let lottery = share(&report, "lottery", group)?;
        assert!(
            (lottery - EQUAL_SHARE).abs() < 0.05,
            "lottery share of {group}: {lottery}"
        );
    }
    for policy in ["fifo", "lottery"] {
        let total: f64 = GROUPS
            .iter()
            .map(|group| share(&report, policy, group).unwrap_or(0.0))
            .sum();
        assert!((total - 1.0).abs() < 1e-9, "{policy} shares sum to {total}");
    }
    let fifo_fast = share(&report, "fifo", "fast")?;
    assert!(fifo_fast > 0.6, "fifo fast-group share {fifo_fast}");
    Ok(())
}
