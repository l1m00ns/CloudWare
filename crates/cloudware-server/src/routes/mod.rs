pub mod analytics;
pub mod auth;
pub mod developers;
pub mod imports;
pub mod licensing;
pub mod mcp;
pub mod orders;
pub mod products;
pub mod public;
pub mod settings;
pub mod stores;
pub mod support;
pub mod theme;

use axum::Router;

use crate::state::AppState;

pub fn api_v1() -> Router<AppState> {
    Router::new()
        .merge(auth::routes())
        .merge(stores::routes())
        .merge(products::routes())
        .merge(orders::routes())
        .merge(licensing::routes())
        .merge(licensing::client_routes())
        .merge(developers::routes())
        .merge(settings::routes())
        .merge(support::routes())
        .merge(analytics::routes())
        .merge(theme::routes())
        .merge(imports::routes())
}
