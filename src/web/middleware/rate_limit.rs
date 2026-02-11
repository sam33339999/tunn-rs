use axum::{
    Json,
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::{
    ratelimit::token_bucket::RateLimitResult, state::AppState,
    web::handlers::rate_limits::extract_client_ip,
};

pub async fn global_api_rate_limit(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let client_ip = extract_client_ip(request.headers());

    match state.rate_limiter.check("__api__", &client_ip).await {
        RateLimitResult::Allowed => {
            state.metrics.inc_ratelimit_allowed("__api__");
            next.run(request).await
        }
        RateLimitResult::Limited { retry_after_ms } => {
            state.metrics.inc_ratelimit_rejected("__api__");
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                  "error": {
                    "code": "RATE_LIMITED",
                    "message": "Too many requests",
                    "retry_after_ms": retry_after_ms,
                  }
                })),
            )
                .into_response()
        }
        RateLimitResult::Blocked { retry_after_ms } => {
            state.metrics.inc_ratelimit_rejected("__api__");
            (
                StatusCode::FORBIDDEN,
                Json(json!({
                  "error": {
                    "code": "IP_BLOCKED",
                    "message": "IP blocked due to repeated rate-limit violations",
                    "retry_after_ms": retry_after_ms,
                  }
                })),
            )
                .into_response()
        }
    }
}
