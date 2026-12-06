use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{Auth, ClientIp, SESSION_COOKIE};
use crate::crypto::random_token;
use crate::db;
use crate::error::AppError;
use crate::models::User;
use crate::state::AppState;
use crate::util::{normalize_email, unique_store_slug, valid_email, validate_password};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/setup/status", get(setup_status))
        .route("/setup", post(setup))
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/sessions", get(list_sessions).delete(revoke_other_sessions))
        .route("/auth/sessions/{session_id}", delete(revoke_session))
        .route("/auth/password", post(change_password))
}

#[derive(Deserialize)]
struct SetupRequest {
    name: String,
    email: String,
    password: String,
    store_name: Option<String>,
}

async fn setup_status(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let count = db::count_users(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "counting users"))?;
    Ok(Json(json!({
        "needs_setup": count == 0,
        "version": crate::VERSION,
        "signing_key_id": state.signer.key_id,
    })))
}

async fn setup(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    Json(payload): Json<SetupRequest>,
) -> Result<Response, AppError> {
    if !state.rate.check(&format!("setup:{ip}"), 5, 300) {
        return Err(AppError::TooManyRequests(
            "Too many attempts. Try again later.".into(),
        ));
    }
    if db::count_users(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "counting users"))?
        > 0
    {
        return Err(AppError::conflict(
            "CloudWare is already configured. Sign in instead.",
        ));
    }

    let email = normalize_email(&payload.email);
    if !valid_email(&email) {
        return Err(AppError::validation("Enter a valid email address."));
    }
    if payload.name.trim().len() < 2 {
        return Err(AppError::validation("Enter your name."));
    }
    validate_password(&payload.password)?;
    let password_hash = hash_password(&payload.password)?;
    let store_name = payload
        .store_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("My Store")
        .to_string();
    let store_slug = unique_store_slug(&state.db, &store_name).await;

    let user_id = uuid::Uuid::new_v4().to_string();
    let store_id = uuid::Uuid::new_v4().to_string();
    let now = db::now();
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting transaction"))?;
    sqlx::query(
        "INSERT INTO users (id, email, password_hash, name, role, created_at, updated_at)
         VALUES (?, ?, ?, ?, 'owner', ?, ?)",
    )
    .bind(&user_id)
    .bind(&email)
    .bind(&password_hash)
    .bind(payload.name.trim())
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating owner account"))?;
    sqlx::query(
        "INSERT INTO stores (id, owner_id, name, slug, description, currency, brand_color, status, created_at, updated_at)
         VALUES (?, ?, ?, ?, '', 'EUR', '#22d3ee', 'active', ?, ?)",
    )
    .bind(&store_id)
    .bind(&user_id)
    .bind(&store_name)
    .bind(&store_slug)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating store"))?;
    // Atomic bootstrap guard: concurrent setup requests cannot create two owners.
    let locked = sqlx::query(
        "INSERT INTO settings (key, value, created_at, updated_at) VALUES ('bootstrap', 'completed', ?, ?)
         ON CONFLICT(key) DO NOTHING",
    )
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "locking setup"))?
    .rows_affected();
    if locked == 0 {
        return Err(AppError::conflict("CloudWare is already configured. Sign in instead."));
    }
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing setup"))?;

    db::audit(
        &state.db,
        Some(&store_id),
        "user",
        &user_id,
        "setup.completed",
        Some(&email),
        json!({"store_id": store_id}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    let (token, csrf) = create_session(&state, &user_id, &ip, None).await?;
    let user = load_user(&state, &user_id).await?;
    let stores = user_stores(&state, &user_id).await?;
    let mut response = Json(json!({
        "user": user,
        "csrf_token": csrf,
        "stores": stores,
    }))
    .into_response();
    response.headers_mut().append(
        header::SET_COOKIE,
        session_cookie(&state, &token, 30 * 24 * 3600),
    );
    let _ = jar;
    Ok((StatusCode::CREATED, response).into_response())
}

#[derive(Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, AppError> {
    if !state.rate.check(&format!("login:{ip}"), 10, 60) {
        return Err(AppError::TooManyRequests(
            "Too many sign-in attempts. Wait a minute.".into(),
        ));
    }
    let email = normalize_email(&payload.email);
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = ?")
        .bind(&email)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading user"))?
        .ok_or_else(|| AppError::unauthorized("Invalid email or password."))?;

    if !verify_password(&user.password_hash, &payload.password) {
        db::audit(
            &state.db,
            None,
            "anonymous",
            "unknown",
            "auth.login_failed",
            Some(&email),
            json!({}),
            state.stored_ip_hash(&ip).as_deref(),
        )
        .await;
        return Err(AppError::unauthorized("Invalid email or password."));
    }

    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(300).collect::<String>());
    let (token, csrf) = create_session(&state, &user.id, &ip, user_agent.as_deref()).await?;

    db::audit(
        &state.db,
        None,
        "user",
        &user.id,
        "auth.login",
        Some(&email),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    let stores = user_stores(&state, &user.id).await?;
    let mut response = Json(json!({
        "user": user,
        "csrf_token": csrf,
        "stores": stores,
    }))
    .into_response();
    response
        .headers_mut()
        .append(header::SET_COOKIE, session_cookie(&state, &token, 30 * 24 * 3600));
    Ok(response)
}

async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    if let Some(cookie) = jar.get(SESSION_COOKIE) {
        let hash = crate::crypto::sha256_hex(cookie.value());
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(hash)
            .execute(&state.db)
            .await
            .ok();
    }
    let mut response = Json(json!({"ok": true})).into_response();
    response.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&format!(
            "{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
            if state.config.secure_cookies { "; Secure" } else { "" }
        ))
        .map_err(|_| AppError::internal(anyhow::anyhow!("invalid cookie header")))?,
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::HeaderName::from_static("clear-site-data"),
        HeaderValue::from_static("\"cache\""),
    );
    Ok(response)
}

async fn me(State(state): State<AppState>, Auth(auth): Auth) -> Result<Json<Value>, AppError> {
    let authenticated = auth.user()?.clone();
    let user = load_user(&state, &authenticated.id).await?;
    let stores = user_stores(&state, &authenticated.id).await?;
    Ok(Json(json!({
        "user": user,
        "csrf_token": authenticated.csrf_token,
        "stores": stores,
    })))
}

pub async fn load_user(state: &AppState, user_id: &str) -> Result<User, AppError> {
    sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading user"))?
        .ok_or_else(|| AppError::not_found("User not found."))
}

async fn user_stores(state: &AppState, user_id: &str) -> Result<Vec<Value>, AppError> {
    let stores = sqlx::query_as::<_, crate::models::Store>(
        "SELECT * FROM stores WHERE owner_id = ? ORDER BY created_at ASC",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading stores"))?;
    Ok(stores.iter().map(store_value).collect())
}

pub fn store_value(store: &crate::models::Store) -> Value {
    json!({
        "id": store.id,
        "owner_id": store.owner_id,
        "name": store.name,
        "slug": store.slug,
        "description": store.description,
        "currency": store.currency,
        "support_email": store.support_email,
        "logo_url": store.logo_url,
        "brand_color": store.brand_color,
        "status": store.status,
        "stripe_publishable_key": store.stripe_publishable_key,
        "stripe_configured": store.stripe_configured(),
        "manual_instructions": store.manual_instructions,
        "paypal_client_id": store.paypal_client_id,
        "paypal_webhook_id": store.paypal_webhook_id,
        "paypal_mode": store.paypal_mode,
        "paypal_configured": store.paypal_configured(),
        "mollie_configured": store.mollie_configured(),
        "coinbase_configured": store.coinbase_configured(),
        "smtp_host": store.smtp_host,
        "smtp_port": store.smtp_port,
        "smtp_username": store.smtp_username,
        "smtp_from_email": store.smtp_from_email,
        "smtp_from_name": store.smtp_from_name,
        "smtp_security": store.smtp_security,
        "smtp_configured": store.smtp_configured(),
        "email_order_enabled": store.email_order_enabled,
        "email_delivery_enabled": store.email_delivery_enabled,
        "captcha_provider": store.captcha_provider,
        "captcha_site_key": store.captcha_site_key,
        "captcha_configured": store.captcha_configured(),
        "discord_configured": store.discord_webhook_enc.is_some(),
        "telegram_configured": store.telegram_bot_token_enc.is_some()
            && store.telegram_chat_id.is_some(),
        "telegram_chat_id": store.telegram_chat_id,
        "support_widget_enabled": store.support_widget_enabled,
        "embed_enabled": store.embed_enabled,
        "theme_preset": store.theme_preset,
        "custom_css_bytes": store.custom_css.len(),
        "payment_methods": store.payment_methods(),
        "created_at": store.created_at,
        "updated_at": store.updated_at,
    })
}

async fn create_session(
    state: &AppState,
    user_id: &str,
    ip: &str,
    user_agent: Option<&str>,
) -> Result<(String, String), AppError> {
    let token = random_token("cws_", 32);
    let csrf = random_token("csrf_", 24);
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, csrf_token, expires_at, created_at, ip_hash, user_agent)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(crate::crypto::sha256_hex(&token))
    .bind(&csrf)
    .bind(db::now_plus_days(30))
    .bind(db::now())
    .bind(state.stored_ip_hash(ip))
    .bind(user_agent)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating session"))?;
    Ok((token, csrf))
}

async fn list_sessions(
    State(state): State<AppState>,
    Auth(auth): Auth,
) -> Result<Json<Value>, AppError> {
    let user = auth.user()?;
    let rows = sqlx::query(
        "SELECT id, created_at, expires_at, ip_hash, user_agent FROM sessions
         WHERE user_id = ? ORDER BY created_at DESC LIMIT 50",
    )
    .bind(&user.id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading sessions"))?;
    use sqlx::Row;
    let sessions: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "id": row.get::<String, _>("id"),
                "current": row.get::<String, _>("id") == user.session_id,
                "created_at": row.get::<String, _>("created_at"),
                "expires_at": row.get::<String, _>("expires_at"),
                "ip_hash": row.get::<Option<String>, _>("ip_hash"),
                "user_agent": row.get::<Option<String>, _>("user_agent"),
            })
        })
        .collect();
    Ok(Json(json!({"sessions": sessions})))
}

async fn revoke_session(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(session_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let user = auth.user()?;
    if session_id == user.session_id {
        return Err(AppError::validation(
            "Sign out instead of revoking the current session.",
        ));
    }
    let affected = sqlx::query("DELETE FROM sessions WHERE id = ? AND user_id = ?")
        .bind(&session_id)
        .bind(&user.id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "revoking session"))?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Session not found."));
    }
    Ok(Json(json!({"ok": true})))
}

async fn revoke_other_sessions(
    State(state): State<AppState>,
    Auth(auth): Auth,
) -> Result<Json<Value>, AppError> {
    let user = auth.user()?;
    let affected = sqlx::query("DELETE FROM sessions WHERE user_id = ? AND id <> ?")
        .bind(&user.id)
        .bind(&user.session_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "revoking sessions"))?
        .rows_affected();
    Ok(Json(json!({"ok": true, "revoked": affected})))
}

#[derive(Deserialize)]
struct PasswordRequest {
    current_password: String,
    new_password: String,
}

async fn change_password(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<Value>, AppError> {
    let authenticated = auth.user()?.clone();
    let user = load_user(&state, &authenticated.id).await?;
    if !verify_password(&user.password_hash, &payload.current_password) {
        return Err(AppError::unauthorized("Current password is incorrect."));
    }
    crate::util::validate_password(&payload.new_password)?;
    let hash = hash_password(&payload.new_password)?;
    sqlx::query("UPDATE users SET password_hash = ?, updated_at = ? WHERE id = ?")
        .bind(&hash)
        .bind(db::now())
        .bind(&user.id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "updating password"))?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ? AND id <> ?")
        .bind(&user.id)
        .bind(&authenticated.session_id)
        .execute(&state.db)
        .await
        .ok();
    db::audit(
        &state.db,
        None,
        "user",
        &user.id,
        "auth.password_changed",
        Some(&user.email),
        json!({}),
        None,
    )
    .await;
    Ok(Json(json!({"ok": true})))
}

fn session_cookie(state: &AppState, token: &str, max_age: i64) -> HeaderValue {
    let value = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{}",
        if state.config.secure_cookies { "; Secure" } else { "" }
    );
    HeaderValue::from_str(&value).expect("cookie header is ASCII")
}

fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::internal(anyhow::anyhow!("hashing password: {e}")))
}

pub(crate) fn verify_password(hash: &str, password: &str) -> bool {
    let parsed = match PasswordHash::new(hash) {
        Ok(parsed) => parsed,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}
