use std::sync::Arc;
use std::time::Duration;

use once_cell::sync::OnceCell;
use prometheus::{
    Encoder, Gauge, HistogramOpts, HistogramVec, IntCounterVec, IntGauge, Opts, Registry,
    TextEncoder,
};

use crate::{AppError, AppResult, cache::tunnel_cache::CacheStatsSnapshot};

static GLOBAL_METRICS: OnceCell<Arc<AppMetrics>> = OnceCell::new();

#[derive(Clone)]
pub struct AppMetrics {
    registry: Registry,
    http_request_duration_seconds: HistogramVec,
    http_requests_total: IntCounterVec,
    http_requests_in_flight: IntGauge,
    tunnel_active_count: IntGauge,
    cache_hit_ratio: Gauge,
    cache_entries: IntGauge,
    cache_tunnel_entries: IntGauge,
    cache_fingerprint_entries: IntGauge,
    cache_rate_override_entries: IntGauge,
    cache_tunnel_hits: IntGauge,
    cache_tunnel_misses: IntGauge,
    cache_fingerprint_hits: IntGauge,
    cache_fingerprint_misses: IntGauge,
    cache_rate_override_hits: IntGauge,
    cache_rate_override_misses: IntGauge,
    cache_tunnel_hit_ratio: Gauge,
    cache_fingerprint_hit_ratio: Gauge,
    cache_rate_override_hit_ratio: Gauge,
    ip_blocks_active_count: IntGauge,
    ratelimit_allowed_total: IntCounterVec,
    ratelimit_rejected_total: IntCounterVec,
    ssh_auth_failures_total: IntCounterVec,
    db_query_duration_seconds: HistogramVec,
}

impl AppMetrics {
    pub fn new() -> AppResult<Self> {
        let registry = Registry::new();

        let http_request_duration_seconds = HistogramVec::new(
            HistogramOpts::new(
                "http_request_duration_seconds",
                "HTTP request duration in seconds",
            ),
            &["method", "endpoint", "status"],
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create histogram failed: {err}")))?;

        let http_requests_total = IntCounterVec::new(
            Opts::new("http_requests_total", "Total HTTP requests"),
            &["method", "endpoint", "status"],
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create counter failed: {err}")))?;

        let http_requests_in_flight =
            IntGauge::new("http_requests_in_flight", "In-flight HTTP requests")
                .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;

        let tunnel_active_count = IntGauge::new("tunnel_active_count", "Number of active tunnels")
            .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;

        let cache_hit_ratio = Gauge::new("cache_hit_ratio", "Current cache hit ratio")
            .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;

        let cache_entries = IntGauge::new("cache_entries", "Current cache entry count")
            .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;

        let cache_tunnel_entries = IntGauge::new(
            "cache_tunnel_entries",
            "Current tunnel config cache entry count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_fingerprint_entries = IntGauge::new(
            "cache_fingerprint_entries",
            "Current fingerprint cache entry count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_rate_override_entries = IntGauge::new(
            "cache_rate_override_entries",
            "Current rate override cache entry count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_tunnel_hits = IntGauge::new(
            "cache_tunnel_hits",
            "Cumulative tunnel config cache hit count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_tunnel_misses = IntGauge::new(
            "cache_tunnel_misses",
            "Cumulative tunnel config cache miss count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_fingerprint_hits = IntGauge::new(
            "cache_fingerprint_hits",
            "Cumulative fingerprint cache hit count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_fingerprint_misses = IntGauge::new(
            "cache_fingerprint_misses",
            "Cumulative fingerprint cache miss count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_rate_override_hits = IntGauge::new(
            "cache_rate_override_hits",
            "Cumulative rate override cache hit count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_rate_override_misses = IntGauge::new(
            "cache_rate_override_misses",
            "Cumulative rate override cache miss count",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;

        let cache_tunnel_hit_ratio =
            Gauge::new("cache_tunnel_hit_ratio", "Tunnel config cache hit ratio")
                .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_fingerprint_hit_ratio =
            Gauge::new("cache_fingerprint_hit_ratio", "Fingerprint cache hit ratio")
                .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;
        let cache_rate_override_hit_ratio = Gauge::new(
            "cache_rate_override_hit_ratio",
            "Rate override cache hit ratio",
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;

        let ip_blocks_active_count =
            IntGauge::new("ip_blocks_active_count", "Number of actively blocked IPs")
                .map_err(|err| AppError::Internal(anyhow::anyhow!("create gauge failed: {err}")))?;

        let ratelimit_allowed_total = IntCounterVec::new(
            Opts::new(
                "ratelimit_allowed_total",
                "Total requests allowed by rate limiting",
            ),
            &["subdomain"],
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create counter failed: {err}")))?;

        let ratelimit_rejected_total = IntCounterVec::new(
            Opts::new(
                "ratelimit_rejected_total",
                "Total requests rejected by rate limiting",
            ),
            &["subdomain"],
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create counter failed: {err}")))?;

        let ssh_auth_failures_total = IntCounterVec::new(
            Opts::new(
                "ssh_auth_failures_total",
                "Total SSH authentication failures by reason",
            ),
            &["reason"],
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create counter failed: {err}")))?;

        let db_query_duration_seconds = HistogramVec::new(
            HistogramOpts::new(
                "db_query_duration_seconds",
                "Database query duration in seconds",
            ),
            &["query", "status"],
        )
        .map_err(|err| AppError::Internal(anyhow::anyhow!("create histogram failed: {err}")))?;

        register_collector(&registry, http_request_duration_seconds.clone())?;
        register_collector(&registry, http_requests_total.clone())?;
        register_collector(&registry, http_requests_in_flight.clone())?;
        register_collector(&registry, tunnel_active_count.clone())?;
        register_collector(&registry, cache_hit_ratio.clone())?;
        register_collector(&registry, cache_entries.clone())?;
        register_collector(&registry, cache_tunnel_entries.clone())?;
        register_collector(&registry, cache_fingerprint_entries.clone())?;
        register_collector(&registry, cache_rate_override_entries.clone())?;
        register_collector(&registry, cache_tunnel_hits.clone())?;
        register_collector(&registry, cache_tunnel_misses.clone())?;
        register_collector(&registry, cache_fingerprint_hits.clone())?;
        register_collector(&registry, cache_fingerprint_misses.clone())?;
        register_collector(&registry, cache_rate_override_hits.clone())?;
        register_collector(&registry, cache_rate_override_misses.clone())?;
        register_collector(&registry, cache_tunnel_hit_ratio.clone())?;
        register_collector(&registry, cache_fingerprint_hit_ratio.clone())?;
        register_collector(&registry, cache_rate_override_hit_ratio.clone())?;
        register_collector(&registry, ip_blocks_active_count.clone())?;
        register_collector(&registry, ratelimit_allowed_total.clone())?;
        register_collector(&registry, ratelimit_rejected_total.clone())?;
        register_collector(&registry, ssh_auth_failures_total.clone())?;
        register_collector(&registry, db_query_duration_seconds.clone())?;

        Ok(Self {
            registry,
            http_request_duration_seconds,
            http_requests_total,
            http_requests_in_flight,
            tunnel_active_count,
            cache_hit_ratio,
            cache_entries,
            cache_tunnel_entries,
            cache_fingerprint_entries,
            cache_rate_override_entries,
            cache_tunnel_hits,
            cache_tunnel_misses,
            cache_fingerprint_hits,
            cache_fingerprint_misses,
            cache_rate_override_hits,
            cache_rate_override_misses,
            cache_tunnel_hit_ratio,
            cache_fingerprint_hit_ratio,
            cache_rate_override_hit_ratio,
            ip_blocks_active_count,
            ratelimit_allowed_total,
            ratelimit_rejected_total,
            ssh_auth_failures_total,
            db_query_duration_seconds,
        })
    }

    pub fn inc_http_in_flight(&self) {
        self.http_requests_in_flight.inc();
    }

    pub fn dec_http_in_flight(&self) {
        self.http_requests_in_flight.dec();
    }

    pub fn observe_http(&self, method: &str, endpoint: &str, status: u16, duration: Duration) {
        let status = status.to_string();
        let endpoint = normalize_endpoint(endpoint);

        self.http_requests_total
            .with_label_values(&[method, &endpoint, &status])
            .inc();
        self.http_request_duration_seconds
            .with_label_values(&[method, &endpoint, &status])
            .observe(duration.as_secs_f64());
    }

    pub fn inc_ratelimit_allowed(&self, subdomain: &str) {
        self.ratelimit_allowed_total
            .with_label_values(&[normalize_subdomain(subdomain)])
            .inc();
    }

    pub fn inc_ratelimit_rejected(&self, subdomain: &str) {
        self.ratelimit_rejected_total
            .with_label_values(&[normalize_subdomain(subdomain)])
            .inc();
    }

    pub fn set_tunnel_active_count(&self, count: i64) {
        self.tunnel_active_count.set(count);
    }

    pub fn set_cache_hit_ratio(&self, ratio: f64) {
        self.cache_hit_ratio.set(ratio);
    }

    pub fn set_cache_entries(&self, entries: i64) {
        self.cache_entries.set(entries);
    }

    pub fn set_cache_stats(&self, stats: &CacheStatsSnapshot) {
        self.cache_entries.set(stats.total_entries as i64);
        self.cache_hit_ratio.set(stats.total_hit_ratio);

        self.cache_tunnel_entries.set(stats.tunnel_entries as i64);
        self.cache_fingerprint_entries
            .set(stats.fingerprint_entries as i64);
        self.cache_rate_override_entries
            .set(stats.rate_override_entries as i64);
        self.cache_tunnel_hits.set(stats.tunnel_hits as i64);
        self.cache_tunnel_misses.set(stats.tunnel_misses as i64);
        self.cache_fingerprint_hits
            .set(stats.fingerprint_hits as i64);
        self.cache_fingerprint_misses
            .set(stats.fingerprint_misses as i64);
        self.cache_rate_override_hits
            .set(stats.rate_override_hits as i64);
        self.cache_rate_override_misses
            .set(stats.rate_override_misses as i64);

        self.cache_tunnel_hit_ratio.set(stats.tunnel_hit_ratio);
        self.cache_fingerprint_hit_ratio
            .set(stats.fingerprint_hit_ratio);
        self.cache_rate_override_hit_ratio
            .set(stats.rate_override_hit_ratio);
    }

    pub fn set_ip_blocks_active_count(&self, count: i64) {
        self.ip_blocks_active_count.set(count);
    }

    pub fn inc_ssh_auth_failure(&self, reason: &str) {
        self.ssh_auth_failures_total
            .with_label_values(&[normalize_reason(reason)])
            .inc();
    }

    pub fn observe_db_query(&self, query_name: &str, success: bool, duration: Duration) {
        let status = if success { "ok" } else { "error" };
        self.db_query_duration_seconds
            .with_label_values(&[query_name, status])
            .observe(duration.as_secs_f64());
    }

    pub fn render(&self) -> AppResult<String> {
        let metric_families = self.registry.gather();
        let mut body = Vec::new();
        TextEncoder::new()
            .encode(&metric_families, &mut body)
            .map_err(|err| AppError::Internal(anyhow::anyhow!("metrics encode failed: {err}")))?;

        String::from_utf8(body)
            .map_err(|err| AppError::Internal(anyhow::anyhow!("metrics output is not utf8: {err}")))
    }
}

pub fn install_global(metrics: Arc<AppMetrics>) {
    let _ = GLOBAL_METRICS.set(metrics);
}

pub fn global() -> Option<&'static Arc<AppMetrics>> {
    GLOBAL_METRICS.get()
}

fn register_collector<C>(registry: &Registry, collector: C) -> AppResult<()>
where
    C: prometheus::core::Collector + Clone + Send + Sync + 'static,
{
    registry
        .register(Box::new(collector))
        .map_err(|err| AppError::Internal(anyhow::anyhow!("metrics register failed: {err}")))?;
    Ok(())
}

fn normalize_endpoint(endpoint: &str) -> String {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() {
        "/".to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_subdomain(subdomain: &str) -> &str {
    let trimmed = subdomain.trim();
    if trimmed.is_empty() {
        "unknown"
    } else {
        trimmed
    }
}

fn normalize_reason(reason: &str) -> &str {
    let trimmed = reason.trim();
    if trimmed.is_empty() {
        "unknown"
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::AppMetrics;

    #[test]
    fn test_render_contains_expected_metric_names() {
        let metrics = AppMetrics::new().expect("metrics");
        metrics.observe_http("GET", "/health", 200, Duration::from_millis(20));
        metrics.inc_ratelimit_allowed("demo");
        metrics.inc_ratelimit_rejected("demo");
        metrics.inc_ssh_auth_failure("token_mismatch");
        metrics.observe_db_query("find_tunnel_by_subdomain", true, Duration::from_millis(2));
        metrics.set_tunnel_active_count(3);
        metrics.set_cache_entries(42);
        metrics.set_cache_hit_ratio(0.91);
        metrics.set_ip_blocks_active_count(1);

        let output = metrics.render().expect("render");
        assert!(output.contains("http_request_duration_seconds"));
        assert!(output.contains("http_requests_total"));
        assert!(output.contains("ratelimit_allowed_total"));
        assert!(output.contains("ratelimit_rejected_total"));
        assert!(output.contains("ssh_auth_failures_total"));
        assert!(output.contains("db_query_duration_seconds"));
        assert!(output.contains("tunnel_active_count"));
        assert!(output.contains("cache_hit_ratio"));
        assert!(output.contains("cache_tunnel_hits"));
    }
}
