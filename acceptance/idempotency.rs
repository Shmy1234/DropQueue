use serde_json::json;
use tokio::task::JoinSet;

use crate::support::{OPERATOR_KEY, Stack, TestResult, assert_error, expect_status, number};

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn retried_hold_returns_original_response() -> TestResult {
    let stack = Stack::start("idem_retry").await?;
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, "alice").await?;
    let key = stack.key();
    let first = stack.hold(&alice, 1, &key).await?;
    expect_status(&first, 201)?;
    stack.set_clock(90).await?;
    let retry = stack.hold(&alice, 1, &key).await?;
    assert_eq!((retry.status, &retry.raw), (201, &first.raw));
    assert_eq!(stack.audit().await?.holds(&drop_id).await?.len(), 1);
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn reused_key_with_different_body_is_refused() -> TestResult {
    let stack = Stack::start("idem_reuse").await?;
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, "alice").await?;
    let key = stack.key();
    expect_status(&stack.hold(&alice, 1, &key).await?, 201)?;
    let reused = stack.hold(&alice, 2, &key).await?;
    assert_eq!(
        (reused.status, reused.code()),
        (422, "idempotency_key_reused")
    );
    let holds = stack.audit().await?.holds(&drop_id).await?;
    assert_eq!(holds.len(), 1);
    assert_eq!(holds[0].quantity, 1);
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn concurrent_requests_with_one_key_execute_once() -> TestResult {
    let stack = Stack::start("idem_concurrent").await?;
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, "alice").await?;
    let key = stack.key();
    let mut tasks = JoinSet::new();
    for _ in 0..10 {
        let (api, token, key) = (stack.api.clone(), alice.token.clone(), key.clone());
        tasks.spawn(async move {
            api.post(
                "/v1/holds",
                Some(&token),
                Some(&key),
                &json!({ "quantity": 1 }),
            )
            .await
        });
    }
    let mut bodies = Vec::new();
    while let Some(outcome) = tasks.join_next().await {
        let reply = outcome??;
        expect_status(&reply, 201)?;
        bodies.push(reply.raw);
    }
    assert!(
        bodies.windows(2).all(|pair| pair[0] == pair[1]),
        "replies differ: {bodies:?}"
    );
    assert_eq!(stack.audit().await?.holds(&drop_id).await?.len(), 1);
    assert_eq!(
        number(&stack.drop_status(&drop_id).await?, "units_held")?,
        1
    );
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn state_changes_require_a_key() -> TestResult {
    let stack = Stack::start("idem_required").await?;
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, "alice").await?;
    let drop_body = json!({
        "name": "no key", "units": 1, "unit_price_minor": 1, "currency": "USD",
        "opens_at": "2030-01-01T00:01:00Z"
    });
    let join_path = format!("/v1/drops/{drop_id}/entries");
    let bob = json!({ "customer_ref": "bob" });
    let one = json!({ "quantity": 1 });
    let api = &stack.api;
    let attempts = [
        api.post("/v1/drops", Some(OPERATOR_KEY), None, &drop_body)
            .await?,
        api.post(&join_path, None, None, &bob).await?,
        api.post("/v1/holds", Some(&alice.token), None, &one)
            .await?,
    ];
    for reply in &attempts {
        assert_error(reply, 400, "idempotency_key_required");
    }
    assert_eq!(stack.count(&drop_id, "entries").await?, 1);
    assert_eq!(stack.audit().await?.holds(&drop_id).await?.len(), 0);
    Ok(())
}
