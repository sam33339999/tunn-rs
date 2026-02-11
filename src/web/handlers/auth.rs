use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppError, AppResult,
    db::queries::{CreateUserInput, DbQueries},
    state::AppState,
    web::middleware::auth::issue_jwt,
};

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: Uuid,
    pub email: String,
    pub username: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserResponse,
}

pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> AppResult<Response> {
    validate_auth_input(&payload.email, &payload.username, &payload.password)?;

    let queries = DbQueries::new(state.db_pool.clone());

    if queries.find_user_by_email(&payload.email).await?.is_some() {
        return Err(AppError::Validation("email already exists".into()));
    }

    if queries
        .find_user_by_username(&payload.username)
        .await?
        .is_some()
    {
        return Err(AppError::Validation("username already exists".into()));
    }

    let password_hash = hash_password(&payload.password)?;

    let user = queries
        .create_user(CreateUserInput {
            email: payload.email,
            username: payload.username,
            password_hash,
        })
        .await?;

    let token = issue_jwt(
        user.id,
        &state.config.jwt_secret,
        state.config.jwt_expiration,
    )?;

    let response = AuthResponse {
        token,
        user: UserResponse {
            id: user.id,
            email: user.email,
            username: user.username,
        },
    };

    Ok((StatusCode::CREATED, Json(response)).into_response())
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> AppResult<Response> {
    if payload.email.trim().is_empty() || payload.password.is_empty() {
        return Err(AppError::Validation(
            "email and password are required".into(),
        ));
    }

    let queries = DbQueries::new(state.db_pool.clone());
    let user = queries
        .find_user_by_email(&payload.email)
        .await?
        .ok_or(AppError::Unauthorized)?;

    if !verify_password(&payload.password, &user.password_hash) {
        return Err(AppError::Unauthorized);
    }

    let token = issue_jwt(
        user.id,
        &state.config.jwt_secret,
        state.config.jwt_expiration,
    )?;

    let response = AuthResponse {
        token,
        user: UserResponse {
            id: user.id,
            email: user.email,
            username: user.username,
        },
    };

    Ok((StatusCode::OK, Json(response)).into_response())
}

fn validate_auth_input(email: &str, username: &str, password: &str) -> AppResult<()> {
    if !is_valid_email(email) {
        return Err(AppError::Validation("invalid email format".into()));
    }

    if username.trim().is_empty() {
        return Err(AppError::Validation("username cannot be empty".into()));
    }

    if password.len() < 8 {
        return Err(AppError::Validation(
            "password must be at least 8 characters".into(),
        ));
    }

    Ok(())
}

fn is_valid_email(email: &str) -> bool {
    let trimmed = email.trim();
    let Some((local, domain)) = trimmed.split_once('@') else {
        return false;
    };

    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut argon2::password_hash::rand_core::OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|err| anyhow::anyhow!("failed to hash password: {err}"))?
        .to_string();

    Ok(hash)
}

fn verify_password(password: &str, password_hash: &str) -> bool {
    let parsed_hash = match PasswordHash::new(password_hash) {
        Ok(parsed_hash) => parsed_hash,
        Err(_) => return false,
    };

    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::{hash_password, is_valid_email, validate_auth_input, verify_password};

    #[test]
    fn test_email_validation() {
        assert!(is_valid_email("dev@example.com"));
        assert!(!is_valid_email("invalid-email"));
    }

    #[test]
    fn test_password_hash_and_verify() {
        let password = "test-password";
        let hash = hash_password(password).expect("password should hash");

        assert!(verify_password(password, &hash));
        assert!(!verify_password("wrong-password", &hash));
    }

    #[test]
    fn test_validate_auth_input() {
        assert!(validate_auth_input("a@b.com", "user", "password123").is_ok());
        assert!(validate_auth_input("bad", "user", "password123").is_err());
        assert!(validate_auth_input("a@b.com", "", "password123").is_err());
        assert!(validate_auth_input("a@b.com", "user", "short").is_err());
    }
}
