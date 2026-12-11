use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde_json::{Value, json};

use super::service::{Res, bearer, failed, rfc3339_utc, send, signature_header_with};

const WINDOW_SECONDS: u64 = 30;
const HOLD_TTL_SECONDS: u64 = 30;

#[derive(Clone)]
pub struct Target {
    pub base: String,
    pub operator_key: String,
    pub webhook_secret: String,
}

#[derive(Debug, Clone, Copy)]
enum Behaviour {
    Pays,
    PaysTwice,
    Fails,
    Abandons,
    PaysTooLate,
}

fn behaviour(rng: &mut StdRng) -> Behaviour {
    match rng.random_range(0..100_u32) {
        0..=44 => Behaviour::Pays,
        45..=59 => Behaviour::PaysTwice,
        60..=74 => Behaviour::Fails,
        75..=89 => Behaviour::Abandons,
        _ => Behaviour::PaysTooLate,
    }
}

fn unix_now() -> i64 {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_secs()).unwrap_or_default()
}

pub async fn run(target: &Target, seed: u64, customers: u32, units: u32) -> Res<Value> {
    let client = reqwest::Client::new();
    let opens = unix_now() + 5;
    let body = json!({
        "name": format!("Seeded demo drop {seed}"), "units": units, "unit_price_minor": 4900,
        "currency": "USD", "opens_at": rfc3339_utc(opens),
        "lottery_window_seconds": WINDOW_SECONDS, "hold_ttl_seconds": HOLD_TTL_SECONDS,
        "admission_ttl_seconds": 30, "max_units_per_customer": 2,
        "admission_batch": units.div_ceil(2).max(1),
    });
    let headers = [
        bearer(&target.operator_key),
        (
            "idempotency-key".to_owned(),
            format!("demo-drop-{seed}-{opens}"),
        ),
    ];
    let created = send(
        &client,
        &target.base,
        "POST",
        "/v1/drops",
        &headers,
        Some(body.to_string()),
    )
    .await?;
    let drop_id = created.json()["drop_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("drop refused: {}", created.text))?;
    println!(
        "{}",
        json!({ "msg": "drop created", "drop_id": drop_id, "opens_at": rfc3339_utc(opens) })
    );
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..customers {
        let (client, target, drop_id) = (client.clone(), target.clone(), drop_id.clone());
        tasks.spawn(async move { customer(&client, &target, &drop_id, seed, index, opens).await });
    }
    let mut tally = std::collections::BTreeMap::new();
    while let Some(done) = tasks.join_next().await {
        let label = done
            .map_err(failed)?
            .unwrap_or_else(|message| format!("error: {message}"));
        *tally.entry(label).or_insert(0_u32) += 1;
    }
    let audit = send(
        &client,
        &target.base,
        "GET",
        &format!("/v1/drops/{drop_id}/audit"),
        &[bearer(&target.operator_key)],
        None,
    )
    .await?;
    Ok(json!({ "drop_id": drop_id, "customers": tally, "audit": audit.json() }))
}

async fn customer(
    client: &reqwest::Client,
    target: &Target,
    drop_id: &str,
    seed: u64,
    index: u32,
    opens: i64,
) -> Res<String> {
    let mut rng = StdRng::seed_from_u64(seed ^ (u64::from(index) << 20));
    let join_delay = rng.random_range(0..WINDOW_SECONDS * 1000 + 8000);
    let wait = u64::try_from(opens - unix_now()).unwrap_or(0) * 1000 + join_delay;
    tokio::time::sleep(Duration::from_millis(wait)).await;
    let join_headers = [(
        "idempotency-key".to_owned(),
        format!("demo-join-{seed}-{index}-{opens}"),
    )];
    let join_body = json!({ "customer_ref": format!("shopper-{index:03}") }).to_string();
    let joined = send(
        client,
        &target.base,
        "POST",
        &format!("/v1/drops/{drop_id}/entries"),
        &join_headers,
        Some(join_body),
    )
    .await?;
    let token = joined.json()["entry_token"]
        .as_str()
        .map(str::to_owned)
        .ok_or("join refused")?;
    let mut waited = 0;
    loop {
        let me = send(
            client,
            &target.base,
            "GET",
            "/v1/entries/me",
            &[bearer(&token)],
            None,
        )
        .await?
        .json();
        match me["status"].as_str() {
            Some("admitted") => break,
            Some("waiting") if waited < 400 => {
                waited += 1;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            Some(other) => return Ok(format!("never admitted ({other})")),
            None => return Err("entry unreadable".to_owned()),
        }
    }
    let quantity = rng.random_range(1..=2_u32);
    let hold_headers = [
        bearer(&token),
        (
            "idempotency-key".to_owned(),
            format!("demo-hold-{seed}-{index}-{opens}"),
        ),
    ];
    let held = send(
        client,
        &target.base,
        "POST",
        "/v1/holds",
        &hold_headers,
        Some(json!({ "quantity": quantity }).to_string()),
    )
    .await?;
    if held.status != 201 {
        return Ok(format!(
            "hold refused ({})",
            held.json()["error"]["code"].as_str().unwrap_or("unknown")
        ));
    }
    settle_payment(client, target, &held.json(), index, behaviour(&mut rng)).await
}

async fn settle_payment(
    client: &reqwest::Client,
    target: &Target,
    hold: &Value,
    index: u32,
    how: Behaviour,
) -> Res<String> {
    let (kind, delivery, pause) = match how {
        Behaviour::Pays => ("payment.succeeded", 1, 3),
        Behaviour::PaysTwice => ("payment.succeeded", 2, 5),
        Behaviour::Fails => ("payment.failed", 1, 4),
        Behaviour::Abandons => return Ok("abandoned, hold expired".to_owned()),
        Behaviour::PaysTooLate => ("payment.succeeded", 1, HOLD_TTL_SECONDS + 3),
    };
    tokio::time::sleep(Duration::from_secs(pause)).await;
    let event = json!({
        "event_id": format!("demo-evt-{index}-{}", hold["hold_id"].as_str().unwrap_or_default()),
        "type": kind, "hold_id": hold["hold_id"], "amount_minor": hold["amount_minor"],
        "currency": hold["currency"],
    })
    .to_string();
    let mut outcome = String::new();
    for _ in 0..delivery {
        let signature = (
            "dropqueue-signature".to_owned(),
            signature_header_with(&target.webhook_secret, &event, unix_now()),
        );
        let reply = send(
            client,
            &target.base,
            "POST",
            "/v1/payments/webhook",
            &[signature],
            Some(event.clone()),
        )
        .await?;
        reply.json()["outcome"]
            .as_str()
            .unwrap_or("rejected")
            .clone_into(&mut outcome);
    }
    Ok(outcome)
}
