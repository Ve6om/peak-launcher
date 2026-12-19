//! One at a time per key: installs that run side by side (importing dozens of
//! packs at once) share game files, Java runtimes and mod loader setups, and
//! two of them building the same one at the same moment trip over each other.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

static LOCKS: OnceLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();

/// Wait for any other task working on `key`, then hold it until the guard drops.
pub async fn lock(key: impl Into<String>) -> tokio::sync::OwnedMutexGuard<()> {
    let m = {
        let mut all = LOCKS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        all.entry(key.into()).or_default().clone()
    };
    m.lock_owned().await
}

#[cfg(test)]
mod tests {
    use super::lock;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn same_key_runs_one_at_a_time() {
        let inside = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let (inside, most) = (inside.clone(), most.clone());
                tokio::spawn(async move {
                    let _g = lock("forge-1.16.5").await;
                    let n = inside.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(n, Ordering::SeqCst);
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                    inside.fetch_sub(1, Ordering::SeqCst);
                })
            })
            .collect();
        for t in tasks {
            t.await.unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 1);
        // A different key doesn't wait.
        let _a = lock("a").await;
        let _b = lock("b").await;
    }
}
