use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use dropqueue_app::time::OffsetDateTime;
use dropqueue_app::{
    Answer, AuditReport, Board, DropCreated, DropStatus, EntryView, HoldRequest, HoldView,
    Idempotency, JoinRequest, Joined, ManualClock, NewDrop, PaymentEvent, Proof, Random, Render,
    ReservationStore, StoreError, Stored, SystemClock, WebhookResult,
};
use dropqueue_http::{AppState, OperatorKey, Tokens, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const KEY: &str = "operator-key-for-tests";

struct FakeStore {
    reachable: bool,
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
        down()
    }

    fn count_join(
        &self,
        _: String,
        _: OffsetDateTime,
    ) -> impl std::future::Future<Output = Result<i64, StoreError>> + Send {
        down()
    }

    fn join(
        &self,
        _: Idempotency,
        _: JoinRequest,
        _: OffsetDateTime,
        _: Render<Joined>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        down()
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
        _: Render<HoldView>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        down()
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
        _: Render<HoldView>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        down()
    }

    fn payment(
        &self,
        _: PaymentEvent,
        _: OffsetDateTime,
        _: Render<WebhookResult>,
    ) -> impl std::future::Future<Output = Result<Stored, StoreError>> + Send {
        down()
    }
}

struct FixedRandom;

impl Random for FixedRandom {
    fn bytes(&self) -> [u8; 32] {
        [7; 32]
    }
}

fn app(reachable: bool, manual_clock: bool) -> Router {
    let manual = Arc::new(ManualClock::new());
    router(AppState {
        store: Arc::new(FakeStore { reachable }),
        clock: if manual_clock {
            manual.clone()
        } else {
            Arc::new(SystemClock)
        },
        test_clock: manual_clock.then_some(manual as Arc<dyn dropqueue_app::SettableClock>),
        random: Arc::new(FixedRandom),
        operator_key: OperatorKey::new(KEY),
        tokens: Tokens::new("session-secret-for-tests"),
        webhook_secret: Arc::from(b"webhook-secret-for-tests".as_slice()),
        join_rate_limit_per_minute: 30,
    })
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
