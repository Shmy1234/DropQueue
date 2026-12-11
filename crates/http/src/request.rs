use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use dropqueue_app::{Refusal, Stored};
use sha2::{Digest, Sha256};

use crate::error::ApiError;

pub fn idempotency_key(headers: &HeaderMap) -> Result<String, ApiError> {
    let value = headers
        .get("idempotency-key")
        .ok_or_else(ApiError::idempotency_key_required)?
        .to_str()
        .map_err(|_| ApiError::validation_failed("the idempotency key is malformed"))?;
    let valid = (8..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if valid {
        Ok(value.to_owned())
    } else {
        Err(ApiError::validation_failed(
            "the idempotency key is malformed",
        ))
    }
}

#[must_use]
pub fn request_hash(body: &[u8]) -> String {
    dropqueue_app::to_hex(&Sha256::digest(body))
}

pub fn bearer(headers: &HeaderMap) -> Result<&str, ApiError> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(ApiError::unauthenticated)
}

pub fn answer(stored: &Stored) -> Response {
    let status = StatusCode::from_u16(stored.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (
        status,
        [(CONTENT_TYPE, "application/json")],
        stored.body.clone(),
    )
        .into_response()
}

pub fn refusal_error(refusal: Refusal) -> ApiError {
    let conflict = |code, message| ApiError::new(StatusCode::CONFLICT, code, message);
    match refusal {
        Refusal::NotFound => ApiError::not_found(),
        Refusal::DropNotOpen => conflict("drop_not_open", "the drop has not opened yet"),
        Refusal::AlreadyJoined => conflict("already_joined", "this customer already joined"),
        Refusal::NotAdmitted => conflict("not_admitted", "the entry is not admitted"),
        Refusal::HoldExists => conflict("hold_exists", "the entry already used its hold"),
        Refusal::InsufficientUnits => conflict("insufficient_units", "not enough units remain"),
        Refusal::SoldOut => conflict("sold_out", "the drop is sold out"),
        Refusal::HoldNotActive => conflict("hold_not_active", "the hold is not active"),
        Refusal::WindowOpen => conflict("window_open", "the lottery window is still open"),
        Refusal::IdempotencyKeyReused => ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency_key_reused",
            "the key was used with a different request",
        ),
        Refusal::QuantityOutOfRange => {
            ApiError::validation_failed("quantity is outside the allowed range")
        }
    }
}

pub fn stored_error(error: &ApiError) -> Stored {
    Stored {
        status: error.status().as_u16(),
        body: error.body(),
    }
}

pub struct ClientAddr(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ClientAddr {
    type Rejection = std::convert::Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        let address = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or_else(|| "unknown".to_owned(), |info| info.0.ip().to_string());
        std::future::ready(Ok(Self(address)))
    }
}
