use std::time::Duration;

use sqlx::PgPool;

use crate::{
    AppResult, cache::tunnel_cache::TunnelCache, config::AppConfig, db::queries::DbQueries,
    tunnel::registry::TunnelRegistry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupReason {
    IdleTimeout,
    MaxLifetime,
}

pub async fn cleanup_loop(
    registry: TunnelRegistry,
    cache: TunnelCache,
    db_pool: PgPool,
    config: AppConfig,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(config.cleanup_interval_secs));

    loop {
        interval.tick().await;

        if let Err(error) = cleanup_once(&registry, &cache, &db_pool, &config).await {
            tracing::error!(error = %error, "tunnel cleanup iteration failed");
        }
    }
}

pub async fn cleanup_once(
    registry: &TunnelRegistry,
    cache: &TunnelCache,
    db_pool: &PgPool,
    config: &AppConfig,
) -> AppResult<Vec<(String, CleanupReason)>> {
    let now_epoch_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
    let idle_timeout = Duration::from_secs(config.default_idle_timeout_secs);
    let max_lifetime = Duration::from_secs(config.default_max_lifetime_secs);

    let tunnels = registry.list_all().await;
    let mut to_remove = Vec::new();

    for tunnel in tunnels {
        let created_elapsed = tunnel.created_at.elapsed();

        let last_activity_ms = tunnel
            .last_activity
            .load(std::sync::atomic::Ordering::Relaxed);
        let idle_elapsed = if last_activity_ms == 0 || now_epoch_ms < last_activity_ms {
            created_elapsed
        } else {
            Duration::from_millis(now_epoch_ms - last_activity_ms)
        };

        if let Some(reason) =
            should_cleanup(created_elapsed, idle_elapsed, idle_timeout, max_lifetime)
        {
            to_remove.push((tunnel.subdomain.clone(), reason));
        }
    }

    if to_remove.is_empty() {
        return Ok(Vec::new());
    }

    let queries = DbQueries::new(db_pool.clone());

    for (subdomain, reason) in &to_remove {
        if let Some(tunnel) = registry.remove(subdomain).await {
            tunnel
                .shutdown
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
        cache.invalidate_tunnel(subdomain).await;
        if let Some(tunnel) = queries.find_tunnel_by_subdomain(subdomain).await? {
            let _ = queries.delete_tunnel(tunnel.id).await?;
        }

        tracing::info!(
            subdomain = subdomain,
            reason = ?reason,
            "tunnel removed by cleaner"
        );
    }

    Ok(to_remove)
}

fn should_cleanup(
    created_elapsed: Duration,
    idle_elapsed: Duration,
    idle_timeout: Duration,
    max_lifetime: Duration,
) -> Option<CleanupReason> {
    if idle_elapsed > idle_timeout {
        return Some(CleanupReason::IdleTimeout);
    }

    if created_elapsed > max_lifetime {
        return Some(CleanupReason::MaxLifetime);
    }

    None
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{CleanupReason, should_cleanup};

    #[test]
    fn test_cleanup_idle_tunnel() {
        let reason = should_cleanup(
            Duration::from_secs(10),
            Duration::from_secs(100),
            Duration::from_secs(60),
            Duration::from_secs(3600),
        );
        assert_eq!(reason, Some(CleanupReason::IdleTimeout));
    }

    #[test]
    fn test_cleanup_expired_tunnel() {
        let reason = should_cleanup(
            Duration::from_secs(4000),
            Duration::from_secs(10),
            Duration::from_secs(60),
            Duration::from_secs(3600),
        );
        assert_eq!(reason, Some(CleanupReason::MaxLifetime));
    }

    #[test]
    fn test_cleanup_active_tunnel_kept() {
        let reason = should_cleanup(
            Duration::from_secs(30),
            Duration::from_secs(20),
            Duration::from_secs(60),
            Duration::from_secs(3600),
        );
        assert_eq!(reason, None);
    }
}
