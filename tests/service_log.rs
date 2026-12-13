use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio_postgres::NoTls;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const OPERATOR: &str = "log-operator-key-0123456789abcdef";
const SESSION: &str = "log-session-secret-0123456789abcdef";
const WEBHOOK: &str = "log-webhook-secret-0123456789abcdef";
const CUSTOMER: &str = "customer-ref-visible-in-no-log";

async fn database_url() -> Result<Option<String>, Box<dyn std::error::Error>> {
    let Ok(admin_url) = std::env::var("DATABASE_URL") else {
        if std::env::var("CI").is_ok() {
            return Err("DATABASE_URL must be set in CI".into());
        }
        return Ok(None);
    };
    let database = format!("dq_log_{}", std::process::id());
    let (admin, connection) = tokio_postgres::connect(&admin_url, NoTls).await?;
    tokio::spawn(connection);
    admin
        .batch_execute(&format!("create database {database}"))
        .await?;
    let (server, _) = admin_url
        .rsplit_once('/')
        .ok_or("DATABASE_URL has no database")?;
    Ok(Some(format!("{server}/{database}")))
}

fn spawn_service(database_url: &str) -> Result<Child, Box<dyn std::error::Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_dropqueue"))
        .envs([
            ("APP_ENV", "test"),
            ("LOG_LEVEL", "debug"),
            ("RANDOM_SEED", "1"),
            ("BIND_ADDR", "127.0.0.1:0"),
            ("OPERATOR_API_KEY", OPERATOR),
            ("SESSION_SECRET", SESSION),
            ("PAYMENT_WEBHOOK_SECRET", WEBHOOK),
            ("CLOCK_MODE", "manual"),
            ("JOIN_RATE_LIMIT_PER_MINUTE", "1000"),
        ])
        .env("DATABASE_URL", database_url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?)
}

async fn post(
    base: &str,
    path: &str,
    bearer: Option<&str>,
    key: &str,
    body: Value,
) -> Result<reqwest::Response, reqwest::Error> {
    let mut request = reqwest::Client::new()
        .post(format!("{base}{path}"))
        .header("idempotency-key", key)
        .json(&body);
    if let Some(token) = bearer {
        request = request.bearer_auth(token);
    }
    request.send().await
}

fn drop_body() -> Value {
    json!({
        "name": "log drop", "units": 3, "unit_price_minor": 2500, "currency": "USD",
        "opens_at": "2030-01-01T00:01:00Z", "lottery_window_seconds": 0,
        "hold_ttl_seconds": 60, "admission_ttl_seconds": 60, "max_units_per_customer": 2,
        "admission_batch": 10,
        "seed": "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
    })
}

async fn drive(base: &str) -> Result<String, Box<dyn std::error::Error>> {
    let clock = post(
        base,
        "/v1/test/clock",
        Some(OPERATOR),
        "clock-key-000001",
        json!({"now": "2030-01-01T00:02:00Z"}),
    )
    .await?;
    assert_eq!(clock.status().as_u16(), 200);
    let created: Value = post(
        base,
        "/v1/drops",
        Some(OPERATOR),
        "drop-key-000001",
        drop_body(),
    )
    .await?
    .json()
    .await?;
    let drop_id = created["drop_id"].as_str().ok_or("no drop id")?;
    let joined: Value = post(
        base,
        &format!("/v1/drops/{drop_id}/entries"),
        None,
        "join-key-000001",
        json!({ "customer_ref": CUSTOMER }),
    )
    .await?
    .json()
    .await?;
    let token = joined["entry_token"].as_str().ok_or("no token")?.to_owned();
    post(
        base,
        "/v1/holds",
        Some(&token),
        "hold-key-000001",
        json!({"quantity": 1}),
    )
    .await?;
    post(
        base,
        "/v1/holds",
        Some("forged-token"),
        "hold-key-000002",
        json!({"quantity": 1}),
    )
    .await?;
    reqwest::Client::new()
        .post(format!("{base}/v1/payments/webhook"))
        .header("dropqueue-signature", "t=1,v1=00")
        .body("{}")
        .send()
        .await?;
    Ok(token)
}

#[tokio::test]
async fn service_log_never_contains_secrets_tokens_or_customer_references() -> TestResult {
    let Some(database_url) = database_url().await? else {
        return Ok(());
    };
    let mut child = spawn_service(&database_url)?;
    let mut stdout = BufReader::new(child.stdout.take().ok_or("no stdout")?).lines();
    let mut stderr = child.stderr.take().ok_or("no stderr")?;
    let mut log = String::new();
    let address = tokio::time::timeout(Duration::from_secs(30), async {
        while let Some(line) = stdout.next_line().await? {
            log.push_str(&line);
            let record: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            if let Some(address) = record["addr"].as_str() {
                return Ok::<_, std::io::Error>(address.to_owned());
            }
        }
        Ok(String::new())
    })
    .await??;
    let token = drive(&format!("http://{address}")).await?;
    child.kill().await?;
    while let Ok(Some(line)) =
        tokio::time::timeout(Duration::from_secs(2), stdout.next_line()).await?
    {
        log.push_str(&line);
        log.push(char::from(10));
    }
    let mut errors = String::new();
    stderr.read_to_string(&mut errors).await?;
    log.push_str(&errors);
    assert!(log.contains("listening"), "{log}");
    for forbidden in [
        OPERATOR,
        SESSION,
        WEBHOOK,
        CUSTOMER,
        token.as_str(),
        "forged-token",
    ] {
        assert!(!log.contains(forbidden), "log leaks {forbidden}");
    }
    Ok(())
}
