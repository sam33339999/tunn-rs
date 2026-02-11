use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use russh::server::Handle as SshSessionHandle;
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    time::timeout,
};

use crate::{
    AppError, AppResult,
    cache::tunnel_cache::CachedTunnel,
    db::queries::DbQueries,
    ssh::handler::AuthenticatedTunnel,
    state::AppState,
    tunnel::registry::{Tunnel, TunnelStats},
};

pub async fn start_reverse_tunnel(
    state: Arc<AppState>,
    authenticated: &AuthenticatedTunnel,
    session_handle: SshSessionHandle,
    connected_address: String,
    connected_port: u32,
) -> AppResult<u16> {
    if let Some(existing) = state.registry.remove(&authenticated.subdomain).await {
        // Replace stale runtimes on every new tcpip_forward request to avoid
        // reusing a closed SSH session handle after reconnects.
        existing.shutdown.store(true, Ordering::Relaxed);
        tracing::info!(
            subdomain = authenticated.subdomain,
            "replacing existing reverse tunnel runtime"
        );
    }

    let cached = resolve_cached_tunnel(state.clone(), authenticated).await?;

    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|err| {
        AppError::Internal(anyhow::anyhow!("failed to bind local listener: {err}"))
    })?;

    let local_port = listener
        .local_addr()
        .map_err(|err| {
            AppError::Internal(anyhow::anyhow!(
                "failed to read local listener address: {err}"
            ))
        })?
        .port();

    let stats = Arc::new(TunnelStats::default());
    let last_activity = Arc::new(AtomicU64::new(now_epoch_ms()));
    let shutdown = Arc::new(AtomicBool::new(false));

    state
        .registry
        .register(Tunnel {
            subdomain: cached.subdomain.clone(),
            secret_token: cached.secret_token.clone(),
            local_port,
            created_at: Instant::now(),
            last_activity: last_activity.clone(),
            stats: stats.clone(),
            shutdown: shutdown.clone(),
        })
        .await?;

    state
        .cache
        .put_tunnel(CachedTunnel {
            tunnel_id: cached.tunnel_id,
            subdomain: cached.subdomain.clone(),
            secret_token: cached.secret_token,
            local_port,
            status: cached.status,
            rate_limit_rps: cached.rate_limit_rps,
            rate_limit_burst: cached.rate_limit_burst,
        })
        .await;

    let connected_address = if connected_address.trim().is_empty() {
        "127.0.0.1".to_string()
    } else {
        connected_address
    };
    let connected_port = if connected_port == 0 {
        u32::from(local_port)
    } else {
        connected_port
    };
    let subdomain = authenticated.subdomain.clone();
    tokio::spawn(async move {
        run_local_listener(
            listener,
            subdomain,
            stats,
            last_activity,
            shutdown,
            session_handle,
            connected_address,
            connected_port,
        )
        .await;
    });

    Ok(local_port)
}

pub async fn stop_reverse_tunnel(state: Arc<AppState>, subdomain: &str) -> AppResult<()> {
    if let Some(tunnel) = state.registry.remove(subdomain).await {
        tunnel.shutdown.store(true, Ordering::Relaxed);
    }

    state.cache.invalidate_tunnel(subdomain).await;
    Ok(())
}

async fn resolve_cached_tunnel(
    state: Arc<AppState>,
    authenticated: &AuthenticatedTunnel,
) -> AppResult<CachedTunnel> {
    if let Some(cached) = state.cache.get_tunnel(&authenticated.subdomain).await {
        if cached.tunnel_id == authenticated.tunnel_id {
            return Ok(cached);
        }
    }

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_active_tunnel_by_subdomain(&authenticated.subdomain)
        .await?
        .ok_or(AppError::Unauthorized)?;

    Ok(CachedTunnel {
        tunnel_id: tunnel.id,
        subdomain: tunnel.subdomain,
        secret_token: tunnel.secret_token,
        local_port: 0,
        status: tunnel.status,
        rate_limit_rps: tunnel.rate_limit_rps.map(|v| v as u32),
        rate_limit_burst: tunnel.rate_limit_burst.map(|v| v as u32),
    })
}

async fn run_local_listener(
    listener: TcpListener,
    subdomain: String,
    stats: Arc<TunnelStats>,
    last_activity: Arc<AtomicU64>,
    shutdown: Arc<AtomicBool>,
    session_handle: SshSessionHandle,
    connected_address: String,
    connected_port: u32,
) {
    loop {
        if shutdown.load(Ordering::Relaxed) {
            break;
        }

        match timeout(Duration::from_secs(1), listener.accept()).await {
            Ok(Ok((stream, peer_addr))) => {
                stats.active_connections.fetch_add(1, Ordering::Relaxed);
                stats.total_requests.fetch_add(1, Ordering::Relaxed);
                last_activity.store(now_epoch_ms(), Ordering::Relaxed);

                let stats = stats.clone();
                let last_activity = last_activity.clone();
                let subdomain = subdomain.clone();
                let session_handle = session_handle.clone();
                let connected_address = connected_address.clone();
                tokio::spawn(async move {
                    handle_local_connection(
                        stream,
                        peer_addr,
                        subdomain,
                        stats,
                        last_activity,
                        session_handle,
                        connected_address,
                        connected_port,
                    )
                    .await;
                });
            }
            Ok(Err(err)) => {
                stats.error_count.fetch_add(1, Ordering::Relaxed);
                tracing::warn!(error = %err, subdomain = subdomain, "local listener accept failed");
            }
            Err(_) => {
                // timeout tick for shutdown polling
            }
        }
    }
}

async fn handle_local_connection(
    mut stream: TcpStream,
    peer_addr: SocketAddr,
    subdomain: String,
    stats: Arc<TunnelStats>,
    last_activity: Arc<AtomicU64>,
    session_handle: SshSessionHandle,
    connected_address: String,
    connected_port: u32,
) {
    let mut bytes_in = 0_u64;
    let mut bytes_out = 0_u64;

    let result: AppResult<()> = async {
        let originator_address = peer_addr.ip().to_string();
        let originator_port = u32::from(peer_addr.port());

        let channel = session_handle
            .channel_open_forwarded_tcpip(
                connected_address.clone(),
                connected_port,
                originator_address,
                originator_port,
            )
            .await
            .map_err(|err| {
                AppError::Internal(anyhow::anyhow!(
                    "open forwarded-tcpip channel failed: {err}"
                ))
            })?;

        let mut ssh_stream = channel.into_stream();
        let (to_remote, from_remote) = copy_bidirectional(&mut stream, &mut ssh_stream)
            .await
            .map_err(|err| {
                AppError::Internal(anyhow::anyhow!(
                    "bidirectional tunnel copy failed for {subdomain}: {err}"
                ))
            })?;

        bytes_in = to_remote;
        bytes_out = from_remote;

        Ok(())
    }
    .await;

    if let Err(error) = result {
        stats.error_count.fetch_add(1, Ordering::Relaxed);
        tracing::warn!(error = %error, subdomain = subdomain, "local connection handler failed");
    }

    stats.total_bytes_in.fetch_add(bytes_in, Ordering::Relaxed);
    stats
        .total_bytes_out
        .fetch_add(bytes_out, Ordering::Relaxed);
    stats.active_connections.fetch_sub(1, Ordering::Relaxed);
    last_activity.store(now_epoch_ms(), Ordering::Relaxed);
}

fn now_epoch_ms() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}
