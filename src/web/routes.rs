use axum::{
    Router, middleware,
    routing::{any, delete, get, post},
};
use tower::limit::GlobalConcurrencyLimitLayer;

use crate::{
    state::AppState,
    web::{handlers, middleware as app_middleware},
};

pub fn create_router(state: AppState) -> Router {
    let public_routes = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/metrics", get(handlers::metrics::prometheus))
        .route("/", get(handlers::playground::root))
        .route("/app", get(handlers::app::page))
        .route("/app.css", get(handlers::app::css))
        .route("/app.js", get(handlers::app::js))
        .route("/playground", get(handlers::playground::page))
        .route("/playground.css", get(handlers::playground::css))
        .route("/playground.js", get(handlers::playground::js))
        .route("/auth/register", post(handlers::auth::register))
        .route("/auth/login", post(handlers::auth::login));

    let protected_routes = Router::new()
        .route(
            "/tunnels",
            get(handlers::tunnels::list).post(handlers::tunnels::create),
        )
        .route(
            "/tunnels/:subdomain",
            get(handlers::tunnels::get_detail)
                .patch(handlers::tunnels::update)
                .delete(handlers::tunnels::delete),
        )
        .route(
            "/tunnels/:subdomain/rotate-token",
            post(handlers::tunnels::rotate_token),
        )
        .route("/tunnels/:subdomain/keys", post(handlers::keys::add))
        .route(
            "/tunnels/:subdomain/keys/:key_id",
            delete(handlers::keys::remove),
        )
        .route(
            "/tunnels/:subdomain/stats",
            get(handlers::stats::tunnel_stats),
        )
        .route(
            "/tunnels/:subdomain/stats/history",
            get(handlers::stats::tunnel_stats_history),
        )
        .route("/stats/server", get(handlers::stats::server_stats))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            app_middleware::rate_limit::global_api_rate_limit,
        ))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            app_middleware::auth::require_auth,
        ));

    let mut router = Router::new()
        .merge(public_routes)
        .merge(protected_routes)
        .fallback(any(handlers::proxy::proxy_tunnel_request))
        .with_state(state.clone());

    if state.config.http_concurrency_limit > 0 {
        router = router.layer(GlobalConcurrencyLimitLayer::new(
            state.config.http_concurrency_limit as usize,
        ));
    }

    let router = router.layer(middleware::from_fn_with_state(
        state.clone(),
        app_middleware::metrics::collect_http_metrics,
    ));

    let router = app_middleware::security::maybe_apply_security_headers(
        router,
        state.config.enable_security_headers,
    );

    app_middleware::phishing::maybe_apply_phishing_interstitial(
        router,
        state.clone(),
        state.config.enable_phishing_interstitial,
    )
}
