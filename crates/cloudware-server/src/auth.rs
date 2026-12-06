use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{header, Method};
use axum_extra::extract::CookieJar;
use chrono::Utc;
use serde_json::json;
use std::net::{IpAddr, SocketAddr};

use crate::crypto::{constant_time_eq, parse_api_key, sha256_hex};
use crate::db;
use crate::error::AppError;
use crate::models::{ApiKey, Store, User};
use crate::state::AppState;

pub const SESSION_COOKIE: &str = "cw_session";

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
    pub csrf_token: String,
    pub session_id: String,
}

#[derive(Debug, Clone)]
pub struct ApiKeyActor {
    pub key_id: String,
    pub store_id: String,
    pub name: String,
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Actor {
    User(AuthenticatedUser),
    ApiKey(ApiKeyActor),
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub actor: Actor,
}

impl AuthContext {
    pub fn user(&self) -> Result<&AuthenticatedUser, AppError> {
        match &self.actor {
            Actor::User(u) => Ok(u),
            Actor::ApiKey(_) => Err(AppError::forbidden(
                "This endpoint requires a dashboard session, not an API key.",
            )),
        }
    }

    pub fn actor_id(&self) -> &str {
        match &self.actor {
            Actor::User(u) => &u.id,
            Actor::ApiKey(k) => &k.key_id,
        }
    }

    pub fn actor_type(&self) -> &'static str {
        match self.actor {
            Actor::User(_) => "user",
            Actor::ApiKey(_) => "api_key",
        }
    }

    pub fn require_scope(&self, scope: &str) -> Result<(), AppError> {
        match &self.actor {
            Actor::User(_) => Ok(()),
            Actor::ApiKey(k) => {
                if k.scopes.iter().any(|s| s == "*" || s == scope) {
                    Ok(())
                } else {
                    Err(AppError::forbidden(format!(
                        "API key is missing the `{scope}` scope."
                    )))
                }
            }
        }
    }
}

pub struct Auth(pub AuthContext);

impl FromRequestParts<AppState> for Auth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(value) = parts.headers.get(header::AUTHORIZATION) {
            let value = value
                .to_str()
                .map_err(|_| AppError::unauthorized("Invalid Authorization header."))?;
            let token = value
                .strip_prefix("Bearer ")
                .ok_or_else(|| AppError::unauthorized("Expected `Authorization: Bearer <key>`."))?;
            return authenticate_api_key(state, token).await.map(Auth);
        }

        let jar = CookieJar::from_headers(&parts.headers);
        let raw = jar
            .get(SESSION_COOKIE)
            .map(|c| c.value().to_string())
            .ok_or_else(|| AppError::unauthorized("Authentication required."))?;
        let token_hash = sha256_hex(&raw);

        let row = sqlx::query_as::<_, (String, String, String, String, String, String, String, String, String)>(
            "SELECT s.id, s.csrf_token, s.expires_at, u.id, u.email, u.name, u.role, u.created_at, u.updated_at
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?",
        )
        .bind(&token_hash)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading session"))?
        .ok_or_else(|| AppError::unauthorized("Session expired or invalid. Please sign in again."))?;

        let (session_id, csrf_token, expires_at, user_id, email, name, role, created_at, updated_at) = row;
        let expires = chrono::DateTime::parse_from_rfc3339(&expires_at)
            .map_err(|_| AppError::unauthorized("Session expired. Please sign in again."))?;
        if expires.with_timezone(&Utc) <= Utc::now() {
            sqlx::query("DELETE FROM sessions WHERE id = ?")
                .bind(&session_id)
                .execute(&state.db)
                .await
                .ok();
            return Err(AppError::unauthorized("Session expired. Please sign in again."));
        }

        let method = &parts.method;
        if !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
            let provided = parts
                .headers
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default();
            if !constant_time_eq(provided.as_bytes(), csrf_token.as_bytes()) {
                return Err(AppError::forbidden(
                    "Missing or invalid CSRF token. Refresh the dashboard and try again.",
                ));
            }
        }

        let _ = (created_at, updated_at);
        Ok(Auth(AuthContext {
            actor: Actor::User(AuthenticatedUser {
                id: user_id,
                email,
                name,
                role,
                csrf_token,
                session_id,
            }),
        }))
    }
}

async fn authenticate_api_key(state: &AppState, token: &str) -> Result<AuthContext, AppError> {
    let (prefix, secret) =
        parse_api_key(token).ok_or_else(|| AppError::unauthorized("Malformed API key."))?;
    let key = sqlx::query_as::<_, ApiKey>("SELECT * FROM api_keys WHERE prefix = ?")
        .bind(prefix)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading API key"))?
        .ok_or_else(|| AppError::unauthorized("Invalid API key."))?;

    if key.revoked_at.is_some() {
        return Err(AppError::unauthorized("This API key has been revoked."));
    }
    if let Some(expires_at) = &key.expires_at {
        if chrono::DateTime::parse_from_rfc3339(expires_at)
            .map(|d| d.with_timezone(&Utc) <= Utc::now())
            .unwrap_or(true)
        {
            return Err(AppError::unauthorized("This API key has expired."));
        }
    }
    if !constant_time_eq(sha256_hex(secret).as_bytes(), key.secret_hash.as_bytes()) {
        return Err(AppError::unauthorized("Invalid API key."));
    }

    sqlx::query("UPDATE api_keys SET last_used_at = ? WHERE id = ?")
        .bind(db::now())
        .bind(&key.id)
        .execute(&state.db)
        .await
        .ok();

    let scopes: Vec<String> = serde_json::from_str(&key.scopes).unwrap_or_default();
    Ok(AuthContext {
        actor: Actor::ApiKey(ApiKeyActor {
            key_id: key.id,
            store_id: key.store_id,
            name: key.name,
            scopes,
        }),
    })
}

/// Fetch a store the caller may manage. API keys are pinned to one store.
pub async fn authorize_store(
    state: &AppState,
    auth: &AuthContext,
    store_id: &str,
    scope: &str,
) -> Result<Store, AppError> {
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))?;

    match &auth.actor {
        Actor::User(user) => {
            if store.owner_id != user.id && user.role != "admin" {
                return Err(AppError::not_found("Store not found."));
            }
        }
        Actor::ApiKey(key) => {
            if key.store_id != store.id {
                return Err(AppError::forbidden("This API key belongs to another store."));
            }
            auth.require_scope(scope)?;
        }
    }
    Ok(store)
}

pub async fn authorize_user(state: &AppState, user_id: &str) -> Result<User, AppError> {
    sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading user"))?
        .ok_or_else(|| AppError::not_found("User not found."))
}

pub struct ClientIp(pub String);

/// Parse and canonicalize a proxy header or socket address. Rejecting arbitrary
/// strings prevents header injection into rate-limit keys and captcha requests.
pub(crate) fn normalize_ip(raw: &str) -> Option<String> {
    let value = raw.trim().trim_matches('"');
    if value.is_empty() || value.eq_ignore_ascii_case("unknown") {
        return None;
    }
    let value = value
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']').map(|(ip, _)| ip))
        .unwrap_or(value);
    if let Ok(ip) = value.parse::<IpAddr>() {
        return Some(ip.to_string());
    }
    if let Ok(socket) = value.parse::<SocketAddr>() {
        return Some(socket.ip().to_string());
    }
    None
}

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if state.config.trust_proxy {
            if let Some(forwarded) = parts.headers.get("x-forwarded-for") {
                if let Ok(value) = forwarded.to_str() {
                    for candidate in value.split(',') {
                        if let Some(ip) = normalize_ip(candidate) {
                            return Ok(ClientIp(ip));
                        }
                    }
                }
            }
            if let Some(real) = parts.headers.get("x-real-ip") {
                if let Ok(value) = real.to_str() {
                    if let Some(ip) = normalize_ip(value) {
                        return Ok(ClientIp(ip));
                    }
                }
            }
        }
        if let Some(ConnectInfo(addr)) = parts.extensions.get::<ConnectInfo<SocketAddr>>() {
            return Ok(ClientIp(addr.ip().to_string()));
        }
        Ok(ClientIp("unknown".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_ip;

    #[test]
    fn client_ip_headers_are_canonicalized() {
        assert_eq!(normalize_ip("203.0.113.9"), Some("203.0.113.9".into()));
        assert_eq!(
            normalize_ip("[2001:db8::1]:443"),
            Some("2001:db8::1".into())
        );
        assert_eq!(normalize_ip("unknown"), None);
        assert_eq!(normalize_ip("not-an-ip"), None);
        assert_eq!(normalize_ip(""), None);
    }
}

pub fn audit_metadata(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(_) => value,
        other => json!({ "value": other }),
    }
}

pub fn bearer_from_headers(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(ToOwned::to_owned)
}
