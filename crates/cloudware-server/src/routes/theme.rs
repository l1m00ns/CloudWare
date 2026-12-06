//! Theme Studio API. Themes are validated server-side and stored per store.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{authorize_store, Auth, ClientIp};
use crate::db;
use crate::error::AppError;
use crate::state::AppState;
use crate::theme::{preset_catalog, sanitize_css, value_for_store, Theme};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/theme-presets", get(presets))
        .route(
            "/stores/{store_id}/theme",
            get(get_theme).put(update_theme),
        )
        .route("/stores/{store_id}/theme/reset", post(reset_theme))
}

async fn presets(Auth(_auth): Auth) -> Json<Value> {
    Json(json!({ "presets": preset_catalog() }))
}

async fn get_theme(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let store = authorize_store(&state, &auth, &store_id, "store:read").await?;
    Ok(Json(json!({
        "theme": crate::theme::for_store(&store),
        "preset": store.theme_preset,
        "custom_css": store.custom_css,
        "presets": preset_catalog(),
        "custom_css_limit": crate::theme::MAX_CSS_BYTES,
    })))
}

#[derive(Deserialize)]
struct UpdateThemeRequest {
    theme: Theme,
    #[serde(default)]
    custom_css: String,
}

async fn update_theme(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<UpdateThemeRequest>,
) -> Result<Json<Value>, AppError> {
    let store = authorize_store(&state, &auth, &store_id, "store:write").await?;
    let theme = payload.theme.validate().map_err(AppError::validation)?;
    let css = sanitize_css(&payload.custom_css).map_err(AppError::validation)?;
    let preset = if theme.preset.is_empty() {
        "custom".to_string()
    } else {
        theme.preset.clone()
    };
    sqlx::query(
        "UPDATE stores SET theme_json = ?, theme_preset = ?, custom_css = ?, updated_at = ? WHERE id = ?",
    )
    .bind(theme.to_value().to_string())
    .bind(&preset)
    .bind(&css)
    .bind(db::now())
    .bind(&store.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "saving theme"))?;

    db::audit(
        &state.db,
        Some(&store.id),
        auth.actor_type(),
        auth.actor_id(),
        "theme.updated",
        Some(&preset),
        json!({
            "mode": theme.mode,
            "grid_columns": theme.grid_columns,
            "custom_css_bytes": css.len(),
        }),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    Ok(Json(json!({
        "theme": theme,
        "preset": preset,
        "custom_css": css,
    })))
}

#[derive(Deserialize, Default)]
struct ResetThemeRequest {
    preset: Option<String>,
}

async fn reset_theme(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<ResetThemeRequest>,
) -> Result<Json<Value>, AppError> {
    let store = authorize_store(&state, &auth, &store_id, "store:write").await?;
    let preset = payload
        .preset
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("midnight");
    let theme = Theme::preset(preset).validate().map_err(AppError::validation)?;
    sqlx::query(
        "UPDATE stores SET theme_json = ?, theme_preset = ?, custom_css = '', updated_at = ? WHERE id = ?",
    )
    .bind(theme.to_value().to_string())
    .bind(preset)
    .bind(db::now())
    .bind(&store.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "resetting theme"))?;

    db::audit(
        &state.db,
        Some(&store.id),
        auth.actor_type(),
        auth.actor_id(),
        "theme.reset",
        Some(preset),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    let store = sqlx::query_as::<_, crate::models::Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store.id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    Ok(Json(value_for_store(&store)))
}

