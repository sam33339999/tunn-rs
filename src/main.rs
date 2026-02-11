use std::sync::Arc;
use std::time::Duration;
use std::{net::SocketAddr, str::FromStr};

use socket2::{Domain, Protocol, Socket, Type};

use tunn_rs::{
    AppResult,
    cache::tunnel_cache::TunnelCache,
    config::AppConfig,
    db::{create_pool, run_migrations},
    logging::init_tracing,
    metrics::{AppMetrics, install_global},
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

    let db_pool = create_pool(config.as_ref()).await?;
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
        metrics: Arc::new(AppMetrics::new()?),
        config: config.clone(),
    };
    install_global(state.metrics.clone());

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
    let listener = create_http_listener(config.as_ref())?;

    tracing::info!(
        web_port = config.web_port,
        web_tcp_backlog = config.web_tcp_backlog,
        ssh_port = config.ssh_port,
        "tunn-rs bootstrap complete"
    );

    axum::serve(listener, app)
        .tcp_nodelay(true)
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

fn create_http_listener(config: &AppConfig) -> AppResult<tokio::net::TcpListener> {
    let bind_addr = format!("0.0.0.0:{}", config.web_port);
    let addr = SocketAddr::from_str(&bind_addr)
        .map_err(|err| anyhow::anyhow!("invalid HTTP bind address {bind_addr}: {err}"))?;
    let domain = if addr.is_ipv4() {
        Domain::IPV4
    } else {
        Domain::IPV6
    };
    let socket = Socket::new(domain, Type::STREAM, Some(Protocol::TCP))
        .map_err(|err| anyhow::anyhow!("failed to create HTTP socket: {err}"))?;

    socket
        .set_reuse_address(true)
        .map_err(|err| anyhow::anyhow!("failed to set SO_REUSEADDR: {err}"))?;
    socket
        .bind(&addr.into())
        .map_err(|err| anyhow::anyhow!("failed to bind {bind_addr}: {err}"))?;
    socket
        .listen(config.web_tcp_backlog)
        .map_err(|err| anyhow::anyhow!("failed to listen on {bind_addr}: {err}"))?;
    socket
        .set_nonblocking(true)
        .map_err(|err| anyhow::anyhow!("failed to set HTTP socket nonblocking: {err}"))?;

    let std_listener: std::net::TcpListener = socket.into();
    tokio::net::TcpListener::from_std(std_listener)
        .map_err(|err| anyhow::anyhow!("failed to build tokio listener: {err}").into())
}
