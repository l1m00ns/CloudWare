use axum::body::Bytes;
use axum::extract::{Form, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashMap;

use crate::auth::ClientIp;
use crate::crypto::{constant_time_eq, hmac_sha256_hex, random_token, sha256_hex};
use crate::db;
use crate::error::AppError;
use crate::models::{Order, OrderItem, Store, Variant};
use crate::routes::orders::{delivery_value, public_order_fields};
use crate::services::{captcha, email, fulfillment, payments, webhooks};
use crate::state::AppState;
use crate::util::{is_disposable_email, normalize_email, valid_email};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/stores/{slug}", get(storefront))
        .route("/stores/{slug}/checkout", post(checkout))
        .route("/stores/{slug}/events", post(track_event))
        .route("/orders/{token}", get(order_by_token))
        .route("/downloads/{token}", get(download))
        .route("/signing-keys", get(signing_keys))
        .route("/domain", get(domain_context))
        .route("/payments/stripe/{store_id}", post(stripe_webhook))
        .route("/payments/paypal/{store_id}", post(paypal_webhook))
        .route("/payments/mollie/{store_id}", post(mollie_webhook))
        .route("/payments/coinbase/{store_id}", post(coinbase_webhook))
        .merge(crate::routes::support::public_routes())
}

async fn find_store(state: &AppState, slug: &str) -> Result<Store, AppError> {
    sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE slug = ?")
        .bind(slug)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))
}

fn public_store_value(store: &Store) -> Value {
    json!({
        "id": store.id,
        "name": store.name,
        "slug": store.slug,
        "description": store.description,
        "currency": store.currency,
        "support_email": store.support_email,
        "logo_url": store.logo_url,
        "brand_color": store.brand_color,
        "status": store.status,
        "payment_methods": store.payment_methods(),
        "captcha": if store.captcha_configured() {
            json!({"provider": store.captcha_provider, "site_key": store.captcha_site_key})
        } else {
            Value::Null
        },
        "support_enabled": store.support_widget_enabled,
        "embed_enabled": store.embed_enabled,
        "theme": crate::theme::for_store(store),
        "custom_css": store.custom_css,
    })
}

async fn storefront(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<Value>, AppError> {
    let store = find_store(&state, &slug).await?;
    let products = sqlx::query_as::<_, crate::models::Product>(
        "SELECT * FROM products WHERE store_id = ? AND status = 'active' ORDER BY created_at ASC",
    )
    .bind(&store.id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading storefront"))?;
    let mut product_values = Vec::with_capacity(products.len());
    for product in &products {
        let variants = sqlx::query_as::<_, Variant>(
            "SELECT * FROM product_variants WHERE product_id = ? AND active = 1 ORDER BY sort_order ASC, created_at ASC",
        )
        .bind(&product.id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading variants"))?;
        let mut variant_values = Vec::with_capacity(variants.len());
        for variant in &variants {
            let available = if variant.delivery_type == "license_keys" {
                Some(
                    sqlx::query_scalar::<_, i64>(
                        "SELECT COUNT(*) FROM inventory_items WHERE variant_id = ? AND status = 'available'",
                    )
                    .bind(&variant.id)
                    .fetch_one(&state.db)
                    .await
                    .unwrap_or(0),
                )
            } else {
                variant.stock
            };
            if available.is_some_and(|value| value <= 0) {
                continue;
            }
            variant_values.push(json!({
                "id": variant.id,
                "name": variant.name,
                "price_cents": variant.price_cents,
                "currency": variant.currency,
                "stock_available": available,
                "instant": true,
                "license": variant.license_app_id.is_some(),
            }));
        }
        if variant_values.is_empty() {
            continue;
        }
        product_values.push(json!({
            "id": product.id,
            "name": product.name,
            "slug": product.slug,
            "description": product.description,
            "image_url": product.image_url,
            "featured": product.featured,
            "variants": variant_values,
        }));
    }
    Ok(Json(json!({
        "store": public_store_value(&store),
        "products": product_values,
    })))
}

#[derive(Deserialize)]
struct TrackRequest {
    kind: String,
    product_id: Option<String>,
}

async fn track_event(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(slug): Path<String>,
    Json(payload): Json<TrackRequest>,
) -> Result<Json<Value>, AppError> {
    if !state.rate.check(&format!("track:{ip}"), 120, 60) {
        return Err(AppError::TooManyRequests("Too many events.".into()));
    }
    if payload.kind != "view" && payload.kind != "checkout_start" {
        return Err(AppError::validation("Unknown event kind."));
    }
    let store = find_store(&state, &slug).await?;
    if let Some(product_id) = &payload.product_id {
        let exists: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM products WHERE id = ? AND store_id = ?")
                .bind(product_id)
                .bind(&store.id)
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);
        if exists == 0 {
            return Err(AppError::not_found("Product not found."));
        }
    }
    sqlx::query(
        "INSERT INTO storefront_events (id, store_id, product_id, kind, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&store.id)
    .bind(&payload.product_id)
    .bind(&payload.kind)
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "recording event"))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct CheckoutRequest {
    email: String,
    name: Option<String>,
    items: Vec<CheckoutItem>,
    coupon_code: Option<String>,
    payment_method: Option<String>,
    notes: Option<String>,
    captcha_token: Option<String>,
}

#[derive(Deserialize)]
struct CheckoutItem {
    variant_id: String,
    quantity: Option<i64>,
}

struct CheckoutLine {
    variant: Variant,
    product_name: String,
    quantity: i64,
}

async fn checkout(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<CheckoutRequest>,
) -> Result<Response, AppError> {
    if !state.rate.check(&format!("checkout:{ip}"), 20, 60) {
        return Err(AppError::TooManyRequests(
            "Too many checkout attempts. Try again in a minute.".into(),
        ));
    }
    let store = find_store(&state, &slug).await?;
    if store.status != "active" {
        return Err(AppError::forbidden("This store is not accepting orders right now."));
    }
    captcha::verify(
        &state,
        &store,
        payload.captcha_token.as_deref(),
        Some(&ip),
    )
    .await?;
    let email = normalize_email(&payload.email);
    if !valid_email(&email) {
        return Err(AppError::validation("Enter a valid email address."));
    }
    if is_disposable_email(&email) {
        return Err(AppError::validation(
            "Disposable email addresses are not accepted. Use a permanent email.",
        ));
    }
    let ip_hash = state.ip_hash(&ip);
    let stored_ip_hash = state.stored_ip_hash(&ip);

    // Fraud checks: blacklist by email, domain, IP.
    let blacklist = sqlx::query("SELECT kind, value FROM blacklist_entries WHERE store_id = ?")
        .bind(&store.id)
        .fetch_all(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading blacklist"))?;
    let domain = email.split_once('@').map(|(_, d)| d).unwrap_or("");
    for entry in &blacklist {
        let kind: String = entry.get("kind");
        let value: String = entry.get("value");
        let blocked = match kind.as_str() {
            "email" => value.eq_ignore_ascii_case(&email),
            "domain" => value.eq_ignore_ascii_case(domain),
            // New entries are HMAC hashes; legacy rows may still contain a
            // literal address and remain supported.
            "ip" => value.eq_ignore_ascii_case(&ip) || value.eq_ignore_ascii_case(&ip_hash),
            _ => false,
        };
        if blocked {
            return Err(AppError::forbidden(
                "This order cannot be completed. Contact the store owner.",
            ));
        }
    }

    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if let Some(existing) =
        find_order_by_idempotency(&state, &store, &idempotency_key).await?
    {
        if existing.customer_email != email {
            return Err(AppError::conflict(
                "This idempotency key was already used for another customer.",
            ));
        }
        return checkout_response(&state, &store, existing, true).await;
    }

    if payload.items.is_empty() || payload.items.len() > 30 {
        return Err(AppError::validation("Your cart must contain between 1 and 30 lines."));
    }
    let mut merged: HashMap<String, i64> = HashMap::new();
    let mut order_ids: Vec<String> = Vec::new();
    for item in &payload.items {
        let quantity = item.quantity.unwrap_or(1);
        if !(1..=10).contains(&quantity) {
            return Err(AppError::validation("Quantity must be between 1 and 10."));
        }
        if !merged.contains_key(&item.variant_id) {
            order_ids.push(item.variant_id.clone());
        }
        *merged.entry(item.variant_id.clone()).or_insert(0) += quantity;
    }
    if merged.values().sum::<i64>() > 50 {
        return Err(AppError::validation("A single order is limited to 50 items."));
    }

    let mut lines = Vec::with_capacity(order_ids.len());
    for variant_id in &order_ids {
        let row = sqlx::query(
            "SELECT v.*, p.name AS product_name, p.status AS product_status
             FROM product_variants v JOIN products p ON p.id = v.product_id
             WHERE v.id = ? AND p.store_id = ?",
        )
        .bind(variant_id)
        .bind(&store.id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading cart item"))?;
        let row = row.ok_or_else(|| AppError::validation("A product in your cart is unavailable."))?;
        let product_status: String = row.get("product_status");
        let active: bool = row.get("active");
        if product_status != "active" || !active {
            return Err(AppError::validation("A product in your cart is unavailable."));
        }
        let variant = Variant {
            id: row.get("id"),
            product_id: row.get("product_id"),
            name: row.get("name"),
            sku: row.get("sku"),
            price_cents: row.get("price_cents"),
            currency: row.get("currency"),
            stock: row.get("stock"),
            delivery_type: row.get("delivery_type"),
            static_content: row.get("static_content"),
            file_id: row.get("file_id"),
            license_app_id: row.get("license_app_id"),
            license_duration_hours: row.get("license_duration_hours"),
            license_max_devices: row.get("license_max_devices"),
            license_features: row.get("license_features"),
            dynamic_url: row.get("dynamic_url"),
            max_downloads: row.get("max_downloads"),
            download_expiry_hours: row.get("download_expiry_hours"),
            sort_order: row.get("sort_order"),
            active,
            created_at: row.get("created_at"),
        };
        let quantity = merged[variant_id];
        let available = if variant.delivery_type == "license_keys" {
            sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM inventory_items WHERE variant_id = ? AND status = 'available'",
            )
            .bind(&variant.id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(0)
        } else {
            variant.stock.unwrap_or(i64::MAX)
        };
        if available < quantity {
            return Err(AppError::Conflict(format!(
                "Not enough stock for `{}`. Please reduce the quantity.",
                row.get::<String, _>("product_name")
            )));
        }
        lines.push(CheckoutLine {
            variant,
            product_name: row.get("product_name"),
            quantity,
        });
    }

    let subtotal_cents: i64 = lines
        .iter()
        .map(|line| line.variant.price_cents * line.quantity)
        .sum();
    let mut discount_cents = 0i64;
    let mut coupon_code: Option<String> = None;
    if let Some(code) = payload
        .coupon_code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        let code = code.to_ascii_uppercase();
        let coupon = sqlx::query_as::<_, crate::models::Coupon>(
            "SELECT * FROM coupons WHERE store_id = ? AND code = ?",
        )
        .bind(&store.id)
        .bind(&code)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading coupon"))?;
        let coupon = coupon.ok_or_else(|| AppError::validation("This coupon code is invalid."))?;
        if !coupon.active {
            return Err(AppError::validation("This coupon is no longer active."));
        }
        if coupon
            .expires_at
            .as_ref()
            .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
            .is_some_and(|d| d.with_timezone(&Utc) <= Utc::now())
        {
            return Err(AppError::validation("This coupon has expired."));
        }
        if coupon.max_uses.is_some_and(|max| coupon.times_used >= max) {
            return Err(AppError::validation("This coupon has reached its usage limit."));
        }
        if subtotal_cents < coupon.min_order_cents {
            return Err(AppError::validation(format!(
                "This coupon requires a minimum order of {} {}.",
                coupon.min_order_cents / 100,
                store.currency
            )));
        }
        discount_cents = if coupon.discount_type == "percent" {
            (subtotal_cents * coupon.amount / 100).min(subtotal_cents)
        } else {
            coupon.amount.min(subtotal_cents)
        };
        coupon_code = Some(coupon.code);
    }
    let total_cents = (subtotal_cents - discount_cents).max(0);
    let payment_method = payload.payment_method.unwrap_or_else(|| "manual".into());
    if !store
        .payment_methods()
        .iter()
        .any(|method| *method == payment_method)
    {
        return Err(AppError::validation(
            "This payment method is not available for this store.",
        ));
    }

    let order_id = uuid::Uuid::new_v4().to_string();
    let number = format!(
        "CW-{}-{}",
        Utc::now().format("%y%m%d"),
        hex::encode(&uuid::Uuid::new_v4().as_bytes()[..3]).to_ascii_uppercase()
    );
    let access_token = random_token("cwo_", 32);
    let access_enc = state
        .vault
        .encrypt(&access_token)
        .map_err(|e| AppError::internal(e.context("encrypting order token")))?;
    let now = db::now();
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting transaction"))?;
    sqlx::query(
        "INSERT INTO orders
         (id, store_id, number, customer_email, customer_name, status, currency, subtotal_cents,
          discount_cents, total_cents, payment_method, access_token_hash, access_token_enc,
          idempotency_key, coupon_code, notes, ip_hash, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, 'pending', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&order_id)
    .bind(&store.id)
    .bind(&number)
    .bind(&email)
    .bind(payload.name.unwrap_or_default().chars().take(120).collect::<String>())
    .bind(&store.currency)
    .bind(subtotal_cents)
    .bind(discount_cents)
    .bind(total_cents)
    .bind(&payment_method)
    .bind(sha256_hex(&access_token))
    .bind(access_enc)
    .bind(&idempotency_key)
    .bind(&coupon_code)
    .bind(payload.notes.unwrap_or_default().chars().take(1000).collect::<String>())
    .bind(stored_ip_hash.clone())
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating order"))?;

    for line in &lines {
        sqlx::query(
            "INSERT INTO order_items
             (id, order_id, product_id, variant_id, product_name, variant_name, delivery_type,
              unit_price_cents, quantity, total_cents)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&order_id)
        .bind(&line.variant.product_id)
        .bind(&line.variant.id)
        .bind(&line.product_name)
        .bind(&line.variant.name)
        .bind(&line.variant.delivery_type)
        .bind(line.variant.price_cents)
        .bind(line.quantity)
        .bind(line.variant.price_cents * line.quantity)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "creating order item"))?;

        if line.variant.delivery_type == "license_keys" {
            let ids: Vec<String> = sqlx::query_scalar(
                "SELECT id FROM inventory_items WHERE variant_id = ? AND status = 'available'
                 ORDER BY created_at ASC LIMIT ?",
            )
            .bind(&line.variant.id)
            .bind(line.quantity)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| AppError::from_db(e, "reserving stock"))?;
            if ids.len() as i64 != line.quantity {
                return Err(AppError::Conflict(format!(
                    "Stock changed while checking out for `{}`. Try again.",
                    line.product_name
                )));
            }
            for id in ids {
                let updated = sqlx::query(
                    "UPDATE inventory_items SET status = 'reserved', order_id = ?
                     WHERE id = ? AND status = 'available'",
                )
                .bind(&order_id)
                .bind(&id)
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::from_db(e, "reserving inventory"))?
                .rows_affected();
                if updated == 0 {
                    return Err(AppError::Conflict("Stock is no longer available.".into()));
                }
            }
        } else if let Some(_stock) = line.variant.stock {
            let updated = sqlx::query(
                "UPDATE product_variants SET stock = stock - ? WHERE id = ? AND stock >= ?",
            )
            .bind(line.quantity)
            .bind(&line.variant.id)
            .bind(line.quantity)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::from_db(e, "reserving stock"))?;
            if updated.rows_affected() == 0 {
                return Err(AppError::Conflict(format!(
                    "Stock changed while checking out for `{}`. Try again.",
                    line.product_name
                )));
            }
        }
    }

    if let Some(code) = &coupon_code {
        sqlx::query("UPDATE coupons SET times_used = times_used + 1 WHERE store_id = ? AND code = ?")
            .bind(&store.id)
            .bind(code)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::from_db(e, "updating coupon usage"))?;
    }
    sqlx::query(
        "INSERT INTO storefront_events (id, store_id, kind, created_at) VALUES (?, ?, 'checkout_start', ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&store.id)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .ok();
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing order"))?;

    let order = fulfillment::get_order(&state, &order_id).await?;
    db::audit(
        &state.db,
        Some(&store.id),
        "customer",
        &email,
        "order.created",
        Some(&order.number),
        json!({"total_cents": total_cents, "items": lines.len()}),
        stored_ip_hash.as_deref(),
    )
    .await;
    webhooks::enqueue_event(
        &state,
        &store.id,
        "order.created",
        json!({
            "order_id": order.id,
            "number": order.number,
            "email": order.customer_email,
            "total_cents": order.total_cents,
            "currency": order.currency,
            "payment_method": order.payment_method,
        }),
    )
    .await;
    email::enqueue_order_created(&state, &store, &order).await;

    if total_cents == 0 {
        let order = fulfillment::mark_paid_and_fulfill(&state, &order_id).await?;
        return public_order_response(&state, &store, &order, Some(&access_token), true).await;
    }

    if payment_method != "manual" {
        let session = if payment_method == "stripe" {
            create_stripe_session(&state, &store, &order, &access_token)
                .await
                .map(|(reference, url)| (reference, url))
        } else {
            payments::start(&state, &store, &order, &access_token)
                .await
                .map(|session| (session.reference, session.url))
        };
        match session {
            Ok((reference, url)) => {
                sqlx::query("UPDATE orders SET payment_ref = ?, payment_url = ? WHERE id = ?")
                    .bind(&reference)
                    .bind(&url)
                    .bind(&order.id)
                    .execute(&state.db)
                    .await
                    .map_err(|e| AppError::from_db(e, "saving payment session"))?;
            }
            Err(e) => {
                let _ = fulfillment::cancel_pending_order(&state, &order_id).await;
                return Err(e);
            }
        }
    }

    let order = fulfillment::get_order(&state, &order_id).await?;
    public_order_response(&state, &store, &order, Some(&access_token), true).await
}

async fn find_order_by_idempotency(
    state: &AppState,
    store: &Store,
    key: &str,
) -> Result<Option<Order>, AppError> {
    sqlx::query_as::<_, Order>(
        "SELECT * FROM orders WHERE store_id = ? AND idempotency_key = ?",
    )
    .bind(&store.id)
    .bind(key)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading idempotent order"))
}

async fn checkout_response(
    state: &AppState,
    store: &Store,
    order: Order,
    include_token: bool,
) -> Result<Response, AppError> {
    let access_token = state
        .vault
        .decrypt(&order.access_token_enc)
        .map_err(|e| AppError::internal(e.context("decrypting order token")))?;
    public_order_response(
        state,
        store,
        &order,
        if include_token { Some(&access_token) } else { None },
        true,
    )
    .await
}

async fn public_order_response(
    state: &AppState,
    store: &Store,
    order: &Order,
    access_token: Option<&str>,
    include_items: bool,
) -> Result<Response, AppError> {
    let items = if include_items {
        fulfillment::order_items(&state.db, &order.id).await?
    } else {
        vec![]
    };
    let deliveries = fulfillment::order_deliveries(&state.db, &order.id).await?;
    let delivery_values: Vec<Value> = deliveries
        .iter()
        .filter(|d| d.status == "delivered")
        .map(|delivery| delivery_value(state, delivery))
        .collect();
    let instructions = if order.status == "pending" && order.payment_method == "manual" {
        Some(
            store
                .manual_instructions
                .clone()
                .unwrap_or_else(|| {
                    format!(
                        "Pay using the method agreed with {}. Keep your order number {} as reference. Your order is delivered as soon as payment is confirmed.",
                        store.name, order.number
                    )
                }),
        )
    } else {
        None
    };
    let body = json!({
        "order": public_order_fields(order),
        "store": public_store_value(store),
        "items": items.iter().map(item_value).collect::<Vec<_>>(),
        "deliveries": delivery_values,
        "payment": {
            "method": order.payment_method,
            "checkout_url": order.payment_url,
            "instructions": instructions,
        },
        "access_token": access_token,
        "order_url": access_token.map(|token| format!("{}/s/{}/order/{}", state.config.public_url, store.slug, token)),
    });
    let mut response = Json(body).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, private"),
    );
    Ok(response)
}

fn item_value(item: &OrderItem) -> Value {
    json!({
        "id": item.id,
        "product_id": item.product_id,
        "variant_id": item.variant_id,
        "product_name": item.product_name,
        "variant_name": item.variant_name,
        "delivery_type": item.delivery_type,
        "unit_price_cents": item.unit_price_cents,
        "quantity": item.quantity,
        "total_cents": item.total_cents,
    })
}

async fn order_by_token(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let token = token.trim();
    if token.len() < 20 {
        return Err(AppError::not_found("Order not found."));
    }
    let order = sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE access_token_hash = ?")
        .bind(sha256_hex(token))
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading order"))?
        .ok_or_else(|| AppError::not_found("Order not found."))?;
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&order.store_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    public_order_response(&state, &store, &order, None, true).await
}

async fn download(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    if token.len() < 20 {
        return Err(AppError::not_found("Download not found."));
    }
    let row = sqlx::query(
        "SELECT d.id, d.file_id, d.max_downloads, d.download_count, d.expires_at, d.status,
                o.status AS order_status, f.storage_path, f.original_name, f.content_type
         FROM deliveries d
         JOIN orders o ON o.id = d.order_id
         LEFT JOIN product_files f ON f.id = d.file_id
         WHERE d.download_token_hash = ?",
    )
    .bind(sha256_hex(&token))
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading download"))?
    .ok_or_else(|| AppError::not_found("This download link is invalid."))?;

    let status: String = row.get("status");
    let order_status: String = row.get("order_status");
    if status != "delivered" || matches!(order_status.as_str(), "refunded" | "cancelled") {
        return Err(AppError::forbidden("This download link has been revoked."));
    }
    let max: Option<i64> = row.get("max_downloads");
    let count: i64 = row.get("download_count");
    if max.is_some_and(|m| count >= m) {
        return Err(AppError::forbidden(
            "This download link has reached its download limit.",
        ));
    }
    if let Some(expires) = row.get::<Option<String>, _>("expires_at") {
        if DateTime::parse_from_rfc3339(&expires)
            .map(|d| d.with_timezone(&Utc) <= Utc::now())
            .unwrap_or(true)
        {
            return Err(AppError::forbidden("This download link has expired."));
        }
    }
    let id: String = row.get("id");
    let updated = sqlx::query(
        "UPDATE deliveries SET download_count = download_count + 1
         WHERE id = ? AND (max_downloads IS NULL OR download_count < max_downloads)",
    )
    .bind(&id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "counting download"))?
    .rows_affected();
    if updated == 0 {
        return Err(AppError::forbidden("This download link has reached its download limit."));
    }
    let path: String = row
        .get::<Option<String>, _>("storage_path")
        .ok_or_else(|| AppError::not_found("The file is no longer available."))?;
    let data = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::not_found("The file is no longer available."))?;
    let content_type: String = row
        .get::<Option<String>, _>("content_type")
        .unwrap_or_else(|| "application/octet-stream".into());
    let filename: String = row
        .get::<Option<String>, _>("original_name")
        .unwrap_or_else(|| "download".into());
    let mut response = (StatusCode::OK, data).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!(
            "attachment; filename=\"{}\"",
            filename.replace(['"', '\\', '\r', '\n'], "_")
        ))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, private"),
    );
    Ok(response)
}

async fn domain_context(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let host = host.split(':').next().unwrap_or_default().trim_end_matches('.');
    if host.is_empty() {
        return Ok(Json(json!({"domain": null})));
    }
    let row = sqlx::query(
        "SELECT d.domain, s.slug, s.name, s.brand_color
         FROM store_domains d JOIN stores s ON s.id = d.store_id
         WHERE d.domain = ? COLLATE NOCASE AND d.status = 'active'",
    )
    .bind(host)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading domain context"))?;
    let Some(row) = row else {
        return Ok(Json(json!({"domain": null})));
    };
    Ok(Json(json!({
        "domain": row.get::<String, _>("domain"),
        "store": {
            "slug": row.get::<String, _>("slug"),
            "name": row.get::<String, _>("name"),
            "brand_color": row.get::<String, _>("brand_color"),
        }
    })))
}

async fn signing_keys(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "keys": [{
            "kid": state.signer.key_id,
            "algorithm": "Ed25519",
            "public_key": state.signer.public_key_b64,
            "format": "base64url",
            "usage": "CloudWare license certificates",
        }]
    }))
}

// ─── Stripe ──────────────────────────────────────────────────────────────────

async fn create_stripe_session(
    state: &AppState,
    store: &Store,
    order: &Order,
    access_token: &str,
) -> Result<(String, String), AppError> {
    let secret_enc = store
        .stripe_secret_enc
        .as_ref()
        .ok_or_else(|| AppError::validation("Stripe is not configured."))?;
    let secret = state
        .vault
        .decrypt(secret_enc)
        .map_err(|e| AppError::internal(e.context("decrypting Stripe key")))?;
    let success_url = format!(
        "{}/s/{}/order/{}?paid=1",
        state.config.public_url, store.slug, access_token
    );
    let cancel_url = format!("{}/s/{}", state.config.public_url, store.slug);
    let expires_at = (Utc::now() + chrono::Duration::minutes(31)).timestamp().to_string();
    let params = vec![
        ("mode".to_string(), "payment".to_string()),
        ("success_url".to_string(), success_url),
        ("cancel_url".to_string(), cancel_url),
        ("customer_email".to_string(), order.customer_email.clone()),
        ("client_reference_id".to_string(), order.id.clone()),
        ("metadata[order_id]".to_string(), order.id.clone()),
        ("metadata[store_id]".to_string(), store.id.clone()),
        ("expires_at".to_string(), expires_at),
        ("line_items[0][quantity]".to_string(), "1".to_string()),
        (
            "line_items[0][price_data][currency]".to_string(),
            order.currency.to_ascii_lowercase(),
        ),
        (
            "line_items[0][price_data][unit_amount]".to_string(),
            order.total_cents.to_string(),
        ),
        (
            "line_items[0][price_data][product_data][name]".to_string(),
            format!("{} — {}", store.name, order.number),
        ),
    ];
    let response = state
        .http
        .post("https://api.stripe.com/v1/checkout/sessions")
        .basic_auth(&secret, Some(""))
        .form(&params)
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("Stripe is unreachable: {e}")))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| AppError::Payment(format!("Invalid Stripe response: {e}")))?;
    if !status.is_success() {
        let message = body
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("Stripe refused the checkout session.");
        return Err(AppError::Payment(message.to_string()));
    }
    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Payment("Stripe did not return a session id.".into()))?;
    let url = body
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Payment("Stripe did not return a checkout URL.".into()))?;
    Ok((id.to_string(), url.to_string()))
}

fn verify_stripe_signature(header: &str, payload: &[u8], secret: &str) -> bool {
    let mut timestamp: Option<i64> = None;
    let mut signatures: Vec<&str> = Vec::new();
    for part in header.split(',') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("t=") {
            timestamp = value.parse().ok();
        } else if let Some(value) = part.strip_prefix("v1=") {
            signatures.push(value);
        }
    }
    let timestamp = match timestamp {
        Some(t) => t,
        None => return false,
    };
    if (Utc::now().timestamp() - timestamp).abs() > 300 {
        return false;
    }
    let signed_payload = [timestamp.to_string().as_bytes(), b".", payload].concat();
    let expected = hmac_sha256_hex(secret.as_bytes(), &signed_payload);
    signatures
        .iter()
        .any(|signature| constant_time_eq(signature.as_bytes(), expected.as_bytes()))
}

async fn paypal_webhook(
    State(state): State<AppState>,
    Path(store_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))?;
    payments::handle_paypal_webhook(&state, &store, &headers, &body).await?;
    Ok(Json(json!({"received": true})))
}

#[derive(Deserialize)]
struct MollieWebhook {
    id: String,
}

async fn mollie_webhook(
    State(state): State<AppState>,
    Path(store_id): Path<String>,
    Form(payload): Form<MollieWebhook>,
) -> Result<Json<Value>, AppError> {
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))?;
    payments::handle_mollie_webhook(&state, &store, &payload.id).await?;
    Ok(Json(json!({"received": true})))
}

async fn coinbase_webhook(
    State(state): State<AppState>,
    Path(store_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))?;
    payments::handle_coinbase_webhook(&state, &store, &headers, &body).await?;
    Ok(Json(json!({"received": true})))
}

async fn stripe_webhook(
    State(state): State<AppState>,
    Path(store_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))?;
    let secret_enc = store
        .stripe_webhook_secret_enc
        .as_ref()
        .ok_or_else(|| AppError::bad_request("Stripe webhooks are not configured for this store."))?;
    let secret = state
        .vault
        .decrypt(secret_enc)
        .map_err(|e| AppError::internal(e.context("decrypting Stripe webhook secret")))?;
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("Missing Stripe-Signature header."))?;
    if !verify_stripe_signature(signature, &body, &secret) {
        return Err(AppError::unauthorized("Invalid Stripe signature."));
    }
    let event: Value = serde_json::from_slice(&body)
        .map_err(|_| AppError::bad_request("Invalid Stripe payload."))?;
    let event_type = event.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let object = event.pointer("/data/object").cloned().unwrap_or(Value::Null);
    let session_id = object.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let metadata_order = object
        .pointer("/metadata/order_id")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let reference = object
        .get("client_reference_id")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let order = if !session_id.is_empty() {
        sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE store_id = ? AND payment_ref = ?")
            .bind(&store.id)
            .bind(session_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading Stripe order"))?
    } else {
        None
    };
    let order = match order {
        Some(order) => Some(order),
        None => {
            let id = if !metadata_order.is_empty() {
                metadata_order
            } else {
                reference
            };
            if id.is_empty() {
                None
            } else {
                sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE id = ? AND store_id = ?")
                    .bind(id)
                    .bind(&store.id)
                    .fetch_optional(&state.db)
                    .await
                    .map_err(|e| AppError::from_db(e, "loading Stripe order"))?
            }
        }
    };

    if let Some(order) = order {
        match event_type {
            "checkout.session.completed" | "checkout.session.async_payment_succeeded" => {
                // A completed Checkout Session is not necessarily paid (delayed
                // methods emit `unpaid` first). Only fulfill a paid session whose
                // amount and currency still match the immutable order snapshot.
                let payment_status = object
                    .get("payment_status")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                if !matches!(payment_status, "paid" | "no_payment_required") {
                    tracing::warn!(session_id, payment_status, "Stripe session is not paid");
                    return Ok(Json(json!({"received": true})));
                }
                let amount_total = object.get("amount_total").and_then(|v| v.as_i64());
                let currency = object
                    .get("currency")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&order.currency);
                if amount_total != Some(order.total_cents)
                    || !currency.eq_ignore_ascii_case(&order.currency)
                {
                    tracing::warn!(
                        order_id = %order.id,
                        ?amount_total,
                        currency,
                        expected = order.total_cents,
                        "Stripe amount mismatch"
                    );
                    return Err(AppError::unauthorized("Stripe amount mismatch."));
                }
                if order.status == "pending" || order.status == "fulfilling" || order.status == "failed" {
                    fulfillment::mark_paid_and_fulfill(&state, &order.id).await?;
                }
            }
            "checkout.session.expired" => {
                if order.status == "pending" {
                    let _ = fulfillment::cancel_pending_order(&state, &order.id).await;
                }
            }
            _ => {}
        }
    } else {
        tracing::warn!(event_type, session_id, "Stripe webhook for unknown order");
    }
    Ok(Json(json!({"received": true})))
}

