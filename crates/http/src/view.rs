use dropqueue_app::{
    AuditReport, Board, DropCreated, DropSettings, DropStatus, EntryView, HoldView, Joined, Proof,
    WebhookResult, format_rfc3339,
};
use serde_json::{Value, json};

fn settings(drop_id: &str, settings: &DropSettings) -> serde_json::Map<String, Value> {
    let Value::Object(map) = json!({
        "drop_id": drop_id,
        "name": settings.name,
        "units": settings.units,
        "unit_price_minor": settings.unit_price_minor,
        "currency": settings.currency.as_str(),
        "opens_at": format_rfc3339(settings.opens_at),
        "window_closes_at": format_rfc3339(settings.window_closes_at()),
        "lottery_window_seconds": settings.lottery_window_seconds,
        "hold_ttl_seconds": settings.hold_ttl_seconds,
        "admission_ttl_seconds": settings.admission_ttl_seconds,
        "max_units_per_customer": settings.max_units_per_customer,
        "admission_batch": settings.admission_batch,
    }) else {
        return serde_json::Map::new();
    };
    map
}

#[must_use]
pub fn drop_created(created: &DropCreated) -> Value {
    let mut map = settings(&created.drop_id, &created.settings);
    map.insert("seed_commitment".into(), json!(created.seed_commitment));
    Value::Object(map)
}

#[must_use]
pub fn drop_status(status: &DropStatus) -> Value {
    let mut map = settings(&status.created.drop_id, &status.created.settings);
    for (name, value) in [
        ("seed_commitment", json!(status.created.seed_commitment)),
        ("seed", json!(status.seed)),
        ("phase", json!(status.phase)),
        ("units_total", json!(status.units.total)),
        ("units_available", json!(status.units.available)),
        ("units_held", json!(status.units.held)),
        ("units_confirmed", json!(status.units.confirmed)),
        ("entries", json!(status.entries)),
        ("admission_frontier", json!(status.admission_frontier)),
    ] {
        map.insert(name.into(), value);
    }
    Value::Object(map)
}

#[must_use]
pub fn joined(joined: &Joined) -> Value {
    json!({ "entry_id": joined.entry_id, "arrival": joined.arrival })
}

#[must_use]
pub fn entry(entry: &EntryView) -> Value {
    json!({
        "entry_id": entry.entry_id,
        "drop_id": entry.drop_id,
        "arrival": entry.arrival,
        "position": entry.position,
        "status": entry.status,
        "admitted_at": entry.admitted_at.map(format_rfc3339),
        "hold_id": entry.hold_id,
    })
}

#[must_use]
pub fn hold(hold: &HoldView) -> Value {
    json!({
        "hold_id": hold.hold_id,
        "unit_ids": hold.unit_ids,
        "quantity": hold.quantity,
        "amount_minor": hold.amount_minor,
        "currency": hold.currency,
        "expires_at": format_rfc3339(hold.expires_at),
        "status": hold.status,
        "payment": hold.payment,
    })
}

#[must_use]
pub fn webhook(result: &WebhookResult) -> Value {
    json!({ "event_id": result.event_id, "outcome": result.outcome })
}

#[must_use]
pub fn proof(proof: &Proof) -> Value {
    let lottery: Vec<Value> = proof
        .lottery
        .iter()
        .map(|line| {
            json!({ "position": line.position, "entry_id": line.entry_id, "ticket": line.ticket })
        })
        .collect();
    json!({
        "drop_id": proof.drop_id,
        "seed": proof.seed,
        "seed_commitment": proof.seed_commitment,
        "lottery": lottery,
    })
}

#[must_use]
pub fn audit(audit: &AuditReport) -> Value {
    json!({
        "drop_id": audit.drop_id,
        "units_total": audit.units.total,
        "available": audit.units.available,
        "held": audit.units.held,
        "confirmed": audit.units.confirmed,
        "late_payments": audit.late_payments,
        "violations": audit.violations,
    })
}

#[must_use]
pub fn board(board: &Board) -> Value {
    let entries: Vec<Value> = board
        .entries
        .iter()
        .map(|entry| {
            json!({
                "customer_ref": entry.customer_ref,
                "arrival": entry.arrival,
                "position": entry.position,
                "status": entry.status,
                "hold_state": entry.hold_state,
                "quantity": entry.quantity,
                "expires_at": entry.expires_at.map(format_rfc3339),
            })
        })
        .collect();
    json!({ "drop": drop_status(&board.status), "entries": entries })
}
