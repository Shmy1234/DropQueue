mod auth;
mod error;
mod json;
mod routes;
mod state;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use dropqueue_app::ReservationStore;

pub use auth::OperatorKey;
pub use error::ApiError;
pub use state::AppState;

const MAX_BODY_BYTES: usize = 16 * 1024;

pub fn router<S: ReservationStore>(state: AppState<S>) -> Router {
    let mut router = Router::new().route("/healthz", get(routes::health::<S>));
    if state.test_clock.is_some() {
        router = router.route("/v1/test/clock", post(routes::set_clock::<S>));
    }
    router
        .fallback(routes::not_found)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
}

pub async fn serve(listener: tokio::net::TcpListener, router: Router) -> std::io::Result<()> {
    axum::serve(listener, router).await
}
