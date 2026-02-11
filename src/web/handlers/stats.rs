use std::sync::atomic::Ordering;

use axum::{
    Json,
    extract::{Extension, Path, State},
    http::HeaderMap,
};
use serde::Serialize;
use sqlx::Row;

use crate::{
    AppError, AppResult,
    db::queries::DbQueries,
    state::AppState,
    web::{
        handlers::rate_limits::enforce_subdomain_rate_limit, middleware::auth::AuthenticatedUser,
    },
};

#[derive(Debug, Serialize)]
pub struct TunnelStatsResponse {
    pub subdomain: String,
    pub realtime: RealtimeStats,
    pub totals: TotalStats,
    pub rate_limit: TunnelRateLimitStats,
}

#[derive(Debug, Serialize)]
pub struct RealtimeStats {
    pub active_connections: u32,
    pub requests_per_second: f64,
    pub bytes_in_per_second: u64,
    pub bytes_out_per_second: u64,
    pub uptime_seconds: u64,
    pub websocket_connections: u64,
}

#[derive(Debug, Serialize)]
pub struct TotalStats {
    pub total_requests: u64,
    pub total_bytes_in: u64,
    pub total_bytes_out: u64,
    pub error_count: u64,
    pub websocket_upgrades: u64,
}

#[derive(Debug, Serialize)]
pub struct TunnelRateLimitStats {
    pub requests_per_second: u32,
    pub burst: u32,
    pub tokens_remaining: Option<u32>,
    pub is_override: bool,
}

#[derive(Debug, Serialize)]
pub struct ServerStatsResponse {
    pub server: ServerRuntimeStats,
    pub rate_limits: ServerRateLimitStats,
    pub tunnels_by_status: TunnelStatusCounts,
}

#[derive(Debug, Serialize)]
pub struct ServerRuntimeStats {
    pub active_tunnels: usize,
    pub max_tunnels: u32,
    pub cache_entries: u64,
    pub cache_hit_ratio: f64,
}

#[derive(Debug, Serialize)]
pub struct ServerRateLimitStats {
    pub blocked_ips: i64,
    pub default_requests_per_second: u32,
    pub default_burst: u32,
}

#[derive(Debug, Serialize)]
pub struct TunnelStatusCounts {
    pub active: i64,
    pub paused: i64,
    pub deleted: i64,
}

pub async fn tunnel_stats(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path(subdomain): Path<String>,
) -> AppResult<Json<TunnelStatsResponse>> {
    enforce_subdomain_rate_limit(&state, &subdomain, &headers).await?;

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_tunnel_by_subdomain(&subdomain)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    if tunnel.owner_id != auth_user.user_id {
        return Err(AppError::PermissionDenied);
    }

    if tunnel.status == "deleted" {
        return Err(AppError::TunnelNotFound);
    }

    let runtime_tunnel = state.registry.get(&subdomain).await;

    let (realtime, totals) = if let Some(runtime_tunnel) = runtime_tunnel {
        let uptime_seconds = runtime_tunnel.created_at.elapsed().as_secs();
        let total_requests = runtime_tunnel.stats.total_requests.load(Ordering::Relaxed);
        let total_bytes_in = runtime_tunnel.stats.total_bytes_in.load(Ordering::Relaxed);
        let total_bytes_out = runtime_tunnel.stats.total_bytes_out.load(Ordering::Relaxed);
        let error_count = runtime_tunnel.stats.error_count.load(Ordering::Relaxed);
        let websocket_upgrades = runtime_tunnel
            .stats
            .websocket_upgrades
            .load(Ordering::Relaxed);
        let active_connections = runtime_tunnel
            .stats
            .active_connections
            .load(Ordering::Relaxed);

        let uptime = uptime_seconds.max(1);

        (
            RealtimeStats {
                active_connections,
                requests_per_second: total_requests as f64 / uptime as f64,
                bytes_in_per_second: total_bytes_in / uptime,
                bytes_out_per_second: total_bytes_out / uptime,
                uptime_seconds,
                websocket_connections: websocket_upgrades,
            },
            TotalStats {
                total_requests,
                total_bytes_in,
                total_bytes_out,
                error_count,
                websocket_upgrades,
            },
        )
    } else {
        (
            RealtimeStats {
                active_connections: 0,
                requests_per_second: 0.0,
                bytes_in_per_second: 0,
                bytes_out_per_second: 0,
                uptime_seconds: 0,
                websocket_connections: 0,
            },
            TotalStats {
                total_requests: 0,
                total_bytes_in: 0,
                total_bytes_out: 0,
                error_count: 0,
                websocket_upgrades: 0,
            },
        )
    };

    let rate_limit = state.rate_limiter.current_limit(&subdomain).await;
    let rate_limit = TunnelRateLimitStats {
        requests_per_second: rate_limit.requests_per_second,
        burst: rate_limit.burst,
        tokens_remaining: None,
        is_override: tunnel.rate_limit_rps.is_some() || tunnel.rate_limit_burst.is_some(),
    };

    Ok(Json(TunnelStatsResponse {
        subdomain,
        realtime,
        totals,
        rate_limit,
    }))
}

pub async fn server_stats(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthenticatedUser>,
) -> AppResult<Json<ServerStatsResponse>> {
    let active_tunnels = state.registry.count().await;

    let counts_row = sqlx::query(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE status = 'active') AS active,
            COUNT(*) FILTER (WHERE status = 'paused') AS paused,
            COUNT(*) FILTER (WHERE status = 'deleted') AS deleted
        FROM tunnels
        "#,
    )
    .fetch_one(&state.db_pool)
    .await?;

    let default_limit = state.rate_limiter.current_limit("__default__").await;
    let blocked_ips = state.rate_limiter.blocked_ip_count().await as i64;

    Ok(Json(ServerStatsResponse {
        server: ServerRuntimeStats {
            active_tunnels,
            max_tunnels: state.config.max_tunnels_global,
            cache_entries: state.cache.entry_count(),
            cache_hit_ratio: state.cache.hit_ratio(),
        },
        rate_limits: ServerRateLimitStats {
            blocked_ips,
            default_requests_per_second: default_limit.requests_per_second,
            default_burst: default_limit.burst,
        },
        tunnels_by_status: TunnelStatusCounts {
            active: counts_row.try_get::<i64, _>("active")?,
            paused: counts_row.try_get::<i64, _>("paused")?,
            deleted: counts_row.try_get::<i64, _>("deleted")?,
        },
    }))
}
