use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use super::{ip_blocker::IpBlocker, overrides::RateConfig};

#[derive(Debug, Clone, Copy)]
pub enum RateLimitResult {
    Allowed,
    Limited { retry_after_ms: u64 },
    Blocked { retry_after_ms: u64 },
}

#[derive(Clone)]
pub struct TunnelRateLimiter {
    default: RateConfig,
    overrides: Arc<Mutex<HashMap<String, RateConfig>>>,
    buckets: Arc<Mutex<HashMap<(String, String), TokenBucketState>>>,
    ip_blocker: IpBlocker,
}

#[derive(Debug, Clone, Copy)]
struct TokenBucketState {
    tokens: f64,
    last_refill: Instant,
}

impl TunnelRateLimiter {
    pub fn new(default_rps: u32, default_burst: u32) -> Self {
        Self {
            default: RateConfig {
                requests_per_second: default_rps,
                burst: default_burst,
            },
            overrides: Arc::new(Mutex::new(HashMap::new())),
            buckets: Arc::new(Mutex::new(HashMap::new())),
            ip_blocker: IpBlocker::new(10, Duration::from_secs(3600)),
        }
    }

    pub fn with_ip_blocking(
        default_rps: u32,
        default_burst: u32,
        threshold: u32,
        block_duration: Duration,
    ) -> Self {
        Self {
            default: RateConfig {
                requests_per_second: default_rps,
                burst: default_burst,
            },
            overrides: Arc::new(Mutex::new(HashMap::new())),
            buckets: Arc::new(Mutex::new(HashMap::new())),
            ip_blocker: IpBlocker::new(threshold, block_duration),
        }
    }

    pub async fn check(&self, subdomain: &str, client_ip: &str) -> RateLimitResult {
        if self.ip_blocker.is_blocked(client_ip) {
            let retry_after_ms = self
                .ip_blocker
                .block_remaining(client_ip)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            return RateLimitResult::Blocked { retry_after_ms };
        }

        let limit = self.current_limit(subdomain).await;
        let key = (subdomain.to_string(), client_ip.to_string());

        let mut buckets = self.buckets.lock().expect("mutex poisoned");
        let now = Instant::now();

        let state = buckets.entry(key).or_insert(TokenBucketState {
            tokens: limit.burst as f64,
            last_refill: now,
        });

        refill_tokens(state, limit, now);

        if state.tokens >= 1.0 {
            state.tokens -= 1.0;
            RateLimitResult::Allowed
        } else {
            self.ip_blocker.record_violation(client_ip);

            if self.ip_blocker.is_blocked(client_ip) {
                let retry_after_ms = self
                    .ip_blocker
                    .block_remaining(client_ip)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                return RateLimitResult::Blocked { retry_after_ms };
            }

            let retry_after_ms = retry_after(limit.requests_per_second);
            RateLimitResult::Limited { retry_after_ms }
        }
    }

    pub async fn set_override(&self, subdomain: impl Into<String>, rps: u32, burst: u32) {
        self.overrides.lock().expect("mutex poisoned").insert(
            subdomain.into(),
            RateConfig {
                requests_per_second: rps,
                burst,
            },
        );
    }

    pub async fn remove_override(&self, subdomain: &str) {
        self.overrides
            .lock()
            .expect("mutex poisoned")
            .remove(subdomain);
    }

    pub async fn current_limit(&self, subdomain: &str) -> RateConfig {
        self.overrides
            .lock()
            .expect("mutex poisoned")
            .get(subdomain)
            .copied()
            .unwrap_or(self.default)
    }

    pub async fn blocked_ip_count(&self) -> usize {
        self.ip_blocker.blocked_count()
    }
}

fn refill_tokens(state: &mut TokenBucketState, limit: RateConfig, now: Instant) {
    let elapsed = now.duration_since(state.last_refill).as_secs_f64();
    if elapsed <= 0.0 {
        return;
    }

    let refill = elapsed * f64::from(limit.requests_per_second);
    state.tokens = (state.tokens + refill).min(f64::from(limit.burst));
    state.last_refill = now;
}

fn retry_after(rps: u32) -> u64 {
    let secs = 1.0 / f64::from(rps.max(1));
    (secs * 1000.0).ceil() as u64
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{RateLimitResult, TunnelRateLimiter};

    #[tokio::test]
    async fn test_allows_within_quota() {
        let limiter = TunnelRateLimiter::new(10, 20);
        for _ in 0..10 {
            assert!(matches!(
                limiter.check("demo", "127.0.0.1").await,
                RateLimitResult::Allowed
            ));
        }
    }

    #[tokio::test]
    async fn test_rejects_over_burst() {
        let limiter = TunnelRateLimiter::new(10, 2);

        assert!(matches!(
            limiter.check("demo", "127.0.0.1").await,
            RateLimitResult::Allowed
        ));
        assert!(matches!(
            limiter.check("demo", "127.0.0.1").await,
            RateLimitResult::Allowed
        ));
        assert!(matches!(
            limiter.check("demo", "127.0.0.1").await,
            RateLimitResult::Limited { .. }
        ));
    }

    #[tokio::test]
    async fn test_refills_over_time() {
        let limiter = TunnelRateLimiter::new(5, 1);

        assert!(matches!(
            limiter.check("demo", "127.0.0.1").await,
            RateLimitResult::Allowed
        ));
        assert!(matches!(
            limiter.check("demo", "127.0.0.1").await,
            RateLimitResult::Limited { .. }
        ));

        tokio::time::sleep(Duration::from_millis(220)).await;

        assert!(matches!(
            limiter.check("demo", "127.0.0.1").await,
            RateLimitResult::Allowed
        ));
    }

    #[tokio::test]
    async fn test_override_higher_limit() {
        let limiter = TunnelRateLimiter::new(1, 1);
        limiter.set_override("demo", 100, 100).await;

        let mut allowed = 0;
        for _ in 0..20 {
            if matches!(
                limiter.check("demo", "127.0.0.1").await,
                RateLimitResult::Allowed
            ) {
                allowed += 1;
            }
        }

        assert!(allowed >= 10);
    }

    #[tokio::test]
    async fn test_override_removal_fallback() {
        let limiter = TunnelRateLimiter::new(1, 1);
        limiter.set_override("demo", 100, 100).await;
        limiter.remove_override("demo").await;

        let current = limiter.current_limit("demo").await;
        assert_eq!(current.requests_per_second, 1);
        assert_eq!(current.burst, 1);
    }

    #[tokio::test]
    async fn test_ip_block_threshold() {
        let limiter = TunnelRateLimiter::with_ip_blocking(1, 1, 2, Duration::from_secs(30));

        assert!(matches!(
            limiter.check("demo", "10.0.0.1").await,
            RateLimitResult::Allowed
        ));
        let _ = limiter.check("demo", "10.0.0.1").await;
        let result = limiter.check("demo", "10.0.0.1").await;

        assert!(matches!(result, RateLimitResult::Blocked { .. }));
    }

    #[tokio::test]
    async fn test_ip_block_expiry() {
        let limiter = TunnelRateLimiter::with_ip_blocking(10, 1, 1, Duration::from_millis(120));

        assert!(matches!(
            limiter.check("demo", "10.0.0.2").await,
            RateLimitResult::Allowed
        ));
        let _ = limiter.check("demo", "10.0.0.2").await;

        tokio::time::sleep(Duration::from_millis(140)).await;

        let result = limiter.check("demo", "10.0.0.2").await;
        assert!(matches!(result, RateLimitResult::Allowed));
    }
}
