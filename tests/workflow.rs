use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use dropqueue_app::{ManualClock, Random, SettableClock};
use dropqueue_db::PgStore;
use dropqueue_http::{AppState, OperatorKey, Tokens, router, serve};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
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
    keys: AtomicU64,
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
    let pool = dropqueue_db::connect(&format!("{server}/{database}"), 8).await?;
    dropqueue_db::migrate(&pool).await?;
    let clock = Arc::new(ManualClock::new());
    let state = AppState {
        store: Arc::new(PgStore::new(pool)),
        clock: clock.clone(),
        test_clock: Some(clock.clone() as Arc<dyn SettableClock>),
        random: Arc::new(Counter(AtomicU64::new(1))),
        operator_key: OperatorKey::new(OPERATOR),
        tokens: Tokens::new("session-secret-for-workflow"),
        webhook_secret: Arc::from(WEBHOOK.as_bytes()),
        join_rate_limit_per_minute: 10_000,
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}", listener.local_addr()?);
    tokio::spawn(serve(listener, router(state)));
    Ok(Some(Service {
        base,
        http: reqwest::Client::new(),
        clock,
        keys: AtomicU64::new(0),
    }))
}

impl Service {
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
    assert_eq!(
        proof["lottery"].as_array().map(Vec::len),
        Some(3),
        "{proof}"
    );
    let mut admitted = Vec::new();
    for entry in &entries {
        let (_, me) = service.get("/v1/entries/me", Some(&entry.1)).await?;
        if me["status"] == "admitted" {
            admitted.push(entry);
        }
    }
    assert_eq!(admitted.len(), 2);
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
