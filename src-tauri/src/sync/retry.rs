use rand::Rng;
use std::time::Duration;

/// Computes bounded exponential backoff with jitter for resilient Gmail API retries.
pub fn compute_backoff(attempt: u32) -> Duration {
    let exp = 2u64.saturating_pow(attempt.min(10));
    let base_secs = exp.min(900); // Cap at 15 minutes
    let jitter_ms: u64 = rand::thread_rng().gen_range(0..1000);
    Duration::from_secs(base_secs) + Duration::from_millis(jitter_ms)
}
