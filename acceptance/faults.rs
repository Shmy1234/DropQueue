use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::task::JoinSet;

use crate::support::{
    Entry, Reply, Res, Stack, TestResult, assert_zero_violations, number, payment, run_harness,
    run_report, succeeded, text, unix,
};

type Requests = Vec<(Entry, String)>;

async fn send_holds_then_kill(
    stack: &mut Stack,
    requests: &Requests,
    kill_after: usize,
) -> Res<BTreeMap<usize, Reply>> {
    let mut tasks = JoinSet::new();
    for (index, (entry, key)) in requests.iter().cloned().enumerate() {
        let api = stack.api.clone();
        tasks.spawn(async move {
            let body = json!({ "quantity": 1 });
            (
                index,
                api.post("/v1/holds", Some(&entry.token), Some(&key), &body)
                    .await,
            )
        });
    }
    let mut answered = BTreeMap::new();
    while answered.len() < kill_after {
        let (index, reply) = tasks.join_next().await.ok_or("hold tasks ended early")??;
        answered.insert(index, reply?);
    }
    stack.kill().await?;
    while let Some(outcome) = tasks.join_next().await {
        if let (index, Ok(reply)) = outcome? {
            answered.insert(index, reply);
        }
    }
    Ok(answered)
}

async fn retry_holds(
    stack: &Stack,
    requests: &Requests,
    before_kill: &BTreeMap<usize, Reply>,
) -> Res<Vec<Value>> {
    let mut holds = Vec::new();
    for (index, (entry, key)) in requests.iter().enumerate() {
        let reply = stack.hold(entry, 1, key).await?;
        if let Some(original) = before_kill.get(&index) {
            assert_eq!((reply.status, &reply.raw), (original.status, &original.raw));
        }
        match (reply.status, reply.code()) {
            (201, _) => holds.push(reply.body),
            (409, "insufficient_units") => {}
            _ => return Err(format!("unexpected retry reply: {}", reply.raw).into()),
        }
    }
    Ok(holds)
}

async fn pay_twice_then_kill(stack: &mut Stack, events: &[Value]) -> Res<()> {
    let mut tasks = JoinSet::new();
    for event in events.iter().chain(events) {
        let (api, event) = (stack.api.clone(), event.clone());
        tasks.spawn(async move { api.webhook(&event, unix(61)).await });
    }
    for _ in 0..events.len() {
        tasks
            .join_next()
            .await
            .ok_or("webhook tasks ended early")???;
    }
    stack.kill().await?;
    while tasks.join_next().await.is_some() {}
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn killed_service_recovers_without_violations() -> TestResult {
    let mut stack = Stack::start("kill_recovery").await?;
    let settings = json!({
        "units": 10, "admission_batch": 30, "lottery_window_seconds": 0, "max_units_per_customer": 1
    });
    let drop_id = stack.create_drop(settings).await?;
    stack.set_clock(60).await?;
    let names: Vec<String> = (0..30)
        .map(|index| format!("customer-{index:02}"))
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let entries = stack.join_all(&drop_id, &refs).await?;
    let requests: Requests = entries
        .into_iter()
        .map(|entry| (entry, stack.key()))
        .collect();
    let before_kill = send_holds_then_kill(&mut stack, &requests, 5).await?;
    stack.restart().await?;
    stack.set_clock(60).await?;
    let holds = retry_holds(&stack, &requests, &before_kill).await?;
    let hold_ids: BTreeSet<String> = holds
        .iter()
        .map(|hold| text(hold, "hold_id"))
        .collect::<Res<_>>()?;
    assert_eq!((holds.len(), hold_ids.len()), (10, 10));
    let events = success_events(&holds);
    pay_twice_then_kill(&mut stack, &events).await?;
    stack.restart().await?;
    stack.set_clock(61).await?;
    for event in &events {
        let reply = stack.api.webhook(event, unix(61)).await?;
        assert_eq!(reply.body["outcome"], "confirmed");
    }
    assert_eq!(stack.count(&drop_id, "units_confirmed").await?, 10);
    stack.assert_no_violations(&drop_id, 10).await
}

fn success_events(holds: &[Value]) -> Vec<Value> {
    holds
        .iter()
        .enumerate()
        .map(|(index, hold)| payment(&format!("evt-kill-{index:04}"), "payment.succeeded", hold))
        .collect()
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn fault_runs_inject_faults_and_report_zero_violations() -> TestResult {
    let report = run_report("faults", &["--seeds", "1-5"], true).await?;
    assert_eq!(
        (&report["kind"], &report["label"]),
        (&json!("faults"), &json!("measured"))
    );
    assert_eq!(report["seeds"], json!([1, 2, 3, 4, 5]));
    assert_eq!(number(&report, "runs")?, 5);
    for fault in [
        "kills",
        "duplicate_deliveries",
        "delayed_webhooks",
        "late_webhooks",
    ] {
        assert!(
            number(&report["injected"], fault)? > 0,
            "no {fault} were injected"
        );
    }
    assert_zero_violations(&report)?;
    let recovery = &report["recovery_ms"];
    assert!(number(recovery, "p50")? <= number(recovery, "p95")?);
    Ok(())
}

async fn plan(seed: &str) -> Res<(Vec<u8>, Value)> {
    let arguments = ["faults", "--seeds", seed, "--plan-only"].map(str::to_owned);
    let output = run_harness(&arguments).await?;
    succeeded(&output)?;
    let first_line = String::from_utf8(output.stdout.clone())?
        .lines()
        .next()
        .ok_or("plan output is empty")?
        .to_owned();
    Ok((output.stdout, serde_json::from_str(&first_line)?))
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn fault_plan_is_reproducible_from_seed() -> TestResult {
    let (first_bytes, first) = plan("7-7").await?;
    let (second_bytes, _) = plan("7-7").await?;
    let (_, other) = plan("8-8").await?;
    assert_eq!(
        first_bytes, second_bytes,
        "same seed must print the same plan"
    );
    assert_eq!(first["seed"], 7);
    let digest = text(&first, "digest")?;
    assert_eq!(
        digest,
        hex::encode(Sha256::digest(first["plan"].to_string().as_bytes()))
    );
    assert_ne!(digest, text(&other, "digest")?);
    Ok(())
}
