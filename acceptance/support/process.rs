use std::process::{Output, Stdio};
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, BufReader, Lines};
use tokio::process::{Child, ChildStdout, Command};

use super::{OPERATOR_KEY, Res, SESSION_SECRET, WEBHOOK_SECRET};

const STARTUP_LIMIT: Duration = Duration::from_secs(30);
const HARNESS_LIMIT: Duration = Duration::from_secs(240);

#[derive(Debug, Clone)]
pub struct Settings {
    pub app_env: &'static str,
    pub clock_mode: &'static str,
    pub join_rate_limit_per_minute: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            app_env: "test",
            clock_mode: "manual",
            join_rate_limit_per_minute: 100_000,
        }
    }
}

impl Settings {
    pub fn variables(&self, database_url: &str) -> Vec<(&'static str, String)> {
        vec![
            ("APP_ENV", self.app_env.to_owned()),
            ("LOG_LEVEL", "info".to_owned()),
            ("RANDOM_SEED", "1".to_owned()),
            ("DATABASE_URL", database_url.to_owned()),
            ("BIND_ADDR", "127.0.0.1:0".to_owned()),
            ("OPERATOR_API_KEY", OPERATOR_KEY.to_owned()),
            ("SESSION_SECRET", SESSION_SECRET.to_owned()),
            ("PAYMENT_WEBHOOK_SECRET", WEBHOOK_SECRET.to_owned()),
            ("CLOCK_MODE", self.clock_mode.to_owned()),
            (
                "JOIN_RATE_LIMIT_PER_MINUTE",
                self.join_rate_limit_per_minute.to_string(),
            ),
        ]
    }
}

pub fn service_binary() -> &'static str {
    env!("CARGO_BIN_EXE_dropqueue")
}

pub async fn spawn_service(settings: &Settings, database_url: &str) -> Res<(Child, String)> {
    let mut child = Command::new(service_binary())
        .envs(settings.variables(database_url))
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or("service stdout is not captured")?;
    let mut lines = BufReader::new(stdout).lines();
    let address = tokio::time::timeout(STARTUP_LIMIT, listening_address(&mut lines)).await??;
    tokio::spawn(drain(lines));
    Ok((child, format!("http://{address}")))
}

async fn listening_address(lines: &mut Lines<BufReader<ChildStdout>>) -> Res<String> {
    while let Some(line) = lines.next_line().await? {
        let record: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        if let (true, Some(address)) = (record["msg"] == "listening", record["addr"].as_str()) {
            return Ok(address.to_owned());
        }
    }
    Err("service exited before it reported a listening address".into())
}

async fn drain(mut lines: Lines<BufReader<ChildStdout>>) {
    while let Ok(Some(_)) = lines.next_line().await {}
}

pub async fn run_to_exit(variables: Vec<(&'static str, String)>, removed: &[&str]) -> Res<Output> {
    let mut command = Command::new(service_binary());
    command.envs(variables).kill_on_drop(true);
    for name in removed {
        command.env_remove(name);
    }
    Ok(tokio::time::timeout(STARTUP_LIMIT, command.output()).await??)
}

pub async fn run_harness(arguments: &[String]) -> Res<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dropqueue-harness"));
    command.args(arguments).kill_on_drop(true);
    Ok(tokio::time::timeout(HARNESS_LIMIT, command.output()).await??)
}
