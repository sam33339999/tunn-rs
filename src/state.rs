use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    cache::tunnel_cache::TunnelCache, config::AppConfig, metrics::AppMetrics,
    ratelimit::token_bucket::TunnelRateLimiter, tunnel::registry::TunnelRegistry,
};

#[derive(Clone)]
pub struct AppState {
    pub db_pool: PgPool,
    pub cache: TunnelCache,
    pub registry: TunnelRegistry,
    pub rate_limiter: TunnelRateLimiter,
    pub metrics: Arc<AppMetrics>,
    pub config: Arc<AppConfig>,
}
