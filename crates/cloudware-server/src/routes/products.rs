use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use chrono::DateTime;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashSet;

use crate::auth::{authorize_store, Auth, ClientIp};
use crate::crypto::sha256_hex;
use crate::db;
use crate::error::AppError;
use crate::models::{Coupon, Product, Store, Variant};
use crate::services::webhooks;
use crate::state::AppState;
use crate::util::{unique_product_slug, valid_http_url};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/stores/{store_id}/products",
            get(list_products).post(create_product),
        )
        .route(
            "/stores/{store_id}/products/{product_id}",
            get(get_product).patch(update_product).delete(archive_product),
        )
        .route(
            "/stores/{store_id}/products/{product_id}/variants",
            post(create_variant),
        )
        .route(
            "/stores/{store_id}/products/{product_id}/variants/{variant_id}",
            patch(update_variant).delete(delete_variant),
        )
        .route(
            "/stores/{store_id}/variants/{variant_id}/inventory",
            get(list_inventory).post(import_inventory),
        )
        .route(
            "/stores/{store_id}/variants/{variant_id}/inventory/{item_id}",
            delete(delete_inventory),
        )
        .route(
            "/stores/{store_id}/coupons",
            get(list_coupons).post(create_coupon),
        )
        .route(
            "/stores/{store_id}/coupons/{coupon_id}",
            patch(update_coupon).delete(delete_coupon),
        )
}

#[derive(Debug, Clone, Deserialize)]
pub struct VariantRequest {
    pub name: String,
    pub price_cents: i64,
    pub sku: Option<String>,
    pub stock: Option<i64>,
    pub delivery_type: String,
    pub static_content: Option<String>,
    pub file_id: Option<String>,
    pub license_app_id: Option<String>,
    pub license_duration_hours: Option<i64>,
    pub license_max_devices: Option<i64>,
    pub license_features: Option<Vec<String>>,
    pub dynamic_url: Option<String>,
    pub max_downloads: Option<i64>,
    pub download_expiry_hours: Option<i64>,
    pub active: Option<bool>,
    pub sort_order: Option<i64>,
}

struct ValidVariant {
    name: String,
    price_cents: i64,
    sku: Option<String>,
    stock: Option<i64>,
    delivery_type: String,
    static_content: Option<String>,
    file_id: Option<String>,
    license_app_id: Option<String>,
    license_duration_hours: Option<i64>,
    license_max_devices: i64,
    license_features: String,
    dynamic_url: Option<String>,
    max_downloads: i64,
    download_expiry_hours: i64,
    active: bool,
    sort_order: i64,
}

async fn validate_variant(
    state: &AppState,
    store: &Store,
    req: &VariantRequest,
) -> Result<ValidVariant, AppError> {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 120 {
        return Err(AppError::validation("Variant name must be 1-120 characters."));
    }
    if req.price_cents < 0 {
        return Err(AppError::validation("Price cannot be negative."));
    }
    if let Some(stock) = req.stock {
        if stock < 0 {
            return Err(AppError::validation("Stock cannot be negative."));
        }
    }
    if req
        .sku
        .as_deref()
        .map(|s| s.len() > 80)
        .unwrap_or(false)
    {
        return Err(AppError::validation("SKU is too long."));
    }
    let delivery_type = req.delivery_type.to_ascii_lowercase();
    if !matches!(
        delivery_type.as_str(),
        "license_keys" | "generated_license" | "file" | "static" | "dynamic"
    ) {
        return Err(AppError::validation("Unknown delivery type."));
    }
    if delivery_type == "generated_license" && req.license_app_id.is_none() {
        return Err(AppError::validation(
            "Generated licenses require a licensing application.",
        ));
    }
    if let Some(app_id) = &req.license_app_id {
        let exists: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM applications WHERE id = ? AND store_id = ?")
                .bind(app_id)
                .bind(&store.id)
                .fetch_one(&state.db)
                .await
                .map_err(|e| AppError::from_db(e, "checking application"))?;
        if exists == 0 {
            return Err(AppError::validation(
                "The selected licensing application does not belong to this store.",
            ));
        }
    }
    if delivery_type == "file" {
        let file_id = req
            .file_id
            .as_ref()
            .ok_or_else(|| AppError::validation("Choose a file for this variant."))?;
        let exists: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM product_files WHERE id = ? AND store_id = ?")
                .bind(file_id)
                .bind(&store.id)
                .fetch_one(&state.db)
                .await
                .map_err(|e| AppError::from_db(e, "checking file"))?;
        if exists == 0 {
            return Err(AppError::validation("The selected file does not belong to this store."));
        }
    }
    if delivery_type == "static"
        && req
            .static_content
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
    {
        return Err(AppError::validation("Static delivery requires content."));
    }
    if delivery_type == "static" && req.static_content.as_deref().unwrap_or("").len() > 20_000 {
        return Err(AppError::validation("Static delivery content is too long."));
    }
    if delivery_type == "dynamic" {
        let url = req
            .dynamic_url
            .as_deref()
            .ok_or_else(|| AppError::validation("Dynamic delivery requires a webhook URL."))?;
        if !valid_http_url(url) {
            return Err(AppError::validation("Dynamic delivery URL must be http(s)."));
        }
    }
    if let Some(hours) = req.license_duration_hours {
        if hours <= 0 || hours > 24 * 365 * 50 {
            return Err(AppError::validation("License duration is invalid."));
        }
    }
    if req.max_downloads.unwrap_or(5) < 1 {
        return Err(AppError::validation("Downloads must be at least 1."));
    }
    if req.download_expiry_hours.unwrap_or(72) < 1 {
        return Err(AppError::validation("Download expiry must be at least 1 hour."));
    }

    Ok(ValidVariant {
        name,
        price_cents: req.price_cents,
        sku: req.sku.clone().filter(|s| !s.trim().is_empty()),
        stock: req.stock,
        delivery_type,
        static_content: req.static_content.clone().filter(|s| !s.trim().is_empty()),
        file_id: req.file_id.clone(),
        license_app_id: req.license_app_id.clone(),
        license_duration_hours: req.license_duration_hours,
        license_max_devices: req.license_max_devices.unwrap_or(1).max(1),
        license_features: serde_json::to_string(&req.license_features.clone().unwrap_or_default())?,
        dynamic_url: req.dynamic_url.clone(),
        max_downloads: req.max_downloads.unwrap_or(5),
        download_expiry_hours: req.download_expiry_hours.unwrap_or(72),
        active: req.active.unwrap_or(true),
        sort_order: req.sort_order.unwrap_or(0),
    })
}

#[allow(clippy::too_many_arguments)]
async fn insert_variant_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    product_id: &str,
    currency: &str,
    variant: &ValidVariant,
) -> Result<String, AppError> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO product_variants
         (id, product_id, name, sku, price_cents, currency, stock, delivery_type, static_content,
          file_id, license_app_id, license_duration_hours, license_max_devices, license_features,
          dynamic_url, max_downloads, download_expiry_hours, sort_order, active, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(product_id)
    .bind(&variant.name)
    .bind(&variant.sku)
    .bind(variant.price_cents)
    .bind(currency)
    .bind(variant.stock)
    .bind(&variant.delivery_type)
    .bind(&variant.static_content)
    .bind(&variant.file_id)
    .bind(&variant.license_app_id)
    .bind(variant.license_duration_hours)
    .bind(variant.license_max_devices)
    .bind(&variant.license_features)
    .bind(&variant.dynamic_url)
    .bind(variant.max_downloads)
    .bind(variant.download_expiry_hours)
    .bind(variant.sort_order)
    .bind(variant.active)
    .bind(db::now())
    .execute(&mut **tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating variant"))?;
    Ok(id)
}

pub async fn product_value(state: &AppState, product: &Product) -> Result<Value, AppError> {
    let variants = sqlx::query_as::<_, Variant>(
        "SELECT * FROM product_variants WHERE product_id = ? ORDER BY sort_order ASC, created_at ASC",
    )
    .bind(&product.id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading variants"))?;
    let mut variant_values = Vec::with_capacity(variants.len());
    for variant in &variants {
        variant_values.push(variant_value(state, variant).await?);
    }
    let sales: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(oi.quantity), 0) FROM order_items oi
         JOIN orders o ON o.id = oi.order_id
         WHERE oi.product_id = ? AND o.status = 'fulfilled'",
    )
    .bind(&product.id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    Ok(json!({
        "id": product.id,
        "store_id": product.store_id,
        "name": product.name,
        "slug": product.slug,
        "description": product.description,
        "status": product.status,
        "image_url": product.image_url,
        "external_source": product.external_source,
        "external_id": product.external_id,
        "featured": product.featured,
        "created_at": product.created_at,
        "updated_at": product.updated_at,
        "variants": variant_values,
        "sales": sales,
    }))
}

pub async fn variant_value(state: &AppState, variant: &Variant) -> Result<Value, AppError> {
    let (available, pool_count): (Option<i64>, i64) = if variant.delivery_type == "license_keys" {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM inventory_items WHERE variant_id = ? AND status = 'available'",
        )
        .bind(&variant.id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
        (Some(count), count)
    } else {
        (variant.stock, 0)
    };
    let app_name: Option<String> = if let Some(app_id) = &variant.license_app_id {
        sqlx::query_scalar("SELECT name FROM applications WHERE id = ?")
            .bind(app_id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    let file_name: Option<String> = if let Some(file_id) = &variant.file_id {
        sqlx::query_scalar("SELECT original_name FROM product_files WHERE id = ?")
            .bind(file_id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    Ok(json!({
        "id": variant.id,
        "product_id": variant.product_id,
        "name": variant.name,
        "sku": variant.sku,
        "price_cents": variant.price_cents,
        "currency": variant.currency,
        "stock": variant.stock,
        "stock_available": available,
        "pool_count": pool_count,
        "delivery_type": variant.delivery_type,
        "static_content": variant.static_content,
        "file_id": variant.file_id,
        "file_name": file_name,
        "license_app_id": variant.license_app_id,
        "license_app_name": app_name,
        "license_duration_hours": variant.license_duration_hours,
        "license_max_devices": variant.license_max_devices,
        "license_features": crate::util::json_string_list(&variant.license_features),
        "dynamic_url": variant.dynamic_url,
        "max_downloads": variant.max_downloads,
        "download_expiry_hours": variant.download_expiry_hours,
        "sort_order": variant.sort_order,
        "active": variant.active,
        "created_at": variant.created_at,
    }))
}

async fn load_product(
    state: &AppState,
    store_id: &str,
    product_id: &str,
) -> Result<Product, AppError> {
    sqlx::query_as::<_, Product>("SELECT * FROM products WHERE id = ? AND store_id = ?")
        .bind(product_id)
        .bind(store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading product"))?
        .ok_or_else(|| AppError::not_found("Product not found."))
}

async fn list_products(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let products = sqlx::query_as::<_, Product>(
        "SELECT * FROM products WHERE store_id = ? ORDER BY created_at DESC",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading products"))?;
    let mut values = Vec::with_capacity(products.len());
    for product in &products {
        values.push(product_value(&state, product).await?);
    }
    Ok(Json(json!({"products": values})))
}

#[derive(Deserialize)]
struct CreateProductRequest {
    name: String,
    description: Option<String>,
    status: Option<String>,
    image_url: Option<String>,
    featured: Option<bool>,
    variants: Vec<VariantRequest>,
}

async fn create_product(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<CreateProductRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let store = authorize_store(&state, &auth, &store_id, "products:write").await?;
    let name = payload.name.trim().to_string();
    if name.len() < 2 || name.len() > 120 {
        return Err(AppError::validation("Product name must be 2-120 characters."));
    }
    if payload.variants.is_empty() {
        return Err(AppError::validation("Add at least one variant."));
    }
    if payload.variants.len() > 20 {
        return Err(AppError::validation("A product can have up to 20 variants."));
    }
    let status = payload.status.unwrap_or_else(|| "active".into());
    if !matches!(status.as_str(), "active" | "draft" | "archived") {
        return Err(AppError::validation("Invalid product status."));
    }
    let image_url = payload
        .image_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(image) = image_url {
        if !valid_http_url(image) {
            return Err(AppError::validation("Product image must be an http(s) URL."));
        }
    }
    let featured = payload.featured.unwrap_or(false);
    let mut valid_variants = Vec::with_capacity(payload.variants.len());
    for req in &payload.variants {
        valid_variants.push(validate_variant(&state, &store, req).await?);
    }
    let id = uuid::Uuid::new_v4().to_string();
    let slug = unique_product_slug(&state.db, &store_id, &name).await;
    let now = db::now();
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting transaction"))?;
    sqlx::query(
        "INSERT INTO products
         (id, store_id, name, slug, description, status, image_url, featured, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&store_id)
    .bind(&name)
    .bind(&slug)
    .bind(payload.description.unwrap_or_default())
    .bind(&status)
    .bind(image_url)
    .bind(featured)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating product"))?;
    for variant in &valid_variants {
        insert_variant_tx(&mut tx, &id, &store.currency, variant).await?;
    }
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing product"))?;

    webhooks::enqueue_event(
        &state,
        &store_id,
        "product.created",
        json!({"product_id": id, "name": name, "slug": slug}),
    )
    .await;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "product.created",
        Some(&id),
        json!({"name": name}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    let product = load_product(&state, &store_id, &id).await?;
    Ok((StatusCode::CREATED, Json(product_value(&state, &product).await?)))
}

async fn get_product(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, product_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let product = load_product(&state, &store_id, &product_id).await?;
    Ok(Json(product_value(&state, &product).await?))
}

#[derive(Deserialize)]
struct UpdateProductRequest {
    name: Option<String>,
    description: Option<String>,
    status: Option<String>,
    image_url: Option<String>,
    featured: Option<bool>,
}

async fn update_product(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, product_id)): Path<(String, String)>,
    Json(payload): Json<UpdateProductRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    let mut product = load_product(&state, &store_id, &product_id).await?;
    if let Some(name) = payload.name {
        let name = name.trim().to_string();
        if name.len() < 2 || name.len() > 120 {
            return Err(AppError::validation("Product name must be 2-120 characters."));
        }
        product.name = name;
    }
    if let Some(description) = payload.description {
        if description.len() > 20_000 {
            return Err(AppError::validation("Description is too long."));
        }
        product.description = description;
    }
    if let Some(status) = payload.status {
        if !matches!(status.as_str(), "active" | "draft" | "archived") {
            return Err(AppError::validation("Invalid product status."));
        }
        product.status = status;
    }
    if let Some(image) = payload.image_url {
        let image = image.trim().to_string();
        if !image.is_empty() && !valid_http_url(&image) {
            return Err(AppError::validation("Product image must be an http(s) URL."));
        }
        product.image_url = if image.is_empty() { None } else { Some(image) };
    }
    if let Some(featured) = payload.featured {
        product.featured = featured;
    }
    sqlx::query(
        "UPDATE products SET name = ?, description = ?, status = ?, image_url = ?, featured = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&product.name)
    .bind(&product.description)
    .bind(&product.status)
    .bind(&product.image_url)
    .bind(product.featured)
    .bind(db::now())
    .bind(&product.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating product"))?;
    let product = load_product(&state, &store_id, &product_id).await?;
    Ok(Json(product_value(&state, &product).await?))
}

async fn archive_product(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, product_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    let affected = sqlx::query(
        "UPDATE products SET status = 'archived', updated_at = ? WHERE id = ? AND store_id = ?",
    )
    .bind(db::now())
    .bind(&product_id)
    .bind(&store_id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "archiving product"))?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Product not found."));
    }
    Ok(Json(json!({"ok": true})))
}

async fn create_variant(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, product_id)): Path<(String, String)>,
    Json(payload): Json<VariantRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let store = authorize_store(&state, &auth, &store_id, "products:write").await?;
    load_product(&state, &store_id, &product_id).await?;
    let valid = validate_variant(&state, &store, &payload).await?;
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting transaction"))?;
    let id = insert_variant_tx(&mut tx, &product_id, &store.currency, &valid).await?;
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing variant"))?;
    let variant = sqlx::query_as::<_, Variant>("SELECT * FROM product_variants WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading variant"))?;
    Ok((StatusCode::CREATED, Json(variant_value(&state, &variant).await?)))
}

#[derive(Deserialize)]
struct UpdateVariantRequest {
    name: Option<String>,
    price_cents: Option<i64>,
    sku: Option<String>,
    stock: Option<Option<i64>>,
    max_downloads: Option<i64>,
    download_expiry_hours: Option<i64>,
    active: Option<bool>,
    sort_order: Option<i64>,
}

async fn update_variant(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, product_id, variant_id)): Path<(String, String, String)>,
    Json(payload): Json<UpdateVariantRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    load_product(&state, &store_id, &product_id).await?;
    let variant = sqlx::query_as::<_, Variant>(
        "SELECT * FROM product_variants WHERE id = ? AND product_id = ?",
    )
    .bind(&variant_id)
    .bind(&product_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading variant"))?
    .ok_or_else(|| AppError::not_found("Variant not found."))?;

    let name = payload
        .name
        .map(|n| n.trim().to_string())
        .unwrap_or(variant.name);
    if name.is_empty() || name.len() > 120 {
        return Err(AppError::validation("Variant name must be 1-120 characters."));
    }
    let price = payload.price_cents.unwrap_or(variant.price_cents);
    if price < 0 {
        return Err(AppError::validation("Price cannot be negative."));
    }
    let stock = match payload.stock {
        Some(value) => {
            if value.is_some_and(|v| v < 0) {
                return Err(AppError::validation("Stock cannot be negative."));
            }
            value
        }
        None => variant.stock,
    };
    let max_downloads = payload.max_downloads.unwrap_or(variant.max_downloads).max(1);
    let expiry = payload
        .download_expiry_hours
        .unwrap_or(variant.download_expiry_hours)
        .max(1);
    let active = payload.active.unwrap_or(variant.active);
    let sort_order = payload.sort_order.unwrap_or(variant.sort_order);
    sqlx::query(
        "UPDATE product_variants SET name = ?, price_cents = ?, sku = ?, stock = ?, max_downloads = ?,
         download_expiry_hours = ?, active = ?, sort_order = ? WHERE id = ?",
    )
    .bind(&name)
    .bind(price)
    .bind(payload.sku.or(variant.sku))
    .bind(stock)
    .bind(max_downloads)
    .bind(expiry)
    .bind(active)
    .bind(sort_order)
    .bind(&variant_id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating variant"))?;
    let variant = sqlx::query_as::<_, Variant>("SELECT * FROM product_variants WHERE id = ?")
        .bind(&variant_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading variant"))?;
    Ok(Json(variant_value(&state, &variant).await?))
}

async fn delete_variant(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, product_id, variant_id)): Path<(String, String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    load_product(&state, &store_id, &product_id).await?;
    let affected =
        sqlx::query("DELETE FROM product_variants WHERE id = ? AND product_id = ?")
            .bind(&variant_id)
            .bind(&product_id)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "deleting variant"))?
            .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Variant not found."));
    }
    Ok(Json(json!({"ok": true})))
}

async fn list_inventory(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, variant_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let belongs: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM product_variants v JOIN products p ON p.id = v.product_id
         WHERE v.id = ? AND p.store_id = ?",
    )
    .bind(&variant_id)
    .bind(&store_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "checking variant"))?;
    if belongs == 0 {
        return Err(AppError::not_found("Variant not found."));
    }
    let rows = sqlx::query(
        "SELECT id, status, order_id, created_at, delivered_at FROM inventory_items
         WHERE variant_id = ? ORDER BY created_at DESC LIMIT 500",
    )
    .bind(&variant_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading inventory"))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "id": row.get::<String, _>("id"),
                "masked": format!("••••-{}", &row.get::<String, _>("id")[..4]),
                "status": row.get::<String, _>("status"),
                "order_id": row.get::<Option<String>, _>("order_id"),
                "created_at": row.get::<String, _>("created_at"),
                "delivered_at": row.get::<Option<String>, _>("delivered_at"),
            })
        })
        .collect();
    let available: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_items WHERE variant_id = ? AND status = 'available'",
    )
    .bind(&variant_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    Ok(Json(json!({"items": items, "available": available})))
}

#[derive(Deserialize)]
struct ImportInventoryRequest {
    keys: Option<Vec<String>>,
    keys_text: Option<String>,
}

async fn import_inventory(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, variant_id)): Path<(String, String)>,
    Json(payload): Json<ImportInventoryRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    let variant = sqlx::query_as::<_, Variant>(
        "SELECT v.* FROM product_variants v JOIN products p ON p.id = v.product_id
         WHERE v.id = ? AND p.store_id = ?",
    )
    .bind(&variant_id)
    .bind(&store_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading variant"))?
    .ok_or_else(|| AppError::not_found("Variant not found."))?;
    if variant.delivery_type != "license_keys" && variant.delivery_type != "generated_license" {
        return Err(AppError::validation(
            "Inventory can only be imported for key-based variants.",
        ));
    }

    let mut keys: Vec<String> = payload.keys.unwrap_or_default();
    if let Some(text) = payload.keys_text {
        keys.extend(text.lines().map(ToOwned::to_owned));
    }
    if keys.is_empty() {
        return Err(AppError::validation("No keys provided."));
    }
    if keys.len() > 5000 {
        return Err(AppError::validation("Import at most 5,000 keys at a time."));
    }
    let mut seen = HashSet::new();
    let mut clean = Vec::new();
    for key in keys {
        let key = key.trim().to_string();
        if key.is_empty() {
            continue;
        }
        if key.len() < 3 || key.len() > 500 {
            return Err(AppError::validation("Each key must be 3-500 characters."));
        }
        let hash = sha256_hex(&key);
        if seen.insert(hash) {
            clean.push(key);
        }
    }
    if clean.is_empty() {
        return Err(AppError::validation("No usable keys found."));
    }

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting transaction"))?;
    let mut inserted = 0i64;
    let mut duplicates = 0i64;
    for key in &clean {
        let value_hash = sha256_hex(key);
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM inventory_items WHERE variant_id = ? AND value_hash = ?",
        )
        .bind(&variant_id)
        .bind(&value_hash)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "checking duplicate key"))?;
        if exists > 0 {
            duplicates += 1;
            continue;
        }
        let encrypted = state
            .vault
            .encrypt(key)
            .map_err(|e| AppError::internal(e.context("encrypting inventory key")))?;
        sqlx::query(
            "INSERT INTO inventory_items (id, variant_id, value_enc, value_hash, status, created_at)
             VALUES (?, ?, ?, ?, 'available', ?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&variant_id)
        .bind(encrypted)
        .bind(&value_hash)
        .bind(db::now())
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "importing inventory key"))?;
        inserted += 1;
    }
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing inventory"))?;

    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "inventory.imported",
        Some(&variant_id),
        json!({"inserted": inserted, "duplicates": duplicates}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;

    let available: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_items WHERE variant_id = ? AND status = 'available'",
    )
    .bind(&variant_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    Ok(Json(json!({
        "inserted": inserted,
        "duplicates": duplicates,
        "available": available,
    })))
}

async fn delete_inventory(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, variant_id, item_id)): Path<(String, String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    let affected = sqlx::query(
        "DELETE FROM inventory_items WHERE id = ? AND variant_id = ?
         AND status = 'available'
         AND variant_id IN (SELECT v.id FROM product_variants v JOIN products p ON p.id = v.product_id WHERE p.store_id = ?)",
    )
    .bind(&item_id)
    .bind(&variant_id)
    .bind(&store_id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "deleting inventory item"))?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Available inventory item not found."));
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct CreateCouponRequest {
    code: String,
    discount_type: String,
    amount: i64,
    min_order_cents: Option<i64>,
    max_uses: Option<i64>,
    expires_at: Option<String>,
    active: Option<bool>,
}

fn validate_coupon(payload: &CreateCouponRequest) -> Result<(), AppError> {
    let code = payload.code.trim();
    if code.len() < 3
        || code.len() > 32
        || !code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::validation(
            "Coupon code must be 3-32 letters, digits, dashes or underscores.",
        ));
    }
    if !matches!(payload.discount_type.as_str(), "percent" | "fixed") {
        return Err(AppError::validation("Coupon type must be percent or fixed."));
    }
    if payload.amount <= 0 {
        return Err(AppError::validation("Coupon amount must be positive."));
    }
    if payload.discount_type == "percent" && payload.amount > 100 {
        return Err(AppError::validation("A percentage coupon cannot exceed 100%."));
    }
    if payload.min_order_cents.unwrap_or(0) < 0 || payload.max_uses.is_some_and(|m| m < 1) {
        return Err(AppError::validation("Coupon limits are invalid."));
    }
    if let Some(expires) = &payload.expires_at {
        DateTime::parse_from_rfc3339(expires)
            .map_err(|_| AppError::validation("Coupon expiry must be an RFC3339 date."))?;
    }
    Ok(())
}

async fn list_coupons(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:read").await?;
    let coupons = sqlx::query_as::<_, Coupon>(
        "SELECT * FROM coupons WHERE store_id = ? ORDER BY created_at DESC",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading coupons"))?;
    Ok(Json(json!({"coupons": coupons})))
}

async fn create_coupon(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path(store_id): Path<String>,
    Json(payload): Json<CreateCouponRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    validate_coupon(&payload)?;
    let id = uuid::Uuid::new_v4().to_string();
    let code = payload.code.trim().to_ascii_uppercase();
    sqlx::query(
        "INSERT INTO coupons
         (id, store_id, code, discount_type, amount, min_order_cents, max_uses, times_used, active, expires_at, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&store_id)
    .bind(&code)
    .bind(&payload.discount_type)
    .bind(payload.amount)
    .bind(payload.min_order_cents.unwrap_or(0))
    .bind(payload.max_uses)
    .bind(payload.active.unwrap_or(true))
    .bind(&payload.expires_at)
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating coupon"))?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "coupon.created",
        Some(&code),
        json!({"type": payload.discount_type, "amount": payload.amount}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    webhooks::enqueue_event(
        &state,
        &store_id,
        "coupon.created",
        json!({"coupon_id": id, "code": code}),
    )
    .await;
    let coupon = sqlx::query_as::<_, Coupon>("SELECT * FROM coupons WHERE id = ?")
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading coupon"))?;
    Ok((StatusCode::CREATED, Json(json!(coupon))))
}

#[derive(Deserialize)]
struct UpdateCouponRequest {
    active: Option<bool>,
    max_uses: Option<Option<i64>>,
    expires_at: Option<Option<String>>,
}

async fn update_coupon(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, coupon_id)): Path<(String, String)>,
    Json(payload): Json<UpdateCouponRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    let coupon = sqlx::query_as::<_, Coupon>("SELECT * FROM coupons WHERE id = ? AND store_id = ?")
        .bind(&coupon_id)
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading coupon"))?
        .ok_or_else(|| AppError::not_found("Coupon not found."))?;
    let active = payload.active.unwrap_or(coupon.active);
    let max_uses = match payload.max_uses {
        Some(value) => {
            if value.is_some_and(|v| v < 1) {
                return Err(AppError::validation("Max uses must be at least 1."));
            }
            value
        }
        None => coupon.max_uses,
    };
    let expires_at = match payload.expires_at {
        Some(value) => {
            if let Some(date) = &value {
                DateTime::parse_from_rfc3339(date)
                    .map_err(|_| AppError::validation("Coupon expiry must be an RFC3339 date."))?;
            }
            value
        }
        None => coupon.expires_at,
    };
    sqlx::query("UPDATE coupons SET active = ?, max_uses = ?, expires_at = ? WHERE id = ?")
        .bind(active)
        .bind(max_uses)
        .bind(&expires_at)
        .bind(&coupon_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "updating coupon"))?;
    let coupon = sqlx::query_as::<_, Coupon>("SELECT * FROM coupons WHERE id = ?")
        .bind(&coupon_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading coupon"))?;
    Ok(Json(json!(coupon)))
}

async fn delete_coupon(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, coupon_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "products:write").await?;
    let affected = sqlx::query("DELETE FROM coupons WHERE id = ? AND store_id = ?")
        .bind(&coupon_id)
        .bind(&store_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "deleting coupon"))?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found("Coupon not found."));
    }
    Ok(Json(json!({"ok": true})))
}

