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
    db::{
        models::Tunnel,
        queries::{AddKeyInput, DbQueries},
    },
    services::key_service::KeyService,
    state::AppState,
    web::handlers::rate_limits::enforce_subdomain_rate_limit,
    web::middleware::auth::AuthenticatedUser,
};

#[derive(Debug, Deserialize)]
pub struct AddKeyRequest {
    pub key_name: String,
    pub ssh_public_key: String,
}

#[derive(Debug, Serialize)]
pub struct KeyResponse {
    pub id: Uuid,
    pub key_name: String,
    pub fingerprint: String,
    pub is_owner: bool,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

pub async fn add(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path(subdomain): Path<String>,
    Json(payload): Json<AddKeyRequest>,
) -> AppResult<Response> {
    enforce_subdomain_rate_limit(&state, &subdomain, &headers).await?;

    if payload.key_name.trim().is_empty() {
        return Err(AppError::Validation("key_name cannot be empty".into()));
    }

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_tunnel_by_subdomain(&subdomain)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    ensure_tunnel_owner(&tunnel, auth_user.user_id)?;

    let keys = queries.list_keys_by_tunnel(tunnel.id).await?;
    if keys.len() as u32 >= state.config.max_keys_per_tunnel {
        return Err(AppError::MaxKeysReached);
    }

    let fingerprint = KeyService::compute_fingerprint(&payload.ssh_public_key)
        .map_err(|_| AppError::Validation("invalid ssh_public_key".into()))?;

    if queries
        .find_key_by_fingerprint_and_tunnel(tunnel.id, &fingerprint)
        .await?
        .is_some()
    {
        return Err(AppError::Validation("duplicate key fingerprint".into()));
    }

    let created = queries
        .add_key(AddKeyInput {
            tunnel_id: tunnel.id,
            key_name: payload.key_name,
            ssh_public_key: payload.ssh_public_key,
            fingerprint,
            is_owner: false,
        })
        .await?;

    state.cache.invalidate_tunnel(&subdomain).await;

    Ok((StatusCode::CREATED, Json(to_key_response(created))).into_response())
}

pub async fn remove(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthenticatedUser>,
    headers: HeaderMap,
    Path((subdomain, key_id)): Path<(String, Uuid)>,
) -> AppResult<Response> {
    enforce_subdomain_rate_limit(&state, &subdomain, &headers).await?;

    let queries = DbQueries::new(state.db_pool.clone());
    let tunnel = queries
        .find_tunnel_by_subdomain(&subdomain)
        .await?
        .ok_or(AppError::TunnelNotFound)?;

    ensure_tunnel_owner(&tunnel, auth_user.user_id)?;

    let keys = queries.list_keys_by_tunnel(tunnel.id).await?;
    let target_key = keys.into_iter().find(|key| key.id == key_id);

    let Some(target_key) = target_key else {
        return Err(AppError::KeyNotFound);
    };

    if target_key.is_owner {
        return Err(AppError::PermissionDenied);
    }

    let removed = queries.remove_key(tunnel.id, key_id).await?;
    if !removed {
        return Err(AppError::KeyNotFound);
    }

    state.cache.invalidate_tunnel(&subdomain).await;

    Ok(StatusCode::NO_CONTENT.into_response())
}

fn to_key_response(key: crate::db::models::AuthorizedKey) -> KeyResponse {
    KeyResponse {
        id: key.id,
        key_name: key.key_name,
        fingerprint: key.fingerprint,
        is_owner: key.is_owner,
        created_at: key.created_at,
        last_used_at: key.last_used_at,
    }
}

fn ensure_tunnel_owner(tunnel: &Tunnel, user_id: Uuid) -> AppResult<()> {
    if tunnel.owner_id != user_id {
        return Err(AppError::PermissionDenied);
    }

    if tunnel.status == "deleted" {
        return Err(AppError::TunnelNotFound);
    }

    Ok(())
}
