use axum::{
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};

use crate::{AppResult, state::AppState};

pub async fn prometheus(State(state): State<AppState>) -> Response {
    match render_metrics(state).await {
        Ok(body) => (
            [(
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            )],
            body,
        )
            .into_response(),
        Err(error) => error.into_response(),
    }
}

async fn render_metrics(state: AppState) -> AppResult<String> {
    let active_tunnels = state.registry.count().await as i64;
    let blocked_ips = state.rate_limiter.blocked_ip_count().await as i64;
    let cache_stats = state.cache.stats_snapshot();

    state.metrics.set_tunnel_active_count(active_tunnels);
    state.metrics.set_ip_blocks_active_count(blocked_ips);
    state.metrics.set_cache_stats(&cache_stats);

    state.metrics.render()
}
