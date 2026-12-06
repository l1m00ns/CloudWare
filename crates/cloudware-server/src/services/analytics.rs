use chrono::{Duration, Utc};
use serde::Serialize;
use sqlx::Row;

use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct DayPoint {
    pub date: String,
    pub revenue_cents: i64,
    pub orders: i64,
}

#[derive(Debug, Serialize)]
pub struct TopProduct {
    pub product_id: String,
    pub name: String,
    pub units: i64,
    pub revenue_cents: i64,
}

#[derive(Debug, Serialize)]
pub struct Overview {
    pub revenue_cents: i64,
    pub orders: i64,
    pub customers: i64,
    pub average_order_cents: i64,
    pub refunded_cents: i64,
    pub conversion_rate: f64,
    pub views: i64,
    pub active_licenses: i64,
    pub activations: i64,
    pub series: Vec<DayPoint>,
    pub top_products: Vec<TopProduct>,
}

pub async fn overview(state: &AppState, store_id: &str, days: i64) -> Result<Overview, AppError> {
    let days = days.clamp(1, 365);
    let since = (Utc::now() - Duration::days(days))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

    let totals = sqlx::query(
        "SELECT
           COALESCE(SUM(CASE WHEN status = 'fulfilled' THEN total_cents ELSE 0 END), 0) AS revenue,
           COALESCE(SUM(CASE WHEN status IN ('fulfilled','pending','fulfilling') THEN 1 ELSE 0 END), 0) AS orders,
           COUNT(DISTINCT CASE WHEN status IN ('fulfilled','pending','fulfilling') THEN customer_email END) AS customers,
           COALESCE(SUM(CASE WHEN status = 'refunded' THEN total_cents ELSE 0 END), 0) AS refunded
         FROM orders WHERE store_id = ? AND created_at >= ?",
    )
    .bind(store_id)
    .bind(&since)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "analytics totals"))?;

    let revenue: i64 = totals.get("revenue");
    let orders: i64 = totals.get("orders");
    let customers: i64 = totals.get("customers");
    let refunded: i64 = totals.get("refunded");
    let average = if orders > 0 { revenue / orders } else { 0 };

    let views: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM storefront_events WHERE store_id = ? AND kind = 'view' AND created_at >= ?",
    )
    .bind(store_id)
    .bind(&since)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "analytics views"))?;
    let checkout_starts: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM storefront_events WHERE store_id = ? AND kind = 'checkout_start' AND created_at >= ?",
    )
    .bind(store_id)
    .bind(&since)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "analytics checkouts"))?;
    let conversion = if views > 0 {
        (orders as f64 / views as f64) * 100.0
    } else if checkout_starts > 0 {
        (orders as f64 / checkout_starts as f64) * 100.0
    } else {
        0.0
    };

    let active_licenses: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM app_licenses l JOIN applications a ON a.id = l.app_id
         WHERE a.store_id = ? AND l.status = 'active'",
    )
    .bind(store_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "analytics licenses"))?;
    let activations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM app_devices d
         JOIN app_licenses l ON l.id = d.license_id
         JOIN applications a ON a.id = l.app_id
         WHERE a.store_id = ? AND d.first_seen >= ?",
    )
    .bind(store_id)
    .bind(&since)
    .fetch_one(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "analytics activations"))?;

    let rows = sqlx::query(
        "SELECT substr(created_at, 1, 10) AS day,
                COALESCE(SUM(CASE WHEN status = 'fulfilled' THEN total_cents ELSE 0 END), 0) AS revenue,
                COUNT(*) AS orders
         FROM orders WHERE store_id = ? AND created_at >= ?
         GROUP BY day ORDER BY day ASC",
    )
    .bind(store_id)
    .bind(&since)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "analytics series"))?;

    let mut by_day = std::collections::HashMap::<String, (i64, i64)>::new();
    for row in rows {
        let day: String = row.get("day");
        by_day.insert(day, (row.get("revenue"), row.get("orders")));
    }
    let mut series = Vec::with_capacity(days as usize);
    for offset in (0..days).rev() {
        let date = (Utc::now() - Duration::days(offset)).format("%Y-%m-%d").to_string();
        let (revenue_cents, orders) = by_day.get(&date).copied().unwrap_or((0, 0));
        series.push(DayPoint {
            date,
            revenue_cents,
            orders,
        });
    }

    let top_rows = sqlx::query(
        "SELECT oi.product_id, oi.product_name AS name,
                SUM(oi.quantity) AS units, SUM(oi.total_cents) AS revenue
         FROM order_items oi JOIN orders o ON o.id = oi.order_id
         WHERE o.store_id = ? AND o.status = 'fulfilled' AND o.created_at >= ?
         GROUP BY oi.product_id, oi.product_name
         ORDER BY revenue DESC LIMIT 5",
    )
    .bind(store_id)
    .bind(&since)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "analytics top products"))?;
    let top_products = top_rows
        .into_iter()
        .map(|row| TopProduct {
            product_id: row.get("product_id"),
            name: row.get("name"),
            units: row.get("units"),
            revenue_cents: row.get("revenue"),
        })
        .collect();

    Ok(Overview {
        revenue_cents: revenue,
        orders,
        customers,
        average_order_cents: average,
        refunded_cents: refunded,
        conversion_rate: (conversion * 10.0).round() / 10.0,
        views,
        active_licenses,
        activations,
        series,
        top_products,
    })
}
