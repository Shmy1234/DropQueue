use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use dropqueue_app::{Idempotency, JoinRequest, Joined, Render, ReservationStore, Stored, new_id};
use dropqueue_domain::CustomerRef;
use serde::Deserialize;
use serde_json::Value;

use crate::drops_api::clock_minute;
use crate::error::ApiError;
use crate::json::{body_bytes, parse_slice};
use crate::request::{
    ClientAddr, answer, bearer, idempotency_key, refusal_error, request_hash, stored_error,
};
use crate::state::AppState;
use crate::token::Claims;
use crate::view;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JoinBody {
    customer_ref: String,
}

fn unavailable<T>(_: T) -> ApiError {
    ApiError::unavailable()
}

pub async fn join<S: ReservationStore>(
    State(state): State<AppState<S>>,
    ClientAddr(client): ClientAddr,
    headers: HeaderMap,
    Path(drop_id): Path<String>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let key = idempotency_key(&headers)?;
    let bytes = body_bytes(body)?;
    let request: JoinBody = parse_slice(&bytes)?;
    let customer_ref = CustomerRef::parse(&request.customer_ref)
        .map_err(|_| ApiError::validation_failed("customer_ref is not valid"))?;
    let now = state.clock.now();
    let used = state
        .store
        .count_join(client, clock_minute(now))
        .await
        .map_err(unavailable)?;
    if used > state.join_rate_limit_per_minute {
        return Err(ApiError::rate_limited());
    }
    let idempotency = Idempotency {
        scope: format!("drop:{drop_id}"),
        operation: "join",
        key,
        request_hash: request_hash(&bytes),
    };
    let join = JoinRequest {
        drop_id: drop_id.clone(),
        entry_id: new_id(state.random.as_ref()),
        customer_ref,
    };
    let render = render_joined(state.tokens.clone(), drop_id, now);
    let stored = state
        .store
        .join(idempotency, join, now, render)
        .await
        .map_err(unavailable)?;
    Ok(answer(&stored))
}

fn render_joined(
    tokens: crate::token::Tokens,
    drop_id: String,
    now: dropqueue_app::time::OffsetDateTime,
) -> Render<Joined> {
    Box::new(move |result| match result {
        Ok(joined) => {
            let claims = Claims {
                drop_id,
                entry_id: joined.entry_id.clone(),
            };
            let mut body = view::joined(joined);
            body["entry_token"] = Value::String(tokens.issue(&claims, now));
            Stored {
                status: 201,
                body: body.to_string(),
            }
        }
        Err(refusal) => stored_error(&refusal_error(*refusal)),
    })
}

pub fn claims<S: ReservationStore>(
    state: &AppState<S>,
    headers: &HeaderMap,
) -> Result<Claims, ApiError> {
    state.tokens.verify(bearer(headers)?, state.clock.now())
}

pub async fn me<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let claims = claims(&state, &headers)?;
    let entry = state
        .store
        .entry(claims.entry_id, state.clock.now())
        .await
        .map_err(unavailable)?
        .map_err(refusal_error)?;
    Ok(Json(view::entry(&entry)))
}
