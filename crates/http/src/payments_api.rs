use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::HeaderMap;
use axum::response::Response;
use dropqueue_app::{PaymentEvent, PaymentKind, ReservationStore, Stored};
use dropqueue_domain::Currency;
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::Sha256;

use crate::error::ApiError;
use crate::json::{body_bytes, parse_slice};
use crate::request::{answer, refusal_error, stored_error};
use crate::state::AppState;
use crate::view;

const TOLERANCE_SECONDS: u64 = 300;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WebhookBody {
    event_id: String,
    #[serde(rename = "type")]
    kind: String,
    hold_id: String,
    amount_minor: i64,
    currency: String,
}

fn unavailable<T>(_: T) -> ApiError {
    ApiError::unavailable()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

fn signature_valid(secret: &[u8], header: &str, body: &[u8], now_unix: i64) -> bool {
    let mut timestamp = None;
    let mut signature = None;
    for part in header.split(',') {
        match part.split_once('=') {
            Some(("t", value)) => timestamp = value.parse::<i64>().ok(),
            Some(("v1", value)) => signature = from_hex(value),
            _ => {}
        }
    }
    let (Some(timestamp), Some(signature)) = (timestamp, signature) else {
        return false;
    };
    if now_unix.abs_diff(timestamp) > TOLERANCE_SECONDS {
        return false;
    }
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret) else {
        return false;
    };
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(body);
    mac.verify_slice(&signature).is_ok()
}

fn event_from(body: WebhookBody) -> Result<PaymentEvent, ApiError> {
    let valid_id = (1..=128).contains(&body.event_id.len())
        && body
            .event_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if !valid_id {
        return Err(ApiError::validation_failed("event_id is not valid"));
    }
    let kind = match body.kind.as_str() {
        "payment.succeeded" => PaymentKind::Succeeded,
        "payment.failed" => PaymentKind::Failed,
        _ => return Err(ApiError::validation_failed("type is not supported")),
    };
    let currency = Currency::parse(&body.currency)
        .map_err(|_| ApiError::validation_failed("currency is not valid"))?;
    Ok(PaymentEvent {
        event_id: body.event_id,
        kind,
        hold_id: body.hold_id,
        amount_minor: body.amount_minor,
        currency,
    })
}

pub async fn receive<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let bytes = body_bytes(body)?;
    let now = state.clock.now();
    let header = headers
        .get("dropqueue-signature")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !signature_valid(&state.webhook_secret, header, &bytes, now.unix_timestamp()) {
        return Err(ApiError::unauthenticated());
    }
    let event = event_from(parse_slice(&bytes)?)?;
    let render: dropqueue_app::Render<dropqueue_app::WebhookResult> =
        Box::new(|result| match result {
            Ok(done) => Stored {
                status: 200,
                body: view::webhook(done).to_string(),
            },
            Err(refusal) => stored_error(&refusal_error(*refusal)),
        });
    let stored = state
        .store
        .payment(event, now, render)
        .await
        .map_err(unavailable)?;
    Ok(answer(&stored))
}

pub async fn simulate<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Response, ApiError> {
    let axum::Json(hold) = crate::holds_api::read(
        State(state.clone()),
        headers,
        axum::extract::Path(id.clone()),
    )
    .await?;
    let body = Bytes::from(
        serde_json::json!({
            "event_id": format!("demo-{id}"), "type": "payment.succeeded",
            "hold_id": id, "amount_minor": hold["amount_minor"], "currency": hold["currency"]
        })
        .to_string(),
    );
    let timestamp = state.clock.now().unix_timestamp();
    let mut mac = Hmac::<Sha256>::new_from_slice(&state.webhook_secret).map_err(unavailable)?;
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(&body);
    let signature = hex::encode(mac.finalize().into_bytes());
    let mut signed = HeaderMap::new();
    signed.insert(
        "dropqueue-signature",
        format!("t={timestamp},v1={signature}")
            .parse()
            .map_err(unavailable)?,
    );
    receive(State(state), signed, Ok(body)).await
}
