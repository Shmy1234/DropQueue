mod config;
mod random;

use std::process::ExitCode;
use std::sync::Arc;

use anyhow::Context;
use config::{ClockMode, Config};
use dropqueue_app::{Clock, ManualClock, SettableClock, SystemClock};
use dropqueue_db::PgStore;
use dropqueue_http::{AppState, OperatorKey, Tokens, router_with_options, serve};
use serde_json::json;

const DATABASE_POOL_SIZE: u32 = 10;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dropqueue: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> anyhow::Result<()> {
    let config = Config::from_lookup(&|name| std::env::var(name).ok())?;
    init_logging(&config.log_level);
    let pool = dropqueue_db::connect(&config.database_url, DATABASE_POOL_SIZE)
        .await
        .map_err(|_| anyhow::anyhow!("cannot connect to the database"))?;
    dropqueue_db::migrate(&pool)
        .await
        .context("cannot apply database migrations")?;
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .context("cannot bind BIND_ADDR")?;
    let address = listener.local_addr()?;
    let app = router_with_options(
        app_state(&config, PgStore::new(pool)),
        config.static_dir,
        config.development,
    );
    println!(
        "{}",
        json!({ "msg": "listening", "addr": address.to_string() })
    );
    serve(listener, app).await.context("server stopped")
}

fn app_state(config: &Config, store: PgStore) -> AppState<PgStore> {
    let (clock, test_clock): (Arc<dyn Clock>, Option<Arc<dyn SettableClock>>) =
        match config.clock_mode {
            ClockMode::System => (Arc::new(SystemClock), None),
            ClockMode::Manual => {
                let manual = Arc::new(ManualClock::new());
                (manual.clone(), Some(manual))
            }
        };
    AppState {
        store: Arc::new(store),
        clock,
        test_clock,
        random: Arc::new(random::SeededRandom::new(config.random_seed)),
        operator_key: OperatorKey::new(&config.operator_api_key),
        tokens: Tokens::new(&config.session_secret),
        webhook_secret: Arc::from(config.webhook_secret.as_bytes()),
        join_rate_limit_per_minute: config.join_rate_limit_per_minute,
    }
}

fn init_logging(level: &str) {
    let level = level.parse().unwrap_or(tracing::Level::INFO);
    tracing_subscriber::fmt()
        .json()
        .with_max_level(level)
        .with_writer(std::io::stderr)
        .init();
}
