use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{authorize_store, Auth, ClientIp};
use crate::crypto::{generate_api_key, random_token};
use crate::db;
use crate::error::AppError;
use crate::models::{ApiKey, WebhookEndpoint};
use crate::services::webhooks;
use crate::state::AppState;
use crate::util::valid_http_url;

pub const AVAILABLE_SCOPES: &[&str] = &[
    "store:read",
    "store:write",
    "products:read",
    "products:write",
    "orders:read",
    "orders:write",
    "licenses:read",
    "licenses:write",
    "analytics:read",
    "webhooks:write",
    "support:read",
    "support:write",
];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/stores/{store_id}/api-keys",
            get(list_api_keys).post(create_api_key),
        )
        .route(
            "/stores/{store_id}/api-keys/{key_id}",
            delete(revoke_api_key),
        )
        .route(
            "/stores/{store_id}/webhooks",
            get(list_webhooks).post(create_webhook),
        )
        .route(
            "/stores/{store_id}/webhooks/{webhook_id}",
            patch(update_webhook).delete(delete_webhook),
        )
        .route(
            "/stores/{store_id}/webhooks/{webhook_id}/test",
            post(test_webhook),
        )
        .route(
            "/stores/{store_id}/webhooks/{webhook_id}/rotate-secret",
            post(rotate_webhook_secret),
        )
        .route(
            "/stores/{store_id}/webhooks/{webhook_id}/deliveries",
            get(webhook_deliveries),
        )
}

fn api_key_value(key: &ApiKey) -> Value {
    json!({
        "id": key.id,
        "name": key.name,
        "prefix": key.prefix,
        "masked": format!("cw_{}_••••••••", key.prefix),
        "scopes": serde_json::from_str::<Vec<String>>(&key.scopes).unwrap_or_default(),
        "last_used_at": key.last_used_at,
        "expires_at": key.expires_at,
        "revoked_at": key.revoked_at,
        "created_at": key.created_at,
    })
}

async fn list_api_keys(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    auth.user()?;
    let keys = sqlx::query_as::<_, ApiKey>(
        "SELECT * FROM api_keys WHERE store_id = ? ORDER BY created_at DESC",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading API keys"))?;
    Ok(Json(json!({
        "api_keys": keys.iter().map(api_key_value).collect::<Vec<_>>(),
        "available_scopes": AVAILABLE_SCOPES,
    })))
}

#[derive(Deserialize)]
struct CreateApiKeyRequest {
    name: String,
    scopes: Vec<String>,
    expires_in_days: Option<i64>,
}

async fn create_api_key(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<CreateApiKeyRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    auth.user()?;
    let name = payload.name.trim().to_string();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::validation("Key name must be 1-80 characters."));
    }
    if payload.scopes.is_empty() {
        return Err(AppError::validation("Select at least one scope."));
    }
    for scope in &payload.scopes {
        if scope != "*" && !AVAILABLE_SCOPES.contains(&scope.as_str()) {
            return Err(AppError::validation(format!("Unknown scope `{scope}`.")));
        }
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM api_keys WHERE store_id = ? AND revoked_at IS NULL")
        .bind(&store_id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
    if count >= 25 {
        return Err(AppError::conflict("This store can have up to 25 active API keys."));
    }
    let pair = generate_api_key();
    let id = uuid::Uuid::new_v4().to_string();
    let expires_at = payload
        .expires_in_days
        .filter(|d| *d > 0)
        .map(db::now_plus_days);
    sqlx::query(
        "INSERT INTO api_keys (id, store_id, name, prefix, secret_hash, scopes, expires_at, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&store_id)
    .bind(&name)
    .bind(&pair.prefix)
    .bind(&pair.secret_hash)
    .bind(serde_json::to_string(&payload.scopes)?)
    .bind(&expires_at)
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating API key"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "api_key.created",
        Some(&id),
        json!({"name": name, "scopes": payload.scopes}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let key = sqlx::query_as::<_, ApiKey>("SELECT * FROM api_keys WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading API key"))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "api_key": api_key_value(&key),
            "token": pair.token,
            "warning": "Copy this token now. CloudWare only stores its hash."
        })),
    ))
}

async fn revoke_api_key(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, key_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    auth.user()?;
    let affected = sqlx::query(
        "UPDATE api_keys SET revoked_at = ? WHERE id = ? AND store_id = ? AND revoked_at IS NULL",
    )
    .bind(db::now())
    .bind(&key_id)
    .bind(&store_id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "revoking API key"))?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Active API key not found."));
    }
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "api_key.revoked",
        Some(&key_id),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({"ok": true})))
}

fn webhook_value(endpoint: &WebhookEndpoint) -> Value {
    json!({
        "id": endpoint.id,
        "url": endpoint.url,
        "description": endpoint.description,
        "events": serde_json::from_str::<Vec<String>>(&endpoint.events).unwrap_or_default(),
        "active": endpoint.active,
        "secret_masked": "whsec_••••••••",
        "created_at": endpoint.created_at,
    })
}

async fn list_webhooks(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    auth.user()?;
    let endpoints = sqlx::query_as::<_, WebhookEndpoint>(
        "SELECT * FROM webhook_endpoints WHERE store_id = ? ORDER BY created_at DESC",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading webhooks"))?;
    Ok(Json(json!({
        "webhooks": endpoints.iter().map(webhook_value).collect::<Vec<_>>(),
        "events": webhooks::EVENTS,
    })))
}

#[derive(Deserialize)]
struct CreateWebhookRequest {
    url: String,
    description: Option<String>,
    events: Vec<String>,
    active: Option<bool>,
}

fn validate_events(events: &[String]) -> Result<(), AppError> {
    if events.is_empty() {
        return Err(AppError::validation("Select at least one event."));
    }
    for event in events {
        if event != "*" && !webhooks::EVENTS.contains(&event.as_str()) {
            return Err(AppError::validation(format!("Unknown event `{event}`.")));
        }
    }
    Ok(())
}

async fn create_webhook(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<CreateWebhookRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "webhooks:write").await?;
    auth.user()?;
    if !valid_http_url(&payload.url) {
        return Err(AppError::validation("Webhook URL must be http(s)."));
    }
    webhooks::validate_url(&state, &payload.url).await?;
    validate_events(&payload.events)?;
    let secret = format!("whsec_{}", random_token("", 32));
    let secret_enc = state
        .vault
        .encrypt(&secret)
        .map_err(|e| AppError::internal(e.context("encrypting webhook secret")))?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO webhook_endpoints (id, store_id, url, description, secret_enc, events, active, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&store_id)
    .bind(payload.url.trim())
    .bind(payload.description.unwrap_or_default())
    .bind(secret_enc)
    .bind(serde_json::to_string(&payload.events)?)
    .bind(payload.active.unwrap_or(true))
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating webhook"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "webhook.created",
        Some(&id),
        json!({"url": payload.url}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let endpoint = sqlx::query_as::<_, WebhookEndpoint>(
        "SELECT * FROM webhook_endpoints WHERE id = ?",
    )
    .bind(&id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading webhook"))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "webhook": webhook_value(&endpoint),
            "secret": secret,
            "warning": "Use this secret to verify X-CloudWare-Signature. It is only shown once."
        })),
    ))
}

#[derive(Deserialize)]
struct UpdateWebhookRequest {
    url: Option<String>,
    description: Option<String>,
    events: Option<Vec<String>>,
    active: Option<bool>,
}

async fn update_webhook(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, webhook_id)): Path<(String, String)>,
    Json(payload): Json<UpdateWebhookRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "webhooks:write").await?;
    auth.user()?;
    let mut endpoint = sqlx::query_as::<_, WebhookEndpoint>(
        "SELECT * FROM webhook_endpoints WHERE id = ? AND store_id = ?",
    )
    .bind(&webhook_id)
    .bind(&store_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading webhook"))?
    .ok_or_else(|| AppError::not_found("Webhook not found."))?;
    if let Some(url) = payload.url {
        if !valid_http_url(&url) {
            return Err(AppError::validation("Webhook URL must be http(s)."));
        }
        webhooks::validate_url(&state, &url).await?;
        endpoint.url = url;
    }
    if let Some(description) = payload.description {
        endpoint.description = description;
    }
    if let Some(events) = payload.events {
        validate_events(&events)?;
        endpoint.events = serde_json::to_string(&events)?;
    }
    if let Some(active) = payload.active {
        endpoint.active = active;
    }
    sqlx::query(
        "UPDATE webhook_endpoints SET url = ?, description = ?, events = ?, active = ? WHERE id = ?",
    )
    .bind(&endpoint.url)
    .bind(&endpoint.description)
    .bind(&endpoint.events)
    .bind(endpoint.active)
    .bind(&endpoint.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating webhook"))?;
    let endpoint = sqlx::query_as::<_, WebhookEndpoint>(
        "SELECT * FROM webhook_endpoints WHERE id = ?",
    )
    .bind(&webhook_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading webhook"))?;
    Ok(Json(webhook_value(&endpoint)))
}

async fn delete_webhook(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, webhook_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "webhooks:write").await?;
    auth.user()?;
    let affected = sqlx::query("DELETE FROM webhook_endpoints WHERE id = ? AND store_id = ?")
        .bind(&webhook_id)
        .bind(&store_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "deleting webhook"))?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Webhook not found."));
    }
    Ok(Json(json!({"ok": true})))
}

async fn test_webhook(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, webhook_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "webhooks:write").await?;
    auth.user()?;
    let belongs: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM webhook_endpoints WHERE id = ? AND store_id = ?",
    )
    .bind(&webhook_id)
    .bind(&store_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "checking webhook"))?;
    if belongs == 0 {
        return Err(AppError::not_found("Webhook not found."));
    }
    let status = webhooks::deliver_now(&state, &webhook_id, "webhook.test").await?;
    Ok(Json(json!({"ok": true, "status": status})))
}

async fn rotate_webhook_secret(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, webhook_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "webhooks:write").await?;
    auth.user()?;
    let belongs: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM webhook_endpoints WHERE id = ? AND store_id = ?",
    )
    .bind(&webhook_id)
    .bind(&store_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "checking webhook"))?;
    if belongs == 0 {
        return Err(AppError::not_found("Webhook not found."));
    }
    let secret = format!("whsec_{}", random_token("", 32));
    let secret_enc = state
        .vault
        .encrypt(&secret)
        .map_err(|e| AppError::internal(e.context("encrypting webhook secret")))?;
    sqlx::query("UPDATE webhook_endpoints SET secret_enc = ? WHERE id = ?")
        .bind(secret_enc)
        .bind(&webhook_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "rotating webhook secret"))?;
    Ok(Json(json!({"secret": secret, "warning": "The previous secret is now invalid."})))
}

#[derive(Deserialize)]
struct DeliveryQuery {
    limit: Option<i64>,
}

async fn webhook_deliveries(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, webhook_id)): Path<(String, String)>,
    Query(query): Query<DeliveryQuery>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    auth.user()?;
    let belongs: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM webhook_endpoints WHERE id = ? AND store_id = ?",
    )
    .bind(&webhook_id)
    .bind(&store_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "checking webhook"))?;
    if belongs == 0 {
        return Err(AppError::not_found("Webhook not found."));
    }
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let rows = sqlx::query_as::<_, crate::models::WebhookDeliveryRow>(
        "SELECT * FROM webhook_deliveries WHERE endpoint_id = ? ORDER BY created_at DESC LIMIT ?",
    )
    .bind(&webhook_id)
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading webhook deliveries"))?;
    let deliveries: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "id": row.id,
                "event": row.event,
                "status": row.status,
                "attempts": row.attempts,
                "response_status": row.response_status,
                "last_error": row.last_error,
                "next_attempt_at": row.next_attempt_at,
                "created_at": row.created_at,
                "delivered_at": row.delivered_at,
                "payload": serde_json::from_str::<Value>(&row.payload).unwrap_or(Value::Null),
            })
        })
        .collect();
    Ok(Json(json!({"deliveries": deliveries})))
}
