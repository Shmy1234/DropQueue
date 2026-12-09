use serde_json::json;

use crate::support::{
    OPERATOR_KEY, Settings, Stack, TestResult, admin_database_url, expect_status, number, payment,
    run_to_exit, text, unix,
};

type Variables = Vec<(&'static str, String)>;

async fn assert_refused(variables: Variables, removed: &[&str], named: &str) -> TestResult {
    let output = run_to_exit(variables, removed).await?;
    assert!(
        !output.status.success(),
        "startup must fail when {named} is invalid"
    );
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        printed.contains(named),
        "startup error must name {named}: {printed}"
    );
    assert!(
        !printed.contains(OPERATOR_KEY),
        "startup error must not print secrets"
    );
    Ok(())
}

fn without(mut variables: Variables, removed: &str) -> Variables {
    variables.retain(|(name, _)| *name != removed);
    variables
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn startup_refuses_invalid_configuration() -> TestResult {
    let database_url = admin_database_url()?;
    let production = Settings {
        app_env: "production",
        ..Settings::default()
    };
    assert_refused(production.variables(&database_url), &[], "CLOCK_MODE").await?;
    let standard = Settings::default().variables(&database_url);
    let missing_database = without(standard.clone(), "DATABASE_URL");
    assert_refused(missing_database, &["DATABASE_URL"], "DATABASE_URL").await?;
    let mut bad_address = without(standard, "BIND_ADDR");
    bad_address.push(("BIND_ADDR", "not-an-address".to_owned()));
    assert_refused(bad_address, &[], "BIND_ADDR").await
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn test_clock_is_forward_only_and_absent_in_system_mode() -> TestResult {
    let manual = Stack::start("clock_manual").await?;
    manual.set_clock(100).await?;
    let back = json!({ "now": "2030-01-01T00:00:50Z" });
    let reply = manual
        .api
        .post("/v1/test/clock", Some(OPERATOR_KEY), None, &back)
        .await?;
    assert_eq!((reply.status, reply.code()), (409, "clock_backwards"));
    let system = Settings {
        clock_mode: "system",
        ..Settings::default()
    };
    let stack = Stack::start_with("clock_system", system).await?;
    let forward = json!({ "now": "2030-01-01T00:10:00Z" });
    let reply = stack
        .api
        .post("/v1/test/clock", Some(OPERATOR_KEY), None, &forward)
        .await?;
    assert_eq!(reply.status, 404);
    expect_status(&stack.api.get("/healthz", None).await?, 200)?;
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn operator_audit_matches_database_audit() -> TestResult {
    let stack = Stack::start("audit_agreement").await?;
    let drop_id = stack
        .create_drop(json!({ "units": 6, "lottery_window_seconds": 0 }))
        .await?;
    stack.set_clock(60).await?;
    let entries = stack.join_all(&drop_id, &["alice", "bob"]).await?;
    let paid = stack.hold_ok(&entries[0], 2).await?;
    stack.hold_ok(&entries[1], 1).await?;
    let event = payment("evt-audit-0001", "payment.succeeded", &paid);
    assert_eq!(
        stack.api.webhook(&event, unix(61)).await?.body["outcome"],
        "confirmed"
    );
    let reply = stack
        .api
        .get(&format!("/v1/drops/{drop_id}/audit"), Some(OPERATOR_KEY))
        .await?;
    expect_status(&reply, 200)?;
    let counts = stack.audit().await?.unit_counts(&drop_id).await?;
    for (field, state, expected) in [
        ("available", "available", 3),
        ("held", "held", 1),
        ("confirmed", "confirmed", 2),
    ] {
        assert_eq!(number(&reply.body, field)?, expected, "audit api {field}");
        assert_eq!(
            counts.get(state).copied().unwrap_or_default(),
            expected,
            "view {state}"
        );
    }
    assert_eq!(number(&reply.body, "units_total")?, 6);
    assert_eq!(reply.body["violations"], json!([]));
    assert_eq!(text(&reply.body, "drop_id")?, drop_id);
    stack.assert_no_violations(&drop_id, 6).await?;
    Ok(())
}
