use std::cell::Cell;

use serde_json::{Value, json};
use tokio::process::Child;
use tokio_postgres::NoTls;

use super::process::spawn_service;
use super::{Api, Audit, OPERATOR_KEY, Reply, Res, Settings, admin_database_url, at, number, text};

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub token: String,
}

pub struct Stack {
    pub api: Api,
    pub database_url: String,
    settings: Settings,
    child: Child,
    next_key: Cell<u32>,
}

impl Stack {
    pub async fn start(name: &str) -> Res<Self> {
        Self::start_with(name, Settings::default()).await
    }

    pub async fn start_with(name: &str, settings: Settings) -> Res<Self> {
        let database_url = fresh_database(name).await?;
        let (child, base_url) = spawn_service(&settings, &database_url).await?;
        Ok(Self {
            api: Api::new(base_url),
            database_url,
            settings,
            child,
            next_key: Cell::new(0),
        })
    }

    pub async fn kill(&mut self) -> Res<()> {
        self.child.kill().await?;
        Ok(())
    }

    pub async fn restart(&mut self) -> Res<()> {
        let (child, base_url) = spawn_service(&self.settings, &self.database_url).await?;
        self.child = child;
        self.api = Api::new(base_url);
        Ok(())
    }

    pub async fn audit(&self) -> Res<Audit> {
        Audit::connect(&self.database_url).await
    }

    pub async fn assert_no_violations(&self, drop_id: &str, units_total: i64) -> Res<()> {
        let found = self.audit().await?.violations(drop_id, units_total).await?;
        if found.is_empty() {
            Ok(())
        } else {
            Err(format!("invariant violations: {found:?}").into())
        }
    }

    pub fn key(&self) -> String {
        let next = self.next_key.get() + 1;
        self.next_key.set(next);
        format!("acceptance-key-{next:06}")
    }

    pub async fn set_clock(&self, seconds: u32) -> Res<()> {
        let body = json!({ "now": at(seconds) });
        let reply = self
            .api
            .post("/v1/test/clock", Some(OPERATOR_KEY), None, &body)
            .await?;
        expect_status(&reply, 200)
    }

    pub async fn create_drop(&self, overrides: Value) -> Res<String> {
        let mut body = standard_drop();
        if let (Some(target), Some(source)) = (body.as_object_mut(), overrides.as_object()) {
            target.extend(source.clone());
        }
        let key = self.key();
        let reply = self
            .api
            .post("/v1/drops", Some(OPERATOR_KEY), Some(&key), &body)
            .await?;
        expect_status(&reply, 201)?;
        text(&reply.body, "drop_id")
    }

    pub async fn drop_status(&self, drop_id: &str) -> Res<Value> {
        let reply = self.api.get(&format!("/v1/drops/{drop_id}"), None).await?;
        expect_status(&reply, 200)?;
        Ok(reply.body)
    }

    pub async fn count(&self, drop_id: &str, field: &str) -> Res<i64> {
        number(&self.drop_status(drop_id).await?, field)
    }

    pub async fn proof(&self, drop_id: &str) -> Res<Reply> {
        self.api
            .get(&format!("/v1/drops/{drop_id}/proof"), None)
            .await
    }

    pub async fn operator_audit(&self, drop_id: &str) -> Res<Reply> {
        let path = format!("/v1/drops/{drop_id}/audit");
        self.api.get(&path, Some(OPERATOR_KEY)).await
    }

    pub async fn join(&self, drop_id: &str, customer_ref: &str, key: &str) -> Res<Reply> {
        let path = format!("/v1/drops/{drop_id}/entries");
        let body = json!({ "customer_ref": customer_ref });
        self.api.post(&path, None, Some(key), &body).await
    }

    pub async fn join_ok(&self, drop_id: &str, customer_ref: &str) -> Res<Entry> {
        let reply = self.join(drop_id, customer_ref, &self.key()).await?;
        expect_status(&reply, 201)?;
        Ok(Entry {
            id: text(&reply.body, "entry_id")?,
            token: text(&reply.body, "entry_token")?,
        })
    }

    pub async fn join_all(&self, drop_id: &str, customer_refs: &[&str]) -> Res<Vec<Entry>> {
        let mut entries = Vec::new();
        for customer_ref in customer_refs {
            entries.push(self.join_ok(drop_id, customer_ref).await?);
        }
        Ok(entries)
    }

    pub async fn me(&self, entry: &Entry) -> Res<Value> {
        let reply = self.api.get("/v1/entries/me", Some(&entry.token)).await?;
        expect_status(&reply, 200)?;
        Ok(reply.body)
    }

    pub async fn hold(&self, entry: &Entry, quantity: i64, key: &str) -> Res<Reply> {
        let body = json!({ "quantity": quantity });
        self.api
            .post("/v1/holds", Some(&entry.token), Some(key), &body)
            .await
    }

    pub async fn hold_ok(&self, entry: &Entry, quantity: i64) -> Res<Value> {
        let reply = self.hold(entry, quantity, &self.key()).await?;
        expect_status(&reply, 201)?;
        Ok(reply.body)
    }

    pub async fn hold_status(&self, entry: &Entry, hold_id: &str) -> Res<Value> {
        let reply = self
            .api
            .get(&format!("/v1/holds/{hold_id}"), Some(&entry.token))
            .await?;
        expect_status(&reply, 200)?;
        Ok(reply.body)
    }

    pub async fn release(&self, entry: &Entry, hold_id: &str) -> Res<Reply> {
        let path = format!("/v1/holds/{hold_id}/release");
        let key = self.key();
        self.api
            .post(&path, Some(&entry.token), Some(&key), &json!({}))
            .await
    }
}

pub fn payment(event_id: &str, kind: &str, hold: &Value) -> Value {
    json!({
        "event_id": event_id,
        "type": kind,
        "hold_id": hold["hold_id"],
        "amount_minor": hold["amount_minor"],
        "currency": hold["currency"],
    })
}

pub fn assert_error(reply: &Reply, status: u16, code: &str) {
    assert_eq!(
        (reply.status, reply.code()),
        (status, code),
        "{}",
        reply.raw
    );
}

pub fn expect_status(reply: &Reply, status: u16) -> Res<()> {
    if reply.status == status {
        Ok(())
    } else {
        Err(format!("expected {status}, got {}: {}", reply.status, reply.raw).into())
    }
}

fn standard_drop() -> Value {
    json!({
        "name": "acceptance drop",
        "units": 10,
        "unit_price_minor": 2500,
        "currency": "USD",
        "opens_at": at(60),
        "lottery_window_seconds": 120,
        "hold_ttl_seconds": 180,
        "admission_ttl_seconds": 120,
        "max_units_per_customer": 2,
        "admission_batch": 10,
    })
}

async fn fresh_database(name: &str) -> Res<String> {
    let admin_url = admin_database_url()?;
    let database = format!("dq_{}_{name}", std::process::id());
    let (client, connection) = tokio_postgres::connect(&admin_url, NoTls).await?;
    tokio::spawn(connection);
    client
        .batch_execute(&format!("DROP DATABASE IF EXISTS {database} WITH (FORCE)"))
        .await?;
    client
        .batch_execute(&format!("CREATE DATABASE {database}"))
        .await?;
    Ok(with_database(&admin_url, &database))
}

pub fn with_database(url: &str, database: &str) -> String {
    let (base, query) = url
        .split_once('?')
        .map_or((url, None), |(b, q)| (b, Some(q)));
    let server = base.rsplit_once('/').map_or(base, |(server, _)| server);
    match query {
        Some(query) => format!("{server}/{database}?{query}"),
        None => format!("{server}/{database}"),
    }
}
