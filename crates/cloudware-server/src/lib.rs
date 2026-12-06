use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

pub mod auth;
pub mod config;
pub mod crypto;
pub mod db;
pub mod error;
pub mod models;
pub mod net;
pub mod routes;
pub mod services;
pub mod state;
pub mod theme;
pub mod util;

use state::AppState;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .nest("/v1", routes::api_v1())
        .nest("/public", routes::public::router())
        .fallback(api_not_found);

    let cors = build_cors(&state.config.cors_origins);

    let app = Router::new()
        .route("/healthz", get(health))
        .route("/api/health", get(health))
        .route(
            "/.well-known/cloudware-domain.txt",
            get(routes::settings::domain_well_known),
        )
        .route("/embed.js", get(embed_script))
        .nest("/api", api)
        .route("/mcp", get(routes::mcp::mcp_get).post(routes::mcp::mcp_post))
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .layer(axum::middleware::from_fn(security_headers))
        // Do not put URLs in tracing spans: order and support URLs contain
        // capability tokens. Method-only traces keep a usable audit signal
        // without leaking credentials into log collectors.
        .layer(TraceLayer::new_for_http().make_span_with(
            |request: &axum::http::Request<axum::body::Body>| {
                tracing::info_span!("http", method = %request.method())
            },
        ))
        .layer(CompressionLayer::new())
        .layer(cors)
        .with_state(state.clone());

    // Serve the built SPA when present; APIs and MCP are matched first. Router
    // layers do not wrap a fallback service in axum, so security headers are
    // applied to the static service explicitly as well.
    let dist = std::path::Path::new("web/dist");
    if dist.join("index.html").exists() {
        let serve = ServeDir::new(dist).fallback(ServeFile::new(dist.join("index.html")));
        let serve = tower::ServiceBuilder::new()
            .layer(axum::middleware::from_fn(security_headers))
            .service(serve);
        app.fallback_service(serve)
    } else {
        app.fallback(spa_missing)
    }
}

fn build_cors(origins: &[String]) -> CorsLayer {
    let allow = if origins.iter().any(|o| o == "*") {
        AllowOrigin::any()
    } else {
        let parsed: Vec<HeaderValue> = origins
            .iter()
            .filter_map(|o| HeaderValue::from_str(o).ok())
            .collect();
        AllowOrigin::list(parsed)
    };
    CorsLayer::new()
        .allow_origin(allow)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::ACCEPT,
            header::ORIGIN,
            header::USER_AGENT,
            axum::http::HeaderName::from_static("x-csrf-token"),
            axum::http::HeaderName::from_static("idempotency-key"),
            axum::http::HeaderName::from_static("x-app-secret"),
            axum::http::HeaderName::from_static("mcp-session-id"),
            axum::http::HeaderName::from_static("x-cloudware-signature"),
        ])
        .expose_headers([
            axum::http::HeaderName::from_static("mcp-session-id"),
            axum::http::HeaderName::from_static("x-request-id"),
        ])
}

async fn security_headers(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let path = request.uri().path().to_string();
    let embeddable = path.starts_with("/embed");
    let sensitive = path.starts_with("/api/") || path == "/mcp";
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if sensitive {
        // API responses can contain session data, order tokens and customer
        // records. Never let a browser or shared proxy cache them.
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    } else if headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"))
    {
        // The SPA shell must be revalidated so a deployment never serves an
        // index referencing chunks that no longer exist. Hashed assets keep
        // their normal long-lived caching.
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::HeaderName::from_static("x-permitted-cross-domain-policies"),
        HeaderValue::from_static("none"),
    );
    headers.insert(
        header::HeaderName::from_static("x-dns-prefetch-control"),
        HeaderValue::from_static("off"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static(
            "camera=(), microphone=(), geolocation=(), payment=(self), interest-cohort=(), browsing-topics=()",
        ),
    );
    if embeddable {
        headers.remove(header::X_FRAME_OPTIONS);
        headers.insert(
            header::HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; script-src 'self' https://challenges.cloudflare.com https://js.hcaptcha.com; connect-src 'self' https://challenges.cloudflare.com https://hcaptcha.com; frame-src 'self' https://challenges.cloudflare.com https://newassets.hcaptcha.com; frame-ancestors *; base-uri 'self'; form-action 'self'",
            ),
        );
    } else {
        headers.insert(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        );
        headers.insert(
            header::HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; script-src 'self' https://challenges.cloudflare.com https://js.hcaptcha.com; connect-src 'self' http://localhost:5173 ws://localhost:5173 https://challenges.cloudflare.com https://hcaptcha.com; frame-src 'self' https://challenges.cloudflare.com https://newassets.hcaptcha.com; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
            ),
        );
    }
    response
}

async fn embed_script() -> Response {
    let script = r#"(function () {
  var script = document.currentScript;
  if (!script) return;
  var store = script.getAttribute('data-store');
  if (!store) { console.error('[CloudWare] data-store is required'); return; }
  var base = new URL(script.src);
  var mount = document.createElement('div');
  mount.setAttribute('data-cloudware-embed', store);
  var iframe = document.createElement('iframe');
  iframe.src = base.origin + '/embed/' + encodeURIComponent(store);
  iframe.title = 'CloudWare checkout';
  iframe.loading = 'lazy';
  iframe.allow = 'payment *; clipboard-write';
  iframe.style.width = '100%';
  iframe.style.border = '0';
  iframe.style.display = 'block';
  iframe.style.height = (script.getAttribute('data-height') || '720') + 'px';
  iframe.style.borderRadius = script.getAttribute('data-radius') || '16px';
  iframe.style.background = 'transparent';
  mount.appendChild(iframe);
  script.parentNode.insertBefore(mount, script.nextSibling);
  window.addEventListener('message', function (event) {
    if (event.origin !== base.origin || event.source !== iframe.contentWindow) return;
    var data = event.data || {};
    if (data.type === 'cloudware:resize' && Number(data.height) > 0) {
      iframe.style.height = Math.max(560, Math.min(Number(data.height), 4000)) + 'px';
    }
    if (data.type === 'cloudware:redirect' && typeof data.url === 'string') {
      if (data.url.indexOf(base.origin + '/') === 0) {
        window.location.assign(data.url);
      }
    }
  });
})();"#;
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        script,
    )
        .into_response()
}

async fn health(State(state): State<AppState>) -> Response {
    let database_ok = sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .is_ok();
    let status = if database_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let mut response = (status, Json(json!({
        "status": if database_ok { "ok" } else { "degraded" },
        "service": "cloudware",
        "version": VERSION,
        "database": if database_ok { "ok" } else { "unavailable" },
        "time": crate::db::now(),
    })))
        .into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn api_not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({"error": {"code": "not_found", "message": "API route not found."}})),
    )
        .into_response()
}

async fn spa_missing() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        r#"<!doctype html><html lang="fr"><head><meta charset="utf-8"><title>CloudWare</title>
        <style>body{background:#06080f;color:#dbeafe;font-family:ui-sans-serif,system-ui;display:grid;place-items:center;height:100vh;margin:0}
        code{background:#111827;padding:.2rem .45rem;border-radius:.35rem}a{color:#22d3ee}</style></head>
        <body><main style="max-width:640px;padding:2rem"><h1>CloudWare API is running.</h1>
        <p>The web console has not been built yet. Run <code>cd web &amp;&amp; npm install &amp;&amp; npm run build</code>,
        or use the Vite dev server on <a href="http://localhost:5173">localhost:5173</a>.</p>
        <p>Health: <a href="/healthz">/healthz</a> · API: <code>/api/v1</code> · MCP: <code>/mcp</code></p></main></body></html>"#,
    )
        .into_response()
}

pub fn shared_state(state: AppState) -> Arc<AppState> {
    Arc::new(state)
}
