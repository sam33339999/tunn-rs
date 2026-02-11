use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use moka::future::Cache;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedTunnel {
    pub tunnel_id: Uuid,
    pub subdomain: String,
    pub secret_token: String,
    pub local_port: u16,
    pub status: String,
    pub rate_limit_rps: Option<u32>,
    pub rate_limit_burst: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedRateConfig {
    pub requests_per_second: u32,
    pub burst: u32,
}

#[derive(Clone)]
pub struct TunnelCache {
    tunnel_configs: Cache<String, CachedTunnel>,
    fingerprints: Cache<(Uuid, String), bool>,
    rate_overrides: Cache<String, CachedRateConfig>,
    counters: Arc<CacheCounters>,
}

#[derive(Default)]
struct CacheCounters {
    tunnel_hits: AtomicU64,
    tunnel_misses: AtomicU64,
    fingerprint_hits: AtomicU64,
    fingerprint_misses: AtomicU64,
    rate_override_hits: AtomicU64,
    rate_override_misses: AtomicU64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStatsSnapshot {
    pub tunnel_entries: u64,
    pub fingerprint_entries: u64,
    pub rate_override_entries: u64,
    pub total_entries: u64,
    pub tunnel_hits: u64,
    pub tunnel_misses: u64,
    pub fingerprint_hits: u64,
    pub fingerprint_misses: u64,
    pub rate_override_hits: u64,
    pub rate_override_misses: u64,
    pub tunnel_hit_ratio: f64,
    pub fingerprint_hit_ratio: f64,
    pub rate_override_hit_ratio: f64,
    pub total_hit_ratio: f64,
}

impl TunnelCache {
    pub fn new(capacity: u64, ttl_secs: u64) -> Self {
        let ttl = std::time::Duration::from_secs(ttl_secs);

        Self {
            tunnel_configs: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(ttl)
                .build(),
            fingerprints: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(ttl)
                .build(),
            rate_overrides: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(ttl)
                .build(),
            counters: Arc::new(CacheCounters::default()),
        }
    }

    pub async fn get_tunnel(&self, subdomain: &str) -> Option<CachedTunnel> {
        let value = self.tunnel_configs.get(subdomain).await;
        if value.is_some() {
            self.counters.tunnel_hits.fetch_add(1, Ordering::Relaxed);
        } else {
            self.counters.tunnel_misses.fetch_add(1, Ordering::Relaxed);
        }
        value
    }

    pub async fn put_tunnel(&self, tunnel: CachedTunnel) {
        self.tunnel_configs
            .insert(tunnel.subdomain.clone(), tunnel)
            .await;
    }

    pub async fn get_fingerprint(&self, tunnel_id: Uuid, fingerprint: &str) -> Option<bool> {
        let value = self
            .fingerprints
            .get(&(tunnel_id, fingerprint.to_string()))
            .await;
        if value.is_some() {
            self.counters
                .fingerprint_hits
                .fetch_add(1, Ordering::Relaxed);
        } else {
            self.counters
                .fingerprint_misses
                .fetch_add(1, Ordering::Relaxed);
        }
        value
    }

    pub async fn put_fingerprint(&self, tunnel_id: Uuid, fingerprint: String, authorized: bool) {
        self.fingerprints
            .insert((tunnel_id, fingerprint), authorized)
            .await;
    }

    pub async fn get_rate_override(&self, subdomain: &str) -> Option<CachedRateConfig> {
        let value = self.rate_overrides.get(subdomain).await;
        if value.is_some() {
            self.counters
                .rate_override_hits
                .fetch_add(1, Ordering::Relaxed);
        } else {
            self.counters
                .rate_override_misses
                .fetch_add(1, Ordering::Relaxed);
        }
        value
    }

    pub async fn put_rate_override(&self, subdomain: String, rate: CachedRateConfig) {
        self.rate_overrides.insert(subdomain, rate).await;
    }

    pub async fn invalidate_tunnel(&self, subdomain: &str) {
        self.tunnel_configs.invalidate(subdomain).await;
    }

    pub fn invalidate_all(&self) {
        self.tunnel_configs.invalidate_all();
        self.fingerprints.invalidate_all();
        self.rate_overrides.invalidate_all();
    }

    pub fn entry_count(&self) -> u64 {
        self.tunnel_configs.entry_count()
            + self.fingerprints.entry_count()
            + self.rate_overrides.entry_count()
    }

    pub fn hit_ratio(&self) -> f64 {
        self.stats_snapshot().total_hit_ratio
    }

    pub fn stats_snapshot(&self) -> CacheStatsSnapshot {
        let tunnel_entries = self.tunnel_configs.entry_count();
        let fingerprint_entries = self.fingerprints.entry_count();
        let rate_override_entries = self.rate_overrides.entry_count();

        let tunnel_hits = self.counters.tunnel_hits.load(Ordering::Relaxed);
        let tunnel_misses = self.counters.tunnel_misses.load(Ordering::Relaxed);
        let fingerprint_hits = self.counters.fingerprint_hits.load(Ordering::Relaxed);
        let fingerprint_misses = self.counters.fingerprint_misses.load(Ordering::Relaxed);
        let rate_override_hits = self.counters.rate_override_hits.load(Ordering::Relaxed);
        let rate_override_misses = self.counters.rate_override_misses.load(Ordering::Relaxed);

        let tunnel_hit_ratio = hit_ratio(tunnel_hits, tunnel_misses);
        let fingerprint_hit_ratio = hit_ratio(fingerprint_hits, fingerprint_misses);
        let rate_override_hit_ratio = hit_ratio(rate_override_hits, rate_override_misses);

        let total_hits = tunnel_hits + fingerprint_hits + rate_override_hits;
        let total_misses = tunnel_misses + fingerprint_misses + rate_override_misses;
        let total_hit_ratio = hit_ratio(total_hits, total_misses);

        CacheStatsSnapshot {
            tunnel_entries,
            fingerprint_entries,
            rate_override_entries,
            total_entries: tunnel_entries + fingerprint_entries + rate_override_entries,
            tunnel_hits,
            tunnel_misses,
            fingerprint_hits,
            fingerprint_misses,
            rate_override_hits,
            rate_override_misses,
            tunnel_hit_ratio,
            fingerprint_hit_ratio,
            rate_override_hit_ratio,
            total_hit_ratio,
        }
    }
}

fn hit_ratio(hits: u64, misses: u64) -> f64 {
    let total = hits + misses;
    if total == 0 {
        return 0.0;
    }

    hits as f64 / total as f64
}
