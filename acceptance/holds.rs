use std::collections::BTreeSet;

use serde_json::json;
use tokio::task::JoinSet;

use crate::support::{
    Res, Stack, TestResult, assert_error, at, expect_status, number, payment, text, unix,
};

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn concurrent_holds_never_exceed_units() -> TestResult {
    let stack = Stack::start("concurrent_holds").await?;
    let settings = json!({
        "units": 5, "admission_batch": 50, "lottery_window_seconds": 0, "max_units_per_customer": 1
    });
    let drop_id = stack.create_drop(settings).await?;
    stack.set_clock(60).await?;
    let customers: Vec<String> = (0..40)
        .map(|index| format!("customer-{index:02}"))
        .collect();
    let refs: Vec<&str> = customers.iter().map(String::as_str).collect();
    let entries = stack.join_all(&drop_id, &refs).await?;
    let mut tasks = JoinSet::new();
    for entry in entries {
        let api = stack.api.clone();
        let key = stack.key();
        tasks.spawn(async move {
            let body = json!({ "quantity": 1 });
            api.post("/v1/holds", Some(&entry.token), Some(&key), &body)
                .await
        });
    }
    let mut granted_units = BTreeSet::new();
    let mut refused = 0;
    while let Some(outcome) = tasks.join_next().await {
        let reply = outcome??;
        match reply.status {
            201 => granted_units.extend(units_of(&reply.body)?),
            409 if reply.code() == "insufficient_units" => refused += 1,
            other => return Err(format!("unexpected hold reply {other}: {}", reply.raw).into()),
        }
    }
    assert_eq!((granted_units.len(), refused), (5, 35));
    let status = stack.drop_status(&drop_id).await?;
    assert_eq!(number(&status, "units_held")?, 5);
    assert_eq!(number(&status, "units_available")?, 0);
    stack.assert_no_violations(&drop_id, 5).await?;
    Ok(())
}

fn units_of(hold: &serde_json::Value) -> Res<Vec<String>> {
    let units = hold["unit_ids"].as_array().ok_or("hold has no unit_ids")?;
    Ok(units
        .iter()
        .filter_map(|unit| unit.as_str().map(str::to_owned))
        .collect())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn hold_quantity_is_bounded_and_single() -> TestResult {
    let stack = Stack::start("hold_quantity").await?;
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, "alice").await?;
    for quantity in [0, 3, -1] {
        let reply = stack.hold(&alice, quantity, &stack.key()).await?;
        assert_eq!(
            (reply.status, reply.code()),
            (422, "validation_failed"),
            "quantity {quantity}"
        );
    }
    let hold = stack.hold_ok(&alice, 2).await?;
    let units: BTreeSet<String> = units_of(&hold)?.into_iter().collect();
    assert_eq!(units.len(), 2);
    assert_eq!(number(&hold, "amount_minor")?, 5000);
    assert_eq!(hold["currency"], "USD");
    assert_eq!(hold["status"], "held");
    assert_eq!(hold["expires_at"], at(240));
    let second = stack.hold(&alice, 1, &stack.key()).await?;
    assert_eq!((second.status, second.code()), (409, "hold_exists"));
    assert_eq!(stack.me(&alice).await?["status"], "holding");
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn expired_hold_returns_units_and_late_payment_is_refunded() -> TestResult {
    let stack = Stack::start("hold_expiry").await?;
    let settings = json!({
        "units": 1, "admission_batch": 2, "lottery_window_seconds": 0, "hold_ttl_seconds": 60
    });
    let drop_id = stack.create_drop(settings).await?;
    stack.set_clock(60).await?;
    let entries = stack.join_all(&drop_id, &["alice", "bob"]).await?;
    let hold = stack.hold_ok(&entries[0], 1).await?;
    let hold_id = text(&hold, "hold_id")?;
    assert_error(
        &stack.hold(&entries[1], 1, &stack.key()).await?,
        409,
        "insufficient_units",
    );
    stack.set_clock(119).await?;
    assert_eq!(
        stack.hold_status(&entries[0], &hold_id).await?["status"],
        "held"
    );
    stack.set_clock(120).await?;
    assert_eq!(
        stack.hold_status(&entries[0], &hold_id).await?["status"],
        "expired"
    );
    assert_eq!(stack.count(&drop_id, "units_available").await?, 1);
    stack.hold_ok(&entries[1], 1).await?;
    let event = payment("evt-late-0001", "payment.succeeded", &hold);
    let reply = stack.api.webhook(&event, unix(121)).await?;
    assert_eq!(reply.body["outcome"], "late_payment");
    let after = stack.hold_status(&entries[0], &hold_id).await?;
    assert_eq!(after["status"], "expired");
    assert_eq!(after["payment"], "late_refund_due");
    assert_eq!(stack.me(&entries[0]).await?["status"], "ended");
    let audit = stack.operator_audit(&drop_id).await?;
    assert_eq!(number(&audit.body, "late_payments")?, 1);
    assert_eq!(number(&audit.body, "confirmed")?, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn released_hold_returns_units() -> TestResult {
    let stack = Stack::start("hold_release").await?;
    let drop_id = stack
        .create_drop(json!({ "units": 2, "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, "alice").await?;
    let hold_id = text(&stack.hold_ok(&alice, 2).await?, "hold_id")?;
    assert_eq!(
        number(&stack.drop_status(&drop_id).await?, "units_available")?,
        0
    );
    let released = stack.release(&alice, &hold_id).await?;
    expect_status(&released, 200)?;
    assert_eq!(released.body["status"], "released");
    assert_eq!(
        number(&stack.drop_status(&drop_id).await?, "units_available")?,
        2
    );
    let again = stack.release(&alice, &hold_id).await?;
    assert_eq!((again.status, again.code()), (409, "hold_not_active"));
    assert_eq!(stack.me(&alice).await?["status"], "ended");
    stack.assert_no_violations(&drop_id, 2).await?;
    Ok(())
}
