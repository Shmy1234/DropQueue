use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use serde_json::{Value, json};

use super::audit::{connect, fresh_database, hold_state, violations};
use super::service::{
    OPERATOR_KEY, Reply, Res, START_UNIX, Service, as_f64, at, bearer, send, set_clock,
    signature_header, wait_healthy,
};

const OPEN_AT: i64 = 60;
const WINDOW_END: i64 = 180;
const HOLD_TTL: i64 = 180;
const TICK: i64 = 10;
const GIVE_UP_AFTER: i64 = 200_000;

#[derive(Debug, Default, Clone)]
pub struct RunResult {
    pub kills: u64,
    pub duplicate_deliveries: u64,
    pub delayed_webhooks: u64,
    pub late_webhooks: u64,
    pub inventory_mismatch: u64,
    pub oversell: u64,
    pub double_confirmation: u64,
    pub idempotency_mismatch: u64,
    pub lost_confirmation: u64,
    pub unexpected_confirmation: u64,
    pub webhook_mismatch: u64,
    pub replay_restarts: u64,
    pub recovery_ms: Vec<u128>,
}

struct Delivery {
    at: i64,
    event_id: String,
    kind: String,
    hold: usize,
    late: bool,
}

#[derive(Default)]
struct HoldRecord {
    hold_id: String,
    amount_minor: i64,
    expires_at: i64,
    terminal: Option<&'static str>,
    outcomes: BTreeMap<String, &'static str>,
}

impl HoldRecord {
    fn audit(&self, state: &str, result: &mut RunResult) {
        match (self.terminal == Some("confirmed"), state == "confirmed") {
            (true, false) => result.lost_confirmation += 1,
            (false, true) => result.unexpected_confirmation += 1,
            _ => {}
        }
    }

    fn observe(
        &mut self,
        id: &str,
        kind: &str,
        on_time: bool,
        reply: &Value,
        result: &mut RunResult,
    ) {
        let expected = self.outcomes.entry(id.to_owned()).or_insert_with(|| {
            match (self.terminal, on_time, kind) {
                (None, true, "payment.succeeded") => *self.terminal.insert("confirmed"),
                (None, true, "payment.failed") => *self.terminal.insert("failed"),
                (Some("confirmed"), _, "payment.succeeded") => "already_confirmed",
                (_, _, "payment.succeeded") => "late_payment",
                _ => "ignored",
            }
        });
        if reply["event_id"] != id || reply["outcome"] != *expected {
            result.webhook_mismatch += 1;
        }
    }
}

struct Run {
    client: reqwest::Client,
    service: Service,
    now: i64,
    operations: u32,
    kill_points: BTreeSet<u32>,
    restart_on_duplicate: bool,
    result: RunResult,
}

impl Run {
    async fn call(
        &mut self,
        method: &str,
        path: &str,
        headers: Vec<(String, String)>,
        body: Option<String>,
    ) -> Res<Reply> {
        self.operations += 1;
        if self.kill_points.remove(&self.operations) {
            let scheduled_request = self.scheduled_request(method, path, &headers, body.as_ref());
            tokio::task::yield_now().await;
            self.restart().await?;
            scheduled_request.abort();
        }
        send(
            &self.client,
            &self.service.base,
            method,
            path,
            &headers,
            body,
        )
        .await
    }

    fn scheduled_request(
        &self,
        method: &str,
        path: &str,
        headers: &[(String, String)],
        body: Option<&String>,
    ) -> tokio::task::JoinHandle<Res<Reply>> {
        let client = self.client.clone();
        let base = self.service.base.clone();
        let (method, path) = (method.to_owned(), path.to_owned());
        let headers = headers.to_vec();
        let body = body.cloned();
        tokio::spawn(async move { send(&client, &base, &method, &path, &headers, body).await })
    }

    async fn restart(&mut self) -> Res<()> {
        let started = Instant::now();
        self.service.restart()?;
        wait_healthy(&self.client, &self.service.base).await?;
        set_clock(&self.client, &self.service.base, self.now).await?;
        self.result.kills += 1;
        self.result.recovery_ms.push(started.elapsed().as_millis());
        Ok(())
    }

    async fn advance(&mut self, seconds: i64) -> Res<()> {
        self.now = seconds;
        set_clock(&self.client, &self.service.base, seconds).await
    }

    async fn idempotent_post(
        &mut self,
        path: &str,
        token: Option<&str>,
        key: &str,
        body: &Value,
    ) -> Res<Reply> {
        let mut headers = vec![("idempotency-key".to_owned(), key.to_owned())];
        headers.extend(token.map(bearer));
        let first = self
            .call("POST", path, headers.clone(), Some(body.to_string()))
            .await?;
        let replay = send(
            &self.client,
            &self.service.base,
            "POST",
            path,
            &headers,
            Some(body.to_string()),
        )
        .await?;
        if (first.status, &first.text) != (replay.status, &replay.text) {
            self.result.idempotency_mismatch += 1;
        }
        Ok(first)
    }
}

fn number(value: &Value, key: &str) -> i64 {
    value[key].as_i64().unwrap_or_default()
}

pub async fn run_seed(seed: u64, plan: &Value, binary: &str, admin_url: &str) -> Res<RunResult> {
    let database = format!("dq_faults_{}_{seed}", std::process::id());
    let database_url = fresh_database(admin_url, &database).await?;
    let client = reqwest::Client::new();
    let service = Service::spawn(binary, &database_url, seed)?;
    wait_healthy(&client, &service.base).await?;
    let kill_points = plan["kills"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|point| u32::try_from(point.as_u64()?).ok())
        .collect();
    let mut run = Run {
        client,
        service,
        now: 0,
        operations: 0,
        kill_points,
        restart_on_duplicate: plan["restart_before_first_duplicate"] == 1,
        result: RunResult::default(),
    };
    run.advance(0).await?;
    let outcome = execute(&mut run, seed, plan, &database_url).await;
    run.service.kill();
    outcome?;
    if !run.kill_points.is_empty() {
        return Err(format!("unreached kills: {:?}", run.kill_points));
    }
    Ok(run.result)
}

async fn execute(run: &mut Run, seed: u64, plan: &Value, database_url: &str) -> Res<()> {
    let drop_id = create_drop(run, plan).await?;
    let tokens = join_all(run, &drop_id, plan).await?;
    let holds = settle_sale(run, seed, plan, &drop_id, &tokens).await?;
    run.advance(run.now + HOLD_TTL * 2).await?;
    let database = connect(database_url).await?;
    let units = number(&plan["drop"], "units");
    let found = violations(&database, &drop_id, units).await?;
    run.result.inventory_mismatch = found.inventory_mismatch;
    run.result.oversell += found.oversell;
    run.result.double_confirmation += found.double_confirmation;
    for hold in holds.values() {
        hold.audit(
            &hold_state(&database, &hold.hold_id).await?,
            &mut run.result,
        );
    }
    Ok(())
}

async fn create_drop(run: &mut Run, plan: &Value) -> Res<String> {
    let drop = &plan["drop"];
    let body = json!({
        "name": "fault run", "units": drop["units"], "unit_price_minor": drop["price_minor"],
        "currency": drop["currency"], "opens_at": at(OPEN_AT),
        "lottery_window_seconds": drop["lottery_window_seconds"],
        "hold_ttl_seconds": drop["hold_ttl_seconds"],
        "admission_ttl_seconds": drop["admission_ttl_seconds"],
        "max_units_per_customer": drop["max_units_per_customer"], "seed": drop["seed"],
    });
    let reply = run
        .idempotent_post(
            "/v1/drops",
            Some(OPERATOR_KEY),
            "harness-create-drop",
            &body,
        )
        .await?;
    reply.json()["drop_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("drop was not created: {}", reply.text))
}

async fn join_all(run: &mut Run, drop_id: &str, plan: &Value) -> Res<BTreeMap<String, String>> {
    let customers = plan["customers"]
        .as_array()
        .ok_or("plan has no customers")?;
    let mut order: Vec<&Value> = customers.iter().collect();
    order.sort_by_key(|customer| number(customer, "join_offset_seconds"));
    let mut tokens = BTreeMap::new();
    for customer in order {
        let reference = customer["ref"].as_str().ok_or("customer has no ref")?;
        run.advance(OPEN_AT + number(customer, "join_offset_seconds"))
            .await?;
        let key = format!("harness-join-{reference}");
        let body = json!({ "customer_ref": reference });
        let path = format!("/v1/drops/{drop_id}/entries");
        let reply = run.idempotent_post(&path, None, &key, &body).await?;
        let token = reply.json()["entry_token"].as_str().map(str::to_owned);
        tokens.insert(
            reference.to_owned(),
            token.ok_or_else(|| format!("join failed: {}", reply.text))?,
        );
    }
    Ok(tokens)
}

async fn settle_sale(
    run: &mut Run,
    seed: u64,
    plan: &Value,
    drop_id: &str,
    tokens: &BTreeMap<String, String>,
) -> Res<BTreeMap<usize, HoldRecord>> {
    let customers = plan["customers"]
        .as_array()
        .ok_or("plan has no customers")?;
    let mut holds: BTreeMap<usize, HoldRecord> = BTreeMap::new();
    let mut attempted = BTreeSet::new();
    let mut pending: Vec<Delivery> = Vec::new();
    let mut tick = WINDOW_END;
    loop {
        run.advance(tick).await?;
        deliver_due(run, &mut pending, &mut holds, tick).await?;
        let board = run
            .call(
                "GET",
                &format!("/v1/drops/{drop_id}/board"),
                vec![bearer(OPERATOR_KEY)],
                None,
            )
            .await?
            .json();
        let entries = board["entries"].as_array().ok_or("missing board entries")?;
        for entry in entries {
            let reference = entry["customer_ref"].as_str().unwrap_or_default();
            let Some(index) = customers
                .iter()
                .position(|customer| customer["ref"] == reference)
            else {
                continue;
            };
            if entry["status"] == "admitted" && attempted.insert(index) {
                let token = tokens.get(reference).ok_or("missing token")?;
                let quantity = number(&customers[index], "quantity");
                if let Some(record) = place_hold(run, token, reference, quantity, tick).await? {
                    schedule(plan, index, seed, &record, tick, &mut pending);
                    holds.insert(index, record);
                }
            }
        }
        let busy = entries.iter().any(|entry| {
            matches!(
                entry["status"].as_str(),
                Some("waiting" | "admitted" | "holding")
            )
        });
        if !busy && pending.is_empty() {
            return Ok(holds);
        }
        tick += TICK;
        if tick > GIVE_UP_AFTER {
            return Err("run did not settle".to_owned());
        }
    }
}

async fn place_hold(
    run: &mut Run,
    token: &str,
    reference: &str,
    quantity: i64,
    tick: i64,
) -> Res<Option<HoldRecord>> {
    let key = format!("harness-hold-{reference}");
    let body = json!({ "quantity": quantity });
    let reply = run
        .idempotent_post("/v1/holds", Some(token), &key, &body)
        .await?;
    if reply.status == 409 {
        return Ok(None);
    }
    if reply.status != 201 {
        return Err(format!("hold answered {}", reply.status));
    }
    let hold = reply.json();
    Ok(Some(HoldRecord {
        hold_id: hold["hold_id"].as_str().unwrap_or_default().to_owned(),
        amount_minor: number(&hold, "amount_minor"),
        expires_at: tick + HOLD_TTL,
        ..HoldRecord::default()
    }))
}

fn schedule(
    plan: &Value,
    customer: usize,
    _seed: u64,
    record: &HoldRecord,
    tick: i64,
    pending: &mut Vec<Delivery>,
) {
    let created = record.expires_at - HOLD_TTL;
    for event in plan["webhooks"].as_array().into_iter().flatten() {
        if event["customer"].as_u64() != u64::try_from(customer).ok() {
            continue;
        }
        for delivery in event["deliveries"].as_array().into_iter().flatten() {
            let after = number(delivery, "after_hold_seconds");
            let due = created + after;
            pending.push(Delivery {
                at: tick.max(due),
                event_id: event["event_id"].as_str().unwrap_or_default().to_owned(),
                kind: event["type"].as_str().unwrap_or_default().to_owned(),
                hold: customer,
                late: delivery["late"] == 1,
            });
        }
    }
}

async fn deliver_due(
    run: &mut Run,
    pending: &mut Vec<Delivery>,
    holds: &mut BTreeMap<usize, HoldRecord>,
    tick: i64,
) -> Res<()> {
    let (mut due, later): (Vec<_>, Vec<_>) = std::mem::take(pending)
        .into_iter()
        .partition(|item| item.at <= tick);
    *pending = later;
    due.sort_by(|left, right| (left.at, &left.event_id).cmp(&(right.at, &right.event_id)));
    for delivery in due {
        let Some(hold) = holds.get_mut(&delivery.hold) else {
            continue;
        };
        if hold.outcomes.contains_key(&delivery.event_id) {
            if run.restart_on_duplicate {
                run.restart().await?;
                run.result.replay_restarts += 1;
                run.restart_on_duplicate = false;
            }
            run.result.duplicate_deliveries += 1;
        }
        run.result.delayed_webhooks += 1;
        run.result.late_webhooks += u64::from(delivery.late);
        let body = json!({
            "event_id": delivery.event_id, "type": delivery.kind, "hold_id": hold.hold_id,
            "amount_minor": hold.amount_minor, "currency": "USD",
        })
        .to_string();
        let header = signature_header(&body, START_UNIX + tick);
        let reply = run
            .call(
                "POST",
                "/v1/payments/webhook",
                vec![("dropqueue-signature".to_owned(), header)],
                Some(body),
            )
            .await?;
        if reply.status != 200 {
            return Err(format!("webhook refused: {}", reply.text));
        }
        hold.observe(
            &delivery.event_id,
            &delivery.kind,
            tick < hold.expires_at,
            &reply.json(),
            &mut run.result,
        );
    }
    Ok(())
}

pub fn totals(results: &[RunResult]) -> RunResult {
    results.iter().fold(RunResult::default(), |mut sum, item| {
        sum.unexpected_confirmation += item.unexpected_confirmation;
        sum.webhook_mismatch += item.webhook_mismatch;
        sum.replay_restarts += item.replay_restarts;
        sum.kills += item.kills;
        sum.duplicate_deliveries += item.duplicate_deliveries;
        sum.delayed_webhooks += item.delayed_webhooks;
        sum.late_webhooks += item.late_webhooks;
        sum.inventory_mismatch += item.inventory_mismatch;
        sum.oversell += item.oversell;
        sum.double_confirmation += item.double_confirmation;
        sum.idempotency_mismatch += item.idempotency_mismatch;
        sum.lost_confirmation += item.lost_confirmation;
        sum.recovery_ms.extend(&item.recovery_ms);
        sum
    })
}

pub fn fill_report(report: &mut Value, results: &[RunResult]) {
    let sum = totals(results);
    let mut recovery = sum.recovery_ms.clone();
    recovery.sort_unstable();
    let violations = sum.inventory_mismatch
        + sum.unexpected_confirmation
        + sum.webhook_mismatch
        + sum.oversell
        + sum.double_confirmation
        + sum.idempotency_mismatch
        + sum.lost_confirmation;
    let runs = results.len();
    report["runs"] = json!(runs);
    report["injected"] = json!({
        "replay_restarts": sum.replay_restarts,
        "kills": sum.kills, "duplicate_deliveries": sum.duplicate_deliveries,
        "delayed_webhooks": sum.delayed_webhooks, "late_webhooks": sum.late_webhooks,
    });
    report["violations"] = json!({
        "inventory_mismatch": sum.inventory_mismatch,
        "unexpected_confirmation": sum.unexpected_confirmation,
        "webhook_mismatch": sum.webhook_mismatch,
        "oversell": sum.oversell, "double_confirmation": sum.double_confirmation,
        "idempotency_mismatch": sum.idempotency_mismatch, "lost_confirmation": sum.lost_confirmation,
    });
    report["recovery_ms"] = json!({
        "p50": super::service::percentile(&recovery, 500),
        "p95": super::service::percentile(&recovery, 950),
    });
    if violations == 0 && runs > 0 {
        report["violation_rate_95_upper_bound"] = json!(3.0 / as_f64(runs as u128));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payment_oracle_rejects_wrong_replies_and_final_states() {
        let mut result = RunResult::default();
        let mut hold = HoldRecord::default();
        hold.audit("confirmed", &mut result);
        hold.observe(
            "a",
            "payment.failed",
            true,
            &json!({"event_id":"a","outcome":"failed"}),
            &mut result,
        );
        hold.observe(
            "b",
            "payment.succeeded",
            true,
            &json!({"event_id":"b","outcome":"late_payment"}),
            &mut result,
        );
        hold.audit("confirmed", &mut result);
        let mut late = HoldRecord::default();
        late.observe(
            "c",
            "payment.succeeded",
            false,
            &json!({"event_id":"c","outcome":"late_payment"}),
            &mut result,
        );
        late.audit("confirmed", &mut result);
        let mut paid = HoldRecord::default();
        let original = json!({"event_id":"d","outcome":"confirmed"});
        paid.observe("d", "payment.succeeded", true, &original, &mut result);
        paid.observe(
            "e",
            "payment.failed",
            false,
            &json!({"event_id":"e","outcome":"ignored"}),
            &mut result,
        );
        paid.observe("d", "payment.succeeded", false, &original, &mut result);
        assert_eq!(result.webhook_mismatch, 0);
        paid.audit("expired", &mut result);
        paid.observe(
            "d",
            "payment.succeeded",
            false,
            &json!({"event_id":"d","outcome":"already_confirmed"}),
            &mut result,
        );
        paid.observe(
            "d",
            "payment.succeeded",
            false,
            &json!({"event_id":"x","outcome":"confirmed"}),
            &mut result,
        );
        paid.observe("d", "payment.succeeded", false, &Value::Null, &mut result);
        late.observe(
            "f",
            "payment.failed",
            false,
            &json!({"event_id":"f","outcome":"failed"}),
            &mut result,
        );
        let mut report = json!({});
        fill_report(&mut report, &[result]);
        assert_eq!(report["violations"]["unexpected_confirmation"], 3);
        assert_eq!(report["violations"]["lost_confirmation"], 1);
        assert_eq!(report["violations"]["webhook_mismatch"], 4);
        assert!(report.get("violation_rate_95_upper_bound").is_none());
    }

    #[test]
    fn totals_sums_counters_and_concatenates_recovery_samples() {
        let first = RunResult {
            kills: 2,
            duplicate_deliveries: 5,
            delayed_webhooks: 9,
            late_webhooks: 1,
            inventory_mismatch: 0,
            oversell: 0,
            double_confirmation: 0,
            idempotency_mismatch: 0,
            recovery_ms: vec![40, 80],
            ..RunResult::default()
        };
        let second = RunResult {
            kills: 3,
            duplicate_deliveries: 7,
            delayed_webhooks: 11,
            late_webhooks: 2,
            inventory_mismatch: 0,
            oversell: 0,
            double_confirmation: 0,
            idempotency_mismatch: 1,
            recovery_ms: vec![120],
            ..RunResult::default()
        };
        let sum = totals(&[first, second]);
        assert_eq!(sum.kills, 5);
        assert_eq!(sum.duplicate_deliveries, 12);
        assert_eq!(sum.delayed_webhooks, 20);
        assert_eq!(sum.late_webhooks, 3);
        assert_eq!(sum.idempotency_mismatch, 1);
        assert_eq!(sum.recovery_ms, vec![40, 80, 120]);
    }

    #[test]
    fn fill_report_records_upper_bound_only_when_violations_are_zero() {
        let clean = vec![
            RunResult {
                kills: 1,
                recovery_ms: vec![50, 100],
                ..RunResult::default()
            },
            RunResult {
                kills: 2,
                recovery_ms: vec![150, 200],
                ..RunResult::default()
            },
        ];
        let mut clean_report = json!({});
        fill_report(&mut clean_report, &clean);
        assert_eq!(clean_report["runs"].as_u64(), Some(2));
        assert_eq!(clean_report["injected"]["kills"].as_u64(), Some(3));
        assert_eq!(clean_report["recovery_ms"]["p50"].as_u64(), Some(100));
        assert_eq!(clean_report["recovery_ms"]["p95"].as_u64(), Some(200));
        let bound = clean_report["violation_rate_95_upper_bound"]
            .as_f64()
            .unwrap_or(0.0);
        assert!((bound - 1.5).abs() < 1e-9);

        let dirty = vec![RunResult {
            oversell: 1,
            ..RunResult::default()
        }];
        let mut dirty_report = json!({});
        fill_report(&mut dirty_report, &dirty);
        assert!(dirty_report.get("violation_rate_95_upper_bound").is_none());
        assert_eq!(dirty_report["violations"]["oversell"].as_u64(), Some(1));
    }
}
