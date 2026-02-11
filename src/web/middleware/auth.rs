use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::Utc;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{AppError, AppResult, state::AppState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub iat: usize,
    pub exp: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
}

pub fn issue_jwt(user_id: Uuid, secret: &str, expiration_secs: u64) -> AppResult<String> {
    let now = Utc::now().timestamp() as usize;
    let claims = JwtClaims {
        sub: user_id.to_string(),
        iat: now,
        exp: now + expiration_secs as usize,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|err| anyhow::anyhow!("failed to issue JWT: {err}"))?;

    Ok(token)
}

pub fn decode_jwt(token: &str, secret: &str) -> AppResult<JwtClaims> {
    let mut validation = Validation::default();
    validation.validate_exp = true;

    let data = decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|_| AppError::Unauthorized)?;

    Ok(data.claims)
}

pub async fn require_auth(
    State(state): State<AppState>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let token = match bearer_token(request.headers().get(AUTHORIZATION)) {
        Some(token) => token,
        None => return StatusCode::UNAUTHORIZED.into_response(),
    };

    let claims = match decode_jwt(token, &state.config.jwt_secret) {
        Ok(claims) => claims,
        Err(_) => return StatusCode::UNAUTHORIZED.into_response(),
    };

    let user_id = match Uuid::parse_str(&claims.sub) {
        Ok(user_id) => user_id,
        Err(_) => return StatusCode::UNAUTHORIZED.into_response(),
    };

    request
        .extensions_mut()
        .insert(AuthenticatedUser { user_id });

    next.run(request).await
}

fn bearer_token(header: Option<&axum::http::HeaderValue>) -> Option<&str> {
    let raw = header?.to_str().ok()?;
    raw.strip_prefix("Bearer ")
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{bearer_token, decode_jwt, issue_jwt};

    #[test]
    fn test_jwt_round_trip() {
        let user_id = Uuid::new_v4();
        let token = issue_jwt(user_id, "test-secret", 3600).expect("token should be issued");
        let claims = decode_jwt(&token, "test-secret").expect("token should decode");
        assert_eq!(claims.sub, user_id.to_string());
    }

    #[test]
    fn test_jwt_invalid_secret() {
        let user_id = Uuid::new_v4();
        let token = issue_jwt(user_id, "test-secret", 3600).expect("token should be issued");
        assert!(decode_jwt(&token, "wrong-secret").is_err());
    }

    #[test]
    fn test_bearer_token_extract() {
        let value = axum::http::HeaderValue::from_static("Bearer abc.def.ghi");
        assert_eq!(bearer_token(Some(&value)), Some("abc.def.ghi"));
    }
}
