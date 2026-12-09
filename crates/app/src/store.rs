use std::future::Future;

pub trait ReservationStore: Send + Sync + 'static {
    fn is_reachable(&self) -> impl Future<Output = bool> + Send;
}
