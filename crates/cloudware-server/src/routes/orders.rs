use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{authorize_store, Auth, ClientIp};
use crate::db;
use crate::error::AppError;
use crate::models::{Delivery, Order, OrderItem};
use crate::services::fulfillment;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/stores/{store_id}/orders", get(list_orders))
        .route("/stores/{store_id}/orders/{order_id}", get(order_detail))
        .route(
            "/stores/{store_id}/orders/{order_id}/mark-paid",
            post(mark_paid),
        )
        .route(
            "/stores/{store_id}/orders/{order_id}/refund",
            post(refund),
        )
        .route(
            "/stores/{store_id}/orders/{order_id}/cancel",
            post(cancel),
        )
}

#[derive(Deserialize)]
struct OrdersQuery {
    status: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_orders(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
    Query(query): Query<OrdersQuery>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:read").await?;
    let status = query.status.unwrap_or_default();
    let search = query.q.unwrap_or_default().trim().to_string();
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0).max(0);

    let orders = sqlx::query_as::<_, Order>(
        "SELECT * FROM orders WHERE store_id = ?
         AND (? = '' OR status = ?)
         AND (? = '' OR number LIKE '%' || ? || '%' OR customer_email LIKE '%' || ? || '%')
         ORDER BY created_at DESC LIMIT ? OFFSET ?",
    )
    .bind(&store_id)
    .bind(&status)
    .bind(&status)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading orders"))?;

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE store_id = ?
         AND (? = '' OR status = ?)
         AND (? = '' OR number LIKE '%' || ? || '%' OR customer_email LIKE '%' || ? || '%')",
    )
    .bind(&store_id)
    .bind(&status)
    .bind(&status)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "counting orders"))?;

    let values = orders
        .iter()
        .map(|order| {
            json!({
                "id": order.id,
                "number": order.number,
                "customer_email": order.customer_email,
                "customer_name": order.customer_name,
                "status": order.status,
                "currency": order.currency,
                "total_cents": order.total_cents,
                "payment_method": order.payment_method,
                "created_at": order.created_at,
                "paid_at": order.paid_at,
                "fulfilled_at": order.fulfilled_at,
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({"orders": values, "total": total})))
}

pub fn delivery_value(state: &AppState, delivery: &Delivery) -> Value {
    let content = delivery
        .content_enc
        .as_ref()
        .and_then(|enc| state.vault.decrypt(enc).ok());
    let download_url = delivery
        .download_token_enc
        .as_ref()
        .and_then(|enc| state.vault.decrypt(enc).ok())
        .map(|token| format!("{}/api/public/downloads/{}", state.config.public_url, token));
    json!({
        "id": delivery.id,
        "order_item_id": delivery.order_item_id,
        "kind": delivery.kind,
        "status": delivery.status,
        "content": content,
        "download_url": if delivery.status == "delivered" { download_url } else { None },
        "download_count": delivery.download_count,
        "max_downloads": delivery.max_downloads,
        "expires_at": delivery.expires_at,
        "notes": delivery.notes,
        "created_at": delivery.created_at,
    })
}

async fn order_set(
    state: &AppState,
    order: &Order,
) -> Result<(Vec<OrderItem>, Vec<Value>), AppError> {
    let items = fulfillment::order_items(&state.db, &order.id).await?;
    let deliveries = fulfillment::order_deliveries(&state.db, &order.id).await?;
    Ok((
        items,
        deliveries
            .iter()
            .map(|delivery| delivery_value(state, delivery))
            .collect(),
    ))
}

async fn order_detail(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, order_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:read").await?;
    let order = sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE id = ? AND store_id = ?")
        .bind(&order_id)
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading order"))?
        .ok_or_else(|| AppError::not_found("Order not found."))?;
    let (items, deliveries) = order_set(&state, &order).await?;
    Ok(Json(json!({
        "order": public_order_fields(&order),
        "items": items,
        "deliveries": deliveries,
    })))
}

pub fn public_order_fields(order: &Order) -> Value {
    json!({
        "id": order.id,
        "store_id": order.store_id,
        "number": order.number,
        "customer_email": order.customer_email,
        "customer_name": order.customer_name,
        "status": order.status,
        "currency": order.currency,
        "subtotal_cents": order.subtotal_cents,
        "discount_cents": order.discount_cents,
        "total_cents": order.total_cents,
        "payment_method": order.payment_method,
        "payment_url": order.payment_url,
        "coupon_code": order.coupon_code,
        "notes": order.notes,
        "created_at": order.created_at,
        "paid_at": order.paid_at,
        "fulfilled_at": order.fulfilled_at,
    })
}

async fn mark_paid(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, order_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:write").await?;
    let existing = sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE id = ? AND store_id = ?")
        .bind(&order_id)
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading order"))?
        .ok_or_else(|| AppError::not_found("Order not found."))?;
    if existing.status == "cancelled" {
        return Err(AppError::conflict("This order was cancelled. Create a new checkout."));
    }
    let order = fulfillment::mark_paid_and_fulfill(&state, &order_id).await?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "order.marked_paid",
        Some(&order.number),
        json!({"total_cents": order.total_cents}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let (items, deliveries) = order_set(&state, &order).await?;
    Ok(Json(json!({
        "order": public_order_fields(&order),
        "items": items,
        "deliveries": deliveries,
    })))
}

async fn refund(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, order_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:write").await?;
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE id = ? AND store_id = ?")
        .bind(&order_id)
        .bind(&store_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "checking order"))?;
    if exists == 0 {
        return Err(AppError::not_found("Order not found."));
    }
    let order = fulfillment::refund_order(&state, &order_id).await?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "order.refunded",
        Some(&order.number),
        json!({"total_cents": order.total_cents}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let (items, deliveries) = order_set(&state, &order).await?;
    Ok(Json(json!({
        "order": public_order_fields(&order),
        "items": items,
        "deliveries": deliveries,
    })))
}

async fn cancel(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, order_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "orders:write").await?;
    let order = sqlx::query_as::<_, Order>("SELECT * FROM orders WHERE id = ? AND store_id = ?")
        .bind(&order_id)
        .bind(&store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading order"))?
        .ok_or_else(|| AppError::not_found("Order not found."))?;
    fulfillment::cancel_pending_order(&state, &order_id).await?;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "order.cancelled",
        Some(&order.number),
        json!({}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    let order = fulfillment::get_order(&state, &order_id).await?;
    Ok(Json(json!({"order": public_order_fields(&order)})))
}
