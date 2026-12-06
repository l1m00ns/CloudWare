//! Catalog import API: provider credentials, preview, apply and history.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;

use crate::auth::{authorize_store, Auth, ClientIp};
use crate::db;
use crate::error::AppError;
use crate::services::importer::{self, ConflictPolicy, ImportedProduct};
use crate::state::AppState;

const PROVIDERS: &[&str] = &["sellauth", "sellix"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/stores/{store_id}/integrations",
            get(list_integrations),
        )
        .route(
            "/stores/{store_id}/integrations/{provider}",
            put(save_integration).delete(remove_integration),
        )
        .route(
            "/stores/{store_id}/integrations/{provider}/test",
            post(test_integration),
        )
        .route(
            "/stores/{store_id}/imports",
            get(list_jobs).post(run_import),
        )
        .route("/stores/{store_id}/imports/preview", post(preview))
        .route("/stores/{store_id}/imports/{job_id}", get(get_job))
}

fn validate_provider(provider: &str) -> Result<String, AppError> {
    let provider = provider.trim().to_ascii_lowercase();
    if !PROVIDERS.contains(&provider.as_str()) {
        return Err(AppError::validation(
            "Integration provider must be sellauth or sellix.",
        ));
    }
    Ok(provider)
}

#[derive(Deserialize)]
struct IntegrationRequest {
    api_key: Option<String>,
    shop_id: Option<String>,
}

async fn list_integrations(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    let rows = sqlx::query(
        "SELECT provider, config_json, status, last_checked_at, last_error, updated_at
         FROM store_integrations WHERE store_id = ? ORDER BY provider",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading integrations"))?;
    let integrations: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            let config: Value =
                serde_json::from_str(&row.get::<String, _>("config_json")).unwrap_or(json!({}));
            json!({
                "provider": row.get::<String, _>("provider"),
                "configured": true,
                "shop_id": config.get("shop_id").cloned().unwrap_or(Value::Null),
                "status": row.get::<String, _>("status"),
                "last_checked_at": row.get::<Option<String>, _>("last_checked_at"),
                "last_error": row.get::<Option<String>, _>("last_error"),
                "updated_at": row.get::<String, _>("updated_at"),
            })
        })
        .collect();
    Ok(Json(json!({
        "integrations": integrations,
        "providers": [
            {
                "id": "sellauth",
                "name": "SellAuth",
                "requires_shop_id": true,
                "key_hint": "Account → Developers → API key",
                "docs": "https://docs.sellauth.com/api-reference/introduction"
            },
            {
                "id": "sellix",
                "name": "Sellix",
                "requires_shop_id": false,
                "key_hint": "Settings → API keys",
                "docs": "https://developers.sellix.io"
            }
        ]
    })))
}

async fn save_integration(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, provider)): Path<(String, String)>,
    Json(payload): Json<IntegrationRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    let provider = validate_provider(&provider)?;
    let existing: Option<String> = sqlx::query_scalar(
        "SELECT key_enc FROM store_integrations WHERE store_id = ? AND provider = ?",
    )
    .bind(&store_id)
    .bind(&provider)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading integration"))?;
    let provided_key = payload
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if provided_key.is_none() && existing.is_none() {
        return Err(AppError::validation("An API key is required."));
    }
    if provided_key.is_some_and(|value| value.len() > 500) {
        return Err(AppError::validation("This API key is too long."));
    }
    let key_enc = match provided_key {
        Some(key) => state
            .vault
            .encrypt(key)
            .map_err(|e| AppError::internal(e.context("encrypting integration key")))?,
        None => existing.expect("existing integration checked above"),
    };
    let shop_id = payload
        .shop_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if provider == "sellauth" {
        let shop = shop_id.ok_or_else(|| {
            AppError::validation("SellAuth requires the numeric shop ID from your dashboard.")
        })?;
        if shop.len() > 32 || !shop.chars().all(|c| c.is_ascii_digit()) {
            return Err(AppError::validation("SellAuth shop ID must be numeric."));
        }
    }
    let config = json!({ "shop_id": shop_id });
    let now = db::now();
    sqlx::query(
        "INSERT INTO store_integrations
         (store_id, provider, key_enc, config_json, status, created_at, updated_at)
         VALUES (?, ?, ?, ?, 'connected', ?, ?)
         ON CONFLICT(store_id, provider) DO UPDATE SET
           key_enc = excluded.key_enc,
           config_json = excluded.config_json,
           status = 'connected',
           last_error = NULL,
           updated_at = excluded.updated_at",
    )
    .bind(&store_id)
    .bind(&provider)
    .bind(&key_enc)
    .bind(config.to_string())
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "saving integration"))?;

    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "integration.saved",
        Some(&provider),
        json!({"shop_id": shop_id}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({
        "provider": provider,
        "configured": true,
        "shop_id": shop_id,
        "status": "connected"
    })))
}

async fn remove_integration(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, provider)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:write").await?;
    let provider = validate_provider(&provider)?;
    sqlx::query("DELETE FROM store_integrations WHERE store_id = ? AND provider = ?")
        .bind(&store_id)
        .bind(&provider)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "removing integration"))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct TestRequest {
    api_key: Option<String>,
    shop_id: Option<String>,
}

async fn test_integration(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, provider)): Path<(String, String)>,
    Json(payload): Json<TestRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let provider = validate_provider(&provider)?;
    let supplied = payload
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let saved = importer::saved_integration(&state, &store_id, &provider).await;
    let (key, config) = match saved {
        Ok((key, config)) => (supplied.map(ToOwned::to_owned).unwrap_or(key), config),
        Err(_) if supplied.is_some() => {
            (supplied.expect("checked above").to_string(), json!({}))
        }
        Err(error) => return Err(error),
    };
    let shop_id = payload
        .shop_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            config
                .get("shop_id")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        });
    let result = importer::test_provider(&state, &provider, &key, shop_id.as_deref()).await;
    let now = db::now();
    match result {
        Ok(count) => {
            sqlx::query(
                "UPDATE store_integrations SET status = 'connected', last_checked_at = ?, last_error = NULL WHERE store_id = ? AND provider = ?",
            )
            .bind(&now)
            .bind(&store_id)
            .bind(&provider)
            .execute(&state.db)
            .await
            .ok();
            Ok(Json(json!({
                "ok": true,
                "provider": provider,
                "products": count,
                "message": format!("Connection OK — {count} product(s) visible on the first page.")
            })))
        }
        Err(error) => {
            sqlx::query(
                "UPDATE store_integrations SET status = 'error', last_checked_at = ?, last_error = ? WHERE store_id = ? AND provider = ?",
            )
            .bind(&now)
            .bind(error.public_message())
            .bind(&store_id)
            .bind(&provider)
            .execute(&state.db)
            .await
            .ok();
            Err(error)
        }
    }
}

#[derive(Deserialize)]
struct ImportRequest {
    provider: String,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    shop_id: Option<String>,
    #[serde(default)]
    payload: Option<Value>,
    #[serde(default)]
    csv: Option<String>,
    #[serde(default)]
    products: Option<Vec<ImportedProduct>>,
    #[serde(default)]
    conflict_policy: Option<String>,
}

async fn resolve(
    state: &AppState,
    store_id: &str,
    payload: &ImportRequest,
) -> Result<(String, Vec<ImportedProduct>, ConflictPolicy), AppError> {
    let provider = importer::parse_provider(&payload.provider)?;
    let policy = ConflictPolicy::parse(payload.conflict_policy.as_deref().unwrap_or("skip"))?;
    let products = if let Some(products) = &payload.products {
        if products.is_empty() {
            return Err(AppError::validation("No products supplied."));
        }
        if products.len() > 500 {
            return Err(AppError::validation("Import at most 500 products at a time."));
        }
        products.clone()
    } else {
        importer::resolve_products(
            state,
            store_id,
            provider,
            payload.api_key.as_deref(),
            payload.shop_id.as_deref(),
            payload.payload.as_ref(),
            payload.csv.as_deref(),
        )
        .await?
    };
    Ok((provider.to_string(), products, policy))
}

async fn preview(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<ImportRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let (provider, products, policy) = resolve(&state, &store_id, &payload).await?;
    let stats = importer::stats(&products);
    let report = json!(products
        .iter()
        .map(|product| json!({
            "name": product.name,
            "external_id": product.external_id,
            "variants": product.variants.len(),
            "warning": product.warning,
        }))
        .collect::<Vec<_>>());
    let job_id = importer::record_job(
        &state,
        &store_id,
        &provider,
        "preview",
        policy,
        products.len() as i64,
        None,
        report,
        "completed",
    )
    .await?;

    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "import.previewed",
        Some(&job_id),
        json!({"provider": provider, "products": stats.products}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    Ok(Json(json!({
        "job_id": job_id,
        "provider": provider,
        "products": products,
        "stats": stats,
        "conflict_policy": policy.as_str(),
        "dry_run": true,
    })))
}

async fn run_import(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<ImportRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let store = authorize_store(&state, &auth, &store_id, "products:write").await?;
    let (provider, products, policy) = resolve(&state, &store_id, &payload).await?;
    let outcome = importer::apply(&state, &store, &provider, &products, policy).await?;
    let status = if outcome.failed > 0 && outcome.created + outcome.updated + outcome.skipped == 0 {
        "failed"
    } else if outcome.failed > 0 {
        "partial"
    } else {
        "completed"
    };
    let report = serde_json::to_value(&outcome.items).unwrap_or_else(|_| json!([]));
    let job_id = importer::record_job(
        &state,
        &store_id,
        &provider,
        "apply",
        policy,
        products.len() as i64,
        Some(&outcome),
        report,
        status,
    )
    .await?;

    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "catalog.imported",
        Some(&job_id),
        json!({
            "provider": provider,
            "created": outcome.created,
            "updated": outcome.updated,
            "skipped": outcome.skipped,
            "failed": outcome.failed,
        }),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "job_id": job_id,
            "provider": provider,
            "status": status,
            "created": outcome.created,
            "updated": outcome.updated,
            "skipped": outcome.skipped,
            "failed": outcome.failed,
            "items": outcome.items,
            "conflict_policy": policy.as_str(),
            "note": "Imported products are created as drafts with static delivery. Configure delivery before publishing.",
        })),
    ))
}

#[derive(Deserialize)]
struct JobQuery {
    limit: Option<i64>,
}

async fn list_jobs(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
    Query(query): Query<JobQuery>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let limit = query.limit.unwrap_or(40).clamp(1, 200);
    let rows = sqlx::query(
        "SELECT id, provider, mode, status, conflict_policy, products_seen, created, updated,
                skipped, failed, created_at
         FROM import_jobs WHERE store_id = ? ORDER BY created_at DESC LIMIT ?",
    )
    .bind(&store_id)
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading import jobs"))?;
    let jobs: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "id": row.get::<String, _>("id"),
                "provider": row.get::<String, _>("provider"),
                "mode": row.get::<String, _>("mode"),
                "status": row.get::<String, _>("status"),
                "conflict_policy": row.get::<String, _>("conflict_policy"),
                "products_seen": row.get::<i64, _>("products_seen"),
                "created": row.get::<i64, _>("created"),
                "updated": row.get::<i64, _>("updated"),
                "skipped": row.get::<i64, _>("skipped"),
                "failed": row.get::<i64, _>("failed"),
                "created_at": row.get::<String, _>("created_at"),
            })
        })
        .collect();
    Ok(Json(json!({"jobs": jobs})))
}

async fn get_job(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, job_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let row = sqlx::query(
        "SELECT id, provider, mode, status, conflict_policy, products_seen, created, updated,
                skipped, failed, report_json, created_at
         FROM import_jobs WHERE id = ? AND store_id = ?",
    )
    .bind(&job_id)
    .bind(&store_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading import job"))?
    .ok_or_else(|| AppError::not_found("Import job not found."))?;
    let report: Value =
        serde_json::from_str(&row.get::<String, _>("report_json")).unwrap_or(json!([]));
    Ok(Json(json!({
        "id": row.get::<String, _>("id"),
        "provider": row.get::<String, _>("provider"),
        "mode": row.get::<String, _>("mode"),
        "status": row.get::<String, _>("status"),
        "conflict_policy": row.get::<String, _>("conflict_policy"),
        "products_seen": row.get::<i64, _>("products_seen"),
        "created": row.get::<i64, _>("created"),
        "updated": row.get::<i64, _>("updated"),
        "skipped": row.get::<i64, _>("skipped"),
        "failed": row.get::<i64, _>("failed"),
        "report": report,
        "created_at": row.get::<String, _>("created_at"),
    })))
}
