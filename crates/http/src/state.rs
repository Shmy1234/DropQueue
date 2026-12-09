use std::sync::Arc;

use dropqueue_app::{Clock, ReservationStore, SettableClock};

use crate::auth::OperatorKey;

pub struct AppState<S> {
    pub store: Arc<S>,
    pub clock: Arc<dyn Clock>,
    pub test_clock: Option<Arc<dyn SettableClock>>,
    pub operator_key: OperatorKey,
}

impl<S: ReservationStore> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            clock: Arc::clone(&self.clock),
            test_clock: self.test_clock.clone(),
            operator_key: self.operator_key.clone(),
        }
    }
}
