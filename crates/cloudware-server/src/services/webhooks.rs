use std::time::Duration;

use chrono::Utc;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use sqlx::Row;

use crate::db;
use crate::error::AppError;
use crate::net::resolve_public_url;
use crate::state::AppState;

pub const EVENTS: &[&str] = &[
    "order.created",
    "order.paid",
    "order.fulfilled",
    "order.cancelled",
    "order.refunded",
    "license.created",
    "license.activated",
    "license.revoked",
    "license.hwid_reset",
    "product.created",
    "coupon.created",
    "webhook.test",
];

type HmacSha256 = Hmac<Sha256>;

/// Validate a webhook target before it is saved. Private and loopback targets
/// are refused unless `CW_ALLOW_PRIVATE_WEBHOOKS=true`, which is useful for
/// self-hosted bots on the same Docker network.
pub async fn validate_url(state: &AppState, url: &str) -> Result<(), AppError> {
    resolve_public_url(url, state.config.allow_private_webhooks)
        .await
        .map(|_| ())
        .map_err(AppError::validation)
}

pub async fn enqueue_event(state: &AppState, store_id: &str, event: &str, data: Value) {
    let endpoints = match sqlx::query(
        "SELECT id, events FROM webhook_endpoints WHERE store_id = ? AND active = 1",
    )
    .bind(store_id)
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, "failed to load webhook endpoints");
            return;
        }
    };

    for endpoint in endpoints {
        let events_json: String = endpoint.get("events");
        let events: Vec<String> = serde_json::from_str(&events_json).unwrap_or_default();
        let subscribed = events
            .iter()
            .any(|e| e == "*" || e == event || event.starts_with(&format!("{e}.")));
        if !subscribed {
            continue;
        }
        let endpoint_id: String = endpoint.get("id");
        let payload = json!({
            "id": format!("evt_{}", uuid::Uuid::new_v4()),
            "event": event,
            "created_at": db::now(),
            "data": data,
        });
        if let Err(e) = sqlx::query(
            "INSERT INTO webhook_deliveries
             (id, endpoint_id, event, payload, status, attempts, next_attempt_at, created_at)
             VALUES (?, ?, ?, ?, 'pending', 0, ?, ?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&endpoint_id)
        .bind(event)
        .bind(payload.to_string())
        .bind(db::now())
        .bind(db::now())
        .execute(&state.db)
        .await
        {
            tracing::warn!(error = %e, "failed to queue webhook");
        }
    }
}

/// Delivers one event immediately (used by the "send test" button).
pub async fn deliver_now(state: &AppState, endpoint_id: &str, event: &str) -> Result<i64, AppError> {
    let endpoint = sqlx::query(
        "SELECT id, url, secret_enc, events FROM webhook_endpoints WHERE id = ?",
    )
    .bind(endpoint_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading webhook"))?
    .ok_or_else(|| AppError::not_found("Webhook endpoint not found."))?;
    let url: String = endpoint.get("url");
    let secret_enc: String = endpoint.get("secret_enc");
    let secret = state
        .vault
        .decrypt(&secret_enc)
        .map_err(|e| AppError::internal(e.context("decrypting webhook secret")))?;
    let payload = json!({
        "id": format!("evt_{}", uuid::Uuid::new_v4()),
        "event": event,
        "created_at": db::now(),
        "data": {
            "test": true,
            "message": "This is a test event from CloudWare.",
            "endpoint_id": endpoint_id,
        }
    })
    .to_string();
    let status = send_webhook(state, &url, &secret, event, &payload, "test").await;
    sqlx::query(
        "INSERT INTO webhook_deliveries
         (id, endpoint_id, event, payload, status, attempts, next_attempt_at, response_status, last_error, created_at, delivered_at)
         VALUES (?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(endpoint_id)
    .bind(event)
    .bind(&payload)
    .bind(if status.ok { "delivered" } else { "failed" })
    .bind(db::now())
    .bind(status.code)
    .bind(&status.error)
    .bind(db::now())
    .bind(if status.ok { Some(db::now()) } else { None })
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "recording webhook delivery"))?;
    if status.ok {
        Ok(status.code.unwrap_or(200))
    } else {
        Err(AppError::Payment(format!(
            "Webhook failed: {}",
            status.error.unwrap_or_else(|| "unknown error".into())
        )))
    }
}

struct SendResult {
    ok: bool,
    code: Option<i64>,
    error: Option<String>,
}

const MAX_ERROR_BODY: usize = 4_096;

async fn read_error_body(mut response: reqwest::Response) -> String {
    let mut body = Vec::with_capacity(512);
    while body.len() < MAX_ERROR_BODY {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                let remaining = MAX_ERROR_BODY - body.len();
                body.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
            }
            Ok(None) => break,
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&body).to_string()
}

async fn send_webhook(
    state: &AppState,
    url: &str,
    secret: &str,
    event: &str,
    payload: &str,
    delivery_id: &str,
) -> SendResult {
    let timestamp = Utc::now().timestamp();
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(format!("{timestamp}.{payload}").as_bytes());
    let signature = hex::encode(mac.finalize().into_bytes());
    // Resolve and pin one address per delivery. This blocks private targets
    // and prevents a second DNS answer from rebinding to an internal service.
    let (target, host, address) =
        match resolve_public_url(url, state.config.allow_private_webhooks).await {
            Ok(target) => target,
            Err(error) => {
                return SendResult {
                    ok: false,
                    code: None,
                    error: Some(error),
                }
            }
        };
    let client = match reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .resolve(&host, address)
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return SendResult {
                ok: false,
                code: None,
                error: Some(error.to_string()),
            }
        }
    };
    let response = client
        .post(target)
        .header("content-type", "application/json")
        .header("x-cloudware-event", event)
        .header("x-cloudware-delivery", delivery_id)
        .header(
            "x-cloudware-signature",
            format!("t={timestamp},v1={signature}"),
        )
        .body(payload.to_string())
        .send()
        .await;

    match response {
        Ok(resp) => {
            let code = resp.status().as_u16() as i64;
            let ok = resp.status().is_success();
            let error = if ok {
                None
            } else {
                let body = read_error_body(resp).await;
                Some(format!(
                    "HTTP {code}: {}",
                    body.chars().take(300).collect::<String>()
                ))
            };
            SendResult {
                ok,
                code: Some(code),
                error,
            }
        }
        Err(e) => SendResult {
            ok: false,
            code: None,
            error: Some(e.to_string()),
        },
    }
}

pub fn spawn_worker(state: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(5));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if let Err(e) = process_due(&state).await {
                tracing::warn!(error = %e, "webhook worker iteration failed");
            }
        }
    });
}

async fn process_due(state: &AppState) -> anyhow::Result<()> {
    let rows = sqlx::query(
        "SELECT wd.id, wd.endpoint_id, wd.event, wd.payload, wd.attempts, we.url, we.secret_enc
         FROM webhook_deliveries wd
         JOIN webhook_endpoints we ON we.id = wd.endpoint_id
         WHERE wd.status = 'pending' AND wd.next_attempt_at <= ? AND we.active = 1
         ORDER BY wd.next_attempt_at ASC LIMIT 20",
    )
    .bind(db::now())
    .fetch_all(&state.db)
    .await?;

    for row in rows {
        let id: String = row.get("id");
        let event: String = row.get("event");
        let payload: String = row.get("payload");
        let attempts: i64 = row.get("attempts");
        let url: String = row.get("url");
        let secret_enc: String = row.get("secret_enc");
        let secret = match state.vault.decrypt(&secret_enc) {
            Ok(secret) => secret,
            Err(e) => {
                tracing::warn!(error = %e, "cannot decrypt webhook secret");
                sqlx::query("UPDATE webhook_deliveries SET status = 'failed', last_error = ? WHERE id = ?")
                    .bind("cannot decrypt webhook secret")
                    .bind(&id)
                    .execute(&state.db)
                    .await?;
                continue;
            }
        };
        let result = send_webhook(state, &url, &secret, &event, &payload, &id).await;
        let now = db::now();
        if result.ok {
            sqlx::query(
                "UPDATE webhook_deliveries SET status = 'delivered', attempts = attempts + 1,
                 response_status = ?, delivered_at = ?, last_error = NULL WHERE id = ?",
            )
            .bind(result.code)
            .bind(&now)
            .bind(&id)
            .execute(&state.db)
            .await?;
        } else {
            let next_attempt = attempts + 1;
            let backoff_secs: i64 = match next_attempt {
                1 => 10,
                2 => 60,
                3 => 300,
                4 => 1_800,
                5 => 7_200,
                _ => 0,
            };
            let status = if backoff_secs == 0 || next_attempt >= 6 {
                "failed"
            } else {
                "pending"
            };
            sqlx::query(
                "UPDATE webhook_deliveries SET status = ?, attempts = attempts + 1,
                 next_attempt_at = ?, response_status = ?, last_error = ? WHERE id = ?",
            )
            .bind(status)
            .bind(if backoff_secs > 0 {
                db::now_plus_seconds(backoff_secs)
            } else {
                db::now()
            })
            .bind(result.code)
            .bind(result.error.as_deref().unwrap_or("unknown error"))
            .bind(&id)
            .execute(&state.db)
            .await?;
        }
    }
    Ok(())
}
