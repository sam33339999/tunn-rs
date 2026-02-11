use std::sync::Arc;

use uuid::Uuid;

use crate::{
    AppError, AppResult,
    cache::tunnel_cache::CachedTunnel,
    db::{models::Tunnel, queries::DbQueries},
    ratelimit::token_bucket::RateLimitResult,
    state::AppState,
};

#[derive(Debug, Clone)]
pub struct SshAuthRequest<'a> {
    pub username: &'a str,
    pub fingerprint: &'a str,
    pub client_ip: &'a str,
}

#[derive(Debug, Clone)]
pub struct AuthenticatedTunnel {
    pub tunnel_id: Uuid,
    pub subdomain: String,
    pub fingerprint: String,
}

#[derive(Clone)]
pub struct SshAuthService {
    state: Arc<AppState>,
}

impl SshAuthService {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    pub async fn authenticate(
        &self,
        request: SshAuthRequest<'_>,
    ) -> AppResult<AuthenticatedTunnel> {
        let (subdomain, token) = match parse_username(request.username) {
            Ok(value) => value,
            Err(error) => {
                self.state.metrics.inc_ssh_auth_failure("invalid_username");
                return Err(error);
            }
        };
        let normalized_fingerprint = normalize_fingerprint(request.fingerprint);

        match self
            .state
            .rate_limiter
            .check(subdomain, request.client_ip)
            .await
        {
            RateLimitResult::Allowed => {
                self.state.metrics.inc_ratelimit_allowed(subdomain);
            }
            RateLimitResult::Limited { retry_after_ms } => {
                self.state.metrics.inc_ratelimit_rejected(subdomain);
                self.state.metrics.inc_ssh_auth_failure("rate_limited");
                return Err(AppError::RateLimited { retry_after_ms });
            }
            RateLimitResult::Blocked { .. } => {
                self.state.metrics.inc_ratelimit_rejected(subdomain);
                self.state.metrics.inc_ssh_auth_failure("ip_blocked");
                return Err(AppError::IpBlocked);
            }
        }

        let tunnel = self
            .resolve_active_tunnel(subdomain)
            .await
            .map_err(|error| {
                if matches!(error, AppError::Unauthorized) {
                    self.state
                        .metrics
                        .inc_ssh_auth_failure("tunnel_not_found_or_inactive");
                }
                error
            })?;

        if tunnel.secret_token != token {
            tracing::warn!(
                subdomain = subdomain,
                token_prefix = %token_prefix(token),
                client_ip = request.client_ip,
                "ssh auth failed: token mismatch"
            );
            self.state.metrics.inc_ssh_auth_failure("token_mismatch");
            return Err(AppError::Unauthorized);
        }

        let authorized = self
            .authorize_fingerprint(
                tunnel.tunnel_id,
                &normalized_fingerprint,
                request.fingerprint,
            )
            .await?;

        if !authorized {
            tracing::warn!(
                subdomain = subdomain,
                fingerprint = normalized_fingerprint,
                client_ip = request.client_ip,
                "ssh auth failed: unauthorized fingerprint"
            );
            self.state
                .metrics
                .inc_ssh_auth_failure("unauthorized_fingerprint");
            return Err(AppError::Unauthorized);
        }

        Ok(AuthenticatedTunnel {
            tunnel_id: tunnel.tunnel_id,
            subdomain: subdomain.to_string(),
            fingerprint: normalized_fingerprint,
        })
    }

    async fn resolve_active_tunnel(&self, subdomain: &str) -> AppResult<CachedTunnel> {
        if let Some(tunnel) = self.state.cache.get_tunnel(subdomain).await {
            if tunnel.status == "active" {
                return Ok(tunnel);
            }

            return Err(AppError::Unauthorized);
        }

        let queries = DbQueries::new(self.state.db_pool.clone());
        let tunnel = queries
            .find_active_tunnel_by_subdomain(subdomain)
            .await?
            .ok_or(AppError::Unauthorized)?;

        let cached = to_cached_tunnel(&tunnel);
        self.state.cache.put_tunnel(cached.clone()).await;

        Ok(cached)
    }

    async fn authorize_fingerprint(
        &self,
        tunnel_id: Uuid,
        normalized: &str,
        raw: &str,
    ) -> AppResult<bool> {
        if let Some(cached_auth) = self
            .state
            .cache
            .get_fingerprint(tunnel_id, normalized)
            .await
        {
            return Ok(cached_auth);
        }

        let queries = DbQueries::new(self.state.db_pool.clone());
        let mut authorized = queries
            .find_key_by_fingerprint_and_tunnel(tunnel_id, normalized)
            .await?
            .is_some();

        if !authorized && raw != normalized {
            authorized = queries
                .find_key_by_fingerprint_and_tunnel(tunnel_id, raw)
                .await?
                .is_some();
        }

        self.state
            .cache
            .put_fingerprint(tunnel_id, normalized.to_string(), authorized)
            .await;

        Ok(authorized)
    }
}

pub fn parse_username(username: &str) -> AppResult<(&str, &str)> {
    let mut parts = username.splitn(2, ':');
    let subdomain = parts.next().unwrap_or_default().trim();
    let token = parts.next().unwrap_or_default().trim();

    if subdomain.is_empty() || token.is_empty() {
        return Err(AppError::Unauthorized);
    }

    Ok((subdomain, token))
}

pub fn token_prefix(token: &str) -> String {
    token.chars().take(8).collect()
}

fn normalize_fingerprint(fingerprint: &str) -> String {
    let trimmed = fingerprint.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if trimmed.starts_with("SHA256:") {
        trimmed.to_string()
    } else {
        format!("SHA256:{trimmed}")
    }
}

fn to_cached_tunnel(tunnel: &Tunnel) -> CachedTunnel {
    CachedTunnel {
        tunnel_id: tunnel.id,
        subdomain: tunnel.subdomain.clone(),
        secret_token: tunnel.secret_token.clone(),
        local_port: 0,
        status: tunnel.status.clone(),
        rate_limit_rps: tunnel.rate_limit_rps.map(|v| v as u32),
        rate_limit_burst: tunnel.rate_limit_burst.map(|v| v as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::{normalize_fingerprint, parse_username, token_prefix};

    #[test]
    fn test_parse_username_valid() {
        let (subdomain, token) = parse_username("api-demo:abc123").expect("valid username");
        assert_eq!(subdomain, "api-demo");
        assert_eq!(token, "abc123");
    }

    #[test]
    fn test_parse_username_no_colon() {
        assert!(parse_username("api-demo").is_err());
    }

    #[test]
    fn test_parse_username_empty_parts() {
        assert!(parse_username(":token").is_err());
        assert!(parse_username("sub:").is_err());
    }

    #[test]
    fn test_token_prefix() {
        assert_eq!(token_prefix("1234567890abcdef"), "12345678");
    }

    #[test]
    fn test_normalize_fingerprint() {
        assert_eq!(normalize_fingerprint("abc123"), "SHA256:abc123");
        assert_eq!(normalize_fingerprint("SHA256:def456"), "SHA256:def456");
    }
}
