use crate::core::errors::{AppError, AppResult};
use rand::Rng;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// RAII guard that removes an account ID from `in_flight` when dropped.
pub struct AccountSyncGuard {
    account_id: String,
    in_flight: Arc<Mutex<HashSet<String>>>,
    _permit: OwnedSemaphorePermit,
}

impl Drop for AccountSyncGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.in_flight.lock() {
            guard.remove(&self.account_id);
        }
    }
}

/// Computes adaptive polling intervals (seconds) based on profile, active account, and window focus.
pub fn compute_poll_interval_secs(
    profile: &str,
    custom_secs: u64,
    is_active_account: bool,
    window_focused: bool,
) -> u64 {
    match profile {
        "balanced" => {
            if !window_focused {
                60
            } else if is_active_account {
                10
            } else {
                20
            }
        }
        "battery" => {
            if !window_focused {
                120
            } else if is_active_account {
                30
            } else {
                60
            }
        }
        "custom" => {
            let base = custom_secs.clamp(5, 3600);
            if !window_focused {
                base.saturating_mul(3).clamp(30, 3600)
            } else if is_active_account {
                base
            } else {
                base.saturating_mul(2).clamp(10, 3600)
            }
        }
        // "fast" (default)
        _ => {
            if !window_focused {
                45
            } else if is_active_account {
                5
            } else {
                15
            }
        }
    }
}

/// Applies +-15% jitter so 1-50 accounts never fire synchronized bursts against Gmail API.
pub fn with_jitter(base_secs: u64) -> u64 {
    if base_secs <= 2 {
        return base_secs;
    }
    let span = ((base_secs as f64) * 0.15).round() as i64;
    if span <= 0 {
        return base_secs;
    }
    let offset = rand::thread_rng().gen_range(-span..=span);
    ((base_secs as i64) + offset).max(3) as u64
}

/// Coordinates bounded concurrent synchronization across 50-100+ Gmail accounts
/// while preventing duplicate concurrent sync jobs for the same account.
pub struct SyncScheduler {
    permits: Arc<Semaphore>,
    in_flight: Arc<Mutex<HashSet<String>>>,
    blocked: Arc<Mutex<HashSet<String>>>,
}

impl SyncScheduler {
    pub fn new(max_concurrency: usize) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(max_concurrency.clamp(1, 16))),
            in_flight: Arc::new(Mutex::new(HashSet::new())),
            blocked: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn block_account(&self, account_id: &str) {
        if let Ok(mut guard) = self.blocked.lock() {
            guard.insert(account_id.to_string());
        }
    }

    pub fn unblock_account(&self, account_id: &str) {
        if let Ok(mut guard) = self.blocked.lock() {
            guard.remove(account_id);
        }
    }

    pub fn is_blocked(&self, account_id: &str) -> bool {
        self.blocked
            .lock()
            .map(|g| g.contains(account_id))
            .unwrap_or(false)
    }

    pub async fn wait_for_account_idle(&self, account_id: &str, timeout: std::time::Duration) {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let active = self
                .in_flight
                .lock()
                .map(|g| g.contains(account_id))
                .unwrap_or(false);
            if !active || tokio::time::Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }

    pub fn available_permits(&self) -> usize {
        self.permits.available_permits()
    }

    pub async fn acquire_permit(&self) -> AppResult<OwnedSemaphorePermit> {
        self.permits
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| AppError::Configuration(format!("Sync scheduler closed: {e}")))
    }

    /// Attempts to start a sync for `account_id`. Returns `Ok(None)` if a sync
    /// is already running or the account is blocked for removal.
    pub async fn try_begin_account_sync(
        &self,
        account_id: &str,
    ) -> AppResult<Option<AccountSyncGuard>> {
        if self.is_blocked(account_id) {
            return Ok(None);
        }
        {
            let mut guard = self
                .in_flight
                .lock()
                .map_err(|_| AppError::Configuration("Sync scheduler lock poisoned".into()))?;
            if guard.contains(account_id) {
                return Ok(None);
            }
            guard.insert(account_id.to_string());
        }

        match self.acquire_permit().await {
            Ok(permit) => Ok(Some(AccountSyncGuard {
                account_id: account_id.to_string(),
                in_flight: self.in_flight.clone(),
                _permit: permit,
            })),
            Err(e) => {
                if let Ok(mut guard) = self.in_flight.lock() {
                    guard.remove(account_id);
                }
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn prevents_duplicate_concurrent_account_sync() {
        let scheduler = SyncScheduler::new(4);
        let first = scheduler.try_begin_account_sync("acc-1").await.unwrap();
        assert!(first.is_some());

        let duplicate = scheduler.try_begin_account_sync("acc-1").await.unwrap();
        assert!(duplicate.is_none());

        let other = scheduler.try_begin_account_sync("acc-2").await.unwrap();
        assert!(other.is_some());

        drop(first);
        let after_drop = scheduler.try_begin_account_sync("acc-1").await.unwrap();
        assert!(after_drop.is_some());
    }

    #[test]
    fn computes_adaptive_intervals_for_profiles_and_focus() {
        assert_eq!(compute_poll_interval_secs("fast", 5, true, true), 5);
        assert_eq!(compute_poll_interval_secs("fast", 5, false, true), 15);
        assert_eq!(compute_poll_interval_secs("fast", 5, true, false), 45);

        assert_eq!(compute_poll_interval_secs("balanced", 10, true, true), 10);
        assert_eq!(compute_poll_interval_secs("balanced", 10, false, true), 20);
        assert_eq!(compute_poll_interval_secs("balanced", 10, true, false), 60);

        assert_eq!(compute_poll_interval_secs("battery", 30, true, true), 30);
        assert_eq!(compute_poll_interval_secs("battery", 30, false, true), 60);
        assert_eq!(compute_poll_interval_secs("battery", 30, true, false), 120);

        assert_eq!(compute_poll_interval_secs("custom", 8, true, true), 8);
        assert_eq!(compute_poll_interval_secs("custom", 8, false, true), 16);
    }
}
