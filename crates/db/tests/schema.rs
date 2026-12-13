mod fixtures;
mod support;

use fixtures::{
    assert_violates, insert_confirmation, insert_confirmed_unit, insert_drop, insert_entry,
    insert_hold, insert_idempotency, insert_unit, insert_webhook_event, seed_hold,
};
use support::{TestResult, fresh_database};

macro_rules! database {
    () => {
        match fresh_database().await? {
            Some(pool) => pool,
            None => return Ok(()),
        }
    };
}

#[tokio::test]
async fn held_unit_without_a_hold_is_rejected() -> TestResult {
    let pool = database!();
    insert_drop(&pool, "drop-1").await?;
    assert_violates(
        insert_unit(&pool, "u1", "held", None).await,
        "units_available_iff_no_hold",
    )
}

#[tokio::test]
async fn available_unit_pointing_at_a_hold_is_rejected() -> TestResult {
    let pool = database!();
    seed_hold(&pool).await?;
    let result = insert_unit(&pool, "u1", "available", Some("hold-1")).await;
    assert_violates(result, "units_available_iff_no_hold")
}

#[tokio::test]
async fn confirmed_unit_needs_a_confirmation_of_its_own_hold() -> TestResult {
    let pool = database!();
    seed_hold(&pool).await?;
    let without = insert_confirmed_unit(&pool, "u1", "hold-1", None).await;
    assert_violates(without, "units_confirmed_has_confirmation")?;
    insert_confirmation(&pool, "hold-1", "event-1").await?;
    insert_confirmed_unit(&pool, "u2", "hold-1", Some("hold-1")).await?;
    Ok(())
}

#[tokio::test]
async fn a_hold_cannot_be_confirmed_twice() -> TestResult {
    let pool = database!();
    seed_hold(&pool).await?;
    insert_confirmation(&pool, "hold-1", "event-1").await?;
    assert_violates(
        insert_confirmation(&pool, "hold-1", "event-2").await,
        "confirmations_pkey",
    )
}

#[tokio::test]
async fn a_customer_joins_a_drop_once() -> TestResult {
    let pool = database!();
    insert_drop(&pool, "drop-1").await?;
    insert_entry(&pool, "entry-1", "alice", Some(1)).await?;
    let again = insert_entry(&pool, "entry-2", "alice", Some(2)).await;
    assert_violates(again, "entries_customer_unique")
}

#[tokio::test]
async fn a_position_is_given_once_per_drop() -> TestResult {
    let pool = database!();
    insert_drop(&pool, "drop-1").await?;
    insert_entry(&pool, "entry-1", "alice", Some(1)).await?;
    insert_entry(&pool, "entry-2", "bob", None).await?;
    insert_entry(&pool, "entry-3", "carol", None).await?;
    assert_violates(
        insert_entry(&pool, "entry-4", "dave", Some(1)).await,
        "entries_position_unique",
    )
}

#[tokio::test]
async fn an_entry_has_one_hold_attempt() -> TestResult {
    let pool = database!();
    seed_hold(&pool).await?;
    assert_violates(
        insert_hold(&pool, "hold-2", "entry-1").await,
        "holds_one_per_entry",
    )
}

#[tokio::test]
async fn an_event_is_recorded_once() -> TestResult {
    let pool = database!();
    insert_webhook_event(&pool, "event-1").await?;
    assert_violates(
        insert_webhook_event(&pool, "event-1").await,
        "webhook_events_pkey",
    )
}

#[tokio::test]
async fn an_idempotency_key_is_recorded_once_per_scope_and_operation() -> TestResult {
    let pool = database!();
    insert_idempotency(&pool, "key-00000001").await?;
    assert_violates(
        insert_idempotency(&pool, "key-00000001").await,
        "idempotency_pkey",
    )
}

#[tokio::test]
async fn a_commitment_that_does_not_match_the_seed_is_rejected() -> TestResult {
    let pool = database!();
    let result = sqlx::query(
        "insert into drops (id, name, units, unit_price_minor, currency, opens_at,
            lottery_window_seconds, hold_ttl_seconds, admission_ttl_seconds, max_units_per_customer,
            admission_batch, seed, seed_commitment, admission_frontier, created_at)
         values ('drop-1', 'drop', 5, 2500, 'USD', '2030-01-01T00:00:00Z', 120, 180, 120, 2, 5,
            repeat('00', 32), repeat('ab', 32), 5, '2030-01-01T00:00:00Z')",
    )
    .execute(&pool)
    .await;
    assert_violates(result, "drops_commitment_matches_seed")
}

#[tokio::test]
async fn a_drop_with_no_units_is_rejected() -> TestResult {
    let pool = database!();
    let result = sqlx::query(
        "insert into drops (id, name, units, unit_price_minor, currency, opens_at,
            lottery_window_seconds, hold_ttl_seconds, admission_ttl_seconds, max_units_per_customer,
            admission_batch, seed, seed_commitment, admission_frontier, created_at)
         values ('drop-1', 'drop', 0, 2500, 'USD', '2030-01-01T00:00:00Z', 120, 180, 120, 2, 5,
            repeat('00', 32),
            '66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925', 5,
            '2030-01-01T00:00:00Z')",
    )
    .execute(&pool)
    .await;
    assert_violates(result, "drops_units_check")
}

#[tokio::test]
async fn migrating_twice_changes_nothing() -> TestResult {
    let pool = database!();
    dropqueue_db::migrate(&pool).await?;
    let applied: i64 = sqlx::query_scalar("select count(*) from schema_migrations")
        .fetch_one(&pool)
        .await?;
    assert_eq!(applied, 2);
    Ok(())
}

#[tokio::test]
async fn audit_views_expose_units_and_confirmation_counts() -> TestResult {
    let pool = database!();
    seed_hold(&pool).await?;
    insert_confirmation(&pool, "hold-1", "event-1").await?;
    insert_confirmed_unit(&pool, "u1", "hold-1", Some("hold-1")).await?;
    let unit: (String, String, Option<String>) =
        sqlx::query_as("select unit_id, state, hold_id from audit_units where drop_id = 'drop-1'")
            .fetch_one(&pool)
            .await?;
    let hold: (String, String, i32, i32) = sqlx::query_as(
        "select hold_id, state, quantity, confirmations from audit_holds where drop_id = 'drop-1'",
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(
        unit,
        ("u1".into(), "confirmed".into(), Some("hold-1".into()))
    );
    assert_eq!(hold, ("hold-1".into(), "held".into(), 1, 1));
    Ok(())
}

#[tokio::test]
async fn two_units_cannot_link_to_a_quantity_one_hold() -> TestResult {
    let pool = database!();
    seed_hold(&pool).await?;
    insert_unit(&pool, "u1", "held", Some("hold-1")).await?;
    assert_violates(
        insert_unit(&pool, "u2", "held", Some("hold-1")).await,
        "units_linked_within_hold_quantity",
    )
}

#[tokio::test]
async fn relinking_an_available_unit_past_the_quantity_is_rejected() -> TestResult {
    let pool = database!();
    seed_hold(&pool).await?;
    insert_unit(&pool, "u1", "held", Some("hold-1")).await?;
    insert_unit(&pool, "u2", "available", None).await?;
    let result = sqlx::query("update units set state = 'held', hold_id = 'hold-1' where id = 'u2'")
        .execute(&pool)
        .await;
    assert_violates(result, "units_linked_within_hold_quantity")
}
