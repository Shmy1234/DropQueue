use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use dropqueue_app::{ManualClock, Random, SettableClock};
use dropqueue_db::PgStore;
use dropqueue_http::{AppState, OperatorKey, Tokens, router, serve};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_postgres::NoTls;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const OPERATOR: &str = "operator-key-for-workflow";
const WEBHOOK: &str = "webhook-secret-for-workflow";
const START_UNIX: i64 = 1_893_456_000;

struct Counter(AtomicU64);

impl Random for Counter {
    fn bytes(&self) -> [u8; 32] {
        let next = self.0.fetch_add(1, Ordering::Relaxed);
        let mut bytes = [0_u8; 32];
        for (index, byte) in bytes.iter_mut().enumerate() {
            let shift = (index % 8) * 8;
            *byte = u8::try_from((next >> shift) & 0xff).unwrap_or(0)
                ^ u8::try_from(index).unwrap_or(0);
        }
        bytes
    }
}

struct Service {
    base: String,
    http: reqwest::Client,
    clock: Arc<ManualClock>,
    random: Arc<Counter>,
    database_url: String,
    keys: AtomicU64,
}

async fn boot(
    database_url: &str,
    clock: &Arc<ManualClock>,
    random: &Arc<Counter>,
) -> Result<String, Box<dyn std::error::Error>> {
    let pool = dropqueue_db::connect(database_url, 8).await?;
    dropqueue_db::migrate(&pool).await?;
    serve_store(PgStore::new(pool), clock, random).await
}

async fn serve_store(
    store: PgStore,
    clock: &Arc<ManualClock>,
    random: &Arc<Counter>,
) -> Result<String, Box<dyn std::error::Error>> {
    let state = AppState {
        store: Arc::new(store),
        clock: clock.clone(),
        test_clock: Some(clock.clone() as Arc<dyn SettableClock>),
        random: random.clone(),
        operator_key: OperatorKey::new(OPERATOR),
        tokens: Tokens::new("session-secret-for-workflow"),
        webhook_secret: Arc::from(WEBHOOK.as_bytes()),
        join_rate_limit_per_minute: 10_000,
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}", listener.local_addr()?);
    tokio::spawn(serve(listener, router(state)));
    Ok(base)
}

async fn start(name: &str) -> Result<Option<Service>, Box<dyn std::error::Error>> {
    let Ok(admin_url) = std::env::var("DATABASE_URL") else {
        if std::env::var("CI").is_ok() {
            return Err("DATABASE_URL must be set in CI".into());
        }
        eprintln!("DATABASE_URL is not set: workflow test not run locally");
        return Ok(None);
    };
    let database = format!("dq_flow_{}_{name}", std::process::id());
    let (admin, connection) = tokio_postgres::connect(&admin_url, NoTls).await?;
    tokio::spawn(connection);
    admin
        .batch_execute(&format!("create database {database}"))
        .await?;
    let (server, _) = admin_url
        .rsplit_once('/')
        .ok_or("DATABASE_URL has no database")?;
    let database_url = format!("{server}/{database}");
    let clock = Arc::new(ManualClock::new());
    let random = Arc::new(Counter(AtomicU64::new(1)));
    let base = boot(&database_url, &clock, &random).await?;
    Ok(Some(Service {
        base,
        http: reqwest::Client::new(),
        clock,
        random,
        database_url,
        keys: AtomicU64::new(0),
    }))
}

impl Service {
    async fn restart(&mut self) -> TestResult {
        self.base = boot(&self.database_url, &self.clock, &self.random).await?;
        Ok(())
    }

    async fn sql(&self) -> Result<tokio_postgres::Client, Box<dyn std::error::Error>> {
        let (client, connection) = tokio_postgres::connect(&self.database_url, NoTls).await?;
        tokio::spawn(connection);
        Ok(client)
    }

    fn key(&self) -> String {
        format!(
            "workflow-key-{:06}",
            self.keys.fetch_add(1, Ordering::Relaxed)
        )
    }

    fn move_to(&self, seconds: i64) -> TestResult {
        let target =
            dropqueue_app::time::OffsetDateTime::from_unix_timestamp(START_UNIX + seconds)?;
        self.clock.advance_to(target)?;
        Ok(())
    }

    async fn post(
        &self,
        path: &str,
        bearer: Option<&str>,
        key: &str,
        body: &Value,
    ) -> Result<(u16, Value), Box<dyn std::error::Error>> {
        let mut request = self
            .http
            .post(format!("{}{path}", self.base))
            .header("idempotency-key", key)
            .json(body);
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        let response = request.send().await?;
        Ok((
            response.status().as_u16(),
            response.json().await.unwrap_or(Value::Null),
        ))
    }

    async fn raw_post(
        &self,
        path: &str,
        key: &str,
        body: &Value,
    ) -> Result<(u16, String), Box<dyn std::error::Error>> {
        let response = self
            .http
            .post(format!("{}{path}", self.base))
            .bearer_auth(OPERATOR)
            .header("idempotency-key", key)
            .json(body)
            .send()
            .await?;
        Ok((response.status().as_u16(), response.text().await?))
    }

    async fn get(
        &self,
        path: &str,
        bearer: Option<&str>,
    ) -> Result<(u16, Value), Box<dyn std::error::Error>> {
        let mut request = self.http.get(format!("{}{path}", self.base));
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        let response = request.send().await?;
        Ok((
            response.status().as_u16(),
            response.json().await.unwrap_or(Value::Null),
        ))
    }

    async fn webhook(
        &self,
        event: &Value,
        seconds: i64,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let body = event.to_string();
        let stamp = START_UNIX + seconds;
        let mut mac = Hmac::<Sha256>::new_from_slice(WEBHOOK.as_bytes())?;
        mac.update(format!("{stamp}.{body}").as_bytes());
        let signature = dropqueue_app::to_hex(&mac.finalize().into_bytes());
        let response = self
            .http
            .post(format!("{}/v1/payments/webhook", self.base))
            .header("dropqueue-signature", format!("t={stamp},v1={signature}"))
            .body(body)
            .send()
            .await?;
        Ok(response.json().await?)
    }

    async fn join(
        &self,
        drop_id: &str,
        name: &str,
    ) -> Result<(String, String), Box<dyn std::error::Error>> {
        let (status, body) = self
            .post(
                &format!("/v1/drops/{drop_id}/entries"),
                None,
                &self.key(),
                &json!({ "customer_ref": name }),
            )
            .await?;
        assert_eq!(status, 201, "{body}");
        Ok((
            body["entry_id"].as_str().unwrap_or_default().to_owned(),
            body["entry_token"].as_str().unwrap_or_default().to_owned(),
        ))
    }
}

fn drop_body(window: u32, batch: u32) -> Value {
    json!({
        "name": "workflow drop", "units": 3, "unit_price_minor": 2500, "currency": "USD",
        "opens_at": "2030-01-01T00:01:00Z", "lottery_window_seconds": window,
        "hold_ttl_seconds": 60, "admission_ttl_seconds": 60, "max_units_per_customer": 2,
        "admission_batch": batch,
        "seed": "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
    })
}

async fn create_drop(
    service: &Service,
    body: &Value,
) -> Result<String, Box<dyn std::error::Error>> {
    let (status, reply) = service
        .post("/v1/drops", Some(OPERATOR), &service.key(), body)
        .await?;
    assert_eq!(status, 201, "{reply}");
    Ok(reply["drop_id"].as_str().unwrap_or_default().to_owned())
}

#[tokio::test]
async fn lottery_then_hold_confirm_expire_and_audit_stay_consistent() -> TestResult {
    let Some(service) = start("flow").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(60, 2)).await?;
    service.move_to(70)?;
    let mut entries = Vec::new();
    for name in ["alice", "bob", "carol"] {
        entries.push(service.join(&drop_id, name).await?);
    }
    let (_, me) = service.get("/v1/entries/me", Some(&entries[0].1)).await?;
    assert!(
        me["position"].is_null() && me["arrival"] == "lottery",
        "{me}"
    );
    let (status, _) = service
        .get(&format!("/v1/drops/{drop_id}/proof"), None)
        .await?;
    assert_eq!(status, 409);
    service.move_to(125)?;
    let (_, proof) = service
        .get(&format!("/v1/drops/{drop_id}/proof"), None)
        .await?;
    let seed = hex::decode(proof["seed"].as_str().ok_or("missing seed")?)?;
    assert_eq!(proof["seed"], drop_body(60, 2)["seed"]);
    assert_eq!(proof["seed_commitment"], hex::encode(Sha256::digest(&seed)));
    let mut ranked: Vec<_> = ["alice", "bob", "carol"]
        .into_iter()
        .zip(&entries)
        .map(|(name, entry)| {
            let ticket = Sha256::new()
                .chain_update(&seed)
                .chain_update(name)
                .finalize();
            (hex::encode(ticket), entry)
        })
        .collect();
    ranked.sort_unstable();
    let mut admitted = Vec::new();
    assert_eq!(proof["lottery"].as_array().map(Vec::len), Some(3));
    for (index, (ticket, entry)) in ranked.into_iter().enumerate() {
        assert_eq!(
            proof["lottery"][index],
            json!({
                "ticket": ticket, "position": index + 1, "entry_id": entry.0
            })
        );
        let (_, me) = service.get("/v1/entries/me", Some(&entry.1)).await?;
        if index < 2 {
            assert_eq!(me["status"], "admitted");
            admitted.push(entry);
        } else {
            assert_eq!(me["status"], "waiting");
        }
    }
    let (status, hold) = service
        .post(
            "/v1/holds",
            Some(&admitted[0].1),
            &service.key(),
            &json!({ "quantity": 2 }),
        )
        .await?;
    assert_eq!(status, 201, "{hold}");
    let paid = json!({ "event_id": "evt-flow-0001", "type": "payment.succeeded", "hold_id": hold["hold_id"], "amount_minor": hold["amount_minor"], "currency": "USD" });
    assert_eq!(service.webhook(&paid, 126).await?["outcome"], "confirmed");
    assert_eq!(service.webhook(&paid, 126).await?["outcome"], "confirmed");
    let (_, second) = service
        .post(
            "/v1/holds",
            Some(&admitted[1].1),
            &service.key(),
            &json!({ "quantity": 1 }),
        )
        .await?;
    service.move_to(200)?;
    let (_, expired) = service
        .get(
            &format!(
                "/v1/holds/{}",
                second["hold_id"].as_str().unwrap_or_default()
            ),
            Some(&admitted[1].1),
        )
        .await?;
    assert_eq!(expired["status"], "expired", "{expired}");
    let (status, audit) = service
        .get(&format!("/v1/drops/{drop_id}/audit"), Some(OPERATOR))
        .await?;
    assert_eq!(status, 200);
    assert_eq!(
        (audit["confirmed"].as_i64(), audit["available"].as_i64()),
        (Some(2), Some(1)),
        "{audit}"
    );
    assert_eq!(audit["violations"], json!([]));
    Ok(())
}

#[tokio::test]
async fn concurrent_holds_never_oversell() -> TestResult {
    let Some(service) = start("race").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(0, 10)).await?;
    service.move_to(70)?;
    let mut tokens = Vec::new();
    for index in 0..8 {
        tokens.push(service.join(&drop_id, &format!("racer-{index}")).await?.1);
    }
    let service = Arc::new(service);
    let mut tasks = tokio::task::JoinSet::new();
    for token in tokens {
        let service = service.clone();
        tasks.spawn(async move {
            service
                .post(
                    "/v1/holds",
                    Some(&token),
                    &service.key(),
                    &json!({ "quantity": 1 }),
                )
                .await
                .map(|reply| reply.0)
                .map_err(|error| error.to_string())
        });
    }
    let mut created = 0;
    while let Some(done) = tasks.join_next().await {
        if done?? == 201 {
            created += 1;
        }
    }
    assert_eq!(created, 3);
    let (_, audit) = service
        .get(&format!("/v1/drops/{drop_id}/audit"), Some(OPERATOR))
        .await?;
    assert_eq!(
        (audit["held"].as_i64(), audit["violations"].clone()),
        (Some(3), json!([])),
        "{audit}"
    );
    Ok(())
}

#[tokio::test]
async fn concurrent_retries_replay_one_hold_even_after_expiry() -> TestResult {
    let Some(service) = start("retry").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(0, 1)).await?;
    service.move_to(70)?;
    let (_, token) = service.join(&drop_id, "first").await?;
    let (_, next) = service.join(&drop_id, "next").await?;
    let key = service.key();
    let reserve = async |quantity: i32| {
        service
            .post(
                "/v1/holds",
                Some(&token),
                &key,
                &json!({"quantity": quantity}),
            )
            .await
    };
    let (first, retry) = tokio::join!(reserve(2), reserve(2));
    let created = first?;
    assert_eq!(created.0, 201);
    assert_eq!(created, retry?);
    assert_eq!(reserve(1).await?.0, 422);
    let path = format!("/v1/drops/{drop_id}/audit");
    for (time, held, state) in [(129, 2, "waiting"), (130, 0, "admitted")] {
        service.move_to(time)?;
        let (_, audit) = service.get(&path, Some(OPERATOR)).await?;
        assert_eq!(audit["held"], held);
        assert_eq!(audit["available"], 3 - held);
        assert_eq!(audit["violations"], json!([]));
        let (_, me) = service.get("/v1/entries/me", Some(&next)).await?;
        assert_eq!(me["status"], state);
    }
    assert_eq!(reserve(2).await?, created);
    let (_, audit) = service.get(&path, Some(OPERATOR)).await?;
    assert_eq!(audit["available"], 3);
    Ok(())
}

async fn hold(
    service: &Service,
    token: &str,
    quantity: i32,
) -> Result<(u16, Value), Box<dyn std::error::Error>> {
    service
        .post(
            "/v1/holds",
            Some(token),
            &service.key(),
            &json!({ "quantity": quantity }),
        )
        .await
}

fn payment(event_id: &str, kind: &str, hold: &Value) -> Value {
    json!({ "event_id": event_id, "type": kind, "hold_id": hold["hold_id"], "amount_minor": hold["amount_minor"], "currency": "USD" })
}

fn error_code(reply: &(u16, Value)) -> (u16, String) {
    (
        reply.0,
        reply.1["error"]["code"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    )
}

#[tokio::test]
async fn refusals_tell_insufficient_units_from_sold_out() -> TestResult {
    let Some(service) = start("refusals").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(0, 10)).await?;
    service.move_to(70)?;
    let mut tokens = Vec::new();
    for name in ["a", "b", "c", "d"] {
        tokens.push(service.join(&drop_id, name).await?.1);
    }
    let first = hold(&service, &tokens[0], 2).await?;
    assert_eq!(first.0, 201);
    assert_eq!(
        error_code(&hold(&service, &tokens[1], 2).await?),
        (409, "insufficient_units".into())
    );
    let second = hold(&service, &tokens[2], 1).await?;
    assert_eq!(second.0, 201);
    assert_eq!(
        error_code(&hold(&service, &tokens[3], 1).await?),
        (409, "insufficient_units".into())
    );
    for (index, held) in [&first.1, &second.1].into_iter().enumerate() {
        let event = payment(
            &format!("evt-refusal-{index:04}"),
            "payment.succeeded",
            held,
        );
        assert_eq!(service.webhook(&event, 71).await?["outcome"], "confirmed");
    }
    assert_eq!(
        error_code(&hold(&service, &tokens[3], 1).await?),
        (409, "sold_out".into())
    );
    Ok(())
}

#[tokio::test]
async fn webhook_reports_unknown_hold_and_ignores_failure_of_a_confirmed_hold() -> TestResult {
    let Some(service) = start("hooks").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(0, 10)).await?;
    service.move_to(70)?;
    let (_, token) = service.join(&drop_id, "a").await?;
    let unknown = payment(
        "evt-unknown-1",
        "payment.succeeded",
        &json!({ "hold_id": "hold-missing", "amount_minor": 2500 }),
    );
    assert_eq!(
        service.webhook(&unknown, 71).await?["outcome"],
        "unknown_hold"
    );
    let (_, held) = hold(&service, &token, 1).await?;
    let paid = payment("evt-ignored-1", "payment.succeeded", &held);
    assert_eq!(service.webhook(&paid, 72).await?["outcome"], "confirmed");
    let failed = payment("evt-ignored-2", "payment.failed", &held);
    assert_eq!(service.webhook(&failed, 73).await?["outcome"], "ignored");
    let (_, audit) = service
        .get(&format!("/v1/drops/{drop_id}/audit"), Some(OPERATOR))
        .await?;
    assert_eq!(
        (audit["confirmed"].as_i64(), audit["violations"].clone()),
        (Some(1), json!([]))
    );
    Ok(())
}

#[tokio::test]
async fn simultaneous_duplicate_deliveries_confirm_once() -> TestResult {
    let Some(service) = start("dupes").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(0, 10)).await?;
    service.move_to(70)?;
    let (_, token) = service.join(&drop_id, "a").await?;
    let (_, held) = hold(&service, &token, 2).await?;
    let event = payment("evt-dupe-0001", "payment.succeeded", &held);
    let deliveries = futures_join(&service, &event, 71).await?;
    assert!(
        deliveries
            .iter()
            .all(|reply| reply["outcome"] == "confirmed"),
        "{deliveries:?}"
    );
    let sql = service.sql().await?;
    let confirmations: i64 = sql
        .query_one("select count(*) from confirmations", &[])
        .await?
        .get(0);
    let events: i64 = sql
        .query_one("select count(*) from webhook_events", &[])
        .await?
        .get(0);
    assert_eq!((confirmations, events), (1, 1));
    Ok(())
}

async fn futures_join(
    service: &Service,
    event: &Value,
    seconds: i64,
) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let (a, b, c, d) = tokio::join!(
        service.webhook(event, seconds),
        service.webhook(event, seconds),
        service.webhook(event, seconds),
        service.webhook(event, seconds)
    );
    Ok(vec![a?, b?, c?, d?])
}

#[tokio::test]
async fn audit_reports_a_row_corrupted_through_owner_sql() -> TestResult {
    let Some(service) = start("corrupt").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(0, 10)).await?;
    service.move_to(70)?;
    let (_, token) = service.join(&drop_id, "a").await?;
    let (_, held) = hold(&service, &token, 1).await?;
    let path = format!("/v1/drops/{drop_id}/audit");
    assert_eq!(
        service.get(&path, Some(OPERATOR)).await?.1["violations"],
        json!([])
    );
    let sql = service.sql().await?;
    sql.batch_execute("alter table holds disable trigger all; update holds set state = 'confirmed' where state = 'held'")
        .await?;
    let (status, audit) = service.get(&path, Some(OPERATOR)).await?;
    assert_eq!(status, 200);
    let expected = format!(
        "lost_or_unbacked_confirmation:{}",
        held["hold_id"].as_str().unwrap_or_default()
    );
    assert!(
        audit["violations"]
            .as_array()
            .is_some_and(|all| all.iter().any(|item| *item == expected)),
        "{audit}"
    );
    Ok(())
}

#[tokio::test]
async fn creating_a_drop_is_idempotent_even_under_concurrent_duplicates() -> TestResult {
    let Some(service) = start("dropkey").await? else {
        return Ok(());
    };
    let key = service.key();
    let body = drop_body(60, 2);
    let create = |body: Value| {
        let service = &service;
        let key = key.clone();
        async move { service.raw_post("/v1/drops", &key, &body).await }
    };
    let (a, b, c) = tokio::join!(
        create(body.clone()),
        create(body.clone()),
        create(body.clone())
    );
    let replies = [a?, b?, c?];
    assert!(
        replies
            .iter()
            .all(|reply| *reply == replies[0] && reply.0 == 201),
        "{replies:?}"
    );
    let again = create(body.clone()).await?;
    assert_eq!(again, replies[0]);
    let mut changed = body.clone();
    changed["units"] = json!(4);
    let reused = create(changed).await?;
    assert_eq!(reused.0, 422);
    assert!(reused.1.contains("idempotency_key_reused"), "{reused:?}");
    let sql = service.sql().await?;
    let drops: i64 = sql
        .query_one("select count(*) from drops", &[])
        .await?
        .get(0);
    let units: i64 = sql
        .query_one("select count(*) from units", &[])
        .await?
        .get(0);
    assert_eq!((drops, units), (1, 3));
    Ok(())
}

async fn snapshot(
    service: &Service,
    drop_id: &str,
    tokens: &[String],
) -> Result<Value, Box<dyn std::error::Error>> {
    let mut entries = Vec::new();
    for token in tokens {
        let (_, me) = service.get("/v1/entries/me", Some(token)).await?;
        entries.push(json!([me["status"], me["position"]]));
    }
    let (_, audit) = service
        .get(&format!("/v1/drops/{drop_id}/audit"), Some(OPERATOR))
        .await?;
    let (_, status) = service.get(&format!("/v1/drops/{drop_id}"), None).await?;
    Ok(json!({ "entries": entries, "audit": audit, "frontier": status["admission_frontier"] }))
}

async fn lapse_run(name: &str, restart: bool) -> Result<Option<Value>, Box<dyn std::error::Error>> {
    let Some(mut service) = start(name).await? else {
        return Ok(None);
    };
    let drop_id = create_drop(&service, &drop_body(0, 1)).await?;
    service.move_to(70)?;
    let mut tokens = Vec::new();
    for person in ["a", "b", "c"] {
        tokens.push(service.join(&drop_id, person).await?.1);
    }
    service.move_to(131)?;
    if restart {
        service.restart().await?;
    }
    Ok(Some(snapshot(&service, &drop_id, &tokens).await?))
}

#[tokio::test]
async fn lapse_due_before_a_restart_matches_an_uninterrupted_run() -> TestResult {
    let (Some(restarted), Some(steady)) = (
        lapse_run("lapse_r", true).await?,
        lapse_run("lapse_s", false).await?,
    ) else {
        return Ok(());
    };
    assert_eq!(restarted, steady);
    assert_eq!(restarted["entries"][0][0], "ended", "{restarted}");
    assert_eq!(restarted["entries"][1][0], "admitted", "{restarted}");
    Ok(())
}

async fn expiry_run(
    name: &str,
    restarts: u8,
    release: bool,
) -> Result<Option<Value>, Box<dyn std::error::Error>> {
    let Some(mut service) = start(name).await? else {
        return Ok(None);
    };
    let drop_id = create_drop(&service, &drop_body(0, 1)).await?;
    service.move_to(70)?;
    let mut tokens = Vec::new();
    for person in ["a", "b", "c"] {
        tokens.push(service.join(&drop_id, person).await?.1);
    }
    let (_, held) = hold(&service, &tokens[0], 1).await?;
    let hold_path = format!("/v1/holds/{}", held["hold_id"].as_str().unwrap_or_default());
    if release {
        service.move_to(80)?;
        service.restart().await?;
        let released = service
            .post(
                &format!("{hold_path}/release"),
                Some(&tokens[0]),
                &service.key(),
                &json!({}),
            )
            .await?;
        assert_eq!(released.0, 200, "{released:?}");
    } else {
        service.move_to(131)?;
    }
    for _ in 0..restarts {
        service.restart().await?;
        let (_, view) = service.get(&hold_path, Some(&tokens[0])).await?;
        assert_eq!(
            view["status"],
            if release { "released" } else { "expired" },
            "{view}"
        );
    }
    Ok(Some(snapshot(&service, &drop_id, &tokens).await?))
}

#[tokio::test]
async fn expiry_across_restarts_matches_an_uninterrupted_run_and_advances_once() -> TestResult {
    let (Some(restarted), Some(steady)) = (
        expiry_run("exp_r", 3, false).await?,
        expiry_run("exp_s", 0, false).await?,
    ) else {
        return Ok(());
    };
    assert_eq!(restarted, steady);
    assert_eq!(restarted["entries"][1][0], "admitted", "{restarted}");
    assert_eq!(restarted["entries"][2][0], "waiting", "{restarted}");
    Ok(())
}

#[tokio::test]
async fn release_across_restarts_matches_an_uninterrupted_run_and_advances_once() -> TestResult {
    let (Some(restarted), Some(steady)) = (
        expiry_run("rel_r", 3, true).await?,
        expiry_run("rel_s", 0, true).await?,
    ) else {
        return Ok(());
    };
    assert_eq!(restarted, steady);
    assert_eq!(restarted["entries"][1][0], "admitted", "{restarted}");
    assert_eq!(restarted["entries"][2][0], "waiting", "{restarted}");
    Ok(())
}

#[tokio::test]
async fn an_unreachable_database_answers_503_unavailable_on_every_endpoint() -> TestResult {
    let Some(mut service) = start("down").await? else {
        return Ok(());
    };
    let pool = dropqueue_db::connect(&service.database_url, 1).await?;
    pool.close().await;
    service.base = serve_store(PgStore::new(pool), &service.clock, &service.random).await?;
    let body = drop_body(60, 2);
    let create = service.raw_post("/v1/drops", &service.key(), &body).await?;
    assert_eq!(create.0, 503, "{create:?}");
    assert!(create.1.contains("unavailable"), "{create:?}");
    let (status, reply) = service.get("/v1/drops/drop-1", None).await?;
    assert_eq!(
        (status, reply["error"]["code"].clone()),
        (503, json!("unavailable"))
    );
    let (status, _) = service
        .get("/v1/drops/drop-1/audit", Some(OPERATOR))
        .await?;
    assert_eq!(status, 503);
    Ok(())
}

async fn send(
    service: &Service,
    path: &str,
    bearer: &str,
    body: Vec<u8>,
) -> Result<(u16, Value), Box<dyn std::error::Error>> {
    let response = service
        .http
        .post(format!("{}{path}", service.base))
        .bearer_auth(bearer)
        .header("idempotency-key", service.key())
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await?;
    Ok((
        response.status().as_u16(),
        response.json().await.unwrap_or(Value::Null),
    ))
}

#[tokio::test]
async fn malformed_and_oversized_bodies_are_refused_on_every_post_endpoint() -> TestResult {
    let Some(service) = start("matrix").await? else {
        return Ok(());
    };
    let drop_id = create_drop(&service, &drop_body(0, 10)).await?;
    service.move_to(70)?;
    let (_, token) = service.join(&drop_id, "a").await?;
    let targets = [
        ("/v1/drops".to_owned(), OPERATOR.to_owned()),
        (format!("/v1/drops/{drop_id}/entries"), String::new()),
        ("/v1/holds".to_owned(), token.clone()),
        ("/v1/test/clock".to_owned(), OPERATOR.to_owned()),
    ];
    let huge = format!("{{\"customer_ref\":\"{}\"}}", "x".repeat(17 * 1024));
    for (path, bearer) in &targets {
        for malformed in ["", "{", "not json", "[]", "null", "{\"quantity\":\"many\"}"] {
            let (status, reply) =
                send(&service, path, bearer, malformed.as_bytes().to_vec()).await?;
            assert!(
                matches!(status, 400 | 422),
                "{path} {malformed:?} -> {status} {reply}"
            );
            assert!(
                reply["error"]["code"].is_string(),
                "{path} {malformed:?} {reply}"
            );
        }
        let (status, reply) = send(&service, path, bearer, huge.clone().into_bytes()).await?;
        assert_eq!(
            (status, reply["error"]["code"].clone()),
            (413, json!("payload_too_large")),
            "{path}"
        );
    }
    let signature = || -> Result<String, Box<dyn std::error::Error>> {
        let stamp = START_UNIX + 71;
        let mut mac = Hmac::<Sha256>::new_from_slice(WEBHOOK.as_bytes())?;
        mac.update(format!("{stamp}.{{").as_bytes());
        Ok(format!(
            "t={stamp},v1={}",
            dropqueue_app::to_hex(&mac.finalize().into_bytes())
        ))
    };
    let response = service
        .http
        .post(format!("{}/v1/payments/webhook", service.base))
        .header("dropqueue-signature", signature()?)
        .body("{")
        .send()
        .await?;
    assert_eq!(response.status().as_u16(), 400);
    let response = service
        .http
        .post(format!("{}/v1/payments/webhook", service.base))
        .header("dropqueue-signature", "t=1,v1=00")
        .body(huge)
        .send()
        .await?;
    assert_eq!(response.status().as_u16(), 413);
    Ok(())
}
