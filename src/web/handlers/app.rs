use axum::{
    http::header,
    response::{Html, IntoResponse},
};

pub async fn page() -> Html<&'static str> {
    Html(include_str!("../app.html"))
}

pub async fn css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../app.css"),
    )
}

pub async fn js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        include_str!("../app.js"),
    )
}
