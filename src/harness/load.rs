use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::Semaphore;

use super::audit::{connect, fresh_database, violations};
use super::service::{
    OPERATOR_KEY, Res, START_UNIX, Service, as_f64, at, bearer, failed, send, set_clock,
    signature_header, wait_healthy,
};

#[derive(Debug, Default)]
pub struct Customer {
    pub hold_micros: Option<u128>,
    pub errors: u64,
    pub idempotency_mismatch: u64,
}

pub struct LoadResult {
    pub confirmed_units: i64,
    pub elapsed: Duration,
    pub hold_micros: Vec<u128>,
    pub errors: u64,
    pub oversell: u64,
    pub double_confirmation: u64,
    pub idempotency_mismatch: u64,
    pub lost_confirmation: u64,
}

impl LoadResult {
    pub fn validate(&self, customers: u32, units: u32) -> Result<(), String> {
        let expected = i64::from(customers.min(units));
        if expected == 0 || self.confirmed_units != expected {
            return Err(format!(
                "expected {expected} confirmations for a nonempty run, got {}",
                self.confirmed_units
            ));
        }
        if self.errors != 0
            || self.oversell != 0
            || self.double_confirmation != 0
            || self.idempotency_mismatch != 0
            || self.lost_confirmation != 0
        {
            return Err("load recorded errors or invariant violations, see report".to_owned());
        }
        Ok(())
    }
}

pub async fn run(
    customers: u32,
    units: u32,
    concurrency: u32,
    binary: &str,
    admin_url: &str,
) -> Res<LoadResult> {
    let database = format!("dq_load_{}", std::process::id());
    let database_url = fresh_database(admin_url, &database).await?;
    let client = reqwest::Client::new();
    let service = Service::spawn(binary, &database_url, 1)?;
    wait_healthy(&client, &service.base).await?;
    set_clock(&client, &service.base, 0).await?;
    let drop_id = create_drop(&client, &service.base, units).await?;
    let permits = Arc::new(Semaphore::new(usize::try_from(concurrency).unwrap_or(1)));
    let started = Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..customers {
        let permit = permits.clone().acquire_owned().await.map_err(failed)?;
        let (client, base, drop_id) = (client.clone(), service.base.clone(), drop_id.clone());
        tasks.spawn(async move {
            let outcome = one_customer(&client, &base, &drop_id, index).await;
            drop(permit);
            outcome
        });
    }
    let mut results = Vec::new();
    while let Some(done) = tasks.join_next().await {
        results.push(done.map_err(failed)?);
    }
    let elapsed = started.elapsed();
    let database = connect(&database_url).await?;
    let found = violations(&database, &drop_id, i64::from(units)).await?;
    let confirmed: i64 = database
        .query_one(
            "select count(*) from audit_units where state = 'confirmed'",
            &[],
        )
        .await
        .map_err(failed)?
        .get(0);
    let unpaid: i64 = database
        .query_one(
            "select count(*) from audit_holds where state <> 'confirmed'",
            &[],
        )
        .await
        .map_err(failed)?
        .get(0);
    Ok(LoadResult {
        confirmed_units: confirmed,
        elapsed,
        hold_micros: results.iter().filter_map(|item| item.hold_micros).collect(),
        errors: found.inventory_mismatch + results.iter().map(|item| item.errors).sum::<u64>(),
        oversell: found.oversell,
        double_confirmation: found.double_confirmation,
        idempotency_mismatch: results.iter().map(|item| item.idempotency_mismatch).sum(),
        lost_confirmation: u64::try_from(unpaid).unwrap_or_default(),
    })
}

async fn create_drop(client: &reqwest::Client, base: &str, units: u32) -> Res<String> {
    let body = json!({
        "name": "load run", "units": units, "unit_price_minor": 2500, "currency": "USD",
        "opens_at": at(0), "lottery_window_seconds": 0, "hold_ttl_seconds": 1800,
        "admission_ttl_seconds": 3600, "max_units_per_customer": 1, "admission_batch": units,
    });
    let headers = [
        bearer(OPERATOR_KEY),
        ("idempotency-key".to_owned(), "load-create-drop".to_owned()),
    ];
    let reply = send(
        client,
        base,
        "POST",
        "/v1/drops",
        &headers,
        Some(body.to_string()),
    )
    .await?;
    reply.json()["drop_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("drop was not created: {}", reply.text))
}

async fn one_customer(client: &reqwest::Client, base: &str, drop_id: &str, index: u32) -> Customer {
    let mut result = Customer::default();
    if let Err(message) = customer_flow(client, base, drop_id, index, &mut result).await {
        result.errors += 1;
        eprintln!("customer {index}: {message}");
    }
    result
}

async fn customer_flow(
    client: &reqwest::Client,
    base: &str,
    drop_id: &str,
    index: u32,
    result: &mut Customer,
) -> Res<()> {
    let join_headers = [("idempotency-key".to_owned(), format!("load-join-{index}"))];
    let body = json!({ "customer_ref": format!("load-{index}") }).to_string();
    let joined = send(
        client,
        base,
        "POST",
        &format!("/v1/drops/{drop_id}/entries"),
        &join_headers,
        Some(body),
    )
    .await?;
    let token = joined.json()["entry_token"]
        .as_str()
        .map(str::to_owned)
        .ok_or("join refused")?;
    loop {
        let me = send(
            client,
            base,
            "GET",
            "/v1/entries/me",
            &[bearer(&token)],
            None,
        )
        .await?
        .json();
        match me["status"].as_str() {
            Some("admitted") => break,
            Some("waiting") => tokio::time::sleep(Duration::from_millis(50)).await,
            Some("sold_out") => return Ok(()),
            _ => return Err("unexpected entry status".to_owned()),
        }
    }
    let headers = [
        bearer(&token),
        ("idempotency-key".to_owned(), format!("load-hold-{index}")),
    ];
    let hold_body = json!({ "quantity": 1 }).to_string();
    let started = Instant::now();
    let held = send(
        client,
        base,
        "POST",
        "/v1/holds",
        &headers,
        Some(hold_body.clone()),
    )
    .await?;
    let micros = started.elapsed().as_micros();
    match held.status {
        201 => result.hold_micros = Some(micros),
        409 => return Ok(()),
        other => return Err(format!("hold answered {other}")),
    }
    let replay = send(client, base, "POST", "/v1/holds", &headers, Some(hold_body)).await?;
    if (replay.status, &replay.text) != (held.status, &held.text) {
        result.idempotency_mismatch += 1;
    }
    let created = held.json();
    let event = json!({
        "event_id": format!("load-evt-{index}"), "type": "payment.succeeded",
        "hold_id": created["hold_id"], "amount_minor": created["amount_minor"], "currency": "USD",
    })
    .to_string();
    let signature = (
        "dropqueue-signature".to_owned(),
        signature_header(&event, START_UNIX),
    );
    let paid = send(
        client,
        base,
        "POST",
        "/v1/payments/webhook",
        &[signature],
        Some(event),
    )
    .await?;
    if paid.status == 200 {
        Ok(())
    } else {
        Err(format!("webhook answered {}", paid.status))
    }
}

pub fn report_body(result: &LoadResult, customers: u32, units: u32, concurrency: u32) -> Value {
    let mut sorted = result.hold_micros.clone();
    sorted.sort_unstable();
    let ms = |permille: usize| as_f64(super::service::percentile(&sorted, permille)) / 1000.0;
    let seconds = result.elapsed.as_secs_f64().max(f64::EPSILON);
    json!({
        "customers": customers, "units": units, "concurrency": concurrency,
        "confirmed_units": result.confirmed_units,
        "goodput_units_per_second": as_f64(u128::try_from(result.confirmed_units).unwrap_or_default()) / seconds,
        "elapsed_seconds": seconds,
        "hold_latency_us": result.hold_micros,
        "latency_ms": { "hold": { "p50": ms(500), "p95": ms(950), "p99": ms(990) } },
        "errors": result.errors,
        "violations": {
            "oversell": result.oversell, "double_confirmation": result.double_confirmation,
            "idempotency_mismatch": result.idempotency_mismatch,
            "lost_confirmation": result.lost_confirmation,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_run_requires_complete_demand_and_clean_audit() {
        let mut run = LoadResult {
            confirmed_units: 2,
            elapsed: Duration::from_secs(1),
            hold_micros: vec![1, 2],
            errors: 0,
            oversell: 0,
            double_confirmation: 0,
            idempotency_mismatch: 0,
            lost_confirmation: 0,
        };
        assert!(run.validate(2, 3).is_ok());
        assert!(run.validate(3, 2).is_ok());
        assert!(run.validate(3, 3).is_err());
        assert!(run.validate(1, 3).is_err());
        for fault in 0..5 {
            let mut broken = LoadResult {
                hold_micros: vec![1, 2],
                ..run
            };
            match fault {
                0 => broken.errors = 1,
                1 => broken.oversell = 1,
                2 => broken.double_confirmation = 1,
                3 => broken.idempotency_mismatch = 1,
                _ => broken.lost_confirmation = 1,
            }
            assert!(broken.validate(2, 2).is_err());
        }
        run.confirmed_units = 0;
        assert!(run.validate(0, 1).is_err());
    }

    #[test]
    fn report_body_computes_goodput_and_latency_percentiles() {
        let result = LoadResult {
            confirmed_units: 30,
            elapsed: Duration::from_secs(2),
            hold_micros: vec![10_000, 20_000, 30_000, 40_000, 50_000],
            errors: 0,
            oversell: 0,
            double_confirmation: 0,
            idempotency_mismatch: 0,
            lost_confirmation: 0,
        };
        let body = report_body(&result, 300, 30, 32);
        assert_eq!(body["hold_latency_us"], json!(result.hold_micros));
        assert_eq!(body["customers"].as_u64(), Some(300));
        assert_eq!(body["confirmed_units"].as_i64(), Some(30));
        assert_eq!(body["goodput_units_per_second"].as_f64(), Some(15.0));
        assert_eq!(body["latency_ms"]["hold"]["p50"].as_f64(), Some(30.0));
        assert_eq!(body["latency_ms"]["hold"]["p95"].as_f64(), Some(50.0));
        assert_eq!(body["latency_ms"]["hold"]["p99"].as_f64(), Some(50.0));
        assert_eq!(body["errors"].as_u64(), Some(0));
    }
}
