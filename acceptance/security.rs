use serde_json::{Value, json};

use crate::support::{OPERATOR_KEY, Reply, Settings, Stack, TestResult, expect_status, text};

const PENDING_DROP: &str = "{\"name\":\"x\",\"units\":1,\"unit_price_minor\":1,\"currency\":\"USD\",\
                            \"opens_at\":\"2030-01-01T00:01:00Z\"}";

fn assert_clean_error(reply: &Reply, status: u16, code: &str) {
    assert_eq!(
        (reply.status, reply.code()),
        (status, code),
        "{}",
        reply.raw
    );
    let error = reply.body["error"].as_object();
    let keys: Vec<&String> = error.map_or_else(Vec::new, |fields| fields.keys().collect());
    assert_eq!(
        keys,
        ["code", "message"],
        "error body must hold only code and message"
    );
    assert_eq!(reply.body.as_object().map(serde_json::Map::len), Some(1));
    let lowered = reply.raw.to_lowercase();
    for leak in ["sqlx", "postgres", "panicked", "backtrace", "src/", ".rs:"] {
        assert!(
            !lowered.contains(leak),
            "error body leaks {leak}: {}",
            reply.raw
        );
    }
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn operator_endpoints_require_api_key() -> TestResult {
    let stack = Stack::start("operator_auth").await?;
    let drop_id = stack.create_drop(json!({})).await?;
    let body: Value = serde_json::from_str(PENDING_DROP)?;
    for bearer in [None, Some("wrong-operator-key")] {
        let key = stack.key();
        let create = stack
            .api
            .post("/v1/drops", bearer, Some(&key), &body)
            .await?;
        assert_clean_error(&create, 401, "unauthenticated");
        let audit = stack
            .api
            .get(&format!("/v1/drops/{drop_id}/audit"), bearer)
            .await?;
        assert_clean_error(&audit, 401, "unauthenticated");
        let clock = json!({ "now": "2030-01-01T01:00:00Z" });
        let moved = stack
            .api
            .post("/v1/test/clock", bearer, None, &clock)
            .await?;
        assert_clean_error(&moved, 401, "unauthenticated");
    }
    let audit = stack
        .api
        .get(&format!("/v1/drops/{drop_id}/audit"), Some(OPERATOR_KEY))
        .await?;
    expect_status(&audit, 200)?;
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn entry_token_is_scoped_and_tamper_evident() -> TestResult {
    let stack = Stack::start("entry_tokens").await?;
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let entries = stack.join_all(&drop_id, &["alice", "bob"]).await?;
    let alice = Some(entries[0].token.as_str());
    let bob_hold = text(&stack.hold_ok(&entries[1], 1).await?, "hold_id")?;
    let foreign = stack
        .api
        .get(&format!("/v1/holds/{bob_hold}"), alice)
        .await?;
    assert_clean_error(&foreign, 404, "not_found");
    let release = format!("/v1/holds/{bob_hold}/release");
    let stolen = stack
        .api
        .post(&release, alice, Some(&stack.key()), &json!({}))
        .await?;
    assert_clean_error(&stolen, 404, "not_found");
    let tampered = tamper(&entries[0].token);
    for token in [Some(tampered.as_str()), None] {
        let reply = stack.api.get("/v1/entries/me", token).await?;
        assert_clean_error(&reply, 401, "unauthenticated");
    }
    stack.set_clock(61 + 24 * 3600).await?;
    let expired = stack.api.get("/v1/entries/me", alice).await?;
    assert_clean_error(&expired, 401, "unauthenticated");
    Ok(())
}

fn tamper(token: &str) -> String {
    let mut tampered = token.to_owned();
    let middle = tampered.len() / 2;
    let swapped = if tampered[middle..].starts_with('A') {
        "B"
    } else {
        "A"
    };
    tampered.replace_range(middle..=middle, swapped);
    tampered
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn invalid_input_is_refused_without_internals() -> TestResult {
    let stack = Stack::start("input_validation").await?;
    let drop_id = stack.create_drop(json!({})).await?;
    stack.set_clock(70).await?;
    let join_path = format!("/v1/drops/{drop_id}/entries");
    for (body, status, code) in invalid_joins() {
        let headers = [("idempotency-key", stack.key())];
        let reply = stack.api.post_raw(&join_path, &headers, body).await?;
        assert_clean_error(&reply, status, code);
    }
    for units in [0, 10_001] {
        let mut body: Value = serde_json::from_str(PENDING_DROP)?;
        body["units"] = json!(units);
        let key = stack.key();
        let reply = stack
            .api
            .post("/v1/drops", Some(OPERATOR_KEY), Some(&key), &body)
            .await?;
        assert_clean_error(&reply, 422, "validation_failed");
    }
    let short_key = stack.join(&drop_id, "alice", "short").await?;
    assert_clean_error(&short_key, 422, "validation_failed");
    Ok(())
}

fn invalid_joins() -> [(String, u16, &'static str); 6] {
    [
        (
            "{\"customer_ref\":\"alice\",\"extra\":1}".to_owned(),
            400,
            "invalid_request",
        ),
        ("{\"customer_ref\":".to_owned(), 400, "invalid_request"),
        (
            json!({ "customer_ref": "a".repeat(65) }).to_string(),
            422,
            "validation_failed",
        ),
        (
            json!({ "customer_ref": "has space" }).to_string(),
            422,
            "validation_failed",
        ),
        (
            json!({ "customer_ref": "" }).to_string(),
            422,
            "validation_failed",
        ),
        (
            json!({ "customer_ref": "x".repeat(17 * 1024) }).to_string(),
            413,
            "payload_too_large",
        ),
    ]
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn join_rate_limit_applies_per_client() -> TestResult {
    let settings = Settings {
        join_rate_limit_per_minute: 3,
        ..Settings::default()
    };
    let stack = Stack::start_with("join_rate_limit", settings).await?;
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    stack.join_all(&drop_id, &["alice", "bob", "carol"]).await?;
    let limited = stack.join(&drop_id, "dave", &stack.key()).await?;
    assert_clean_error(&limited, 429, "rate_limited");
    stack.set_clock(120).await?;
    stack.join_ok(&drop_id, "dave").await?;
    Ok(())
}
