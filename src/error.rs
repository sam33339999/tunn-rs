use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Subdomain '{0}' is already taken")]
    SubdomainTaken(String),
    #[error("Subdomain '{0}' is reserved")]
    SubdomainReserved(String),
    #[error("Invalid subdomain format: {0}")]
    InvalidSubdomain(String),
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Permission denied")]
    PermissionDenied,
    #[error("Tunnel not found")]
    TunnelNotFound,
    #[error("Key not found")]
    KeyNotFound,
    #[error("Rate limited")]
    RateLimited { retry_after_ms: u64 },
    #[error("IP blocked")]
    IpBlocked,
    #[error("Max tunnels reached")]
    MaxTunnelsReached,
    #[error("Max keys reached")]
    MaxKeysReached,
    #[error("Invalid rate limit: {0}")]
    InvalidRateLimit(String),
    #[error("Config error: {0}")]
    Config(String),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Not implemented: {0}")]
    NotImplemented(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

#[derive(Debug, Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<serde_json::Value>,
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::SubdomainTaken(_) => "SUBDOMAIN_TAKEN",
            Self::SubdomainReserved(_) => "SUBDOMAIN_RESERVED",
            Self::InvalidSubdomain(_) => "INVALID_SUBDOMAIN",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::PermissionDenied => "PERMISSION_DENIED",
            Self::TunnelNotFound => "TUNNEL_NOT_FOUND",
            Self::KeyNotFound => "KEY_NOT_FOUND",
            Self::RateLimited { .. } => "RATE_LIMITED",
            Self::IpBlocked => "IP_BLOCKED",
            Self::MaxTunnelsReached => "MAX_TUNNELS_REACHED",
            Self::MaxKeysReached => "MAX_KEYS_REACHED",
            Self::InvalidRateLimit(_) => "INVALID_RATE_LIMIT",
            Self::Config(_) => "CONFIG_ERROR",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::NotImplemented(_) => "NOT_IMPLEMENTED",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::SubdomainTaken(_) | Self::SubdomainReserved(_) => StatusCode::CONFLICT,
            Self::InvalidSubdomain(_)
            | Self::InvalidRateLimit(_)
            | Self::Validation(_)
            | Self::Config(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::PermissionDenied | Self::IpBlocked => StatusCode::FORBIDDEN,
            Self::TunnelNotFound | Self::KeyNotFound => StatusCode::NOT_FOUND,
            Self::RateLimited { .. } | Self::MaxTunnelsReached | Self::MaxKeysReached => {
                StatusCode::TOO_MANY_REQUESTS
            }
            Self::NotImplemented(_) => StatusCode::NOT_IMPLEMENTED,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let details = match self {
            Self::RateLimited { retry_after_ms } => {
                Some(serde_json::json!({ "retry_after_ms": retry_after_ms }))
            }
            _ => None,
        };

        let envelope = ErrorEnvelope {
            error: ErrorBody {
                code: self.code(),
                message: self.to_string(),
                details,
            },
        };

        (self.status_code(), Json(envelope)).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(value: sqlx::Error) -> Self {
        Self::Internal(anyhow::Error::new(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_to_http_status() {
        assert_eq!(
            AppError::SubdomainTaken("api".into()).status_code(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            AppError::Unauthorized.status_code(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            AppError::RateLimited { retry_after_ms: 50 }.status_code(),
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[test]
    fn test_error_code_string() {
        assert_eq!(
            AppError::SubdomainTaken("api".into()).code(),
            "SUBDOMAIN_TAKEN"
        );
        assert_eq!(
            AppError::Internal(anyhow::anyhow!("x")).code(),
            "INTERNAL_ERROR"
        );
    }
}
