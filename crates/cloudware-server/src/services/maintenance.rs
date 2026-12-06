use std::time::Duration;

use crate::db;
use crate::services::fulfillment;
use crate::state::AppState;

pub fn spawn_worker(state: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if let Err(e) = run_once(&state).await {
                tracing::warn!(error = %e, "maintenance iteration failed");
            }
        }
    });
}

async fn run_once(state: &AppState) -> anyhow::Result<()> {
    // Stripe reservations expire after two hours. Manual payments get a week,
    // because bank transfers legitimately take days. Sellers can cancel sooner.
    let stale_orders: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM orders WHERE status = 'pending' AND (
            (payment_method = 'stripe' AND created_at <= ?)
            OR (payment_method = 'manual' AND created_at <= ?)
         ) LIMIT 100",
    )
    .bind(db::now_plus_hours(-2))
    .bind(db::now_plus_days(-7))
    .fetch_all(&state.db)
    .await?;
    for order_id in stale_orders {
        if let Err(e) = fulfillment::cancel_pending_order(state, &order_id).await {
            tracing::warn!(%order_id, error = %e, "could not release stale order");
        }
    }

    sqlx::query(
        "UPDATE app_licenses SET status = 'expired', updated_at = ?
         WHERE status = 'active' AND expires_at IS NOT NULL AND expires_at <= ?",
    )
    .bind(db::now())
    .bind(db::now())
    .execute(&state.db)
    .await?;

    sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(db::now())
        .execute(&state.db)
        .await?;

    sqlx::query(
        "UPDATE app_sessions SET revoked_at = ? WHERE revoked_at IS NULL AND expires_at <= ?",
    )
    .bind(db::now())
    .bind(db::now())
    .execute(&state.db)
    .await?;

    Ok(())
}
