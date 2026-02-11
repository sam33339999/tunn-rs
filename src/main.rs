use std::sync::Arc;
use std::time::Duration;

use tunn_rs::{
    AppResult,
    cache::tunnel_cache::TunnelCache,
    config::AppConfig,
    db::{create_pool, run_migrations},
    logging::init_tracing,
    ratelimit::token_bucket::TunnelRateLimiter,
    ssh::server::run_ssh_server,
    state::AppState,
    tunnel::cleaner::cleanup_loop,
    tunnel::registry::TunnelRegistry,
    web::routes::create_router,
};

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("startup failed: {error}");
        std::process::exit(1);
    }
}

async fn run() -> AppResult<()> {
    let config = Arc::new(AppConfig::from_env()?);
    init_tracing();

    let db_pool = create_pool(&config.database_url).await?;
    run_migrations(&db_pool).await?;

    let state = AppState {
        db_pool,
        cache: TunnelCache::new(config.cache_size, config.cache_ttl_secs),
        registry: TunnelRegistry::new(config.max_tunnels_global),
        rate_limiter: TunnelRateLimiter::with_ip_blocking(
            config.default_rate_limit_rps,
            config.default_rate_limit_burst,
            config.ip_block_threshold,
            Duration::from_secs(config.ip_block_duration_secs),
        ),
        config: config.clone(),
    };

    let cleaner_registry = state.registry.clone();
    let cleaner_cache = state.cache.clone();
    let cleaner_pool = state.db_pool.clone();
    let cleaner_config = (*config).clone();
    tokio::spawn(async move {
        cleanup_loop(
            cleaner_registry,
            cleaner_cache,
            cleaner_pool,
            cleaner_config,
        )
        .await;
    });

    let ssh_state = Arc::new(state.clone());
    let ssh_config = config.clone();
    tokio::spawn(async move {
        if let Err(err) = run_ssh_server(ssh_state, ssh_config).await {
            tracing::error!(error = %err, "ssh server stopped");
        }
    });

    let app = create_router(state);
    let bind_addr = format!("0.0.0.0:{}", config.web_port);
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .map_err(|err| anyhow::anyhow!("failed to bind {bind_addr}: {err}"))?;

    tracing::info!(
        web_port = config.web_port,
        ssh_port = config.ssh_port,
        "tunn-rs bootstrap complete"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|err| anyhow::anyhow!("http server failed: {err}"))?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut stream) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            let _ = stream.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
