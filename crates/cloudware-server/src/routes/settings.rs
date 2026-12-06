use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{authorize_store, Auth, ClientIp};
use crate::crypto::random_token;
use crate::db;
use crate::error::AppError;
use crate::models::{EmailOutboxRow, Store, StoreDomain};
use crate::net::resolve_public_url;
use crate::services::{email, notifications};
use crate::state::AppState;
use crate::util::{normalize_email, valid_email};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/stores/{store_id}/domain",
            get(get_domain).put(upsert_domain).delete(delete_domain),
        )
        .route("/stores/{store_id}/domain/verify", post(verify_domain))
        .route("/stores/{store_id}/email/test", post(test_email))
        .route("/stores/{store_id}/email/outbox", get(list_outbox))
        .route(
            "/stores/{store_id}/notifications/test",
            post(test_notifications),
        )
}

fn domain_value(domain: &StoreDomain, public_url: &str, cname_target: Option<&str>) -> Value {
    let direct_target = public_url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_string();
    json!({
        "domain": domain.domain,
        "status": domain.status,
        "verification_token": domain.verification_token,
        "record_type": "CNAME",
        "record_name": domain.domain,
        "record_value": cname_target.map(ToOwned::to_owned).unwrap_or(direct_target),
        "record_proxied": cname_target.is_some(),
        "well_known_url": format!("https://{}/.well-known/cloudware-domain.txt", domain.domain),
        "last_error": domain.last_error,
        "last_checked_at": domain.last_checked_at,
        "created_at": domain.created_at,
    })
}

async fn load_domain(state: &AppState, store_id: &str) -> Result<Option<StoreDomain>, AppError> {
    sqlx::query_as::<_, StoreDomain>("SELECT * FROM store_domains WHERE store_id = ?")
        .bind(store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading domain"))
}

async fn get_domain(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    auth.user()?;
    let domain = load_domain(&state, &store_id).await?;
    Ok(Json(json!({
        "domain": domain.as_ref().map(|entry| {
            domain_value(
                entry,
                &state.config.public_url,
                state.config.domain_cname_target.as_deref(),
            )
        }),
    })))
}

fn normalize_domain(raw: &str) -> Result<String, AppError> {
    let mut domain = raw.trim().to_ascii_lowercase();
    for prefix in ["https://", "http://"] {
        if let Some(stripped) = domain.strip_prefix(prefix) {
            domain = stripped.to_string();
            break;
        }
    }
    domain = domain
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_string();
    if domain.starts_with('[') || domain.parse::<std::net::IpAddr>().is_ok() {
        return Err(AppError::validation("Use a domain name, not an IP address."));
    }
    if domain.len() < 4 || domain.len() > 253 || !domain.contains('.') {
        return Err(AppError::validation("Enter a valid domain, for example shop.example.com."));
    }
    if domain == "localhost" || domain.ends_with(".localhost") || domain.ends_with(".local") {
        return Err(AppError::validation("Local domains cannot be verified publicly."));
    }
    for label in domain.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(AppError::validation("This domain contains an invalid label."));
        }
    }
    if domain.split('.').next().is_some_and(|label| !label.starts_with("xn--") && !label.is_ascii()) {
        return Err(AppError::validation(
            "Use the punycode (xn--) form for internationalized domains.",
        ));
    }
    Ok(domain)
}

#[derive(Deserialize)]
struct DomainRequest {
    domain: String,
}

async fn upsert_domain(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<DomainRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    auth.user()?;
    let domain = normalize_domain(&payload.domain)?;
    let id = uuid::Uuid::new_v4().to_string();
    let token = random_token("cw-domain-", 24);
    let now = db::now();
    sqlx::query(
        "INSERT INTO store_domains
         (id, store_id, domain, verification_token, status, created_at, updated_at)
         VALUES (?, ?, ?, ?, 'pending', ?, ?)
         ON CONFLICT(store_id) DO UPDATE SET
           domain = excluded.domain,
           verification_token = excluded.verification_token,
           status = 'pending',
           last_error = NULL,
           last_checked_at = NULL,
           updated_at = excluded.updated_at",
    )
    .bind(&id)
    .bind(&store_id)
    .bind(&domain)
    .bind(&token)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "saving domain"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "domain.updated",
        Some(&domain),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let saved = load_domain(&state, &store_id)
        .await?
        .ok_or_else(|| AppError::internal(anyhow::anyhow!("domain disappeared")))?;
    Ok(Json(json!({
        "domain": domain_value(
            &saved,
            &state.config.public_url,
            state.config.domain_cname_target.as_deref(),
        ),
        "dns": {
            "record_type": "CNAME",
            "host": saved.domain,
            "value": state.config.domain_cname_target.clone().unwrap_or_else(|| {
                state
                    .config
                    .public_url
                    .split("://")
                    .nth(1)
                    .unwrap_or(&state.config.public_url)
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .to_string()
            }),
            "alternative": "If your DNS provider does not support CNAME on the apex, use an ALIAS/ANAME record."
        }
    })))
}

async fn delete_domain(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    auth.user()?;
    sqlx::query("DELETE FROM store_domains WHERE store_id = ?")
        .bind(&store_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "deleting domain"))?;
    Ok(Json(json!({"ok": true})))
}

async fn verify_domain(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    auth.user()?;
    let domain = load_domain(&state, &store_id)
        .await?
        .ok_or_else(|| AppError::not_found("No domain is configured for this store."))?;
    let url = format!(
        "https://{}/.well-known/cloudware-domain.txt",
        domain.domain
    );

    // Resolve once, refuse non-public addresses, and pin the validated address
    // in the HTTP client. Pinning prevents a second DNS answer from rebinding
    // the verification request to an internal service. Redirects are disabled
    // for the same reason.
    let pinned = resolve_public_url(&url, false).await;
    let (status, error) = match pinned {
        Err(message) => ("error", Some(message)),
        Ok((target, host, address)) => {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .resolve(&host, address)
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| AppError::internal(anyhow::anyhow!(e)))?;
        match client.get(target).send().await {
            Ok(response) if response.status().is_success() => {
                if response.content_length().is_some_and(|len| len > 4_096) {
                    ("error", Some("The verification file is unexpectedly large.".to_string()))
                } else {
                    let mut body = Vec::with_capacity(256);
                    let mut response = response;
                    while body.len() < 4_096 {
                        match response.chunk().await {
                            Ok(Some(chunk)) => {
                                let remaining = 4_096 - body.len();
                                body.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
                            }
                            Ok(None) => break,
                            Err(_) => break,
                        }
                    }
                    let body = String::from_utf8_lossy(&body);
                    if body.trim() == domain.verification_token {
                        ("active", None)
                    } else {
                        ("error", Some("The verification file does not contain the expected token.".to_string()))
                    }
                }
            }
            Ok(response) => (
                "error",
                Some(match response.status().as_u16() {
                    404 => "The verification file was not found. Make sure the domain points to this CloudWare instance.".to_string(),
                    301 | 302 | 303 | 307 | 308 => "The domain redirects. Disable the redirect and point it directly to CloudWare.".to_string(),
                    _ => "The domain responded with an error.".to_string(),
                }),
            ),
            Err(e) => (
                "error",
                Some(if e.is_timeout() {
                    "The domain did not respond within 15 seconds.".to_string()
                } else {
                    "Could not reach the domain. Check its DNS record.".to_string()
                }),
            ),
        }
        }
    };
    let now = db::now();
    sqlx::query(
        "UPDATE store_domains SET status = ?, last_error = ?, last_checked_at = ?, updated_at = ? WHERE id = ?",
    )
    .bind(status)
    .bind(error.as_deref())
    .bind(&now)
    .bind(&now)
    .bind(&domain.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating domain status"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "domain.verified",
        Some(&domain.domain),
        json!({"status": status, "error": error}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let saved = load_domain(&state, &store_id)
        .await?
        .ok_or_else(|| AppError::internal(anyhow::anyhow!("domain disappeared")))?;
    Ok(Json(json!({
        "domain": domain_value(
            &saved,
            &state.config.public_url,
            state.config.domain_cname_target.as_deref(),
        ),
        "ok": status == "active",
        "message": if status == "active" {
            "Domain verified. It now serves this storefront."
        } else {
            "Verification failed. Check the DNS record and try again."
        }
    })))
}

/// Served on every host. A pending or active custom domain can prove ownership
/// by returning this random token over HTTPS.
pub async fn domain_well_known(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let host = host.split(':').next().unwrap_or_default().trim_end_matches('.');
    if host.is_empty() {
        return Err(AppError::not_found("Unknown domain."));
    }
    let token: Option<String> = sqlx::query_scalar(
        "SELECT verification_token FROM store_domains WHERE domain = ? COLLATE NOCASE",
    )
    .bind(host)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading domain token"))?;
    let token = token.ok_or_else(|| AppError::not_found("Unknown domain."))?;
    let mut response = (StatusCode::OK, token).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[derive(Deserialize)]
struct TestEmailRequest {
    recipient: String,
}

async fn test_email(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<TestEmailRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    auth.user()?;
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    let recipient = normalize_email(&payload.recipient);
    if !valid_email(&recipient) {
        return Err(AppError::validation("Enter a valid recipient address."));
    }
    email::send_test(&state, &store, &recipient).await?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "email.tested",
        Some(&recipient),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({"ok": true, "message": "Test e-mail sent."})))
}

async fn list_outbox(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    auth.user()?;
    let rows = sqlx::query_as::<_, EmailOutboxRow>(
        "SELECT * FROM email_outbox WHERE store_id = ? ORDER BY created_at DESC LIMIT 50",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading e-mail outbox"))?;
    let mut values = Vec::with_capacity(rows.len());
    for row in &rows {
        values.push(email::outbox_value(&state, row).await);
    }
    Ok(Json(json!({"messages": values})))
}

async fn test_notifications(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    auth.user()?;
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    notifications::test(&state, &store).await?;
    Ok(Json(json!({"ok": true, "message": "Test notification sent."})))
}
