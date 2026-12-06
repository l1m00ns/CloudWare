use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use crate::auth::{authorize_store, Auth, ClientIp};
use crate::crypto::{
    generate_license_key, hash_device, mask_device, random_token, sha256_hex,
};
use crate::db;
use crate::error::AppError;
use crate::models::{AppDevice, AppLicense, AppSession, AppVariable, AppVersion, Application};
use crate::services::licensing::{self, ActivatedLicense, NewLicense};
use crate::services::webhooks;
use crate::state::AppState;
use crate::util::{normalize_email, unique_app_slug, valid_email, valid_http_url};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/stores/{store_id}/applications",
            get(list_apps).post(create_app),
        )
        .route(
            "/stores/{store_id}/applications/{app_id}",
            get(get_app).patch(update_app),
        )
        .route(
            "/stores/{store_id}/applications/{app_id}/rotate-secret",
            post(rotate_secret),
        )
        .route(
            "/stores/{store_id}/applications/{app_id}/versions",
            get(list_versions).post(create_version),
        )
        .route(
            "/stores/{store_id}/applications/{app_id}/versions/{version_id}",
            delete(delete_version),
        )
        .route(
            "/stores/{store_id}/applications/{app_id}/variables",
            get(list_variables).post(upsert_variable),
        )
        .route(
            "/stores/{store_id}/applications/{app_id}/variables/{key}",
            delete(delete_variable),
        )
        .route("/stores/{store_id}/licenses", get(list_licenses))
        .route(
            "/stores/{store_id}/licenses/generate",
            post(generate_licenses),
        )
        .route(
            "/stores/{store_id}/licenses/{license_id}",
            get(license_detail),
        )
        .route(
            "/stores/{store_id}/licenses/{license_id}/status",
            post(set_license_status),
        )
        .route(
            "/stores/{store_id}/licenses/{license_id}/extend",
            post(extend_license),
        )
        .route(
            "/stores/{store_id}/licenses/{license_id}/reset-hwid",
            post(reset_license_hwid),
        )
        .route("/stores/{store_id}/sessions", get(list_store_sessions))
        .route(
            "/stores/{store_id}/sessions/{session_id}/revoke",
            post(revoke_store_session),
        )
}

async fn load_app(state: &AppState, store_id: &str, app_id: &str) -> Result<Application, AppError> {
    sqlx::query_as::<_, Application>(
        "SELECT * FROM applications WHERE id = ? AND store_id = ?",
    )
    .bind(app_id)
    .bind(store_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading application"))?
    .ok_or_else(|| AppError::not_found("Application not found."))
}

async fn load_license(
    state: &AppState,
    store_id: &str,
    license_id: &str,
) -> Result<AppLicense, AppError> {
    sqlx::query_as::<_, AppLicense>(
        "SELECT l.* FROM app_licenses l JOIN applications a ON a.id = l.app_id
         WHERE l.id = ? AND a.store_id = ?",
    )
    .bind(license_id)
    .bind(store_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading license"))?
    .ok_or_else(|| AppError::not_found("License not found."))
}

pub async fn application_value(state: &AppState, app: &Application) -> Result<Value, AppError> {
    let counts = sqlx::query(
        "SELECT COUNT(*) AS total,
                COALESCE(SUM(CASE WHEN status = 'active' THEN 1 ELSE 0 END), 0) AS active,
                COALESCE(SUM(CASE WHEN status = 'banned' THEN 1 ELSE 0 END), 0) AS banned
         FROM app_licenses WHERE app_id = ?",
    )
    .bind(&app.id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading license counts"))?;
    use sqlx::Row;
    let devices: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM app_devices d JOIN app_licenses l ON l.id = d.license_id WHERE l.app_id = ?",
    )
    .bind(&app.id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let live_sessions: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM app_sessions s JOIN app_licenses l ON l.id = s.license_id
         WHERE l.app_id = ? AND s.revoked_at IS NULL AND s.expires_at > ?",
    )
    .bind(&app.id)
    .bind(db::now())
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    Ok(json!({
        "id": app.id,
        "store_id": app.store_id,
        "name": app.name,
        "slug": app.slug,
        "version": app.version,
        "status": app.status,
        "hwid_lock": app.hwid_lock,
        "force_hwid": app.force_hwid,
        "min_hwid_len": app.min_hwid_len,
        "trial_enabled": app.trial_enabled,
        "trial_days": app.trial_days,
        "update_url": app.update_url,
        "secret_masked": "••••••••••••",
        "license_count": counts.get::<i64, _>("total"),
        "active_licenses": counts.get::<i64, _>("active"),
        "banned_licenses": counts.get::<i64, _>("banned"),
        "device_count": devices,
        "live_sessions": live_sessions,
        "created_at": app.created_at,
        "updated_at": app.updated_at,
    }))
}

async fn list_apps(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:read").await?;
    let apps = sqlx::query_as::<_, Application>(
        "SELECT * FROM applications WHERE store_id = ? ORDER BY created_at DESC",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading applications"))?;
    let mut values = Vec::with_capacity(apps.len());
    for app in &apps {
        values.push(application_value(&state, app).await?);
    }
    Ok(Json(json!({"applications": values})))
}

#[derive(Deserialize)]
struct CreateAppRequest {
    name: String,
    version: Option<String>,
    hwid_lock: Option<bool>,
    force_hwid: Option<bool>,
    min_hwid_len: Option<i64>,
    trial_enabled: Option<bool>,
    trial_days: Option<i64>,
    update_url: Option<String>,
}

async fn create_app(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<CreateAppRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    let name = payload.name.trim().to_string();
    if name.len() < 2 || name.len() > 100 {
        return Err(AppError::validation("Application name must be 2-100 characters."));
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM applications WHERE store_id = ?")
        .bind(&store_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "counting applications"))?;
    if count >= 50 {
        return Err(AppError::conflict("This store can have up to 50 applications."));
    }
    if let Some(url) = payload.update_url.as_deref() {
        if !url.is_empty() && !valid_http_url(url) {
            return Err(AppError::validation("Update URL must be http(s)."));
        }
    }
    let secret = format!("cwa_{}", random_token("", 32));
    let id = uuid::Uuid::new_v4().to_string();
    let slug = unique_app_slug(&state.db, &store_id, &name).await;
    let trial_days = payload.trial_days.unwrap_or(7).clamp(1, 90);
    sqlx::query(
        "INSERT INTO applications
         (id, store_id, name, slug, app_secret_hash, version, status, hwid_lock, force_hwid,
          min_hwid_len, trial_enabled, trial_days, update_url, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, 'active', ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&store_id)
    .bind(&name)
    .bind(&slug)
    .bind(sha256_hex(&secret))
    .bind(payload.version.unwrap_or_else(|| "1.0.0".into()))
    .bind(payload.hwid_lock.unwrap_or(true))
    .bind(payload.force_hwid.unwrap_or(true))
    .bind(payload.min_hwid_len.unwrap_or(8).clamp(1, 128))
    .bind(payload.trial_enabled.unwrap_or(false))
    .bind(trial_days)
    .bind(payload.update_url.filter(|u| !u.is_empty()))
    .bind(db::now())
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating application"))?;

    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "application.created",
        Some(&id),
        json!({"name": name}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let app = load_app(&state, &store_id, &id).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "application": application_value(&state, &app).await?,
            "secret": secret,
            "warning": "Store this secret now. It is only shown once."
        })),
    ))
}

async fn get_app(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, app_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:read").await?;
    let app = load_app(&state, &store_id, &app_id).await?;
    Ok(Json(application_value(&state, &app).await?))
}

#[derive(Deserialize)]
struct UpdateAppRequest {
    name: Option<String>,
    version: Option<String>,
    status: Option<String>,
    hwid_lock: Option<bool>,
    force_hwid: Option<bool>,
    min_hwid_len: Option<i64>,
    trial_enabled: Option<bool>,
    trial_days: Option<i64>,
    update_url: Option<String>,
}

async fn update_app(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, app_id)): Path<(String, String)>,
    Json(payload): Json<UpdateAppRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    let mut app = load_app(&state, &store_id, &app_id).await?;
    if let Some(name) = payload.name {
        let name = name.trim().to_string();
        if name.len() < 2 || name.len() > 100 {
            return Err(AppError::validation("Application name must be 2-100 characters."));
        }
        app.name = name;
    }
    if let Some(version) = payload.version {
        if version.len() > 40 || version.trim().is_empty() {
            return Err(AppError::validation("Version is invalid."));
        }
        app.version = version.trim().to_string();
    }
    if let Some(status) = payload.status {
        if !matches!(status.as_str(), "active" | "paused") {
            return Err(AppError::validation("Status must be active or paused."));
        }
        app.status = status;
    }
    if let Some(value) = payload.hwid_lock {
        app.hwid_lock = value;
    }
    if let Some(value) = payload.force_hwid {
        app.force_hwid = value;
    }
    if let Some(value) = payload.min_hwid_len {
        app.min_hwid_len = value.clamp(1, 128);
    }
    if let Some(value) = payload.trial_enabled {
        app.trial_enabled = value;
    }
    if let Some(value) = payload.trial_days {
        app.trial_days = value.clamp(1, 90);
    }
    if let Some(url) = payload.update_url {
        if !url.is_empty() && !valid_http_url(&url) {
            return Err(AppError::validation("Update URL must be http(s)."));
        }
        app.update_url = if url.is_empty() { None } else { Some(url) };
    }
    sqlx::query(
        "UPDATE applications SET name = ?, version = ?, status = ?, hwid_lock = ?, force_hwid = ?,
         min_hwid_len = ?, trial_enabled = ?, trial_days = ?, update_url = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(&app.name)
    .bind(&app.version)
    .bind(&app.status)
    .bind(app.hwid_lock)
    .bind(app.force_hwid)
    .bind(app.min_hwid_len)
    .bind(app.trial_enabled)
    .bind(app.trial_days)
    .bind(&app.update_url)
    .bind(db::now())
    .bind(&app.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating application"))?;
    let app = load_app(&state, &store_id, &app_id).await?;
    Ok(Json(application_value(&state, &app).await?))
}

async fn rotate_secret(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, app_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    load_app(&state, &store_id, &app_id).await?;
    let secret = format!("cwa_{}", random_token("", 32));
    sqlx::query("UPDATE applications SET app_secret_hash = ?, updated_at = ? WHERE id = ?")
        .bind(sha256_hex(&secret))
        .bind(db::now())
        .bind(&app_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "rotating application secret"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "application.secret_rotated",
        Some(&app_id),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({
        "secret": secret,
        "warning": "The previous secret is now invalid. Update your application."
    })))
}

fn license_value(license: &AppLicense, app_name: &str, reveal_key: Option<&str>) -> Value {
    let features = licensing::parse_features(&license.features);
    json!({
        "id": license.id,
        "app_id": license.app_id,
        "app_name": app_name,
        "key": reveal_key,
        "key_masked": license.key_masked,
        "status": license.status,
        "license_type": license.license_type,
        "duration_hours": license.duration_hours,
        "max_devices": license.max_devices,
        "note": license.note,
        "customer_email": license.customer_email,
        "order_id": license.order_id,
        "plan": license.plan,
        "features": features,
        "activated_at": license.activated_at,
        "expires_at": license.expires_at,
        "revoked_at": license.revoked_at,
        "created_at": license.created_at,
        "updated_at": license.updated_at,
    })
}

#[derive(Deserialize)]
struct LicenseQuery {
    app_id: Option<String>,
    status: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_licenses(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
    Query(query): Query<LicenseQuery>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:read").await?;
    let app_id = query.app_id.unwrap_or_default();
    let status = query.status.unwrap_or_default();
    let search = query.q.unwrap_or_default().trim().to_string();
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let offset = query.offset.unwrap_or(0).max(0);
    let rows = sqlx::query(
        "SELECT l.*, a.name AS app_name FROM app_licenses l
         JOIN applications a ON a.id = l.app_id
         WHERE a.store_id = ?
           AND (? = '' OR l.app_id = ?)
           AND (? = '' OR l.status = ?)
           AND (? = '' OR l.key_masked LIKE '%' || ? || '%' OR l.note LIKE '%' || ? || '%' OR l.customer_email LIKE '%' || ? || '%')
         ORDER BY l.created_at DESC LIMIT ? OFFSET ?",
    )
    .bind(&store_id)
    .bind(&app_id)
    .bind(&app_id)
    .bind(&status)
    .bind(&status)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading licenses"))?;
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM app_licenses l JOIN applications a ON a.id = l.app_id
         WHERE a.store_id = ? AND (? = '' OR l.app_id = ?) AND (? = '' OR l.status = ?)",
    )
    .bind(&store_id)
    .bind(&app_id)
    .bind(&app_id)
    .bind(&status)
    .bind(&status)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    use sqlx::Row;
    let licenses: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            let license = AppLicense {
                id: row.get("id"),
                app_id: row.get("app_id"),
                key_hash: row.get("key_hash"),
                key_masked: row.get("key_masked"),
                key_enc: row.get("key_enc"),
                status: row.get("status"),
                license_type: row.get("license_type"),
                duration_hours: row.get("duration_hours"),
                max_devices: row.get("max_devices"),
                note: row.get("note"),
                customer_email: row.get("customer_email"),
                order_id: row.get("order_id"),
                plan: row.get("plan"),
                features: row.get("features"),
                activated_at: row.get("activated_at"),
                expires_at: row.get("expires_at"),
                revoked_at: row.get("revoked_at"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            };
            license_value(&license, &row.get::<String, _>("app_name"), None)
        })
        .collect();
    Ok(Json(json!({"licenses": licenses, "total": total})))
}

#[derive(Deserialize)]
struct GenerateRequest {
    app_id: String,
    count: Option<i64>,
    license_type: String,
    duration: Option<i64>,
    max_devices: Option<i64>,
    note: Option<String>,
    customer_email: Option<String>,
    plan: Option<String>,
    features: Option<Vec<String>>,
}

async fn generate_licenses(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<GenerateRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    let app = load_app(&state, &store_id, &payload.app_id).await?;
    let count = payload.count.unwrap_or(1).clamp(1, 100);
    let duration_hours = licensing::duration_hours(&payload.license_type, payload.duration)?;
    let max_devices = payload.max_devices.unwrap_or(1).clamp(1, 100);
    let customer_email = match payload.customer_email {
        Some(email) if !email.trim().is_empty() => {
            let email = normalize_email(&email);
            if !valid_email(&email) {
                return Err(AppError::validation("Customer email is invalid."));
            }
            Some(email)
        }
        _ => None,
    };
    let note = payload.note.unwrap_or_default().chars().take(500).collect::<String>();
    let plan = payload.plan.unwrap_or_else(|| "default".into());
    let features = payload.features.unwrap_or_default();
    let mut keys = Vec::with_capacity(count as usize);
    let mut licenses = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let key = generate_license_key();
        let license = licensing::insert_license(
            &state.db,
            &state.vault,
            NewLicense {
                app_id: app.id.clone(),
                key: key.clone(),
                license_type: payload.license_type.clone(),
                duration_hours,
                max_devices,
                note: note.clone(),
                customer_email: customer_email.clone(),
                order_id: None,
                plan: plan.clone(),
                features: features.clone(),
                status: "inactive".into(),
            },
        )
        .await?;
        keys.push(key);
        licenses.push(license_value(&license, &app.name, None));
    }
    webhooks::enqueue_event(
        &state,
        &store_id,
        "license.created",
        json!({"app_id": app.id, "app_name": app.name, "count": count}),
    )
    .await;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "license.generated",
        Some(&app.id),
        json!({"count": count, "plan": plan}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "keys": keys,
            "licenses": licenses,
            "warning": "These keys are displayed only once in full. They remain recoverable from each license detail."
        })),
    ))
}

async fn license_detail(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, license_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:read").await?;
    let license = load_license(&state, &store_id, &license_id).await?;
    let app = licensing::app_by_id(&state.db, &license.app_id).await?;
    let key = licensing::reveal_license_key(&state.vault, &license)?;
    let devices = sqlx::query_as::<_, AppDevice>(
        "SELECT * FROM app_devices WHERE license_id = ? ORDER BY last_seen DESC",
    )
    .bind(&license.id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading devices"))?;
    let sessions = sqlx::query_as::<_, AppSession>(
        "SELECT * FROM app_sessions WHERE license_id = ? ORDER BY created_at DESC LIMIT 50",
    )
    .bind(&license.id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading sessions"))?;
    let resets = sqlx::query(
        "SELECT id, actor, status, new_hwid_masked, created_at FROM app_hwid_resets
         WHERE license_id = ? ORDER BY created_at DESC LIMIT 20",
    )
    .bind(&license.id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading hwid resets"))?;
    use sqlx::Row;
    Ok(Json(json!({
        "license": license_value(&license, &app.name, Some(&key)),
        "application": application_value(&state, &app).await?,
        "devices": devices,
        "sessions": sessions.iter().map(|session| json!({
            "id": session.id,
            "device_id": session.device_id,
            "app_version": session.app_version,
            "created_at": session.created_at,
            "last_seen_at": session.last_seen_at,
            "expires_at": session.expires_at,
            "revoked_at": session.revoked_at,
        })).collect::<Vec<_>>(),
        "hwid_resets": resets.into_iter().map(|row| json!({
            "id": row.get::<String, _>("id"),
            "actor": row.get::<String, _>("actor"),
            "status": row.get::<String, _>("status"),
            "new_hwid_masked": row.get::<Option<String>, _>("new_hwid_masked"),
            "created_at": row.get::<String, _>("created_at"),
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
struct StatusRequest {
    status: String,
}

async fn set_license_status(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, license_id)): Path<(String, String)>,
    Json(payload): Json<StatusRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    let license = load_license(&state, &store_id, &license_id).await?;
    if !matches!(
        payload.status.as_str(),
        "active" | "paused" | "banned" | "revoked"
    ) {
        return Err(AppError::validation(
            "Status must be active, paused, banned or revoked.",
        ));
    }
    if payload.status == "active" {
        if let Some(expires_at) = &license.expires_at {
            if DateTime::parse_from_rfc3339(expires_at)
                .map(|d| d.with_timezone(&Utc) <= Utc::now())
                .unwrap_or(true)
            {
                return Err(AppError::conflict(
                    "This license has expired. Extend it before reactivating.",
                ));
            }
        }
    }
    let revoked_at = if matches!(payload.status.as_str(), "banned" | "revoked") {
        Some(db::now())
    } else {
        None
    };
    sqlx::query(
        "UPDATE app_licenses SET status = ?, revoked_at = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&payload.status)
    .bind(&revoked_at)
    .bind(db::now())
    .bind(&license.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating license status"))?;
    if matches!(payload.status.as_str(), "banned" | "revoked" | "paused") {
        licensing::revoke_sessions(&state.db, &license.id).await;
    }
    if matches!(payload.status.as_str(), "banned" | "revoked") {
        webhooks::enqueue_event(
            &state,
            &store_id,
            "license.revoked",
            json!({"license_id": license.id, "status": payload.status}),
        )
        .await;
    }
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "license.status_changed",
        Some(&license.id),
        json!({"status": payload.status, "previous": license.status}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let license = load_license(&state, &store_id, &license_id).await?;
    let app = licensing::app_by_id(&state.db, &license.app_id).await?;
    Ok(Json(license_value(&license, &app.name, None)))
}

#[derive(Deserialize)]
struct ExtendRequest {
    hours: i64,
}

async fn extend_license(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, license_id)): Path<(String, String)>,
    Json(payload): Json<ExtendRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    if payload.hours <= 0 || payload.hours > 24 * 365 * 10 {
        return Err(AppError::validation("Extension must be between 1 hour and 10 years."));
    }
    let license = load_license(&state, &store_id, &license_id).await?;
    if let Some(expires_at) = &license.expires_at {
        let current = DateTime::parse_from_rfc3339(expires_at)
            .map_err(|_| AppError::internal(anyhow::anyhow!("invalid stored expiry")))?
            .with_timezone(&Utc);
        let new_expiry = current + chrono::Duration::hours(payload.hours);
        sqlx::query(
            "UPDATE app_licenses SET expires_at = ?, status = CASE WHEN status = 'expired' THEN 'active' ELSE status END,
             updated_at = ? WHERE id = ?",
        )
        .bind(new_expiry.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .bind(db::now())
        .bind(&license.id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "extending license"))?;
    } else if let Some(duration) = license.duration_hours {
        sqlx::query("UPDATE app_licenses SET duration_hours = ?, updated_at = ? WHERE id = ?")
            .bind(duration + payload.hours)
            .bind(db::now())
            .bind(&license.id)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "extending license"))?;
    } else {
        return Err(AppError::Conflict(
            "Lifetime licenses do not need an extension.".into(),
        ));
    }
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "license.extended",
        Some(&license.id),
        json!({"hours": payload.hours}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let license = load_license(&state, &store_id, &license_id).await?;
    let app = licensing::app_by_id(&state.db, &license.app_id).await?;
    Ok(Json(license_value(&license, &app.name, None)))
}

async fn reset_license_hwid(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, license_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    let license = load_license(&state, &store_id, &license_id).await?;
    let removed = licensing::reset_hwid(
        &state.db,
        &license.id,
        None,
        &format!("{}:{}", auth.actor_type(), auth.actor_id()),
    )
    .await?;
    webhooks::enqueue_event(
        &state,
        &store_id,
        "license.hwid_reset",
        json!({"license_id": license.id, "devices_removed": removed, "actor": "seller"}),
    )
    .await;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "license.hwid_reset",
        Some(&license.id),
        json!({"devices_removed": removed}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({"ok": true, "devices_removed": removed})))
}

async fn list_store_sessions(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:read").await?;
    let rows = sqlx::query(
        "SELECT s.id, s.license_id, s.device_id, s.app_version, s.created_at, s.last_seen_at,
                s.expires_at, s.revoked_at, l.key_masked, a.name AS app_name, d.hwid_masked
         FROM app_sessions s
         JOIN app_licenses l ON l.id = s.license_id
         JOIN applications a ON a.id = l.app_id
         LEFT JOIN app_devices d ON d.id = s.device_id
         WHERE a.store_id = ? AND s.revoked_at IS NULL
         ORDER BY s.last_seen_at DESC LIMIT 200",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading sessions"))?;
    use sqlx::Row;
    let sessions: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "id": row.get::<String, _>("id"),
                "license_id": row.get::<String, _>("license_id"),
                "device_id": row.get::<String, _>("device_id"),
                "app_name": row.get::<String, _>("app_name"),
                "key_masked": row.get::<String, _>("key_masked"),
                "hwid_masked": row.get::<Option<String>, _>("hwid_masked"),
                "app_version": row.get::<Option<String>, _>("app_version"),
                "created_at": row.get::<String, _>("created_at"),
                "last_seen_at": row.get::<String, _>("last_seen_at"),
                "expires_at": row.get::<String, _>("expires_at"),
                "revoked_at": row.get::<Option<String>, _>("revoked_at"),
            })
        })
        .collect();
    Ok(Json(json!({"sessions": sessions})))
}

async fn revoke_store_session(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, session_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    let affected = sqlx::query(
        "UPDATE app_sessions SET revoked_at = ?
         WHERE id = ? AND license_id IN (
           SELECT l.id FROM app_licenses l JOIN applications a ON a.id = l.app_id WHERE a.store_id = ?
         ) AND revoked_at IS NULL",
    )
    .bind(db::now())
    .bind(&session_id)
    .bind(&store_id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "revoking session"))?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Session not found."));
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct VersionRequest {
    version: String,
    channel: Option<String>,
    download_url: String,
    notes: Option<String>,
    mandatory: Option<bool>,
}

async fn list_versions(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, app_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:read").await?;
    load_app(&state, &store_id, &app_id).await?;
    let versions = sqlx::query_as::<_, AppVersion>(
        "SELECT * FROM app_versions WHERE app_id = ? ORDER BY created_at DESC",
    )
    .bind(&app_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading versions"))?;
    Ok(Json(json!({"versions": versions})))
}

async fn create_version(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, app_id)): Path<(String, String)>,
    Json(payload): Json<VersionRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    load_app(&state, &store_id, &app_id).await?;
    let version = payload.version.trim();
    if version.is_empty() || version.len() > 40 {
        return Err(AppError::validation("Version is invalid."));
    }
    if !valid_http_url(&payload.download_url) {
        return Err(AppError::validation("Download URL must be http(s)."));
    }
    let channel = payload.channel.unwrap_or_else(|| "stable".into());
    if channel.len() > 40 || channel.is_empty() {
        return Err(AppError::validation("Channel is invalid."));
    }
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO app_versions (id, app_id, version, channel, download_url, notes, mandatory, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&app_id)
    .bind(version)
    .bind(&channel)
    .bind(&payload.download_url)
    .bind(payload.notes.unwrap_or_default())
    .bind(payload.mandatory.unwrap_or(false))
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating version"))?;
    let version = sqlx::query_as::<_, AppVersion>("SELECT * FROM app_versions WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading version"))?;
    Ok((StatusCode::CREATED, Json(json!(version))))
}

async fn delete_version(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, app_id, version_id)): Path<(String, String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    load_app(&state, &store_id, &app_id).await?;
    let affected = sqlx::query("DELETE FROM app_versions WHERE id = ? AND app_id = ?")
        .bind(&version_id)
        .bind(&app_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "deleting version"))?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Version not found."));
    }
    Ok(Json(json!({"ok": true})))
}

async fn list_variables(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, app_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:read").await?;
    load_app(&state, &store_id, &app_id).await?;
    let variables = sqlx::query_as::<_, AppVariable>(
        "SELECT * FROM app_variables WHERE app_id = ? ORDER BY key ASC",
    )
    .bind(&app_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading variables"))?;
    let values: Vec<Value> = variables
        .iter()
        .map(|var| {
            json!({
                "id": var.id,
                "key": var.key,
                "value": if var.sensitive { Value::String("••••••••".into()) } else { Value::String(var.value.clone()) },
                "sensitive": var.sensitive,
                "updated_at": var.updated_at,
            })
        })
        .collect();
    Ok(Json(json!({"variables": values})))
}

#[derive(Deserialize)]
struct VariableRequest {
    key: String,
    value: String,
    sensitive: Option<bool>,
}

async fn upsert_variable(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, app_id)): Path<(String, String)>,
    Json(payload): Json<VariableRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    load_app(&state, &store_id, &app_id).await?;
    let key = payload.key.trim();
    if key.is_empty()
        || key.len() > 100
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
    {
        return Err(AppError::validation(
            "Variable key must be 1-100 characters: letters, digits, `_`, `.` or `-`.",
        ));
    }
    if payload.value.len() > 20_000 {
        return Err(AppError::validation("Variable value is too long."));
    }
    let sensitive = payload.sensitive.unwrap_or(false);
    let stored = if sensitive {
        state
            .vault
            .encrypt(&payload.value)
            .map_err(|e| AppError::internal(e.context("encrypting variable")))?  
    } else {
        payload.value
    };
    let now = db::now();
    sqlx::query(
        "INSERT INTO app_variables (id, app_id, key, value, sensitive, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(app_id, key) DO UPDATE SET value = excluded.value,
           sensitive = excluded.sensitive, updated_at = excluded.updated_at",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&app_id)
    .bind(key)
    .bind(&stored)
    .bind(sensitive)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "saving variable"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "application.variable_updated",
        Some(&app_id),
        json!({"key": key, "sensitive": sensitive}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({"ok": true})))
}

async fn delete_variable(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, app_id, key)): Path<(String, String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "licenses:write").await?;
    load_app(&state, &store_id, &app_id).await?;
    let affected = sqlx::query("DELETE FROM app_variables WHERE app_id = ? AND key = ?")
        .bind(&app_id)
        .bind(&key)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "deleting variable"))?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Variable not found."));
    }
    Ok(Json(json!({"ok": true})))
}

// ─── Client (SDK) API ────────────────────────────────────────────────────────

pub fn client_routes() -> Router<AppState> {
    Router::new()
        .route("/client/apps/{app_id}/activate", post(client_activate))
        .route("/client/apps/{app_id}/heartbeat", post(client_heartbeat))
        .route("/client/apps/{app_id}/deactivate", post(client_deactivate))
        .route("/client/apps/{app_id}/trial", post(client_trial))
        .route("/client/apps/{app_id}/hwid-reset", post(client_hwid_reset))
        .route("/client/apps/{app_id}/variables", get(client_variables))
        .route("/client/apps/{app_id}/updates", get(client_updates))
}

async fn authenticate_app(
    state: &AppState,
    headers: &HeaderMap,
    app_id: &str,
) -> Result<Application, AppError> {
    let secret = headers
        .get("x-app-secret")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("Missing X-App-Secret header."))?;
    let app = licensing::app_by_id(&state.db, app_id).await?;
    licensing::verify_app_secret(&app, secret).await?;
    Ok(app)
}

fn bearer(headers: &HeaderMap) -> Result<&str, AppError> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(|| AppError::unauthorized("Missing session token."))
}

fn check_client_rate(state: &AppState, id: &str, ip: &str) -> Result<(), AppError> {
    if !state.rate.check(&format!("license-client:{id}:{ip}"), 240, 60) {
        return Err(AppError::TooManyRequests(
            "Too many license requests. Slow down.".into(),
        ));
    }
    Ok(())
}

async fn activation_response(
    state: &AppState,
    app: &Application,
    activated: ActivatedLicense,
) -> Result<Value, AppError> {
    let certificate = licensing::build_certificate(
        state,
        app,
        &activated.license,
        Some(&activated.device),
        Some(&activated.session.id),
    )
    .await?;
    let expires_at = activated
        .expires_at
        .map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    let days_remaining = activated.expires_at.map(|expiry| {
        ((expiry - Utc::now()).num_seconds() as f64 / 86_400.0).ceil().max(0.0) as i64
    });
    Ok(json!({
        "success": true,
        "license": {
            "id": activated.license.id,
            "key_masked": activated.license.key_masked,
            "status": activated.license.status,
            "plan": activated.license.plan,
            "features": licensing::parse_features(&activated.license.features),
            "expires_at": expires_at,
            "days_remaining": days_remaining,
            "max_devices": activated.license.max_devices,
        },
        "session": {
            "token": activated.session_token,
            "expires_at": activated.session.expires_at,
        },
        "certificate": certificate,
        "signing_key": {
            "kid": state.signer.key_id,
            "algorithm": "Ed25519",
            "public_key": state.signer.public_key_b64,
        },
        "application": {
            "id": app.id,
            "name": app.name,
            "version": app.version,
        }
    }))
}

#[derive(Deserialize)]
struct ActivateRequest {
    license_key: String,
    hwid: String,
    app_version: Option<String>,
}

async fn client_activate(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(app_id): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<ActivateRequest>,
) -> Result<Json<Value>, AppError> {
    let app = authenticate_app(&state, &headers, &app_id).await?;
    check_client_rate(&state, &app.id, &ip)?;
    if payload.license_key.trim().is_empty() {
        return Err(AppError::validation("License key is required."));
    }
    let license = licensing::get_license_by_key(&state.db, &app.id, &payload.license_key).await?;
    let ip_hash = state.stored_ip_hash(&ip);
    let activated = licensing::activate(
        &state,
        &app,
        license,
        &payload.hwid,
        payload.app_version.as_deref(),
        ip_hash.as_deref(),
    )
    .await?;
    webhooks::enqueue_event(
        &state,
        &app.store_id,
        "license.activated",
        json!({"license_id": activated.license.id, "app_id": app.id, "hwid": activated.device.hwid_masked}),
    )
    .await;
    Ok(Json(activation_response(&state, &app, activated).await?))
}

async fn client_heartbeat(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(app_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let app = authenticate_app(&state, &headers, &app_id).await?;
    check_client_rate(&state, &app.id, &ip)?;
    let token = bearer(&headers)?;
    let token_hash = sha256_hex(token);
    let session = sqlx::query_as::<_, AppSession>(
        "SELECT s.* FROM app_sessions s JOIN app_licenses l ON l.id = s.license_id
         WHERE s.token_hash = ? AND l.app_id = ? LIMIT 1",
    )
    .bind(&token_hash)
    .bind(&app.id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading session"))?
    .ok_or_else(|| AppError::unauthorized("Session is invalid. Sign in again."))?;
    if session.revoked_at.is_some() {
        return Err(AppError::unauthorized("This session has been revoked."));
    }
    if DateTime::parse_from_rfc3339(&session.expires_at)
        .map(|d| d.with_timezone(&Utc) <= Utc::now())
        .unwrap_or(true)
    {
        return Err(AppError::unauthorized("Session expired. Sign in again."));
    }
    let license = licensing::get_license(&state.db, &session.license_id).await?;
    licensing::validate_license(&state.db, &license).await?;
    let device = sqlx::query_as::<_, AppDevice>("SELECT * FROM app_devices WHERE id = ?")
        .bind(&session.device_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading device"))?;
    let now = db::now();
    let new_expiry = db::now_plus_hours(24);
    sqlx::query("UPDATE app_sessions SET last_seen_at = ?, expires_at = ? WHERE id = ?")
        .bind(&now)
        .bind(&new_expiry)
        .bind(&session.id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "updating heartbeat"))?;
    let certificate = licensing::build_certificate(
        &state,
        &app,
        &license,
        device.as_ref(),
        Some(&session.id),
    )
    .await?;
    Ok(Json(json!({
        "success": true,
        "certificate": certificate,
        "signing_key": {
            "kid": state.signer.key_id,
            "algorithm": "Ed25519",
            "public_key": state.signer.public_key_b64,
        },
        "session_expires_at": new_expiry,
        "license": {
            "status": license.status,
            "plan": license.plan,
            "expires_at": license.expires_at,
            "features": licensing::parse_features(&license.features),
        }
    })))
}

async fn client_deactivate(
    State(state): State<AppState>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let _app = authenticate_app(&state, &headers, &app_id).await?;
    let token = bearer(&headers)?;
    let updated = sqlx::query(
        "UPDATE app_sessions SET revoked_at = ?
         WHERE token_hash = ? AND revoked_at IS NULL
           AND license_id IN (SELECT id FROM app_licenses WHERE app_id = ?)",
    )
    .bind(db::now())
    .bind(sha256_hex(token))
    .bind(&app_id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "deactivating session"))?
    .rows_affected();
    if updated == 0 {
        return Err(AppError::not_found("Active session not found."));
    }
    Ok(Json(json!({"success": true})))
}

#[derive(Deserialize)]
struct TrialRequest {
    hwid: String,
    app_version: Option<String>,
}

async fn client_trial(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(app_id): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<TrialRequest>,
) -> Result<Json<Value>, AppError> {
    let app = authenticate_app(&state, &headers, &app_id).await?;
    check_client_rate(&state, &app.id, &ip)?;
    if !app.trial_enabled {
        return Err(AppError::forbidden("Trials are disabled for this application."));
    }
    if payload.hwid.trim().len() < app.min_hwid_len.max(1) as usize {
        return Err(AppError::validation("Hardware ID is too short."));
    }
    let hwid_hash = hash_device(payload.hwid.trim(), &state.hwid_pepper);
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM app_trials WHERE app_id = ? AND hwid_hash = ?")
        .bind(&app.id)
        .bind(&hwid_hash)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "checking trial"))?;
    if exists > 0 {
        return Err(AppError::conflict("A trial has already been used on this device."));
    }

    let license = licensing::insert_license(
        &state.db,
        &state.vault,
        NewLicense {
            app_id: app.id.clone(),
            key: generate_license_key(),
            license_type: "days".into(),
            duration_hours: Some(app.trial_days * 24),
            max_devices: 1,
            note: "Trial".into(),
            customer_email: None,
            order_id: None,
            plan: "trial".into(),
            features: vec![],
            status: "inactive".into(),
        },
    )
    .await?;
    let trial_insert = sqlx::query(
        "INSERT INTO app_trials (id, app_id, hwid_hash, license_id, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&app.id)
    .bind(&hwid_hash)
    .bind(&license.id)
    .bind(db::now())
    .execute(&state.db)
    .await;
    if trial_insert.is_err() {
        let _ = sqlx::query("DELETE FROM app_licenses WHERE id = ?")
            .bind(&license.id)
            .execute(&state.db)
            .await;
        return Err(AppError::conflict("A trial has already been used on this device."));
    }
    let ip_hash = state.stored_ip_hash(&ip);
    let activated = licensing::activate(
        &state,
        &app,
        license,
        payload.hwid.trim(),
        payload.app_version.as_deref(),
        ip_hash.as_deref(),
    )
    .await?;
    Ok(Json(activation_response(&state, &app, activated).await?))
}

#[derive(Deserialize)]
struct ClientHwidResetRequest {
    new_hwid: String,
}

async fn client_hwid_reset(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(app_id): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<ClientHwidResetRequest>,
) -> Result<Json<Value>, AppError> {
    let app = authenticate_app(&state, &headers, &app_id).await?;
    check_client_rate(&state, &app.id, &ip)?;
    let token = bearer(&headers)?;
    let session = sqlx::query_as::<_, AppSession>(
        "SELECT s.* FROM app_sessions s JOIN app_licenses l ON l.id = s.license_id
         WHERE s.token_hash = ? AND l.app_id = ? AND s.revoked_at IS NULL LIMIT 1",
    )
    .bind(sha256_hex(token))
    .bind(&app.id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading session"))?
    .ok_or_else(|| AppError::unauthorized("Session is invalid."))?;
    if payload.new_hwid.trim().len() < app.min_hwid_len.max(1) as usize {
        return Err(AppError::validation("New hardware ID is too short."));
    }
    let recent: Option<String> = sqlx::query_scalar(
        "SELECT created_at FROM app_hwid_resets WHERE license_id = ? ORDER BY created_at DESC LIMIT 1",
    )
    .bind(&session.license_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "checking reset cooldown"))?;
    if let Some(created_at) = recent {
        if let Ok(date) = DateTime::parse_from_rfc3339(&created_at) {
            if date.with_timezone(&Utc) > Utc::now() - chrono::Duration::days(7) {
                return Err(AppError::conflict(
                    "A device reset was already performed in the last 7 days. Contact support.",
                ));
            }
        }
    }
    licensing::reset_hwid(
        &state.db,
        &session.license_id,
        Some(mask_device(&hash_device(payload.new_hwid.trim(), &state.hwid_pepper))),
        "customer",
    )
    .await?;
    webhooks::enqueue_event(
        &state,
        &app.store_id,
        "license.hwid_reset",
        json!({"license_id": session.license_id, "actor": "customer"}),
    )
    .await;
    Ok(Json(json!({
        "success": true,
        "message": "Device reset. Reactivate your license with the same key on the new device."
    })))
}

async fn client_variables(
    State(state): State<AppState>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let _app = authenticate_app(&state, &headers, &app_id).await?;
    let variables = sqlx::query_as::<_, AppVariable>(
        "SELECT * FROM app_variables WHERE app_id = ? ORDER BY key ASC",
    )
    .bind(&app_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading variables"))?;
    let mut values = serde_json::Map::new();
    for var in variables {
        let value = if var.sensitive {
            state.vault.decrypt(&var.value).unwrap_or_default()
        } else {
            var.value
        };
        values.insert(var.key, Value::String(value));
    }
    Ok(Json(json!({"variables": values})))
}

#[derive(Deserialize)]
struct UpdateQuery {
    version: Option<String>,
    channel: Option<String>,
}

async fn client_updates(
    State(state): State<AppState>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<UpdateQuery>,
) -> Result<Json<Value>, AppError> {
    let app = authenticate_app(&state, &headers, &app_id).await?;
    let channel = query.channel.unwrap_or_else(|| "stable".into());
    let latest = sqlx::query_as::<_, AppVersion>(
        "SELECT * FROM app_versions WHERE app_id = ? AND channel = ? ORDER BY created_at DESC LIMIT 1",
    )
    .bind(&app.id)
    .bind(&channel)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading updates"))?;
    let current = query.version.unwrap_or_default();
    let update_available = latest
        .as_ref()
        .map(|v| !current.is_empty() && v.version != current)
        .unwrap_or(false);
    Ok(Json(json!({
        "update_available": update_available,
        "latest": latest,
        "fallback_url": app.update_url,
        "application_version": app.version,
    })))
}

