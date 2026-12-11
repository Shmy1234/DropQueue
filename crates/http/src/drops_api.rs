use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use dropqueue_app::time::OffsetDateTime;
use dropqueue_app::{
    DropSettings, Idempotency, NewDrop, Random, ReservationStore, Stored, new_id, parse_rfc3339,
};
use dropqueue_domain::{Currency, Seed};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::json::{body_bytes, parse_slice};
use crate::request::{answer, idempotency_key, refusal_error, request_hash, stored_error};
use crate::state::AppState;
use crate::view;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateDrop {
    name: String,
    units: i64,
    unit_price_minor: i64,
    currency: String,
    opens_at: String,
    lottery_window_seconds: Option<i64>,
    hold_ttl_seconds: Option<i64>,
    admission_ttl_seconds: Option<i64>,
    max_units_per_customer: Option<i64>,
    admission_batch: Option<i64>,
    seed: Option<String>,
}

fn bounded(value: i64, low: i64, high: i64, message: &'static str) -> Result<i32, ApiError> {
    if (low..=high).contains(&value) {
        i32::try_from(value).map_err(|_| ApiError::validation_failed(message))
    } else {
        Err(ApiError::validation_failed(message))
    }
}

impl CreateDrop {
    fn settings(&self) -> Result<DropSettings, ApiError> {
        let name_length = self.name.chars().count();
        if !(1..=80).contains(&name_length) {
            return Err(ApiError::validation_failed(
                "name must be 1 to 80 characters",
            ));
        }
        let units = bounded(self.units, 1, 10_000, "units must be 1 to 10000")?;
        if !(0..=10_000_000).contains(&self.unit_price_minor) {
            return Err(ApiError::validation_failed(
                "unit_price_minor is out of range",
            ));
        }
        let currency = Currency::parse(&self.currency)
            .map_err(|_| ApiError::validation_failed("currency must be three uppercase letters"))?;
        let opens_at = parse_rfc3339(&self.opens_at)
            .ok_or_else(|| ApiError::validation_failed("opens_at must be an RFC 3339 instant"))?;
        Ok(DropSettings {
            name: self.name.clone(),
            units,
            unit_price_minor: self.unit_price_minor,
            currency,
            opens_at,
            lottery_window_seconds: bounded(
                self.lottery_window_seconds.unwrap_or(120),
                0,
                3600,
                "lottery_window_seconds must be 0 to 3600",
            )?,
            hold_ttl_seconds: bounded(
                self.hold_ttl_seconds.unwrap_or(180),
                30,
                1800,
                "hold_ttl_seconds must be 30 to 1800",
            )?,
            admission_ttl_seconds: bounded(
                self.admission_ttl_seconds.unwrap_or(120),
                30,
                3600,
                "admission_ttl_seconds must be 30 to 3600",
            )?,
            max_units_per_customer: bounded(
                self.max_units_per_customer.unwrap_or(2),
                1,
                10,
                "max_units_per_customer must be 1 to 10",
            )?,
            admission_batch: bounded(
                self.admission_batch.unwrap_or(i64::from(units)),
                1,
                10_000,
                "admission_batch must be 1 to 10000",
            )?,
        })
    }

    fn into_new_drop(self, random: &dyn Random) -> Result<NewDrop, ApiError> {
        let settings = self.settings()?;
        let seed = match &self.seed {
            Some(text) => Seed::parse(text)
                .map_err(|_| ApiError::validation_failed("seed must be 64 hex characters"))?,
            None => Seed::from_bytes(random.bytes()),
        };
        let unit_count = usize::try_from(settings.units).unwrap_or_default();
        Ok(NewDrop {
            id: new_id(random),
            settings,
            seed,
            unit_ids: (0..unit_count).map(|_| new_id(random)).collect(),
        })
    }
}

fn unavailable<T>(_: T) -> ApiError {
    ApiError::unavailable()
}

pub async fn create<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    state.operator_key.authorize(&headers)?;
    let key = idempotency_key(&headers)?;
    let bytes = body_bytes(body)?;
    let request: CreateDrop = parse_slice(&bytes)?;
    let new_drop = request.into_new_drop(state.random.as_ref())?;
    let idempotency = Idempotency {
        scope: "operator".to_owned(),
        operation: "create_drop",
        key,
        request_hash: request_hash(&bytes),
    };
    let stored = state
        .store
        .create_drop(idempotency, new_drop, state.clock.now(), render_created())
        .await
        .map_err(unavailable)?;
    Ok(answer(&stored))
}

fn render_created() -> dropqueue_app::Render<dropqueue_app::DropCreated> {
    Box::new(|result| match result {
        Ok(created) => Stored {
            status: 201,
            body: view::drop_created(created).to_string(),
        },
        Err(refusal) => stored_error(&refusal_error(*refusal)),
    })
}

pub async fn read<S: ReservationStore>(
    State(state): State<AppState<S>>,
    Path(drop_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let status = state
        .store
        .drop_status(drop_id, state.clock.now())
        .await
        .map_err(unavailable)?
        .map_err(refusal_error)?;
    Ok(Json(view::drop_status(&status)))
}

pub async fn proof<S: ReservationStore>(
    State(state): State<AppState<S>>,
    Path(drop_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let proof = state
        .store
        .proof(drop_id, state.clock.now())
        .await
        .map_err(unavailable)?
        .map_err(refusal_error)?;
    Ok(Json(view::proof(&proof)))
}

pub async fn audit<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    Path(drop_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.operator_key.authorize(&headers)?;
    let report = state
        .store
        .audit(drop_id, state.clock.now())
        .await
        .map_err(unavailable)?
        .map_err(refusal_error)?;
    Ok(Json(view::audit(&report)))
}

pub async fn board<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    Path(drop_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.operator_key.authorize(&headers)?;
    let board = state
        .store
        .board(drop_id, state.clock.now())
        .await
        .map_err(unavailable)?
        .map_err(refusal_error)?;
    Ok(Json(view::board(&board)))
}

pub async fn list<S: ReservationStore>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.operator_key.authorize(&headers)?;
    let drops = state.store.recent_drops(20).await.map_err(unavailable)?;
    let listed: Vec<Value> = drops
        .into_iter()
        .map(|(id, name)| json!({ "drop_id": id, "name": name }))
        .collect();
    Ok(Json(json!({ "drops": listed })))
}

#[must_use]
pub fn clock_minute(now: OffsetDateTime) -> OffsetDateTime {
    let seconds = now.unix_timestamp();
    OffsetDateTime::from_unix_timestamp(seconds - seconds.rem_euclid(60)).unwrap_or(now)
}
