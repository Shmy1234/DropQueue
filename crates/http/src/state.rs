use std::sync::Arc;

use dropqueue_app::{Clock, Random, ReservationStore, SettableClock};

use crate::auth::OperatorKey;
use crate::token::Tokens;

pub struct AppState<S> {
    pub store: Arc<S>,
    pub clock: Arc<dyn Clock>,
    pub test_clock: Option<Arc<dyn SettableClock>>,
    pub random: Arc<dyn Random>,
    pub operator_key: OperatorKey,
    pub tokens: Tokens,
    pub webhook_secret: Arc<[u8]>,
    pub join_rate_limit_per_minute: i64,
}

impl<S: ReservationStore> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            clock: Arc::clone(&self.clock),
            test_clock: self.test_clock.clone(),
            random: Arc::clone(&self.random),
            operator_key: self.operator_key.clone(),
            tokens: self.tokens.clone(),
            webhook_secret: Arc::clone(&self.webhook_secret),
            join_rate_limit_per_minute: self.join_rate_limit_per_minute,
        }
    }
}
