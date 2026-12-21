use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

pub type Res<T> = Result<T, String>;

pub const OPERATOR_KEY: &str = "harness-operator-key";
pub const WEBHOOK_SECRET: &str = "harness-webhook-secret";
pub const START_UNIX: i64 = 1_893_456_000;

pub fn failed<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

pub fn at(seconds: i64) -> String {
    let day = seconds.div_euclid(86_400);
    let within = seconds.rem_euclid(86_400);
    format!(
        "2030-01-{:02}T{:02}:{:02}:{:02}Z",
        1 + day,
        within / 3600,
        (within / 60) % 60,
        within % 60
    )
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

pub fn as_f64(value: u128) -> f64 {
    value.to_string().parse().unwrap_or(f64::MAX)
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> Vec<u8> {
    let mut block = [0_u8; 64];
    block[..key.len()].copy_from_slice(key);
    let pad = |fill: u8| -> Vec<u8> { block.iter().map(|byte| byte ^ fill).collect() };
    let mut inner = Sha256::new();
    inner.update(pad(0x36));
    inner.update(message);
    let mut outer = Sha256::new();
    outer.update(pad(0x5c));
    outer.update(inner.finalize());
    outer.finalize().to_vec()
}

pub fn signature_header(body: &str, unix_seconds: i64) -> String {
    signature_header_with(WEBHOOK_SECRET, body, unix_seconds)
}

pub fn signature_header_with(secret: &str, body: &str, unix_seconds: i64) -> String {
    let signed = format!("{unix_seconds}.{body}");
    let digest = hmac_sha256(secret.as_bytes(), signed.as_bytes());
    format!("t={unix_seconds},v1={}", hex(&digest))
}

pub fn rfc3339_utc(unix_seconds: i64) -> String {
    let days = unix_seconds.div_euclid(86_400);
    let within = unix_seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        within / 3600,
        (within / 60) % 60,
        within % 60
    )
}

pub struct Service {
    child: Child,
    pub base: String,
    binary: String,
    database_url: String,
    seed: u64,
}

impl Service {
    pub fn spawn(binary: &str, database_url: &str, seed: u64) -> Res<Self> {
        let mut child = Command::new(binary)
            .env("APP_ENV", "test")
            .env("CLOCK_MODE", "manual")
            .env("LOG_LEVEL", "error")
            .env("RANDOM_SEED", seed.to_string())
            .env("DATABASE_URL", database_url)
            .env("BIND_ADDR", "127.0.0.1:0")
            .env("OPERATOR_API_KEY", OPERATOR_KEY)
            .env("SESSION_SECRET", "harness-session-secret")
            .env("PAYMENT_WEBHOOK_SECRET", WEBHOOK_SECRET)
            .env("JOIN_RATE_LIMIT_PER_MINUTE", "100000000")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        let stdout = child.stdout.take().ok_or("service has no stdout")?;
        let mut line = String::new();
        BufReader::new(stdout)
            .read_line(&mut line)
            .map_err(failed)?;
        let announced: Value = serde_json::from_str(line.trim()).map_err(failed)?;
        let address = announced["addr"]
            .as_str()
            .ok_or("service did not announce an address")?;
        Ok(Self {
            child,
            base: format!("http://{address}"),
            binary: binary.to_owned(),
            database_url: database_url.to_owned(),
            seed,
        })
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn restart(&mut self) -> Res<()> {
        self.child.kill().map_err(failed)?;
        self.child.wait().map_err(failed)?;
        let fresh = Self::spawn(&self.binary, &self.database_url, self.seed)?;
        *self = fresh;
        Ok(())
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.kill();
    }
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub text: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or(Value::Null)
    }
}

pub async fn send(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: Option<String>,
) -> Res<Reply> {
    let url = format!("{base}{path}");
    let mut request = if method == "GET" {
        client.get(url)
    } else {
        client.post(url).header("content-type", "application/json")
    };
    for (name, value) in headers {
        request = request.header(name.as_str(), value.as_str());
    }
    if let Some(text) = body {
        request = request.body(text);
    }
    let response = request.send().await.map_err(failed)?;
    let status = response.status().as_u16();
    let text = response.text().await.map_err(failed)?;
    Ok(Reply { status, text })
}

pub fn bearer(token: &str) -> (String, String) {
    ("authorization".to_owned(), format!("Bearer {token}"))
}

pub async fn set_clock(client: &reqwest::Client, base: &str, seconds: i64) -> Res<()> {
    let body = serde_json::json!({ "now": at(seconds) }).to_string();
    let reply = send(
        client,
        base,
        "POST",
        "/v1/test/clock",
        &[bearer(OPERATOR_KEY)],
        Some(body),
    )
    .await?;
    if reply.status == 200 {
        Ok(())
    } else {
        Err(format!("clock refused: {}", reply.text))
    }
}

pub async fn wait_healthy(client: &reqwest::Client, base: &str) -> Res<()> {
    for _ in 0..100 {
        let health = send(client, base, "GET", "/healthz", &[], None).await;
        if health.is_ok_and(|reply| reply.status == 200) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Err("service did not become healthy".to_owned())
}

pub fn percentile(sorted: &[u128], permille: usize) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (sorted.len() * permille).div_ceil(1000);
    sorted[rank.clamp(1, sorted.len()) - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_rfc_4231_case_two() {
        let digest = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex(&digest),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn times_roll_over_into_the_next_day() {
        assert_eq!(at(60), "2030-01-01T00:01:00Z");
        assert_eq!(at(86_400 + 3_661), "2030-01-02T01:01:01Z");
    }

    #[test]
    fn civil_dates_are_formatted_from_unix_seconds() {
        assert_eq!(rfc3339_utc(START_UNIX), "2030-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(1_709_164_800), "2024-02-29T00:00:00Z");
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let sorted = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
        assert_eq!(percentile(&sorted, 500), 50);
        assert_eq!(percentile(&sorted, 950), 100);
        assert_eq!(percentile(&[], 500), 0);
    }
}
