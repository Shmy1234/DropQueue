mod support;

use dropqueue_app::ReservationStore;
use dropqueue_db::PgStore;
use support::{TestResult, fresh_database};

#[tokio::test]
async fn store_is_reachable_after_migration_and_unreachable_once_the_pool_is_closed() -> TestResult
{
    let Some(pool) = fresh_database().await? else {
        return Ok(());
    };
    let store = PgStore::new(pool.clone());
    assert!(store.is_reachable().await);
    pool.close().await;
    assert!(!store.is_reachable().await);
    Ok(())
}
