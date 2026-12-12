use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use dropqueue_app::time::OffsetDateTime;
use dropqueue_app::{
    Answer, AuditReport, Board, DropCreated, DropStatus, EntryView, HoldRequest, HoldView,
    Idempotency, JoinRequest, Joined, ManualClock, NewDrop, PaymentEvent, Proof, Random, Refusal,
    Render, ReservationStore, StoreError, Stored, SystemClock, WebhookResult,
};
use dropqueue_http::{AppState, Claims, OperatorKey, Tokens, router, router_with_static};
use hmac::{Hmac, KeyInit, Mac};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::Sha256;
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const KEY: &str = "operator-key-for-tests";
const SESSION_SECRET: &str = "session-secret-for-tests";
const WEBHOOK_SECRET: &[u8] = b"webhook-secret-for-tests";

struct FakeStore {
    reachable: bool,
    join_count: i64,
    drops: Option<Vec<(String, String)>>,
    join_outcome: Option<Result<Joined, Refusal>>,
    hold_outcome: Option<Result<HoldView, Refusal>>,
    webhook_outcome: Option<Result<WebhookResult, Refusal>>,
}

impl FakeStore {
    fn basic(reachable: bool) -> Self {
        Self {
            reachable,
            join_count: 0,
            drops: None,
            join_outcome: None,
            hold_outcome: None,
            webhook_outcome: None,
        }
    }
}

fn down<T: Send>() -> std::future::Ready<Result<T, StoreError>> {
    std::future::ready(Err(StoreError))
}

impl ReservationStore for FakeStore {
    fn is_reachable(&self) -> impl std::future::Future<Output = bool> + Send {
        std::future::ready(self.reachable)
    }

    fn create_drop(
        &self,
        _: Idempotency,
        _: NewDrop,
        _: OffsetDateTime,
        _: Render<DropCreated>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        down()
    }

    fn drop_status(
        &self,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Answer<DropStatus>> + Send {
        down()
    }

    fn proof(
        &self,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Answer<Proof>> + Send {
        down()
    }

    fn audit(
        &self,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Answer<AuditReport>> + Send {
        down()
    }

    fn board(
        &self,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Answer<Board>> + Send {
        down()
    }

    fn recent_drops(
        &self,
        _: i64,
    ) -> impl std::future::Future<Output = Result<Vec<(String, String)>, StoreError>> + Send {
        std::future::ready(self.drops.clone().ok_or(StoreError))
    }

    fn count_join(
        &self,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Result<i64, StoreError>> + Send {
        std::future::ready(if self.join_count > 0 {
            Ok(self.join_count)
        } else {
            Err(StoreError)
        })
    }

    fn join(
        &self,
        _: Idempotency,
        _: JoinRequest,
        _: OffsetDateTime,
        render: Render<Joined>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        let result = self.join_outcome.clone().map(|outcome| render(&outcome));
        std::future::ready(result.ok_or(StoreError))
    }

    fn entry(
        &self,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Answer<EntryView>> + Send {
        down()
    }

    fn hold(
        &self,
        _: Idempotency,
        _: HoldRequest,
        _: OffsetDateTime,
        render: Render<HoldView>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        let result = self.hold_outcome.clone().map(|outcome| render(&outcome));
        std::future::ready(result.ok_or(StoreError))
    }

    fn hold_status(
        &self,
        _: String,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Answer<HoldView>> + Send {
        down()
    }

    fn release(
        &self,
        _: Idempotency,
        _: String,
        _: String,
        _: OffsetDateTime,
        render: Render<HoldView>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        let result = self.hold_outcome.clone().map(|outcome| render(&outcome));
        std::future::ready(result.ok_or(StoreError))
    }

    fn payment(
        &self,
        _: PaymentEvent,
        _: OffsetDateTime,
        render: Render<WebhookResult>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        let result = self.webhook_outcome.clone().map(|outcome| render(&outcome));
        std::future::ready(result.ok_or(StoreError))
    }
}

struct FixedRandom;

impl Random for FixedRandom {
    fn bytes(&self) -> [u8; 32] {
        [7; 32]
    }
}

fn app_with_store(store: FakeStore, manual_clock: bool) -> Router {
    let manual = Arc::new(ManualClock::new());
    router(AppState {
        store: Arc::new(store),
        clock: if manual_clock {
            manual.clone()
        } else {
            Arc::new(SystemClock)
        },
        test_clock: manual_clock.then_some(manual as Arc<dyn dropqueue_app::SettableClock>),
        random: Arc::new(FixedRandom),
        operator_key: OperatorKey::new(KEY),
        tokens: Tokens::new(SESSION_SECRET),
        webhook_secret: Arc::from(WEBHOOK_SECRET),
        join_rate_limit_per_minute: 30,
    })
}

fn app(reachable: bool, manual_clock: bool) -> Router {
    app_with_store(FakeStore::basic(reachable), manual_clock)
}

fn sign_webhook(body: &str, timestamp: i64) -> Result<String, Box<dyn std::error::Error>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(WEBHOOK_SECRET)?;
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(body.as_bytes());
    let digest = hex::encode(mac.finalize().into_bytes());
    Ok(format!("t={timestamp},v1={digest}"))
}

async fn send(
    router: &Router,
    method: &str,
    uri: &str,
    authorization: Option<&str>,
    body: String,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(value) = authorization {
        request = request.header("authorization", value);
    }
    let response = router
        .clone()
        .oneshot(request.body(Body::from(body))?)
        .await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    Ok((
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    ))
}

async fn set_clock(
    router: &Router,
    body: &str,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
    let authorization = format!("Bearer {KEY}");
    send(
        router,
        "POST",
        "/v1/test/clock",
        Some(&authorization),
        body.to_owned(),
    )
    .await
}

#[tokio::test]
async fn health_is_ok_when_the_store_is_reachable() -> TestResult {
    let (status, body) = send(&app(true, true), "GET", "/healthz", None, String::new()).await?;
    assert_eq!(
        (status, body["status"].as_str()),
        (StatusCode::OK, Some("ok"))
    );
    Ok(())
}

#[tokio::test]
async fn health_is_unavailable_with_the_error_envelope_when_the_store_is_down() -> TestResult {
    let (status, body) = send(&app(false, true), "GET", "/healthz", None, String::new()).await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        body,
        json!({ "error": { "code": "unavailable", "message": "the service is not available" } })
    );
    Ok(())
}

#[tokio::test]
async fn unknown_routes_get_the_not_found_envelope() -> TestResult {
    let (status, body) = send(&app(true, true), "GET", "/nope", None, String::new()).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found"))
    );
    Ok(())
}

#[tokio::test]
async fn test_clock_requires_the_operator_key() -> TestResult {
    let router = app(true, true);
    let body = json!({ "now": "2030-01-01T00:01:00Z" }).to_string();
    for authorization in [None, Some("Bearer wrong"), Some(KEY)] {
        let (status, reply) = send(
            &router,
            "POST",
            "/v1/test/clock",
            authorization,
            body.clone(),
        )
        .await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(reply["error"]["code"], "unauthenticated");
    }
    Ok(())
}

#[tokio::test]
async fn test_clock_moves_forward_and_refuses_to_go_back() -> TestResult {
    let router = app(true, true);
    let (status, body) = set_clock(&router, r#"{"now":"2030-01-01T00:01:40Z"}"#).await?;
    assert_eq!(
        (status, body["now"].as_str()),
        (StatusCode::OK, Some("2030-01-01T00:01:40Z"))
    );
    let (status, body) = set_clock(&router, r#"{"now":"2030-01-01T00:00:50Z"}"#).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("clock_backwards"))
    );
    Ok(())
}

#[tokio::test]
async fn test_clock_does_not_exist_in_system_mode() -> TestResult {
    let (status, body) = set_clock(&app(true, false), r#"{"now":"2030-01-01T00:10:00Z"}"#).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found"))
    );
    Ok(())
}

#[tokio::test]
async fn test_clock_rejects_bad_bodies_with_the_documented_codes() -> TestResult {
    let router = app(true, true);
    let cases = [
        (
            r#"{"now":"yesterday"}"#.to_owned(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            r#"{"now":"2030-01-01T00:01:00Z","extra":1}"#.to_owned(),
            StatusCode::BAD_REQUEST,
            "invalid_request",
        ),
        (
            "{not json".to_owned(),
            StatusCode::BAD_REQUEST,
            "invalid_request",
        ),
        (
            format!(r#"{{"now":"{}"}}"#, "x".repeat(20_000)),
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
        ),
    ];
    for (body, expected_status, expected_code) in cases {
        let (status, reply) = set_clock(&router, &body).await?;
        assert_eq!(
            (status, reply["error"]["code"].as_str()),
            (expected_status, Some(expected_code))
        );
    }
    Ok(())
}

async fn post_json(
    router: &Router,
    uri: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error>> {
    let mut request = Request::builder().method("POST").uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = router
        .clone()
        .oneshot(request.body(Body::from(body.to_owned()))?)
        .await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    Ok((
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    ))
}

type Header<'a> = (&'a str, &'a str);

const DROP_BODY: &str = r#"{"name":"x","units":0,"unit_price_minor":1,"currency":"USD","opens_at":"2030-01-01T00:01:00Z"}"#;

#[tokio::test]
async fn drop_creation_checks_auth_then_key_then_ranges() -> TestResult {
    let router = app(true, true);
    let bearer = format!("Bearer {KEY}");
    let cases: [(Vec<Header>, u16, &str); 4] = [
        (
            vec![("idempotency-key", "key-0000001")],
            401,
            "unauthenticated",
        ),
        (
            vec![("authorization", &bearer)],
            400,
            "idempotency_key_required",
        ),
        (
            vec![("authorization", &bearer), ("idempotency-key", "short")],
            422,
            "validation_failed",
        ),
        (
            vec![
                ("authorization", &bearer),
                ("idempotency-key", "key-0000001"),
            ],
            422,
            "validation_failed",
        ),
    ];
    for (headers, expected_status, code) in cases {
        let (status, body) = post_json(&router, "/v1/drops", &headers, DROP_BODY).await?;
        assert_eq!(
            (status.as_u16(), body["error"]["code"].as_str()),
            (expected_status, Some(code))
        );
    }
    Ok(())
}

#[tokio::test]
async fn webhooks_without_a_valid_signature_are_refused_before_any_work() -> TestResult {
    let router = app(true, true);
    let (status, body) = post_json(&router, "/v1/payments/webhook", &[], "{}").await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthenticated"))
    );
    let headers = [("dropqueue-signature", "t=1893456000,v1=00")];
    let (status, _) = post_json(&router, "/v1/payments/webhook", &headers, "{}").await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn entry_endpoints_refuse_missing_and_forged_tokens() -> TestResult {
    let router = app(true, true);
    for authorization in [None, Some("Bearer forged.token")] {
        let (status, body) = send(
            &router,
            "GET",
            "/v1/entries/me",
            authorization,
            String::new(),
        )
        .await?;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (StatusCode::UNAUTHORIZED, Some("unauthenticated"))
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_failing_store_surfaces_as_the_unavailable_envelope() -> TestResult {
    let router = app(true, true);
    let (status, body) = send(&router, "GET", "/v1/drops/abc", None, String::new()).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::SERVICE_UNAVAILABLE, Some("unavailable"))
    );
    Ok(())
}

#[tokio::test]
async fn operator_routes_require_bearer_key_and_return_listed_drops() -> TestResult {
    let mut store = FakeStore::basic(true);
    store.drops = Some(vec![("drop-1".to_owned(), "Spring Sneaker".to_owned())]);
    let router = app_with_store(store, true);

    for path in [
        "/v1/drops",
        "/v1/drops/drop-1/audit",
        "/v1/drops/drop-1/board",
    ] {
        let (status, body) = send(&router, "GET", path, None, String::new()).await?;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (StatusCode::UNAUTHORIZED, Some("unauthenticated"))
        );
    }

    let auth = format!("Bearer {KEY}");
    let (status, body) = send(&router, "GET", "/v1/drops", Some(&auth), String::new()).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "drops": [{ "drop_id": "drop-1", "name": "Spring Sneaker" }] })
    );
    Ok(())
}

#[tokio::test]
async fn drop_creation_validates_every_field_bound_and_rejects_unknown_fields() -> TestResult {
    let router = app(true, true);
    let bearer = format!("Bearer {KEY}");
    let headers = [
        ("authorization", bearer.as_str()),
        ("idempotency-key", "drop-validate-01"),
    ];
    let long_name = "n".repeat(81);
    let cases = [
        (
            json!({
                "name": "", "units": 10, "unit_price_minor": 100, "currency": "USD",
                "opens_at": "2030-01-01T00:01:00Z"
            }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            json!({
                "name": long_name, "units": 10, "unit_price_minor": 100, "currency": "USD",
                "opens_at": "2030-01-01T00:01:00Z"
            }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            json!({
                "name": "ok", "units": 10, "unit_price_minor": -1, "currency": "USD",
                "opens_at": "2030-01-01T00:01:00Z"
            }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            json!({
                "name": "ok", "units": 10, "unit_price_minor": 100, "currency": "usd",
                "opens_at": "2030-01-01T00:01:00Z"
            }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            json!({
                "name": "ok", "units": 10, "unit_price_minor": 100, "currency": "USD",
                "opens_at": "not-a-timestamp"
            }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            json!({
                "name": "ok", "units": 10, "unit_price_minor": 100, "currency": "USD",
                "opens_at": "2030-01-01T00:01:00Z", "hold_ttl_seconds": 10
            }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            json!({
                "name": "ok", "units": 10, "unit_price_minor": 100, "currency": "USD",
                "opens_at": "2030-01-01T00:01:00Z", "seed": "not-hex"
            }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_failed",
        ),
        (
            json!({
                "name": "ok", "units": 10, "unit_price_minor": 100, "currency": "USD",
                "opens_at": "2030-01-01T00:01:00Z", "unexpected": true
            }),
            StatusCode::BAD_REQUEST,
            "invalid_request",
        ),
    ];
    for (payload, expected_status, expected_code) in cases {
        let (status, body) =
            post_json(&router, "/v1/drops", &headers, &payload.to_string()).await?;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (expected_status, Some(expected_code))
        );
    }
    Ok(())
}

#[tokio::test]
async fn join_validates_key_customer_ref_enforces_rate_limit_and_issues_token() -> TestResult {
    let mut limited = FakeStore::basic(true);
    limited.join_count = 31;
    let router = app_with_store(limited, true);
    let (status, body) = post_json(
        &router,
        "/v1/drops/drop-1/entries",
        &[],
        r#"{"customer_ref":"alice"}"#,
    )
    .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("idempotency_key_required"))
    );

    let key = [("idempotency-key", "join-key-001")];
    let (status, body) = post_json(
        &router,
        "/v1/drops/drop-1/entries",
        &key,
        r#"{"customer_ref":"bad ref!"}"#,
    )
    .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("validation_failed"))
    );

    let (status, body) = post_json(
        &router,
        "/v1/drops/drop-1/entries",
        &key,
        r#"{"customer_ref":"alice"}"#,
    )
    .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::TOO_MANY_REQUESTS, Some("rate_limited"))
    );

    let mut ok_store = FakeStore::basic(true);
    ok_store.join_count = 1;
    ok_store.join_outcome = Some(Ok(Joined {
        entry_id: "entry-42".to_owned(),
        arrival: "lottery",
    }));
    let ok_router = app_with_store(ok_store, true);
    let (status, body) = post_json(
        &ok_router,
        "/v1/drops/drop-1/entries",
        &key,
        r#"{"customer_ref":"alice"}"#,
    )
    .await?;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["entry_id"].as_str(), Some("entry-42"));
    assert_eq!(body["arrival"].as_str(), Some("lottery"));
    let token = body["entry_token"].as_str().unwrap_or_default();
    assert_eq!(
        Tokens::new(SESSION_SECRET).verify(token, ManualClock::START),
        Ok(Claims {
            drop_id: "drop-1".to_owned(),
            entry_id: "entry-42".to_owned(),
        })
    );
    Ok(())
}

#[tokio::test]
async fn hold_and_release_verify_entry_token_key_and_surface_refusals() -> TestResult {
    let mut store = FakeStore::basic(true);
    store.hold_outcome = Some(Err(Refusal::NotAdmitted));
    let router = app_with_store(store, true);

    let token = Tokens::new(SESSION_SECRET).issue(
        &Claims {
            drop_id: "drop-1".to_owned(),
            entry_id: "entry-1".to_owned(),
        },
        ManualClock::START,
    );
    let auth = format!("Bearer {token}");

    let (status, body) = post_json(&router, "/v1/holds", &[], r#"{"quantity":1}"#).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthenticated"))
    );

    let (status, body) = post_json(
        &router,
        "/v1/holds",
        &[("authorization", &auth)],
        r#"{"quantity":1}"#,
    )
    .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("idempotency_key_required"))
    );

    let headers = [
        ("authorization", auth.as_str()),
        ("idempotency-key", "hold-key-001"),
    ];
    let (status, body) = post_json(&router, "/v1/holds", &headers, r#"{"quantity":1}"#).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("not_admitted"))
    );

    let (status, body) =
        post_json(&router, "/v1/holds/h-1/release", &headers, r#"{"extra":1}"#).await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_request"))
    );

    let (status, body) = post_json(&router, "/v1/holds/h-1/release", &headers, "").await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("not_admitted"))
    );
    Ok(())
}

#[tokio::test]
async fn webhook_enforces_signature_freshness_and_payload_validation() -> TestResult {
    let mut store = FakeStore::basic(true);
    store.webhook_outcome = Some(Ok(WebhookResult {
        event_id: "evt-1".to_owned(),
        outcome: "confirmed",
    }));
    let router = app_with_store(store, true);
    let now = ManualClock::START.unix_timestamp();

    let valid_body = json!({
        "event_id": "evt-1",
        "type": "payment.succeeded",
        "hold_id": "hold-1",
        "amount_minor": 2500,
        "currency": "USD"
    })
    .to_string();

    for timestamp in [i64::MIN, i64::MAX, now - 301, now + 301] {
        let signature = sign_webhook(&valid_body, timestamp)?;
        let (status, _) = post_json(
            &router,
            "/v1/payments/webhook",
            &[("dropqueue-signature", &signature)],
            &valid_body,
        )
        .await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let tampered_sig = sign_webhook(&valid_body, now)?;
    let (status, _) = post_json(
        &router,
        "/v1/payments/webhook",
        &[("dropqueue-signature", &tampered_sig)],
        "{}",
    )
    .await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let bad_type_body = json!({
        "event_id": "evt-1",
        "type": "payment.refunded",
        "hold_id": "hold-1",
        "amount_minor": 2500,
        "currency": "USD"
    })
    .to_string();
    let bad_type_sig = sign_webhook(&bad_type_body, now)?;
    let (status, body) = post_json(
        &router,
        "/v1/payments/webhook",
        &[("dropqueue-signature", &bad_type_sig)],
        &bad_type_body,
    )
    .await?;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("validation_failed"))
    );

    for timestamp in [now - 300, now, now + 300] {
        let ok_sig = sign_webhook(&valid_body, timestamp)?;
        let (status, body) = post_json(
            &router,
            "/v1/payments/webhook",
            &[("dropqueue-signature", &ok_sig)],
            &valid_body,
        )
        .await?;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "event_id": "evt-1", "outcome": "confirmed" }));
    }
    Ok(())
}

#[tokio::test]
async fn static_workspace_serves_assets_and_blocks_traversal() -> TestResult {
    let base = std::env::temp_dir().join(format!("dq-static-test-{}", std::process::id()));
    let root = base.join("dist");
    let assets = root.join("assets");
    let data = root.join("data");
    std::fs::create_dir_all(&assets)?;
    std::fs::create_dir_all(&data)?;
    std::fs::write(base.join("secret.txt"), "top-secret")?;
    std::fs::write(root.join("index.html"), "<!doctype html><title>DQ</title>")?;
    std::fs::write(assets.join("app.js"), "console.log('ok');")?;
    std::fs::write(data.join("load.json"), "{\"kind\":\"load\"}")?;

    let state = AppState {
        store: Arc::new(FakeStore::basic(true)),
        clock: Arc::new(ManualClock::new()),
        test_clock: None,
        random: Arc::new(FixedRandom),
        operator_key: OperatorKey::new(KEY),
        tokens: Tokens::new(SESSION_SECRET),
        webhook_secret: Arc::from(WEBHOOK_SECRET),
        join_rate_limit_per_minute: 30,
    };
    let app = router_with_static(state, Some(root));

    let res = app
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty())?)
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        res.headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    let bytes = res.into_body().collect().await?.to_bytes();
    assert_eq!(bytes.as_ref(), b"<!doctype html><title>DQ</title>");

    let head = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::HEAD)
                .uri("/assets/app.js")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(
        head.headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/javascript; charset=utf-8")
    );
    assert!(head.into_body().collect().await?.to_bytes().is_empty());

    let report = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/data/load.json")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(report.status(), StatusCode::OK);
    assert_eq!(
        report
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json")
    );

    for blocked in [
        "/data/missing.json",
        "/../secret.txt",
        "/assets/../../secret.txt",
        "/v1/unknown",
    ] {
        let res = app
            .clone()
            .oneshot(Request::builder().uri(blocked).body(Body::empty())?)
            .await?;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{blocked}");
    }

    let post_root = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(post_root.status(), StatusCode::NOT_FOUND);

    let health = app
        .oneshot(Request::builder().uri("/healthz").body(Body::empty())?)
        .await?;
    assert_eq!(health.status(), StatusCode::OK);

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
