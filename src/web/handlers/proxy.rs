use axum::{
    body::{Body, to_bytes},
    extract::State,
    http::{HeaderMap, HeaderName, HeaderValue, Request, Response, StatusCode, Uri, header::HOST},
    response::IntoResponse,
};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::TokioExecutor,
};
use once_cell::sync::Lazy;

use crate::{
    AppError, AppResult, ratelimit::token_bucket::RateLimitResult, state::AppState,
    web::handlers::rate_limits::extract_client_ip,
};

const MAX_PROXY_BODY_BYTES: usize = 10 * 1024 * 1024;

static PROXY_CLIENT: Lazy<Client<HttpConnector, Full<Bytes>>> =
    Lazy::new(|| Client::builder(TokioExecutor::new()).build(HttpConnector::new()));

pub async fn proxy_tunnel_request(
    State(state): State<AppState>,
    request: Request<Body>,
) -> Response<Body> {
    match proxy_tunnel_request_impl(state, request).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

async fn proxy_tunnel_request_impl(
    state: AppState,
    request: Request<Body>,
) -> AppResult<Response<Body>> {
    let host = request
        .headers()
        .get(HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();

    let Some(subdomain) = extract_tunnel_subdomain(&host, &state.config.base_domain) else {
        return Ok((StatusCode::NOT_FOUND, "Not found").into_response());
    };

    let client_ip = extract_client_ip(request.headers());
    match state.rate_limiter.check(&subdomain, &client_ip).await {
        RateLimitResult::Allowed => {
            state.metrics.inc_ratelimit_allowed(&subdomain);
        }
        RateLimitResult::Limited { retry_after_ms } => {
            state.metrics.inc_ratelimit_rejected(&subdomain);
            return Err(AppError::RateLimited { retry_after_ms });
        }
        RateLimitResult::Blocked { .. } => {
            state.metrics.inc_ratelimit_rejected(&subdomain);
            return Err(AppError::IpBlocked);
        }
    }

    let tunnel = match state.registry.get(&subdomain).await {
        Some(tunnel) => tunnel,
        None => {
            return Ok((
                StatusCode::SERVICE_UNAVAILABLE,
                "Tunnel is not connected. Please start the SSH tunnel.",
            )
                .into_response());
        }
    };

    let local_port = tunnel.local_port;
    let (parts, body) = request.into_parts();
    let mut headers = parts.headers;
    rewrite_forward_headers(&mut headers, &host, &client_ip)?;

    let path_and_query = parts
        .uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or("/");
    let target_uri: Uri = format!("http://127.0.0.1:{local_port}{path_and_query}")
        .parse()
        .map_err(|err| AppError::Internal(anyhow::anyhow!("invalid proxy URI: {err}")))?;

    let body = to_bytes(body, MAX_PROXY_BODY_BYTES)
        .await
        .map_err(|err| AppError::Validation(format!("invalid request body: {err}")))?;

    let mut upstream_request = Request::builder()
        .method(parts.method)
        .uri(target_uri)
        .version(parts.version)
        .body(Full::new(body))
        .map_err(|err| {
            AppError::Internal(anyhow::anyhow!("failed to build upstream request: {err}"))
        })?;
    *upstream_request.headers_mut() = headers;

    let upstream_response = PROXY_CLIENT
        .request(upstream_request)
        .await
        .map_err(|err| {
            AppError::Internal(anyhow::anyhow!(
                "proxy request failed for subdomain {subdomain}: {err}"
            ))
        })?;

    let (parts, body) = upstream_response.into_parts();
    let body = body
        .collect()
        .await
        .map_err(|err| AppError::Internal(anyhow::anyhow!("read upstream response failed: {err}")))?
        .to_bytes();

    let mut response = Response::builder()
        .status(parts.status)
        .body(Body::from(body))
        .map_err(|err| {
            AppError::Internal(anyhow::anyhow!("failed to build proxy response: {err}"))
        })?;

    for (name, value) in &parts.headers {
        if !is_hop_by_hop_header(name) {
            response.headers_mut().append(name.clone(), value.clone());
        }
    }

    Ok(response)
}

fn rewrite_forward_headers(headers: &mut HeaderMap, host: &str, client_ip: &str) -> AppResult<()> {
    remove_hop_by_hop_headers(headers);
    append_forwarded_for(headers, client_ip)?;

    headers.insert(
        HeaderName::from_static("x-forwarded-host"),
        HeaderValue::from_str(host).map_err(|err| {
            AppError::Validation(format!("invalid host value for forwarding: {err}"))
        })?,
    );
    headers.insert(
        HeaderName::from_static("x-forwarded-proto"),
        headers
            .get("x-forwarded-proto")
            .cloned()
            .unwrap_or_else(|| HeaderValue::from_static("http")),
    );

    Ok(())
}

fn append_forwarded_for(headers: &mut HeaderMap, client_ip: &str) -> AppResult<()> {
    let key = HeaderName::from_static("x-forwarded-for");
    let combined = headers
        .get(&key)
        .and_then(|v| v.to_str().ok())
        .map(|existing| {
            if existing.trim().is_empty() {
                client_ip.to_string()
            } else {
                format!("{existing}, {client_ip}")
            }
        })
        .unwrap_or_else(|| client_ip.to_string());

    let value = HeaderValue::from_str(&combined)
        .map_err(|err| AppError::Validation(format!("invalid x-forwarded-for header: {err}")))?;
    headers.insert(key, value);
    Ok(())
}

fn remove_hop_by_hop_headers(headers: &mut HeaderMap) {
    let keys: Vec<_> = headers.keys().cloned().collect();
    for key in keys {
        if is_hop_by_hop_header(&key) {
            headers.remove(key);
        }
    }
}

fn is_hop_by_hop_header(name: &HeaderName) -> bool {
    matches!(
        name.as_str().to_ascii_lowercase().as_str(),
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
    )
}

fn extract_tunnel_subdomain(host_header: &str, base_domain: &str) -> Option<String> {
    let host = host_header
        .split(':')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if host.is_empty() {
        return None;
    }

    if host == "localhost" || host == "api.localhost" {
        return None;
    }

    if let Some(stripped) = host.strip_suffix(".localhost") {
        if stripped.is_empty() || stripped == "api" {
            return None;
        }
        return Some(stripped.to_string());
    }

    if let Some(stripped) = host.strip_suffix(&format!(".{base_domain}")) {
        let sub = stripped.trim_end_matches('.');
        if sub.is_empty() || sub == "api" || sub.contains('.') {
            return None;
        }
        return Some(sub.to_string());
    }

    None
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, header};

    use super::{append_forwarded_for, extract_tunnel_subdomain};

    #[test]
    fn test_extract_tunnel_subdomain_localhost() {
        assert_eq!(
            extract_tunnel_subdomain("demo.localhost:3000", "localhost"),
            Some("demo".to_string())
        );
        assert_eq!(extract_tunnel_subdomain("localhost", "localhost"), None);
        assert_eq!(extract_tunnel_subdomain("api.localhost", "localhost"), None);
    }

    #[test]
    fn test_extract_tunnel_subdomain_base_domain() {
        assert_eq!(
            extract_tunnel_subdomain("demo.example.com", "example.com"),
            Some("demo".to_string())
        );
        assert_eq!(
            extract_tunnel_subdomain("api.example.com", "example.com"),
            None
        );
        assert_eq!(
            extract_tunnel_subdomain("foo.bar.example.com", "example.com"),
            None
        );
    }

    #[test]
    fn test_append_forwarded_for() {
        let mut headers = HeaderMap::new();
        headers.insert(header::FORWARDED, "for=1.1.1.1".parse().expect("valid"));
        append_forwarded_for(&mut headers, "2.2.2.2").expect("append to empty x-forwarded-for");
        assert_eq!(
            headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()),
            Some("2.2.2.2")
        );

        append_forwarded_for(&mut headers, "3.3.3.3").expect("append existing x-forwarded-for");
        assert_eq!(
            headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()),
            Some("2.2.2.2, 3.3.3.3")
        );
    }
}
