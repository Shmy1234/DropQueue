mod auth;
mod drops_api;
mod entries_api;
mod error;
mod holds_api;
mod json;
mod payments_api;
mod request;
mod routes;
mod state;
mod static_files;
mod token;
mod view;

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{Method, Uri};
use axum::routing::{get, post};
use dropqueue_app::ReservationStore;

pub use auth::OperatorKey;
pub use error::ApiError;
pub use state::AppState;
pub use token::{Claims, Tokens};

const MAX_BODY_BYTES: usize = 16 * 1024;

pub fn router<S: ReservationStore>(state: AppState<S>) -> Router {
    router_with_static(state, None)
}

pub fn router_with_static<S: ReservationStore>(
    state: AppState<S>,
    static_dir: Option<PathBuf>,
) -> Router {
    router_with_options(state, static_dir, false)
}

pub fn router_with_options<S: ReservationStore>(
    state: AppState<S>,
    static_dir: Option<PathBuf>,
    development: bool,
) -> Router {
    let mut router = Router::new()
        .route("/healthz", get(routes::health::<S>))
        .route(
            "/v1/drops",
            post(drops_api::create::<S>).get(drops_api::list::<S>),
        )
        .route("/v1/drops/{drop_id}", get(drops_api::read::<S>))
        .route("/v1/drops/{drop_id}/proof", get(drops_api::proof::<S>))
        .route("/v1/drops/{drop_id}/audit", get(drops_api::audit::<S>))
        .route("/v1/drops/{drop_id}/board", get(drops_api::board::<S>))
        .route("/v1/drops/{drop_id}/entries", post(entries_api::join::<S>))
        .route("/v1/entries/me", get(entries_api::me::<S>))
        .route("/v1/holds", post(holds_api::create::<S>))
        .route("/v1/holds/{hold_id}", get(holds_api::read::<S>))
        .route("/v1/holds/{hold_id}/release", post(holds_api::release::<S>))
        .route("/v1/payments/webhook", post(payments_api::receive::<S>));
    if development {
        router = router
            .route(
                "/v1/holds/{hold_id}/simulate",
                post(payments_api::simulate::<S>),
            )
            .route("/v1/simulator", get(|| async { axum::Json(true) }));
    }
    if state.test_clock.is_some() {
        router = router.route("/v1/test/clock", post(routes::set_clock::<S>));
    }
    let router = if let Some(root) = static_dir {
        router.fallback(move |method: Method, uri: Uri| {
            let root = root.clone();
            async move { static_files::serve_static(root, method, uri).await }
        })
    } else {
        router.fallback(routes::not_found)
    };
    router
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
}

pub async fn serve(listener: tokio::net::TcpListener, router: Router) -> std::io::Result<()> {
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}
