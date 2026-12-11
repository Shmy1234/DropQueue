use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use dropqueue_app::Random;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

pub struct SeededRandom {
    rng: Mutex<StdRng>,
}

impl SeededRandom {
    pub fn new(seed: u64) -> Self {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let mixed = u64::try_from(started & u128::from(u64::MAX)).unwrap_or_default();
        Self {
            rng: Mutex::new(StdRng::seed_from_u64(seed ^ mixed)),
        }
    }
}

impl Random for SeededRandom {
    fn bytes(&self) -> [u8; 32] {
        let mut bytes = [0_u8; 32];
        self.rng
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .fill_bytes(&mut bytes);
        bytes
    }
}
