use axum::{
    Json,
    extract::{Extension, Path, State},
    http::HeaderMap,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppError, AppResult,
    cache::tunnel_cache::CachedTunnel,
    db::{
        models::Tunnel,
        queries::{CreateTunnelInput, DbQueries, UpdateTunnelInput},
    },
    services::key_service::KeyService,
    state::AppState,
    tunnel::subdomain::{generate_random_subdomain, validate_subdomain},
    web::handlers::rate_limits::enforce_subdomain_rate_limit,
    web::middleware::auth::AuthenticatedUser,
};

#[derive(Debug, Deserialize)]
pub struct CreateTunnelRequest {
    pub subdomain: Option<String>,
    pub rate_limit_rps: Option<i32>,
    pub rate_limit_burst: Option<i32>,
    pub idle_timeout_secs: Option<i32>,
    pub max_lifetime_secs: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTunnelRequest {
    pub rate_limit_rps: Option<i32>,
    pub rate_limit_burst: Option<i32>,
    pub idle_timeout_secs: Option<i32>,
    pub max_lifetime_secs: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct TunnelSummaryResponse {
    pub id: Uuid,
    pub subdomain: String,
    pub status: String,
    pub rate_limit_rps: Option<i32>,
    pub rate_limit_burst: Option<i32>,
    pub idle_timeout_secs: Option<i32>,
    pub max_lifetime_secs: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct TunnelCredentialsResponse {
    pub token: String,
    pub ssh_command: String,
}

#[derive(Debug, Serialize)]
pub struct TunnelCreateResponse {
    pub tunnel: TunnelSummaryResponse,
    pub credentials: TunnelCredentialsResponse,
}

#[derive(Debug, Serialize)]
pub struct RotateTokenResponse {
    pub new_token: String,
    pub ssh_command: String,
    pub previous_token_revoked_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct TunnelDetailResponse {
    pub tunnel: TunnelSummaryResponse,
    pub keys: Vec<TunnelKeyResponse>,
}

#[derive(Debug, Serialize)]
pub struct TunnelKeyResponse {
    pub id: Uuid,
    pub key_name: String,
    pub fingerprint: String,
    pub is_owner: bool,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct TunnelListResponse {
    pub tunnels: Vec<TunnelSummaryResponse>,
}

pub async fn create(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateTunnelRequest>,
) -> AppResult<Response> {
    validate_tunnel_limits(
        payload.rate_limit_rps,
        payload.rate_limit_burst,
        payload.idle_timeout_secs,
        payload.max_lifetime_secs,
    )?;

    let queries = DbQueries::new(state.db_pool.clone());
    let owner_id = auth_user.user_id;

    let existing_tunnels = queries.list_tunnels_by_owner(owner_id).await?;
    if existing_tunnels.len() as u32 >= state.config.max_tunnels_per_user {
        return Err(AppError::MaxTunnelsReached);
    }

    let subdomain = resolve_subdomain(&queries, payload.subdomain).await?;

    let token = KeyService::generate_secret_token();

    let tunnel = queries
        .create_tunnel(CreateTunnelInput {
            owner_id,
            subdomain: subdomain.clone(),
            secret_token: token.clone(),
            rate_limit_rps: payload.rate_limit_rps,
            rate_limit_burst: payload.rate_limit_burst,
            idle_timeout_secs: payload.idle_timeout_secs,
            max_lifetime_secs: payload.max_lifetime_secs,
        })
        .await?;

    if let (Some(rps), Some(burst)) = (tunnel.rate_limit_rps, tunnel.rate_limit_burst) {
        state
            .rate_limiter
            .set_override(tunnel.subdomain.clone(), rps as u32, burst as u32)
            .await;
    }

    state
        .cache
        .put_tunnel(CachedTunnel {
            tunnel_id: tunnel.id,
            subdomain: tunnel.subdomain.clone(),
            secret_token: tunnel.secret_token.clone(),
            local_port: 0,
            status: tunnel.status.clone(),
            rate_limit_rps: tunnel.rate_limit_rps.map(|v| v as u32),
            rate_limit_burst: tunnel.rate_limit_burst.map(|v| v as u32),
        })
        .await;

    let ssh_command = build_ssh_command(
        &tunnel.subdomain,
        &token,
        &state.config.ssh_connect_host,
        state.config.ssh_port,
    );

    let response = TunnelCreateResponse {
        tunnel: to_summary(&tunnel),
        credentials: TunnelCredentialsResponse { token, ssh_command },
    };

    Ok((StatusCode::CREATED, Json(response)).into_response())
}

pub async fn list(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
) -> AppResult<Json<TunnelListResponse>> {
    let queries = DbQueries::new(state.db_pool.clone());
    let tunnels = queries.list_tunnels_by_owner(auth_user.user_id).await?;

    Ok(Json(TunnelListResponse {
        tunnels: tunnels.iter().map(to_summary).collect(),
    }))
}

pub async fn get_detail(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path(subdomain): Path<String>,
) -> AppResult<Json<TunnelDetailResponse>> {
    enforce_subdomain_rate_limit(&state, &subdomain, &headers).await?;

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_tunnel_by_subdomain(&subdomain)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    ensure_owner(&tunnel, auth_user.user_id)?;

    let keys = queries.list_keys_by_tunnel(tunnel.id).await?;

    Ok(Json(TunnelDetailResponse {
        tunnel: to_summary(&tunnel),
        keys: keys
            .into_iter()
            .map(|key| TunnelKeyResponse {
                id: key.id,
                key_name: key.key_name,
                fingerprint: key.fingerprint,
                is_owner: key.is_owner,
                created_at: key.created_at,
                last_used_at: key.last_used_at,
            })
            .collect(),
    }))
}

pub async fn update(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path(subdomain): Path<String>,
    Json(payload): Json<UpdateTunnelRequest>,
) -> AppResult<Json<TunnelSummaryResponse>> {
    enforce_subdomain_rate_limit(&state, &subdomain, &headers).await?;

    validate_tunnel_limits(
        payload.rate_limit_rps,
        payload.rate_limit_burst,
        payload.idle_timeout_secs,
        payload.max_lifetime_secs,
    )?;

    let has_any_update = payload.rate_limit_rps.is_some()
        || payload.rate_limit_burst.is_some()
        || payload.idle_timeout_secs.is_some()
        || payload.max_lifetime_secs.is_some();

    if !has_any_update {
        return Err(AppError::Validation("no fields to update".into()));
    }

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_tunnel_by_subdomain(&subdomain)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    ensure_owner(&tunnel, auth_user.user_id)?;

    let updated = queries
        .update_tunnel(
            tunnel.id,
            UpdateTunnelInput {
                rate_limit_rps: payload.rate_limit_rps,
                rate_limit_burst: payload.rate_limit_burst,
                idle_timeout_secs: payload.idle_timeout_secs,
                max_lifetime_secs: payload.max_lifetime_secs,
                status: None,
            },
        )
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    match (updated.rate_limit_rps, updated.rate_limit_burst) {
        (Some(rps), Some(burst)) => {
            state
                .rate_limiter
                .set_override(updated.subdomain.clone(), rps as u32, burst as u32)
                .await;
        }
        _ => {
            state.rate_limiter.remove_override(&updated.subdomain).await;
        }
    }

    state
        .cache
        .put_tunnel(CachedTunnel {
            tunnel_id: updated.id,
            subdomain: updated.subdomain.clone(),
            secret_token: updated.secret_token.clone(),
            local_port: 0,
            status: updated.status.clone(),
            rate_limit_rps: updated.rate_limit_rps.map(|v| v as u32),
            rate_limit_burst: updated.rate_limit_burst.map(|v| v as u32),
        })
        .await;

    Ok(Json(to_summary(&updated)))
}

pub async fn rotate_token(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path(subdomain): Path<String>,
) -> AppResult<Json<RotateTokenResponse>> {
    enforce_subdomain_rate_limit(&state, &subdomain, &headers).await?;

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_tunnel_by_subdomain(&subdomain)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    ensure_owner(&tunnel, auth_user.user_id)?;

    let new_token = KeyService::generate_secret_token();
    let rotated_at = Utc::now();

    let updated = queries
        .rotate_tunnel_token(tunnel.id, &new_token)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    let local_port = if let Some(cached) = state.cache.get_tunnel(&updated.subdomain).await {
        cached.local_port
    } else if let Some(runtime) = state.registry.get(&updated.subdomain).await {
        runtime.local_port
    } else {
        0
    };

    state
        .cache
        .put_tunnel(CachedTunnel {
            tunnel_id: updated.id,
            subdomain: updated.subdomain.clone(),
            secret_token: updated.secret_token.clone(),
            local_port,
            status: updated.status.clone(),
            rate_limit_rps: updated.rate_limit_rps.map(|v| v as u32),
            rate_limit_burst: updated.rate_limit_burst.map(|v| v as u32),
        })
        .await;

    let ssh_command = build_ssh_command(
        &updated.subdomain,
        &new_token,
        &state.config.ssh_connect_host,
        state.config.ssh_port,
    );

    Ok(Json(RotateTokenResponse {
        new_token,
        ssh_command,
        previous_token_revoked_at: rotated_at,
    }))
}

pub async fn delete(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path(subdomain): Path<String>,
) -> AppResult<Response> {
    enforce_subdomain_rate_limit(&state, &subdomain, &headers).await?;

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_tunnel_by_subdomain(&subdomain)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    ensure_owner(&tunnel, auth_user.user_id)?;

    let _deleted = queries
        .delete_tunnel(tunnel.id)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    if let Some(runtime_tunnel) = state.registry.remove(&subdomain).await {
        runtime_tunnel
            .shutdown
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    state.cache.invalidate_tunnel(&subdomain).await;
    state.rate_limiter.remove_override(&subdomain).await;

    Ok(StatusCode::NO_CONTENT.into_response())
}

fn to_summary(tunnel: &Tunnel) -> TunnelSummaryResponse {
    TunnelSummaryResponse {
        id: tunnel.id,
        subdomain: tunnel.subdomain.clone(),
        status: tunnel.status.clone(),
        rate_limit_rps: tunnel.rate_limit_rps,
        rate_limit_burst: tunnel.rate_limit_burst,
        idle_timeout_secs: tunnel.idle_timeout_secs,
        max_lifetime_secs: tunnel.max_lifetime_secs,
        created_at: tunnel.created_at,
        updated_at: tunnel.updated_at,
    }
}

fn build_ssh_command(
    subdomain: &str,
    token: &str,
    ssh_connect_host: &str,
    ssh_port: u16,
) -> String {
    format!(
        "ssh -i ~/.ssh/id_ed25519 -R 0:localhost:3000 {}:{}@{} -p {}",
        subdomain, token, ssh_connect_host, ssh_port
    )
}

#[cfg(test)]
mod tests {
    use super::build_ssh_command;

    #[test]
    fn test_build_ssh_command_format() {
        let cmd = build_ssh_command("demo", "abc123", "127.0.0.1", 2222);
        assert!(cmd.contains("demo:abc123"));
        assert!(cmd.contains("@127.0.0.1"));
        assert!(cmd.ends_with("-p 2222"));
    }
}

fn ensure_owner(tunnel: &Tunnel, user_id: Uuid) -> AppResult<()> {
    if tunnel.owner_id != user_id {
        return Err(AppError::PermissionDenied);
    }

    if tunnel.status == "deleted" {
        return Err(AppError::TunnelNotFound);
    }

    Ok(())
}

fn validate_tunnel_limits(
    rate_limit_rps: Option<i32>,
    rate_limit_burst: Option<i32>,
    idle_timeout_secs: Option<i32>,
    max_lifetime_secs: Option<i32>,
) -> AppResult<()> {
    for (name, value) in [
        ("rate_limit_rps", rate_limit_rps),
        ("rate_limit_burst", rate_limit_burst),
        ("idle_timeout_secs", idle_timeout_secs),
        ("max_lifetime_secs", max_lifetime_secs),
    ] {
        if let Some(value) = value {
            if value <= 0 {
                return Err(AppError::Validation(format!("{name} must be positive")));
            }
        }
    }

    Ok(())
}

async fn resolve_subdomain(queries: &DbQueries, input: Option<String>) -> AppResult<String> {
    if let Some(custom_subdomain) = input {
        let custom_subdomain = custom_subdomain.trim().to_string();
        validate_subdomain(&custom_subdomain)?;

        if queries.is_reserved(&custom_subdomain).await? {
            return Err(AppError::SubdomainReserved(custom_subdomain));
        }

        if queries
            .find_tunnel_by_subdomain(&custom_subdomain)
            .await?
            .is_some()
        {
            return Err(AppError::SubdomainTaken(custom_subdomain));
        }

        return Ok(custom_subdomain);
    }

    for _ in 0..20 {
        let generated = generate_random_subdomain();

        if queries.is_reserved(&generated).await? {
            continue;
        }

        if queries
            .find_tunnel_by_subdomain(&generated)
            .await?
            .is_none()
        {
            return Ok(generated);
        }
    }

    Err(AppError::Internal(anyhow::anyhow!(
        "failed to generate unique subdomain"
    )))
}
