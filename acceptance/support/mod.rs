mod api;
mod audit;
mod process;
mod reports;
mod stack;
mod time;

pub use api::{Api, Reply, signature_header};
pub use audit::Audit;
pub use process::{Settings, run_harness, run_to_exit, service_binary};
pub use reports::{assert_zero_violations, run_report, share, succeeded};
pub use stack::{Entry, Stack, assert_error, expect_status, payment};
pub use time::{at, unix};

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Res<T> = Result<T, Error>;
pub type TestResult = Res<()>;

pub const OPERATOR_KEY: &str = "acceptance-operator-key-0001";
pub const SESSION_SECRET: &str = "acceptance-session-secret-0001";
pub const WEBHOOK_SECRET: &str = "acceptance-webhook-secret-0001";

pub fn text(value: &serde_json::Value, field: &str) -> Res<String> {
    value[field]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("missing string field {field} in {value}").into())
}

pub fn number(value: &serde_json::Value, field: &str) -> Res<i64> {
    value[field]
        .as_i64()
        .ok_or_else(|| format!("missing integer field {field} in {value}").into())
}

pub fn admin_database_url() -> Res<String> {
    std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL must point at a PostgreSQL server".into())
}
