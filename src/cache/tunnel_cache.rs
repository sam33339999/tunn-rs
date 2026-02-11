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
        }
    }

    pub async fn get_tunnel(&self, subdomain: &str) -> Option<CachedTunnel> {
        self.tunnel_configs.get(subdomain).await
    }

    pub async fn put_tunnel(&self, tunnel: CachedTunnel) {
        self.tunnel_configs
            .insert(tunnel.subdomain.clone(), tunnel)
            .await;
    }

    pub async fn get_fingerprint(&self, tunnel_id: Uuid, fingerprint: &str) -> Option<bool> {
        self.fingerprints
            .get(&(tunnel_id, fingerprint.to_string()))
            .await
    }

    pub async fn put_fingerprint(&self, tunnel_id: Uuid, fingerprint: String, authorized: bool) {
        self.fingerprints
            .insert((tunnel_id, fingerprint), authorized)
            .await;
    }

    pub async fn get_rate_override(&self, subdomain: &str) -> Option<CachedRateConfig> {
        self.rate_overrides.get(subdomain).await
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
        // Moka does not expose a stable hit/miss API for our use case yet.
        0.0
    }
}
