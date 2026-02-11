use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode, header},
    response::{Html, IntoResponse, Response},
};

use crate::{state::AppState, web::handlers::proxy};

pub async fn page() -> Html<&'static str> {
    Html(include_str!("../playground.html"))
}

pub async fn css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../playground.css"),
    )
}

pub async fn js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        include_str!("../playground.js"),
    )
}

pub async fn root(State(state): State<AppState>, request: Request<Body>) -> Response {
    let response = proxy::proxy_tunnel_request(State(state), request).await;
    if response.status() == StatusCode::NOT_FOUND {
        page().await.into_response()
    } else {
        response
    }
}
