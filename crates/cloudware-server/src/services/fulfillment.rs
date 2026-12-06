use anyhow::Context;
use chrono::Utc;
use serde_json::json;
use sqlx::Row;

use crate::crypto::{generate_license_key, normalize_license_key, random_token, sha256_hex};
use crate::db;
use crate::error::AppError;
use crate::models::{Delivery, Order, OrderItem};
use crate::services::licensing::{self, NewLicense};
use crate::services::{email, notifications, webhooks};
use crate::state::AppState;

pub async fn get_order(state: &AppState, order_id: &str) -> Result<Order, AppError> {
    sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE id = ?")
        .bind(order_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading order"))?
        .ok_or_else(|| AppError::not_found("Order not found."))
}

pub async fn order_items(pool: &sqlx::SqlitePool, order_id: &str) -> Result<Vec<OrderItem>, AppError> {
    sqlx::query_as::<_, OrderItem>(
        "SELECT * FROM order_items WHERE order_id = ? ORDER BY rowid ASC",
    )
    .bind(order_id)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::from_db(e, "loading order items"))
}

pub async fn order_deliveries(pool: &sqlx::SqlitePool, order_id: &str) -> Result<Vec<Delivery>, AppError> {
    sqlx::query_as::<_, Delivery>("SELECT * FROM deliveries WHERE order_id = ? ORDER BY rowid ASC")
        .bind(order_id)
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::from_db(e, "loading deliveries"))
}

/// Marks a pending order as paid and delivers every purchased item exactly once.
pub async fn mark_paid_and_fulfill(state: &AppState, order_id: &str) -> Result<Order, AppError> {
    let order = get_order(state, order_id).await?;
    if order.status == "fulfilled" {
        return Ok(order);
    }
    if !["pending", "fulfilling", "failed"].contains(&order.status.as_str()) {
        return Err(AppError::conflict(format!(
            "Cannot fulfill an order with status `{}`.",
            order.status
        )));
    }

    let items = order_items(&state.db, order_id).await?;

    // Claim the order to avoid concurrent fulfilment.
    let claimed = sqlx::query(
        "UPDATE orders SET status = 'fulfilling', paid_at = COALESCE(paid_at, ?), updated_at = ?
         WHERE id = ? AND status IN ('pending','fulfilling','failed')",
    )
    .bind(db::now())
    .bind(db::now())
    .bind(order_id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "claiming order"))?;
    if claimed.rows_affected() == 0 {
        return get_order(state, order_id).await;
    }

    // Fetch current variant metadata for delivery configuration.
    #[derive(sqlx::FromRow)]
    struct VariantCfg {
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
        name: String,
        product_name: String,
    }

    let mut cfgs: std::collections::HashMap<String, VariantCfg> = std::collections::HashMap::new();
    for item in &items {
        if let Some(cfg) = sqlx::query_as::<_, VariantCfg>(
            "SELECT v.delivery_type, v.static_content, v.file_id, v.license_app_id,
                    v.license_duration_hours, v.license_max_devices, v.license_features,
                    v.dynamic_url, v.max_downloads, v.download_expiry_hours,
                    v.name, p.name AS product_name
             FROM product_variants v JOIN products p ON p.id = v.product_id
             WHERE v.id = ?",
        )
        .bind(&item.variant_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading variant"))?
        {
            cfgs.insert(item.variant_id.clone(), cfg);
        }
    }

    // Dynamic delivery calls happen before the transaction so we can keep the
    // database work atomic. The order id doubles as an idempotency key for the
    // seller's endpoint.
    // Preload licensing applications so no pool query happens while the write
    // transaction is open (SQLite allows one writer at a time).
    let mut apps: std::collections::HashMap<String, crate::models::Application> =
        std::collections::HashMap::new();
    for cfg in cfgs.values() {
        if let Some(app_id) = &cfg.license_app_id {
            if !apps.contains_key(app_id) {
                let app = licensing::app_by_id(&state.db, app_id).await?;
                apps.insert(app_id.clone(), app);
            }
        }
    }

    let mut dynamic_content: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for item in &items {
        if let Some(cfg) = cfgs.get(&item.variant_id) {
            if cfg.delivery_type == "dynamic" {
                let content = call_dynamic_delivery(state, cfg.dynamic_url.as_deref(), &order, item)
                    .await
                    .map_err(|e| {
                        AppError::Payment(format!(
                            "Dynamic delivery failed for `{}`: {e}",
                            cfg.product_name
                        ))
                    })?;
                dynamic_content.insert(item.id.clone(), content);
            }
        }
    }

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting transaction"))?;
    let now = db::now();
    let mut created_licenses: Vec<(String, String)> = Vec::new();

    for item in &items {
        let cfg = cfgs.get(&item.variant_id).ok_or_else(|| {
            AppError::Validation(format!(
                "Variant `{}` no longer exists; cannot fulfill `{}`.",
                item.variant_id, item.product_name
            ))
        })?;

        for _ in 0..item.quantity {
            let delivery_id = uuid::Uuid::new_v4().to_string();
            let (kind, content, file_id, token_hash, token_enc, max_downloads, expires_at) =
                match cfg.delivery_type.as_str() {
                    "license_keys" => {
                        let row = sqlx::query(
                            "SELECT id, value_enc FROM inventory_items
                             WHERE variant_id = ? AND status = 'reserved' AND order_id = ?
                             ORDER BY created_at ASC LIMIT 1",
                        )
                        .bind(&item.variant_id)
                        .bind(order_id)
                        .fetch_optional(&mut *tx)
                        .await
                        .map_err(|e| AppError::from_db(e, "reserving inventory"))?;
                        let row = row.ok_or_else(|| {
                            AppError::Conflict(format!(
                                "Stock is no longer available for `{}`.",
                                item.product_name
                            ))
                        })?;
                        let inventory_id: String = row.get("id");
                        let value_enc: String = row.get("value_enc");
                        let key = state
                            .vault
                            .decrypt(&value_enc)
                            .map_err(|e| AppError::internal(e.context("decrypting inventory")))?;
                        sqlx::query(
                            "UPDATE inventory_items SET status = 'delivered', delivered_at = ? WHERE id = ?",
                        )
                        .bind(&now)
                        .bind(&inventory_id)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| AppError::from_db(e, "delivering inventory"))?;

                        if let Some(app_id) = &cfg.license_app_id {
                            let app = apps.get(app_id).cloned().ok_or_else(|| {
                                AppError::Validation(
                                    "The licensing application for this product no longer exists."
                                        .into(),
                                )
                            })?;
                            let features = licensing::parse_features(&cfg.license_features);
                            let license_id = licensing::insert_license_tx(
                                &mut tx,
                                &state.vault,
                                NewLicense {
                                    app_id: app.id.clone(),
                                    key: normalize_license_key(&key),
                                    license_type: if cfg.license_duration_hours.is_some() {
                                        "days".into()
                                    } else {
                                        "lifetime".into()
                                    },
                                    duration_hours: cfg.license_duration_hours,
                                    max_devices: cfg.license_max_devices,
                                    note: format!("Order {}", order.number),
                                    customer_email: Some(order.customer_email.clone()),
                                    order_id: Some(order.id.clone()),
                                    plan: "default".into(),
                                    features,
                                    status: "inactive".into(),
                                },
                            )
                            .await?;
                            created_licenses.push((license_id, app.name.clone()));
                        }
                        let body = format!(
                            "{key}\n\nActivate this key in your application. Keep it private: it is bound to your device on first use."
                        );
                        ("license", body, None, None, None, None, None)
                    }
                    "generated_license" => {
                        let app_id = cfg.license_app_id.as_ref().ok_or_else(|| {
                            AppError::Validation(format!(
                                "`{}` is not linked to a licensing application.",
                                cfg.product_name
                            ))
                        })?;
                        let app = apps.get(app_id).cloned().ok_or_else(|| {
                            AppError::Validation(
                                "The licensing application for this product no longer exists."
                                    .into(),
                            )
                        })?;
                        let key = generate_license_key();
                        let features = licensing::parse_features(&cfg.license_features);
                        let license_id = licensing::insert_license_tx(
                            &mut tx,
                            &state.vault,
                            NewLicense {
                                app_id: app.id.clone(),
                                key: key.clone(),
                                license_type: if cfg.license_duration_hours.is_some() {
                                    "days".into()
                                } else {
                                    "lifetime".into()
                                },
                                duration_hours: cfg.license_duration_hours,
                                max_devices: cfg.license_max_devices,
                                note: format!("Order {}", order.number),
                                customer_email: Some(order.customer_email.clone()),
                                order_id: Some(order.id.clone()),
                                plan: "default".into(),
                                features,
                                status: "inactive".into(),
                            },
                        )
                        .await?;
                        created_licenses.push((license_id, app.name.clone()));
                        let body = format!(
                            "{} - {}\nLicense key: {key}\n\nActivate this key in {}. It starts counting on first activation and is locked to your device.",
                            cfg.product_name, cfg.name, app.name
                        );
                        ("license", body, None, None, None, None, None)
                    }
                    "static" => {
                        let body = cfg.static_content.clone().unwrap_or_default();
                        ("static", body, None, None, None, None, None)
                    }
                    "file" => {
                        let file_id = cfg.file_id.clone().ok_or_else(|| {
                            AppError::Validation(format!(
                                "No file attached to `{}`.",
                                cfg.product_name
                            ))
                        })?;
                        let file = sqlx::query(
                            "SELECT id FROM product_files WHERE id = ?",
                        )
                        .bind(&file_id)
                        .fetch_optional(&mut *tx)
                        .await
                        .map_err(|e| AppError::from_db(e, "loading file"))?
                        .ok_or_else(|| AppError::not_found("Attached file no longer exists."))?;
                        let _ = file;
                        let raw = format!("cwd_{}", random_token("", 32));
                        let base = format!("{}/api/public/downloads", state.config.public_url);
                        let url = format!("{base}/{raw}");
                        let expires = db::now_plus_hours(cfg.download_expiry_hours.max(1));
                        let body = format!(
                            "Your download is ready:\n{url}\n\nThis link expires on {expires} and allows up to {} downloads.",
                            cfg.max_downloads.max(1)
                        );
                        (
                            "file",
                            body,
                            Some(file_id),
                            Some(sha256_hex(&raw)),
                            Some(state.vault.encrypt(&raw).map_err(AppError::internal)?),
                            Some(cfg.max_downloads.max(1)),
                            Some(expires),
                        )
                    }
                    "dynamic" => {
                        let body = dynamic_content
                            .get(&item.id)
                            .cloned()
                            .unwrap_or_else(|| "Delivery pending. Contact support.".into());
                        ("static", body, None, None, None, None, None)
                    }
                    _ => return Err(AppError::internal(anyhow::anyhow!("unknown delivery type"))),
                };

            sqlx::query(
                "INSERT INTO deliveries
                 (id, order_id, order_item_id, kind, status, content_enc, file_id, download_token_hash,
                  download_token_enc, download_count, max_downloads, expires_at, created_at)
                 VALUES (?, ?, ?, ?, 'delivered', ?, ?, ?, ?, 0, ?, ?, ?)",
            )
            .bind(&delivery_id)
            .bind(&order.id)
            .bind(&item.id)
            .bind(kind)
            .bind(
                state
                    .vault
                    .encrypt(&content)
                    .map_err(|e| AppError::internal(e.context("encrypting delivery")))?,
            )
            .bind(file_id)
            .bind(token_hash)
            .bind(token_enc)
            .bind(max_downloads)
            .bind(expires_at)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::from_db(e, "creating delivery"))?;
        }
    }

    sqlx::query("UPDATE orders SET status = 'fulfilled', fulfilled_at = ?, updated_at = ? WHERE id = ?")
        .bind(&now)
        .bind(&now)
        .bind(&order.id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "fulfilling order"))?;

    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing fulfillment"))?;

    // Events are queued after commit; a webhook failure can never roll back a sale.
    let paid_payload = json!({
        "order_id": order.id,
        "number": order.number,
        "email": order.customer_email,
        "total_cents": order.total_cents,
        "currency": order.currency,
        "store_id": order.store_id,
    });
    webhooks::enqueue_event(state, &order.store_id, "order.paid", paid_payload.clone()).await;
    webhooks::enqueue_event(state, &order.store_id, "order.fulfilled", paid_payload).await;
    if let Some(first) = created_licenses.first() {
        webhooks::enqueue_event(
            state,
            &order.store_id,
            "license.created",
            json!({"license_id": first.0, "app": first.1, "order_id": order.id}),
        )
        .await;
    }
    email::enqueue_delivery(state, &order).await;
    if let Ok(Some(store)) = sqlx::query_as::<_, crate::models::Store>(
        "SELECT * FROM stores WHERE id = ?",
    )
    .bind(&order.store_id)
    .fetch_optional(&state.db)
    .await
    {
        notifications::order_paid(state, &store, &order).await;
    }
    get_order(state, &order.id).await
}

async fn call_dynamic_delivery(
    state: &AppState,
    dynamic_url: Option<&str>,
    order: &Order,
    item: &OrderItem,
) -> anyhow::Result<String> {
    let url = dynamic_url.ok_or_else(|| anyhow::anyhow!("no dynamic URL configured"))?;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        anyhow::bail!("dynamic delivery URL must use http or https");
    }
    let payload = json!({
        "event": "order.delivery.request",
        "idempotency_key": format!("{}-{}", order.id, item.id),
        "order": {
            "id": order.id,
            "number": order.number,
            "email": order.customer_email,
            "currency": order.currency,
            "total_cents": order.total_cents,
        },
        "item": {
            "id": item.id,
            "product_name": item.product_name,
            "variant_name": item.variant_name,
            "quantity": item.quantity,
        }
    });
    let response = state
        .http
        .post(url)
        .json(&payload)
        .send()
        .await
        .context("calling delivery webhook")?;
    if !response.status().is_success() {
        anyhow::bail!("delivery webhook returned HTTP {}", response.status());
    }
    if let Ok(json) = response.json::<serde_json::Value>().await {
        if let Some(content) = json.get("content").and_then(|v| v.as_str()) {
            return Ok(content.to_string());
        }
        if let Some(content) = json
            .get("delivery")
            .and_then(|v| v.get("content"))
            .and_then(|v| v.as_str())
        {
            return Ok(content.to_string());
        }
    }
    anyhow::bail!("delivery webhook must return JSON {{\"content\": \"...\"}}")
}

pub async fn cancel_pending_order(state: &AppState, order_id: &str) -> Result<(), AppError> {
    let order = get_order(state, order_id).await?;
    if order.status != "pending" && order.status != "fulfilling" {
        return Err(AppError::conflict("Only pending orders can be cancelled."));
    }
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting transaction"))?;

    sqlx::query(
        "UPDATE inventory_items SET status = 'available', order_id = NULL
         WHERE order_id = ? AND status = 'reserved'",
    )
    .bind(order_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "releasing inventory"))?;

    let items = order_items(&state.db, order_id).await?;
    for item in &items {
        let cfg = sqlx::query(
            "SELECT delivery_type, stock FROM product_variants WHERE id = ?",
        )
        .bind(&item.variant_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "loading variant"))?;
        if let Some(row) = cfg {
            let delivery_type: String = row.get("delivery_type");
            let stock: Option<i64> = row.get("stock");
            if delivery_type != "license_keys" && stock.is_some() {
                sqlx::query("UPDATE product_variants SET stock = stock + ? WHERE id = ?")
                    .bind(item.quantity)
                    .bind(&item.variant_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| AppError::from_db(e, "restoring stock"))?;
            }
        }
    }

    if let Some(code) = &order.coupon_code {
        sqlx::query(
            "UPDATE coupons SET times_used = CASE WHEN times_used > 0 THEN times_used - 1 ELSE 0 END
             WHERE store_id = ? AND code = ?",
        )
        .bind(&order.store_id)
        .bind(code)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "releasing coupon usage"))?;
    }

    sqlx::query("UPDATE orders SET status = 'cancelled', updated_at = ? WHERE id = ?")
        .bind(db::now())
        .bind(order_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "cancelling order"))?;
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing cancellation"))?;
    webhooks::enqueue_event(
        state,
        &order.store_id,
        "order.cancelled",
        json!({"order_id": order.id, "number": order.number}),
    )
    .await;
    Ok(())
}

pub async fn refund_order(state: &AppState, order_id: &str) -> Result<Order, AppError> {
    let order = get_order(state, order_id).await?;
    if order.status == "refunded" {
        return Ok(order);
    }
    if order.status != "fulfilled" {
        return Err(AppError::conflict(
            "Only fulfilled orders can be refunded. Cancel pending orders instead.",
        ));
    }

    let licenses: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM app_licenses WHERE order_id = ? AND status NOT IN ('revoked')",
    )
    .bind(order_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading order licenses"))?;
    for license_id in &licenses {
        sqlx::query(
            "UPDATE app_licenses SET status = 'revoked', revoked_at = ?, updated_at = ? WHERE id = ?",
        )
        .bind(db::now())
        .bind(db::now())
        .bind(license_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "revoking license"))?;
        licensing::revoke_sessions(&state.db, license_id).await;
    }

    sqlx::query("UPDATE deliveries SET status = 'revoked' WHERE order_id = ?")
        .bind(order_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "revoking deliveries"))?;

    sqlx::query("UPDATE orders SET status = 'refunded', updated_at = ? WHERE id = ?")
        .bind(db::now())
        .bind(order_id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "refunding order"))?;

    webhooks::enqueue_event(
        state,
        &order.store_id,
        "order.refunded",
        json!({"order_id": order.id, "number": order.number, "total_cents": order.total_cents}),
    )
    .await;
    for license_id in licenses {
        webhooks::enqueue_event(
            state,
            &order.store_id,
            "license.revoked",
            json!({"license_id": license_id, "order_id": order.id}),
        )
        .await;
    }

    get_order(state, order_id).await
}

pub fn license_expiry_from_now(hours: Option<i64>) -> Option<String> {
    hours.map(|h| {
        (Utc::now() + chrono::Duration::hours(h)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    })
}
