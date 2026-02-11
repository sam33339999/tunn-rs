use axum::{
    Router,
    body::Body,
    extract::State,
    http::{HeaderMap, Method, Request, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};

use crate::state::AppState;

const ACK_PATH: &str = "/_tunn/ack";

pub fn maybe_apply_phishing_interstitial(router: Router, state: AppState, enabled: bool) -> Router {
    if enabled {
        router.layer(middleware::from_fn_with_state(state, phishing_interstitial))
    } else {
        router
    }
}

async fn phishing_interstitial(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();

    let Some(subdomain) = extract_tunnel_subdomain(host, &state.config.base_domain) else {
        return next.run(request).await;
    };

    if request.method() == Method::POST && request.uri().path() == ACK_PATH {
        let next_path =
            extract_next_param(request.uri().query()).unwrap_or_else(|| "/".to_string());

        let cookie = format!(
            "{}_{}=1; Path=/; Max-Age=2592000; HttpOnly; SameSite=Lax",
            "_tunn_ack", subdomain
        );

        return (
            StatusCode::SEE_OTHER,
            [(header::SET_COOKIE, cookie), (header::LOCATION, next_path)],
        )
            .into_response();
    }

    let cookie_name = format!("_tunn_ack_{}", subdomain);
    if has_cookie(request.headers(), &cookie_name) {
        return next.run(request).await;
    }

    let current_path = request
        .uri()
        .path_and_query()
        .map(|v| v.as_str().to_string())
        .unwrap_or_else(|| "/".to_string());

    let body = render_warning_html(&subdomain, &current_path);
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        body,
    )
        .into_response()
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

fn has_cookie(headers: &HeaderMap, key: &str) -> bool {
    let Some(raw_cookie) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) else {
        return false;
    };

    raw_cookie
        .split(';')
        .filter_map(|part| {
            let mut kv = part.trim().splitn(2, '=');
            let k = kv.next()?.trim();
            let v = kv.next().unwrap_or("1").trim();
            Some((k, v))
        })
        .any(|(k, v)| k == key && v == "1")
}

fn extract_next_param(query: Option<&str>) -> Option<String> {
    let query = query?;

    for kv in query.split('&') {
        let mut parts = kv.splitn(2, '=');
        let key = parts.next().unwrap_or_default();
        let value = parts.next().unwrap_or_default();
        if key == "next" {
            let decoded = urlencoding::decode(value).ok()?.to_string();
            return Some(if decoded.starts_with('/') {
                decoded
            } else {
                "/".to_string()
            });
        }
    }

    None
}

fn render_warning_html(subdomain: &str, next_path: &str) -> String {
    let safe_subdomain = html_escape(subdomain);
    let safe_next = urlencoding::encode(next_path);

    format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Security warning</title>
    <style>
      body {{
        font-family: "IBM Plex Sans", sans-serif;
        margin: 0;
        background: #f7efe3;
        color: #20180f;
        min-height: 100vh;
        display: grid;
        place-items: center;
      }}
      .card {{
        max-width: 620px;
        background: #fff;
        border: 1px solid #d8c8b2;
        border-radius: 14px;
        padding: 24px;
        box-shadow: 0 10px 30px rgba(0,0,0,0.08);
      }}
      h1 {{ margin-top: 0; }}
      code {{ background: #f2f0ed; padding: 2px 6px; border-radius: 6px; }}
      button {{
        margin-top: 12px;
        border: 0;
        background: #0d6e6e;
        color: #fff;
        padding: 10px 14px;
        border-radius: 9px;
        cursor: pointer;
      }}
    </style>
  </head>
  <body>
    <div class="card">
      <h1>Security warning</h1>
      <p>You are visiting a user-generated tunnel endpoint for <code>{safe_subdomain}</code>.</p>
      <p>Make sure you trust this URL before continuing.</p>
      <form method="POST" action="/_tunn/ack?next={safe_next}">
        <button type="submit">I understand, continue</button>
      </form>
    </div>
  </body>
</html>
"#
    )
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, header};

    use super::{extract_next_param, extract_tunnel_subdomain, has_cookie};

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
    }

    #[test]
    fn test_has_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            "_tunn_ack_demo=1; other=value"
                .parse()
                .expect("valid cookie"),
        );
        assert!(has_cookie(&headers, "_tunn_ack_demo"));
        assert!(!has_cookie(&headers, "_tunn_ack_other"));
    }

    #[test]
    fn test_extract_next_param() {
        assert_eq!(
            extract_next_param(Some("next=%2Fabc%3Fx%3D1")),
            Some("/abc?x=1".to_string())
        );
        assert_eq!(extract_next_param(Some("foo=bar")), None);
    }
}
