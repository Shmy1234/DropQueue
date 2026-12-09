use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use dropqueue_app::{ManualClock, ReservationStore, SystemClock};
use dropqueue_http::{AppState, OperatorKey, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const KEY: &str = "operator-key-for-tests";

struct FakeStore {
    reachable: bool,
}

impl ReservationStore for FakeStore {
    fn is_reachable(&self) -> impl std::future::Future<Output = bool> + Send {
        std::future::ready(self.reachable)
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
        operator_key: OperatorKey::new(KEY),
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
