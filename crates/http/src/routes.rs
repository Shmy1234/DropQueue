use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::{HeaderMap, StatusCode};
use dropqueue_app::{ClockBackwards, ReservationStore, format_rfc3339, parse_rfc3339};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::json::parse_body;
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetClock {
    now: String,
}

pub async fn health<S: ReservationStore>(
    State(state): State<AppState<S>>,
) -> Result<Json<Value>, ApiError> {
    if state.store.is_reachable().await {
        Ok(Json(json!({ "status": "ok" })))
    } else {
        Err(ApiError::unavailable())
    }
}

pub async fn set_clock<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    state.operator_key.authorize(&headers)?;
    let request: SetClock = parse_body(body)?;
    let target = parse_rfc3339(&request.now)
        .ok_or_else(|| ApiError::validation_failed("now must be an RFC 3339 instant"))?;
    let clock = state.test_clock.as_ref().ok_or_else(ApiError::not_found)?;
    clock.advance_to(target).map_err(|ClockBackwards| {
        ApiError::new(
            StatusCode::CONFLICT,
            "clock_backwards",
            "the clock cannot move backwards",
        )
    })?;
    Ok(Json(json!({ "now": format_rfc3339(clock.now()) })))
}

pub async fn not_found() -> ApiError {
    ApiError::not_found()
}
