use axum::extract::{Multipart, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::auth::{authorize_store, normalize_ip, Auth, ClientIp};
use crate::db;
use crate::error::AppError;
use crate::models::{ProductFile, Store};
use crate::routes::auth::store_value;
use crate::state::AppState;
use crate::util::{normalize_email, sanitize_filename, valid_brand_color, valid_currency, valid_email};

const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/stores", get(list_stores).post(create_store))
        .route(
            "/stores/{store_id}",
            get(get_store).patch(update_store),
        )
        .route(
            "/stores/{store_id}/files",
            get(list_files).post(upload_file),
        )
        .route(
            "/stores/{store_id}/files/{file_id}",
            delete(delete_file),
        )
        .route("/stores/{store_id}/customers", get(customers))
        .route(
            "/stores/{store_id}/blacklist",
            get(list_blacklist).post(add_blacklist),
        )
        .route(
            "/stores/{store_id}/blacklist/{entry_id}",
            delete(remove_blacklist),
        )
        .route("/stores/{store_id}/audit", get(audit_logs))
        .route("/stores/{store_id}/launch-audit", get(launch_audit))
}

async fn launch_audit(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    let audit = crate::services::readiness::evaluate(&state, &store_id).await?;
    Ok(Json(audit))
}

async fn list_stores(State(state): State<AppState>, Auth(auth): Auth) -> Result<Json<Value>, AppError> {
    let stores: Vec<Store> = match &auth.actor {
        crate::auth::Actor::User(user) => {
            sqlx::query_as::<_, Store>(
                "SELECT * FROM stores WHERE owner_id = ? ORDER BY created_at ASC",
            )
            .bind(&user.id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading stores"))?
        }
        crate::auth::Actor::ApiKey(key) => {
            sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
                .bind(&key.store_id)
                .fetch_all(&state.db)
                .await
                .map_err(|e| AppError::from_db(e, "loading store"))?
        }
    };
    Ok(Json(json!({
        "stores": stores.iter().map(store_value).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
struct CreateStoreRequest {
    name: String,
    currency: Option<String>,
}

async fn create_store(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Json(payload): Json<CreateStoreRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let user = auth.user()?.clone();
    let name = payload.name.trim().to_string();
    if name.len() < 2 || name.len() > 80 {
        return Err(AppError::validation("Store name must be 2-80 characters."));
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM stores WHERE owner_id = ?")
        .bind(&user.id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "counting stores"))?;
    if count >= 10 {
        return Err(AppError::conflict("You can own up to 10 stores."));
    }
    let currency = payload
        .currency
        .unwrap_or_else(|| "EUR".into())
        .to_ascii_uppercase();
    if !valid_currency(&currency) {
        return Err(AppError::validation("Unsupported currency."));
    }
    let slug = crate::util::unique_store_slug(&state.db, &name).await;
    let id = uuid::Uuid::new_v4().to_string();
    let now = db::now();
    sqlx::query(
        "INSERT INTO stores (id, owner_id, name, slug, description, currency, brand_color, status, created_at, updated_at)
         VALUES (?, ?, ?, ?, '', ?, '#22d3ee', 'active', ?, ?)",
    )
    .bind(&id)
    .bind(&user.id)
    .bind(&name)
    .bind(&slug)
    .bind(&currency)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating store"))?;

    db::audit(
        &state.db,
        Some(&id),
        "user",
        &user.id,
        "store.created",
        Some(&slug),
        json!({"name": name}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    Ok((StatusCode::CREATED, Json(store_value(&store))))
}

async fn get_store(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let store = authorize_store(&state, &auth, &store_id, "store:read").await?;
    Ok(Json(store_value(&store)))
}

#[derive(Deserialize)]
struct UpdateStoreRequest {
    name: Option<String>,
    description: Option<String>,
    currency: Option<String>,
    support_email: Option<String>,
    logo_url: Option<String>,
    brand_color: Option<String>,
    status: Option<String>,
    manual_instructions: Option<String>,
    stripe_publishable_key: Option<String>,
    stripe_secret_key: Option<String>,
    stripe_webhook_secret: Option<String>,
    paypal_client_id: Option<String>,
    paypal_secret_key: Option<String>,
    paypal_webhook_id: Option<String>,
    paypal_mode: Option<String>,
    mollie_api_key: Option<String>,
    coinbase_api_key: Option<String>,
    coinbase_webhook_secret: Option<String>,
    smtp_host: Option<String>,
    smtp_port: Option<i64>,
    smtp_username: Option<String>,
    smtp_password: Option<String>,
    smtp_from_email: Option<String>,
    smtp_from_name: Option<String>,
    smtp_security: Option<String>,
    email_order_enabled: Option<bool>,
    email_delivery_enabled: Option<bool>,
    captcha_provider: Option<String>,
    captcha_site_key: Option<String>,
    captcha_secret: Option<String>,
    discord_webhook_url: Option<String>,
    telegram_bot_token: Option<String>,
    telegram_chat_id: Option<String>,
    support_widget_enabled: Option<bool>,
    embed_enabled: Option<bool>,
}

async fn update_store(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<UpdateStoreRequest>,
) -> Result<Json<Value>, AppError> {
    let mut store = authorize_store(&state, &auth, &store_id, "store:write").await?;
    let stripe_changed = payload.stripe_secret_key.is_some();
    if let Some(name) = payload.name {
        let name = name.trim().to_string();
        if name.len() < 2 || name.len() > 80 {
            return Err(AppError::validation("Store name must be 2-80 characters."));
        }
        store.name = name;
    }
    if let Some(description) = payload.description {
        if description.len() > 2000 {
            return Err(AppError::validation("Description is too long."));
        }
        store.description = description;
    }
    if let Some(currency) = payload.currency {
        let currency = currency.to_ascii_uppercase();
        if !valid_currency(&currency) {
            return Err(AppError::validation("Unsupported currency."));
        }
        store.currency = currency;
    }
    if let Some(email) = payload.support_email {
        let email = email.trim().to_string();
        store.support_email = if email.is_empty() {
            None
        } else if valid_email(&email) {
            Some(normalize_email(&email))
        } else {
            return Err(AppError::validation("Support email is invalid."));
        };
    }
    if let Some(logo_url) = payload.logo_url {
        let logo_url = logo_url.trim().to_string();
        if !logo_url.is_empty()
            && !(logo_url.starts_with("https://") || logo_url.starts_with("http://"))
        {
            return Err(AppError::validation("Logo URL must start with http:// or https://."));
        }
        store.logo_url = if logo_url.is_empty() { None } else { Some(logo_url) };
    }
    if let Some(color) = payload.brand_color {
        if !valid_brand_color(&color) {
            return Err(AppError::validation("Brand color must be a hex color like #22d3ee."));
        }
        store.brand_color = color;
    }
    if let Some(status) = payload.status {
        if !matches!(status.as_str(), "active" | "paused") {
            return Err(AppError::validation("Status must be active or paused."));
        }
        store.status = status;
    }
    if let Some(instructions) = payload.manual_instructions {
        if instructions.len() > 4000 {
            return Err(AppError::validation("Manual instructions are too long."));
        }
        store.manual_instructions = if instructions.trim().is_empty() {
            None
        } else {
            Some(instructions)
        };
    }
    if let Some(key) = payload.stripe_publishable_key {
        store.stripe_publishable_key = if key.trim().is_empty() {
            None
        } else {
            Some(key.trim().to_string())
        };
    }
    if let Some(secret) = payload.stripe_secret_key {
        store.stripe_secret_enc = if secret.trim().is_empty() {
            None
        } else {
            Some(
                state
                    .vault
                    .encrypt(secret.trim())
                    .map_err(|e| AppError::internal(e.context("encrypting Stripe secret")))?,
            )
        };
    }
    if let Some(secret) = payload.stripe_webhook_secret {
        store.stripe_webhook_secret_enc = if secret.trim().is_empty() {
            None
        } else {
            Some(
                state
                    .vault
                    .encrypt(secret.trim())
                    .map_err(|e| AppError::internal(e.context("encrypting Stripe webhook secret")))?,
            )
        };
    }
    if let Some(value) = payload.paypal_client_id {
        store.paypal_client_id = optional_trim(value, 300);
    }
    if let Some(value) = payload.paypal_secret_key {
        store.paypal_secret_enc = encrypt_optional(&state, value, "PayPal secret")?;
    }
    if let Some(value) = payload.paypal_webhook_id {
        store.paypal_webhook_id = optional_trim(value, 200);
    }
    if let Some(value) = payload.paypal_mode {
        let mode = value.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "live" | "sandbox") {
            return Err(AppError::validation("PayPal mode must be live or sandbox."));
        }
        store.paypal_mode = mode;
    }
    if let Some(value) = payload.mollie_api_key {
        store.mollie_api_key_enc = encrypt_optional(&state, value, "Mollie key")?;
    }
    if let Some(value) = payload.coinbase_api_key {
        store.coinbase_api_key_enc = encrypt_optional(&state, value, "Coinbase key")?;
    }
    if let Some(value) = payload.coinbase_webhook_secret {
        store.coinbase_webhook_secret_enc =
            encrypt_optional(&state, value, "Coinbase webhook secret")?;
    }
    if let Some(value) = payload.smtp_host {
        store.smtp_host = optional_trim(value, 255);
    }
    if let Some(port) = payload.smtp_port {
        if port != 0 && !(1..=65535).contains(&port) {
            return Err(AppError::validation("SMTP port must be between 1 and 65535."));
        }
        store.smtp_port = if port == 0 { None } else { Some(port) };
    }
    if let Some(value) = payload.smtp_username {
        store.smtp_username = optional_trim(value, 255);
    }
    if let Some(value) = payload.smtp_password {
        store.smtp_password_enc = encrypt_optional(&state, value, "SMTP password")?;
    }
    if let Some(value) = payload.smtp_from_email {
        let value = value.trim().to_string();
        store.smtp_from_email = if value.is_empty() {
            None
        } else if valid_email(&value) {
            Some(normalize_email(&value))
        } else {
            return Err(AppError::validation("SMTP sender address is invalid."));
        };
    }
    if let Some(value) = payload.smtp_from_name {
        store.smtp_from_name = optional_trim(value, 100);
    }
    if let Some(value) = payload.smtp_security {
        let mode = value.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "starttls" | "tls" | "none") {
            return Err(AppError::validation(
                "SMTP security must be starttls, tls or none.",
            ));
        }
        store.smtp_security = mode;
    }
    if let Some(value) = payload.email_order_enabled {
        store.email_order_enabled = value;
    }
    if let Some(value) = payload.email_delivery_enabled {
        store.email_delivery_enabled = value;
    }
    if let Some(value) = payload.captcha_provider {
        let provider = value.trim().to_ascii_lowercase();
        if !matches!(provider.as_str(), "none" | "turnstile" | "hcaptcha") {
            return Err(AppError::validation(
                "Captcha provider must be none, turnstile or hcaptcha.",
            ));
        }
        store.captcha_provider = provider;
    }
    if let Some(value) = payload.captcha_site_key {
        store.captcha_site_key = optional_trim(value, 300);
    }
    if let Some(value) = payload.captcha_secret {
        store.captcha_secret_enc = encrypt_optional(&state, value, "captcha secret")?;
    }
    if let Some(value) = payload.discord_webhook_url {
        let value = value.trim();
        if !value.is_empty()
            && !(value.starts_with("https://discord.com/api/webhooks/")
                || value.starts_with("https://discordapp.com/api/webhooks/")
                || value.starts_with("https://ptb.discord.com/api/webhooks/"))
        {
            return Err(AppError::validation("Discord webhook URL is invalid."));
        }
        store.discord_webhook_enc = encrypt_optional(&state, value.to_string(), "Discord webhook")?;
    }
    if let Some(value) = payload.telegram_bot_token {
        let value = value.trim();
        if !value.is_empty() && (!value.contains(':') || value.len() < 20) {
            return Err(AppError::validation("Telegram bot token is invalid."));
        }
        store.telegram_bot_token_enc =
            encrypt_optional(&state, value.to_string(), "Telegram bot token")?;
    }
    if let Some(value) = payload.telegram_chat_id {
        store.telegram_chat_id = optional_trim(value, 80);
    }
    if let Some(value) = payload.support_widget_enabled {
        store.support_widget_enabled = value;
    }
    if let Some(value) = payload.embed_enabled {
        store.embed_enabled = value;
    }
    if store.captcha_provider != "none"
        && (store.captcha_site_key.is_none() || store.captcha_secret_enc.is_none())
    {
        return Err(AppError::validation(
            "A captcha provider requires both a site key and a secret key.",
        ));
    }
    if store.smtp_host.is_some() && store.smtp_from_email.is_none() {
        return Err(AppError::validation(
            "Set a sender address when SMTP is configured.",
        ));
    }

    sqlx::query(
        "UPDATE stores SET name = ?, description = ?, currency = ?, support_email = ?, logo_url = ?,
         brand_color = ?, status = ?, manual_instructions = ?, stripe_publishable_key = ?,
         stripe_secret_enc = ?, stripe_webhook_secret_enc = ?, paypal_client_id = ?,
         paypal_secret_enc = ?, paypal_webhook_id = ?, paypal_mode = ?, mollie_api_key_enc = ?,
         coinbase_api_key_enc = ?, coinbase_webhook_secret_enc = ?, smtp_host = ?, smtp_port = ?,
         smtp_username = ?, smtp_password_enc = ?, smtp_from_email = ?, smtp_from_name = ?,
         smtp_security = ?, email_order_enabled = ?, email_delivery_enabled = ?,
         captcha_provider = ?, captcha_site_key = ?, captcha_secret_enc = ?, discord_webhook_enc = ?,
         telegram_bot_token_enc = ?, telegram_chat_id = ?, support_widget_enabled = ?, embed_enabled = ?,
         updated_at = ? WHERE id = ?",
    )
    .bind(&store.name)
    .bind(&store.description)
    .bind(&store.currency)
    .bind(&store.support_email)
    .bind(&store.logo_url)
    .bind(&store.brand_color)
    .bind(&store.status)
    .bind(&store.manual_instructions)
    .bind(&store.stripe_publishable_key)
    .bind(&store.stripe_secret_enc)
    .bind(&store.stripe_webhook_secret_enc)
    .bind(&store.paypal_client_id)
    .bind(&store.paypal_secret_enc)
    .bind(&store.paypal_webhook_id)
    .bind(&store.paypal_mode)
    .bind(&store.mollie_api_key_enc)
    .bind(&store.coinbase_api_key_enc)
    .bind(&store.coinbase_webhook_secret_enc)
    .bind(&store.smtp_host)
    .bind(store.smtp_port)
    .bind(&store.smtp_username)
    .bind(&store.smtp_password_enc)
    .bind(&store.smtp_from_email)
    .bind(&store.smtp_from_name)
    .bind(&store.smtp_security)
    .bind(store.email_order_enabled)
    .bind(store.email_delivery_enabled)
    .bind(&store.captcha_provider)
    .bind(&store.captcha_site_key)
    .bind(&store.captcha_secret_enc)
    .bind(&store.discord_webhook_enc)
    .bind(&store.telegram_bot_token_enc)
    .bind(&store.telegram_chat_id)
    .bind(store.support_widget_enabled)
    .bind(store.embed_enabled)
    .bind(db::now())
    .bind(&store.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating store"))?;

    db::audit(
        &state.db,
        Some(&store.id),
        auth.actor_type(),
        auth.actor_id(),
        "store.updated",
        Some(&store.slug),
        json!({"stripe_changed": stripe_changed}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store.id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    Ok(Json(store_value(&store)))
}

fn optional_trim(value: String, max_len: usize) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.chars().take(max_len).collect())
    }
}

fn encrypt_optional(
    state: &AppState,
    value: String,
    label: &str,
) -> Result<Option<String>, AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    state
        .vault
        .encrypt(value)
        .map(Some)
        .map_err(|e| AppError::internal(e.context(format!("encrypting {label}"))))
}

fn file_value(file: &ProductFile) -> Value {
    json!({
        "id": file.id,
        "name": file.name,
        "original_name": file.original_name,
        "content_type": file.content_type,
        "size_bytes": file.size_bytes,
        "sha256": file.sha256,
        "created_at": file.created_at,
    })
}

async fn list_files(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let files = sqlx::query_as::<_, ProductFile>(
        "SELECT * FROM product_files WHERE store_id = ? ORDER BY created_at DESC",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading files"))?;
    Ok(Json(json!({"files": files.iter().map(file_value).collect::<Vec<_>>()})))
}

async fn upload_file(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request(format!("Malformed upload: {e}")))?
    {
        if field.name() != Some("file") {
            continue;
        }
        let original_name = field
            .file_name()
            .map(sanitize_filename)
            .unwrap_or_else(|| "file".into());
        let content_type = field
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::bad_request(format!("Could not read upload: {e}")))?;
        if data.is_empty() {
            return Err(AppError::validation("Uploaded file is empty."));
        }
        if data.len() > MAX_FILE_BYTES {
            return Err(AppError::validation("Files are limited to 50 MB."));
        }
        let sha256 = hex::encode(Sha256::digest(&data));
        let id = uuid::Uuid::new_v4().to_string();
        let storage_name = format!("{id}-{original_name}");
        let dir = state.config.data_dir.join("uploads").join(&store_id);
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| AppError::internal(anyhow::Error::new(e).context("creating upload dir")))?;
        let path = dir.join(&storage_name);
        tokio::fs::write(&path, &data)
            .await
            .map_err(|e| AppError::internal(anyhow::Error::new(e).context("writing upload")))?;

        sqlx::query(
            "INSERT INTO product_files
             (id, store_id, name, original_name, storage_path, content_type, size_bytes, sha256, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&store_id)
        .bind(&original_name)
        .bind(&original_name)
        .bind(path.to_string_lossy().to_string())
        .bind(&content_type)
        .bind(data.len() as i64)
        .bind(&sha256)
        .bind(db::now())
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "saving file metadata"))?;

        db::audit(
            &state.db,
            Some(&store_id),
            auth.actor_type(),
            auth.actor_id(),
            "file.uploaded",
            Some(&id),
            json!({"name": original_name, "size": data.len()}),
            state.stored_ip_hash(&ip).as_deref(),
        )
        .await;

        let file = sqlx::query_as::<_, ProductFile>("SELECT * FROM product_files WHERE id = ?")
            .bind(&id)
            .fetch_one(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading file"))?;
        return Ok((StatusCode::CREATED, Json(file_value(&file))));
    }
    Err(AppError::bad_request("No `file` field found in the multipart body."))
}

async fn delete_file(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, file_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    let file = sqlx::query_as::<_, ProductFile>(
        "SELECT * FROM product_files WHERE id = ? AND store_id = ?",
    )
    .bind(&file_id)
    .bind(&store_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading file"))?
    .ok_or_else(|| AppError::not_found("File not found."))?;
    sqlx::query("DELETE FROM product_files WHERE id = ?")
        .bind(&file_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "deleting file"))?;
    let _ = tokio::fs::remove_file(&file.storage_path).await;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "file.deleted",
        Some(&file_id),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({"ok": true})))
}

async fn customers(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:read").await?;
    let rows = sqlx::query(
        "SELECT customer_email AS email, COALESCE(MAX(customer_name), '') AS name,
                COUNT(*) AS orders, COALESCE(SUM(total_cents), 0) AS spent,
                MAX(created_at) AS last_order, MIN(created_at) AS first_order
         FROM orders WHERE store_id = ? AND status IN ('pending','fulfilling','fulfilled')
         GROUP BY customer_email ORDER BY spent DESC LIMIT 200",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading customers"))?;
    let customers: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            use sqlx::Row;
            json!({
                "email": row.get::<String, _>("email"),
                "name": row.get::<String, _>("name"),
                "orders": row.get::<i64, _>("orders"),
                "spent_cents": row.get::<i64, _>("spent"),
                "last_order": row.get::<String, _>("last_order"),
                "first_order": row.get::<String, _>("first_order"),
            })
        })
        .collect();
    Ok(Json(json!({"customers": customers})))
}

async fn list_blacklist(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:read").await?;
    let entries = sqlx::query_as::<_, crate::models::BlacklistEntry>(
        "SELECT * FROM blacklist_entries WHERE store_id = ? ORDER BY created_at DESC",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading blacklist"))?;
    Ok(Json(json!({"entries": entries})))
}

#[derive(Deserialize)]
struct BlacklistRequest {
    kind: String,
    value: String,
    reason: Option<String>,
}

async fn add_blacklist(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<BlacklistRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "orders:write").await?;
    let kind = payload.kind.to_ascii_lowercase();
    if !matches!(kind.as_str(), "email" | "domain" | "ip" | "country") {
        return Err(AppError::validation("Blacklist kind must be email, domain, ip or country."));
    }
    let mut value = payload.value.trim().to_ascii_lowercase();
    if value.is_empty() || value.len() > 255 {
        return Err(AppError::validation("Blacklist value is invalid."));
    }
    if kind == "ip" {
        if !state.config.store_ip_hashes {
            return Err(AppError::validation(
                "IP blacklist rules are disabled while CW_STORE_IP_HASHES=false.",
            ));
        }
        let normalized = normalize_ip(&value)
            .ok_or_else(|| AppError::validation("Enter a valid IP address."))?;
        value = state.ip_hash(&normalized);
    }
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO blacklist_entries (id, store_id, kind, value, reason, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&store_id)
    .bind(&kind)
    .bind(&value)
    .bind(payload.reason.unwrap_or_default())
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "adding blacklist entry"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "blacklist.added",
        Some(&value),
        json!({"kind": kind}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn remove_blacklist(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, entry_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:write").await?;
    let affected = sqlx::query("DELETE FROM blacklist_entries WHERE id = ? AND store_id = ?")
        .bind(&entry_id)
        .bind(&store_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "removing blacklist entry"))?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Blacklist entry not found."));
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct AuditQuery {
    limit: Option<i64>,
}

async fn audit_logs(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "store:read").await?;
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let rows = sqlx::query_as::<_, crate::models::AuditLog>(
        "SELECT * FROM audit_logs WHERE store_id = ? ORDER BY created_at DESC LIMIT ?",
    )
    .bind(&store_id)
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading audit logs"))?;
    let logs: Vec<Value> = rows
        .into_iter()
        .map(|log| {
            json!({
                "id": log.id,
                "actor_type": log.actor_type,
                "actor_id": log.actor_id,
                "action": log.action,
                "target": log.target,
                "metadata": serde_json::from_str::<Value>(&log.metadata).unwrap_or(Value::Null),
                "ip_hash": log.ip_hash,
                "created_at": log.created_at,
            })
        })
        .collect();
    Ok(Json(json!({"logs": logs})))
}

