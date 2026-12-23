//! One lock per content, so that the same images are not generated twice at once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use tokio::sync::OwnedMutexGuard;

#[derive(Debug, Default)]
pub struct ContentLocks {
    locks: Mutex<HashMap<Vec<u8>, Weak<tokio::sync::Mutex<()>>>>,
}

impl ContentLocks {
    pub async fn lock(&self, content_hash: &[u8]) -> OwnedMutexGuard<()> {
        let lock = {
            let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
            locks.retain(|_, lock| lock.strong_count() > 0);
            let existing = locks.get(content_hash).and_then(Weak::upgrade);
            existing.unwrap_or_else(|| {
                let lock = Arc::new(tokio::sync::Mutex::new(()));
                locks.insert(content_hash.to_vec(), Arc::downgrade(&lock));
                lock
            })
        };
        lock.lock_owned().await
    }
}
