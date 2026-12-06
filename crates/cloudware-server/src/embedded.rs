//! The production console is compiled into the server binary.
//!
//! `rust-embed` reads `web/dist` at build time. The release workflow builds the
//! Vite bundle before Cargo, so a downloaded `cloudware` binary contains the
//! complete panel and does not depend on a sibling `web/dist` directory.

use axum::body::Body;
use axum::http::{header, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
struct Assets;

pub async fn spa(uri: Uri) -> Response {
    let requested = uri.path().trim_start_matches('/');
    let requested = if requested.is_empty() {
        "index.html"
    } else {
        requested
    };

    let mut name = requested;
    let mut content = Assets::get(name);
    let mut fallback = false;
    if content.is_none() {
        name = "index.html";
        content = Assets::get(name);
        fallback = true;
    }

    let Some(content) = content else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "CloudWare console is not embedded in this build.",
        )
            .into_response();
    };

    let mime = mime_guess::from_path(name)
        .first_or_octet_stream()
        .essence_str()
        .to_string();
    let cache = if fallback || name == "index.html" {
        "no-cache"
    } else if name.starts_with("assets/") {
        // Vite fingerprints every asset under assets/.
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    };

    let mut response = Response::new(Body::from(content.data.into_owned()));
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&mime) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}
