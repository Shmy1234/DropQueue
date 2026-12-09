use hmac::{Hmac, KeyInit, Mac};
use serde_json::Value;
use sha2::Sha256;

use super::{Res, WEBHOOK_SECRET};

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub body: Value,
    pub raw: String,
}

impl Reply {
    pub fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or_default()
    }
}

#[derive(Clone)]
pub struct Api {
    client: reqwest::Client,
    base_url: String,
}

impl Api {
    pub fn new(base_url: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url,
        }
    }

    pub async fn get(&self, path: &str, bearer: Option<&str>) -> Res<Reply> {
        let mut request = self.client.get(format!("{}{path}", self.base_url));
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        read(request.send().await?).await
    }

    pub async fn post(
        &self,
        path: &str,
        bearer: Option<&str>,
        key: Option<&str>,
        body: &Value,
    ) -> Res<Reply> {
        let mut headers = Vec::new();
        if let Some(token) = bearer {
            headers.push(("authorization", format!("Bearer {token}")));
        }
        if let Some(key) = key {
            headers.push(("idempotency-key", key.to_owned()));
        }
        self.post_raw(path, &headers, body.to_string()).await
    }

    pub async fn post_raw(
        &self,
        path: &str,
        headers: &[(&str, String)],
        body: String,
    ) -> Res<Reply> {
        let mut request = self
            .client
            .post(format!("{}{path}", self.base_url))
            .header("content-type", "application/json")
            .body(body);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        read(request.send().await?).await
    }

    pub async fn webhook(&self, event: &Value, unix_seconds: i64) -> Res<Reply> {
        let body = event.to_string();
        let signature = signature_header(WEBHOOK_SECRET, unix_seconds, &body)?;
        let headers = [("dropqueue-signature", signature)];
        self.post_raw("/v1/payments/webhook", &headers, body).await
    }
}

pub fn signature_header(secret: &str, unix_seconds: i64, body: &str) -> Res<String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())?;
    mac.update(format!("{unix_seconds}.{body}").as_bytes());
    let digest = hex::encode(mac.finalize().into_bytes());
    Ok(format!("t={unix_seconds},v1={digest}"))
}

async fn read(response: reqwest::Response) -> Res<Reply> {
    let status = response.status().as_u16();
    let raw = response.text().await?;
    let body = serde_json::from_str(&raw).unwrap_or(Value::Null);
    Ok(Reply { status, body, raw })
}
