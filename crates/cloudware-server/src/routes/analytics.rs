use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::auth::{authorize_store, Auth};
use crate::error::AppError;
use crate::services::analytics;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/stores/{store_id}/analytics", get(store_analytics))
}

#[derive(Deserialize)]
struct AnalyticsQuery {
    days: Option<i64>,
}

async fn store_analytics(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
    Query(query): Query<AnalyticsQuery>,
) -> Result<Json<analytics::Overview>, AppError> {
    authorize_store(&state, &auth, &store_id, "analytics:read").await?;
    let overview = analytics::overview(&state, &store_id, query.days.unwrap_or(30)).await?;
    Ok(Json(overview))
}
