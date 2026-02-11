use axum::http::HeaderMap;

use crate::{AppError, AppResult, ratelimit::token_bucket::RateLimitResult, state::AppState};

pub fn extract_client_ip(headers: &HeaderMap) -> String {
    first_header_ip(headers, "x-forwarded-for")
        .or_else(|| first_header_ip(headers, "x-real-ip"))
        .unwrap_or_else(|| "unknown".to_string())
}

pub async fn enforce_subdomain_rate_limit(
    state: &AppState,
    subdomain: &str,
    headers: &HeaderMap,
) -> AppResult<()> {
    let client_ip = extract_client_ip(headers);

    match state.rate_limiter.check(subdomain, &client_ip).await {
        RateLimitResult::Allowed => {
            state.metrics.inc_ratelimit_allowed(subdomain);
            Ok(())
        }
        RateLimitResult::Limited { retry_after_ms } => {
            state.metrics.inc_ratelimit_rejected(subdomain);
            Err(AppError::RateLimited { retry_after_ms })
        }
        RateLimitResult::Blocked { .. } => {
            state.metrics.inc_ratelimit_rejected(subdomain);
            Err(AppError::IpBlocked)
        }
    }
}

fn first_header_ip(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(name)?.to_str().ok()?;
    let first = raw.split(',').next()?.trim();
    if first.is_empty() {
        return None;
    }

    Some(first.to_string())
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderMap;

    use super::extract_client_ip;

    #[test]
    fn test_extract_client_ip_forwarded_for() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            "1.2.3.4, 10.0.0.1".parse().expect("valid"),
        );
        assert_eq!(extract_client_ip(&headers), "1.2.3.4");
    }

    #[test]
    fn test_extract_client_ip_real_ip() {
        let mut headers = HeaderMap::new();
        headers.insert("x-real-ip", "5.6.7.8".parse().expect("valid"));
        assert_eq!(extract_client_ip(&headers), "5.6.7.8");
    }
}
