use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use dropqueue_app::{HoldRequest, HoldView, Idempotency, Render, ReservationStore, Stored, new_id};
use serde::Deserialize;
use serde_json::Value;

use crate::entries_api::claims;
use crate::error::ApiError;
use crate::json::{body_bytes, parse_slice};
use crate::request::{answer, idempotency_key, refusal_error, request_hash, stored_error};
use crate::state::AppState;
use crate::view;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoldBody {
    quantity: i64,
}

fn unavailable<T>(_: T) -> ApiError {
    ApiError::unavailable()
}

fn render_hold(status: u16) -> Render<HoldView> {
    Box::new(move |result| match result {
        Ok(hold) => Stored {
            status,
            body: view::hold(hold).to_string(),
        },
        Err(refusal) => stored_error(&refusal_error(*refusal)),
    })
}

pub async fn create<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let claims = claims(&state, &headers)?;
    let key = idempotency_key(&headers)?;
    let bytes = body_bytes(body)?;
    let request: HoldBody = parse_slice(&bytes)?;
    let idempotency = Idempotency {
        scope: format!("entry:{}", claims.entry_id),
        operation: "hold",
        key,
        request_hash: request_hash(&bytes),
    };
    let hold = HoldRequest {
        hold_id: new_id(state.random.as_ref()),
        entry_id: claims.entry_id,
        quantity: request.quantity,
    };
    let stored = state
        .store
        .hold(idempotency, hold, state.clock.now(), render_hold(201))
        .await
        .map_err(unavailable)?;
    Ok(answer(&stored))
}

pub async fn read<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    Path(hold_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let claims = claims(&state, &headers)?;
    let hold = state
        .store
        .hold_status(claims.entry_id, hold_id, state.clock.now())
        .await
        .map_err(unavailable)?
        .map_err(refusal_error)?;
    Ok(Json(view::hold(&hold)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseBody {}

pub async fn release<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    Path(hold_id): Path<String>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let claims = claims(&state, &headers)?;
    let key = idempotency_key(&headers)?;
    let bytes = body_bytes(body)?;
    if !bytes.is_empty() {
        parse_slice::<ReleaseBody>(&bytes)?;
    }
    let idempotency = Idempotency {
        scope: format!("entry:{}", claims.entry_id),
        operation: "release",
        key,
        request_hash: request_hash(format!("{hold_id}|").as_bytes()),
    };
    let stored = state
        .store
        .release(
            idempotency,
            claims.entry_id,
            hold_id,
            state.clock.now(),
            render_hold(200),
        )
        .await
        .map_err(unavailable)?;
    Ok(answer(&stored))
}
