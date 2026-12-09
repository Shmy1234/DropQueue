use serde_json::{Value, json};
use tokio::task::JoinSet;

use crate::support::{
    Entry, Res, Stack, TestResult, WEBHOOK_SECRET, expect_status, number, payment, text, unix,
};

async fn holding_alice(stack: &Stack, name: &str) -> Res<(String, Entry, Value)> {
    let drop_id = stack
        .create_drop(json!({ "lottery_window_seconds": 0, "units": 4 }))
        .await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, name).await?;
    let hold = stack.hold_ok(&alice, 2).await?;
    Ok((drop_id, alice, hold))
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn duplicate_webhooks_confirm_once() -> TestResult {
    let stack = Stack::start("webhook_duplicates").await?;
    let (drop_id, alice, hold) = holding_alice(&stack, "alice").await?;
    let event = payment("evt-dup-0001", "payment.succeeded", &hold);
    let mut tasks = JoinSet::new();
    for _ in 0..5 {
        let (api, event) = (stack.api.clone(), event.clone());
        tasks.spawn(async move { api.webhook(&event, unix(70)).await });
    }
    let mut bodies = Vec::new();
    while let Some(outcome) = tasks.join_next().await {
        let reply = outcome??;
        expect_status(&reply, 200)?;
        assert_eq!(reply.body["outcome"], "confirmed");
        bodies.push(reply.raw);
    }
    assert!(bodies.windows(2).all(|pair| pair[0] == pair[1]));
    let other = payment("evt-dup-0002", "payment.succeeded", &hold);
    let second = stack.api.webhook(&other, unix(71)).await?;
    assert_eq!(second.body["outcome"], "already_confirmed");
    let holds = stack.audit().await?.holds(&drop_id).await?;
    assert_eq!(
        (holds[0].state.as_str(), holds[0].confirmations),
        ("confirmed", 1)
    );
    assert_eq!(
        number(&stack.drop_status(&drop_id).await?, "units_confirmed")?,
        2
    );
    assert_eq!(stack.me(&alice).await?["status"], "purchased");
    let status = stack.hold_status(&alice, &text(&hold, "hold_id")?).await?;
    assert_eq!(status["payment"], "paid");
    stack.assert_no_violations(&drop_id, 4).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn webhook_signature_and_freshness_are_enforced() -> TestResult {
    let stack = Stack::start("webhook_signature").await?;
    let (_, alice, hold) = holding_alice(&stack, "alice").await?;
    let body = payment("evt-sig-0001", "payment.succeeded", &hold).to_string();
    let forged = crate::support::signature_header("wrong-secret-0001", unix(60), &body)?;
    let stale = crate::support::signature_header(WEBHOOK_SECRET, unix(60) - 301, &body)?;
    let future = crate::support::signature_header(WEBHOOK_SECRET, unix(60) + 301, &body)?;
    let path = "/v1/payments/webhook";
    for header in [forged, stale, future] {
        let headers = [("dropqueue-signature", header)];
        let reply = stack.api.post_raw(path, &headers, body.clone()).await?;
        assert_eq!((reply.status, reply.code()), (401, "unauthenticated"));
    }
    let unsigned = stack.api.post_raw(path, &[], body.clone()).await?;
    assert_eq!(unsigned.status, 401);
    let hold_id = text(&hold, "hold_id")?;
    assert_eq!(stack.hold_status(&alice, &hold_id).await?["status"], "held");
    let valid = crate::support::signature_header(WEBHOOK_SECRET, unix(60), &body)?;
    let accepted = stack
        .api
        .post_raw(path, &[("dropqueue-signature", valid)], body)
        .await?;
    assert_eq!(accepted.body["outcome"], "confirmed");
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn amount_mismatch_does_not_confirm() -> TestResult {
    let stack = Stack::start("webhook_amount").await?;
    let (_, alice, hold) = holding_alice(&stack, "alice").await?;
    let mut wrong_amount = payment("evt-amt-0001", "payment.succeeded", &hold);
    wrong_amount["amount_minor"] = json!(4999);
    let mut wrong_currency = payment("evt-amt-0002", "payment.succeeded", &hold);
    wrong_currency["currency"] = json!("EUR");
    for event in [wrong_amount, wrong_currency] {
        let reply = stack.api.webhook(&event, unix(61)).await?;
        assert_eq!(
            (reply.status, &reply.body["outcome"]),
            (200, &json!("amount_mismatch"))
        );
    }
    let status = stack.hold_status(&alice, &text(&hold, "hold_id")?).await?;
    assert_eq!(
        (&status["status"], &status["payment"]),
        (&json!("held"), &json!("none"))
    );
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn failed_payment_returns_units() -> TestResult {
    let stack = Stack::start("webhook_failed").await?;
    let (drop_id, alice, hold) = holding_alice(&stack, "alice").await?;
    let failed = payment("evt-fail-0001", "payment.failed", &hold);
    let reply = stack.api.webhook(&failed, unix(61)).await?;
    assert_eq!(reply.body["outcome"], "failed");
    let status = stack.hold_status(&alice, &text(&hold, "hold_id")?).await?;
    assert_eq!(
        (&status["status"], &status["payment"]),
        (&json!("failed"), &json!("failed"))
    );
    assert_eq!(
        number(&stack.drop_status(&drop_id).await?, "units_available")?,
        4
    );
    assert_eq!(stack.me(&alice).await?["status"], "ended");
    let late = payment("evt-fail-0002", "payment.succeeded", &hold);
    assert_eq!(
        stack.api.webhook(&late, unix(62)).await?.body["outcome"],
        "late_payment"
    );
    let repeat = stack.api.webhook(&failed, unix(63)).await?;
    assert_eq!(repeat.body["outcome"], "failed");
    stack.assert_no_violations(&drop_id, 4).await?;
    Ok(())
}
