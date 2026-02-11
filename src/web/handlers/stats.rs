use std::sync::atomic::Ordering;

use axum::{
    Json,
    extract::{Extension, Path, Query, State},
    http::HeaderMap,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Deserialize)]
pub struct TunnelStatsHistoryQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TunnelStatsHistoryResponse {
    pub subdomain: String,
    pub period: HistoryPeriod,
    pub daily: Vec<DailyTrafficPoint>,
}

#[derive(Debug, Serialize)]
pub struct HistoryPeriod {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
pub struct DailyTrafficPoint {
    pub date: NaiveDate,
    pub request_count: i64,
    pub bytes_transferred: i64,
    pub error_count: i64,
    pub websocket_upgrades: i64,
    pub unique_ips: u64,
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
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub tunnel_cache_entries: u64,
    pub tunnel_cache_hits: u64,
    pub tunnel_cache_misses: u64,
    pub fingerprint_cache_entries: u64,
    pub fingerprint_cache_hits: u64,
    pub fingerprint_cache_misses: u64,
    pub rate_override_cache_entries: u64,
    pub rate_override_cache_hits: u64,
    pub rate_override_cache_misses: u64,
    pub tunnel_cache_hit_ratio: f64,
    pub fingerprint_cache_hit_ratio: f64,
    pub rate_override_cache_hit_ratio: f64,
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

pub async fn tunnel_stats_history(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path(subdomain): Path<String>,
    Query(query): Query<TunnelStatsHistoryQuery>,
) -> AppResult<Json<TunnelStatsHistoryResponse>> {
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

    let today = Utc::now().date_naive();
    let end = parse_query_date("to", query.to.as_deref(), today)?;
    let default_start = end - Duration::days(7);
    let start = parse_query_date("from", query.from.as_deref(), default_start)?;

    if start > end {
        return Err(AppError::Validation(
            "'from' date must be earlier than or equal to 'to' date".into(),
        ));
    }

    let stats = queries
        .get_stats_by_date_range(tunnel.id, start, end)
        .await?;
    let daily = stats
        .into_iter()
        .map(|row| DailyTrafficPoint {
            date: row.date,
            request_count: row.request_count,
            bytes_transferred: row.bytes_transferred,
            error_count: row.error_count,
            websocket_upgrades: row.websocket_upgrades,
            unique_ips: count_unique_ips(&row.unique_ips),
        })
        .collect();

    Ok(Json(TunnelStatsHistoryResponse {
        subdomain,
        period: HistoryPeriod {
            from: start.format("%Y-%m-%d").to_string(),
            to: end.format("%Y-%m-%d").to_string(),
        },
        daily,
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
    let cache = state.cache.stats_snapshot();

    Ok(Json(ServerStatsResponse {
        server: ServerRuntimeStats {
            active_tunnels,
            max_tunnels: state.config.max_tunnels_global,
            cache_entries: cache.total_entries,
            cache_hit_ratio: cache.total_hit_ratio,
            cache_hits: cache.tunnel_hits + cache.fingerprint_hits + cache.rate_override_hits,
            cache_misses: cache.tunnel_misses
                + cache.fingerprint_misses
                + cache.rate_override_misses,
            tunnel_cache_entries: cache.tunnel_entries,
            tunnel_cache_hits: cache.tunnel_hits,
            tunnel_cache_misses: cache.tunnel_misses,
            fingerprint_cache_entries: cache.fingerprint_entries,
            fingerprint_cache_hits: cache.fingerprint_hits,
            fingerprint_cache_misses: cache.fingerprint_misses,
            rate_override_cache_entries: cache.rate_override_entries,
            rate_override_cache_hits: cache.rate_override_hits,
            rate_override_cache_misses: cache.rate_override_misses,
            tunnel_cache_hit_ratio: cache.tunnel_hit_ratio,
            fingerprint_cache_hit_ratio: cache.fingerprint_hit_ratio,
            rate_override_cache_hit_ratio: cache.rate_override_hit_ratio,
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

fn parse_query_date(
    field_name: &str,
    value: Option<&str>,
    default: NaiveDate,
) -> AppResult<NaiveDate> {
    let Some(value) = value else {
        return Ok(default);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(default);
    }

    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        return Ok(date);
    }

    if let Ok(date_time) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(date_time.date_naive());
    }

    Err(AppError::Validation(format!(
        "'{field_name}' must be ISO date (YYYY-MM-DD) or RFC3339 datetime"
    )))
}

fn count_unique_ips(value: &serde_json::Value) -> u64 {
    match value {
        serde_json::Value::Array(items) => {
            use std::collections::HashSet;

            let mut set = HashSet::new();
            for item in items {
                if let Some(ip) = item.as_str() {
                    set.insert(ip.to_string());
                }
            }
            set.len() as u64
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{count_unique_ips, parse_query_date};
    use chrono::NaiveDate;

    #[test]
    fn test_parse_query_date_accepts_date_and_rfc3339() {
        let fallback = NaiveDate::from_ymd_opt(2026, 2, 11).expect("valid date");
        let d1 = parse_query_date("from", Some("2026-02-03"), fallback).expect("date parse");
        let d2 = parse_query_date("from", Some("2026-02-03T18:30:00Z"), fallback)
            .expect("rfc3339 parse");
        assert_eq!(d1, NaiveDate::from_ymd_opt(2026, 2, 3).expect("valid date"));
        assert_eq!(d2, NaiveDate::from_ymd_opt(2026, 2, 3).expect("valid date"));
    }

    #[test]
    fn test_parse_query_date_uses_default_on_empty() {
        let fallback = NaiveDate::from_ymd_opt(2026, 2, 11).expect("valid date");
        let value = parse_query_date("to", Some(""), fallback).expect("fallback");
        assert_eq!(value, fallback);
    }

    #[test]
    fn test_count_unique_ips() {
        let json = serde_json::json!(["127.0.0.1", "127.0.0.1", "10.0.0.5"]);
        assert_eq!(count_unique_ips(&json), 2);
    }
}
