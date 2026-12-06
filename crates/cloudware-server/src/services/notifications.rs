//! Operational alerts delivered to Discord and Telegram.
//!
//! Only the seller's own operational channels are called. Outbound failures are
//! logged and never roll back an order.

use serde_json::json;

use crate::error::AppError;
use crate::models::{Order, Store, SupportTicket};
use crate::state::AppState;

fn valid_discord_url(url: &str) -> bool {
    url.starts_with("https://discord.com/api/webhooks/")
        || url.starts_with("https://discordapp.com/api/webhooks/")
        || url.starts_with("https://ptb.discord.com/api/webhooks/")
}

fn money(cents: i64, currency: &str) -> String {
    format!("{:.2} {}", cents as f64 / 100.0, currency)
}

async fn discord(state: &AppState, store: &Store, content: &str) {
    let Some(enc) = store.discord_webhook_enc.as_deref() else {
        return;
    };
    let Ok(url) = state.vault.decrypt(enc) else {
        tracing::warn!("cannot decrypt Discord webhook");
        return;
    };
    if !valid_discord_url(&url) {
        tracing::warn!("refusing non-Discord notification URL");
        return;
    }
    match state
        .http
        .post(&url)
        .json(&json!({ "content": content, "allowed_mentions": { "parse": [] } }))
        .send()
        .await
    {
        Ok(response) if response.status().is_success() => {}
        Ok(response) => tracing::warn!(status = %response.status(), "Discord notification rejected"),
        Err(e) => tracing::warn!(error = %e, "Discord notification failed"),
    }
}

async fn telegram(state: &AppState, store: &Store, content: &str) {
    let (Some(token_enc), Some(chat_id)) = (
        store.telegram_bot_token_enc.as_deref(),
        store.telegram_chat_id.as_deref(),
    ) else {
        return;
    };
    let Ok(token) = state.vault.decrypt(token_enc) else {
        tracing::warn!("cannot decrypt Telegram bot token");
        return;
    };
    if token.len() < 20 || !token.contains(':') {
        tracing::warn!("invalid Telegram bot token");
        return;
    }
    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    match state
        .http
        .post(url)
        .json(&json!({
            "chat_id": chat_id,
            "text": content,
            "disable_web_page_preview": true
        }))
        .send()
        .await
    {
        Ok(response) if response.status().is_success() => {}
        Ok(response) => tracing::warn!(status = %response.status(), "Telegram notification rejected"),
        Err(e) => tracing::warn!(error = %e, "Telegram notification failed"),
    }
}

async fn broadcast(state: &AppState, store: &Store, content: String) {
    discord(state, store, &content).await;
    telegram(state, store, &content).await;
}

pub async fn order_paid(state: &AppState, store: &Store, order: &Order) {
    let content = format!(
        "💰 Nouvelle vente — {}\n{} — {}\nClient : {}",
        store.name,
        order.number,
        money(order.total_cents, &order.currency),
        order.customer_email
    );
    broadcast(state, store, content).await;
}

pub async fn support_created(state: &AppState, store: &Store, ticket: &SupportTicket) {
    let content = format!(
        "🎟️ Nouveau ticket — {}\n{}\nDe : {}",
        store.name, ticket.subject, ticket.email
    );
    broadcast(state, store, content).await;
}

pub async fn test(state: &AppState, store: &Store) -> Result<(), AppError> {
    if store.discord_webhook_enc.is_some() {
        discord(
            state,
            store,
            "✅ Test CloudWare : les alertes Discord sont opérationnelles.",
        )
        .await;
    }
    if store.telegram_bot_token_enc.is_some() && store.telegram_chat_id.is_some() {
        telegram(
            state,
            store,
            "✅ Test CloudWare : les alertes Telegram sont opérationnelles.",
        )
        .await;
    }
    if store.discord_webhook_enc.is_none() && store.telegram_bot_token_enc.is_none() {
        return Err(AppError::validation(
            "Configure Discord or Telegram before sending a test.",
        ));
    }
    Ok(())
}
