use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::support::{
    Entry, Res, Stack, TestResult, assert_error, at, expect_status, number, text,
};

const SEED_A: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const SEED_A_COMMITMENT: &str = "630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd";
const SEED_B: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
const WINDOW_CUSTOMERS: [&str; 6] = ["alice", "bob", "carol", "dave", "erin", "frank"];
const SEED_A_RANKING: [(&str, &str); 6] = [
    (
        "bob",
        "1fc2cd2e7ec09cb26ed05f6928ecb3410bfc514097082e954cb3edae5e88aac5",
    ),
    (
        "alice",
        "3dd374340e1f0a5cf4070894c82b9e7253298c0c7be70a7f3a03f024c1dfea17",
    ),
    (
        "frank",
        "46d18733bc783978e91953b79d13babdb73204bb961f8272fdf835c9e6b57d53",
    ),
    (
        "carol",
        "66d6d713b5d35d11de864d237ae05ea481d0cb9151fbffcad5d5a790e2743b6c",
    ),
    (
        "dave",
        "a9c5b8e04ed55e9cc6981a70f6c552998c041277c8bdaebebbb046660b38222c",
    ),
    (
        "erin",
        "ba36626cffe2660ce43a5283a3f51749826d5ea4dfe2d9dc3c71564e920850d1",
    ),
];
const SEED_B_ORDER: [&str; 6] = ["bob", "dave", "frank", "erin", "alice", "carol"];

async fn positions(stack: &Stack, entries: &[(&str, Entry)]) -> Res<BTreeMap<String, Value>> {
    let mut found = BTreeMap::new();
    for (customer, entry) in entries {
        found.insert(
            (*customer).to_owned(),
            stack.me(entry).await?["position"].clone(),
        );
    }
    Ok(found)
}

async fn join_named<'a>(
    stack: &Stack,
    drop_id: &str,
    customers: &[&'a str],
) -> Res<Vec<(&'a str, Entry)>> {
    let entries = stack.join_all(drop_id, customers).await?;
    Ok(customers.iter().copied().zip(entries).collect())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn lottery_positions_follow_seeded_ranking_then_fifo() -> TestResult {
    let stack = Stack::start("lottery_ranking").await?;
    let drop_id = stack.create_drop(json!({ "seed": SEED_A })).await?;
    stack.set_clock(70).await?;
    let mut entries = join_named(&stack, &drop_id, &WINDOW_CUSTOMERS).await?;
    for (_, entry) in &entries {
        let me = stack.me(entry).await?;
        assert_eq!(me["arrival"], "lottery");
        assert!(
            me["position"].is_null(),
            "position must stay hidden until the window closes"
        );
    }
    stack.set_clock(180).await?;
    entries.extend(join_named(&stack, &drop_id, &["grace", "heidi"]).await?);
    let found = positions(&stack, &entries).await?;
    let mut expected: Vec<&str> = SEED_A_RANKING
        .iter()
        .map(|(customer, _)| *customer)
        .collect();
    expected.extend(["grace", "heidi"]);
    for (index, customer) in expected.iter().enumerate() {
        assert_eq!(found[*customer], json!(index + 1), "position of {customer}");
    }
    assert_eq!(stack.me(&entries[6].1).await?["arrival"], "fifo");
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn lottery_order_is_independent_of_join_order() -> TestResult {
    let stack = Stack::start("lottery_join_order").await?;
    let forward_drop = stack.create_drop(json!({ "seed": SEED_B })).await?;
    let reverse_drop = stack.create_drop(json!({ "seed": SEED_B })).await?;
    stack.set_clock(70).await?;
    let forward = join_named(&stack, &forward_drop, &WINDOW_CUSTOMERS).await?;
    let mut reversed_customers = WINDOW_CUSTOMERS;
    reversed_customers.reverse();
    let reverse = join_named(&stack, &reverse_drop, &reversed_customers).await?;
    stack.set_clock(180).await?;
    let forward_positions = positions(&stack, &forward).await?;
    let reverse_positions = positions(&stack, &reverse).await?;
    assert_eq!(forward_positions, reverse_positions);
    for (index, customer) in SEED_B_ORDER.iter().enumerate() {
        assert_eq!(
            forward_positions[*customer],
            json!(index + 1),
            "position of {customer}"
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn seed_is_committed_then_revealed_with_proof() -> TestResult {
    let stack = Stack::start("seed_commitment").await?;
    let drop_id = stack.create_drop(json!({ "seed": SEED_A })).await?;
    let before = stack.drop_status(&drop_id).await?;
    assert_eq!(before["seed_commitment"], SEED_A_COMMITMENT);
    assert!(before["seed"].is_null());
    stack.set_clock(70).await?;
    let entries = join_named(&stack, &drop_id, &WINDOW_CUSTOMERS).await?;
    assert_error(&stack.proof(&drop_id).await?, 409, "window_open");
    stack.set_clock(180).await?;
    assert_eq!(stack.drop_status(&drop_id).await?["seed"], SEED_A);
    let proof = stack.proof(&drop_id).await?;
    expect_status(&proof, 200)?;
    assert_eq!(proof.body["seed"], SEED_A);
    assert_eq!(proof.body["seed_commitment"], SEED_A_COMMITMENT);
    assert_lottery_matches_ranking(&proof.body, &entries)?;
    for customer in WINDOW_CUSTOMERS {
        assert!(!proof.raw.contains(customer), "proof reveals {customer}");
    }
    Ok(())
}

fn assert_lottery_matches_ranking(proof: &Value, entries: &[(&str, Entry)]) -> TestResult {
    let ids: BTreeMap<&str, &str> = entries
        .iter()
        .map(|(customer, entry)| (*customer, entry.id.as_str()))
        .collect();
    let lottery = proof["lottery"]
        .as_array()
        .ok_or("proof has no lottery list")?;
    assert_eq!(lottery.len(), SEED_A_RANKING.len());
    for (index, (customer, ticket)) in SEED_A_RANKING.iter().enumerate() {
        assert_eq!(lottery[index]["position"], json!(index + 1));
        assert_eq!(lottery[index]["ticket"], *ticket);
        assert_eq!(lottery[index]["entry_id"], ids[customer]);
    }
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn join_before_opening_is_refused() -> TestResult {
    let stack = Stack::start("join_before_open").await?;
    let drop_id = stack.create_drop(json!({})).await?;
    stack.set_clock(59).await?;
    let reply = stack.join(&drop_id, "alice", &stack.key()).await?;
    assert_eq!((reply.status, reply.code()), (409, "drop_not_open"));
    assert_eq!(number(&stack.drop_status(&drop_id).await?, "entries")?, 0);
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn second_join_for_same_customer_is_refused() -> TestResult {
    let stack = Stack::start("second_join").await?;
    let drop_id = stack.create_drop(json!({})).await?;
    stack.set_clock(70).await?;
    let key = stack.key();
    let first = stack.join(&drop_id, "alice", &key).await?;
    expect_status(&first, 201)?;
    let replay = stack.join(&drop_id, "alice", &key).await?;
    assert_eq!((replay.status, &replay.raw), (201, &first.raw));
    let second = stack.join(&drop_id, "alice", &stack.key()).await?;
    assert_eq!((second.status, second.code()), (409, "already_joined"));
    assert_eq!(number(&stack.drop_status(&drop_id).await?, "entries")?, 1);
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn frontier_admits_next_position_when_a_slot_ends() -> TestResult {
    let stack = Stack::start("frontier").await?;
    let settings = json!({ "units": 5, "admission_batch": 2, "lottery_window_seconds": 0 });
    let drop_id = stack.create_drop(settings).await?;
    stack.set_clock(60).await?;
    let entries = stack.join_all(&drop_id, &["alice", "bob", "carol"]).await?;
    assert_eq!(stack.me(&entries[0]).await?["status"], "admitted");
    assert_eq!(stack.me(&entries[1]).await?["status"], "admitted");
    assert_eq!(stack.me(&entries[2]).await?["status"], "waiting");
    let refused = stack.hold(&entries[2], 1, &stack.key()).await?;
    assert_eq!((refused.status, refused.code()), (409, "not_admitted"));
    let hold = stack.hold_ok(&entries[0], 1).await?;
    expect_status(
        &stack.release(&entries[0], &text(&hold, "hold_id")?).await?,
        200,
    )?;
    assert_eq!(stack.me(&entries[0]).await?["status"], "ended");
    assert_eq!(stack.me(&entries[2]).await?["status"], "admitted");
    assert_eq!(
        number(&stack.drop_status(&drop_id).await?, "admission_frontier")?,
        3
    );
    stack.hold_ok(&entries[2], 1).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "pending: DropQueue M1 acceptance, activated by the owner"]
async fn idle_admission_lapses_and_frees_the_slot() -> TestResult {
    let stack = Stack::start("admission_lapse").await?;
    let settings =
        json!({ "admission_batch": 1, "lottery_window_seconds": 0, "admission_ttl_seconds": 60 });
    let drop_id = stack.create_drop(settings).await?;
    stack.set_clock(60).await?;
    let alice = stack.join_ok(&drop_id, "alice").await?;
    stack.set_clock(70).await?;
    let bob = stack.join_ok(&drop_id, "bob").await?;
    assert_eq!(stack.me(&bob).await?["status"], "waiting");
    stack.set_clock(130).await?;
    assert_eq!(stack.me(&alice).await?["status"], "ended");
    let bob_now = stack.me(&bob).await?;
    assert_eq!(bob_now["status"], "admitted");
    assert_eq!(bob_now["admitted_at"], at(120));
    let refused = stack.hold(&alice, 1, &stack.key()).await?;
    assert_eq!((refused.status, refused.code()), (409, "not_admitted"));
    stack.set_clock(179).await?;
    assert_eq!(stack.me(&bob).await?["status"], "admitted");
    stack.set_clock(180).await?;
    assert_eq!(stack.me(&bob).await?["status"], "ended");
    Ok(())
}
