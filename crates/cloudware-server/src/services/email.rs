//! Transactional e-mail queue.
//!
//! Every message is stored encrypted at rest in `email_outbox`; SMTP delivery
//! happens in a small background worker so checkout never depends on an SMTP
//! server being reachable. Credentials live in the store row, encrypted with
//! the instance vault.

use std::time::Duration;

use anyhow::{Context, Result};
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde_json::json;
use sqlx::Row;

use crate::db;
use crate::error::AppError;
use crate::models::{Order, Store, SupportMessage, SupportTicket};
use crate::state::AppState;

fn configured(store: &Store) -> bool {
    store.smtp_host.is_some()
        && store.smtp_from_email.is_some()
        && (store.smtp_security != "none" || store.smtp_username.is_none())
}

fn money(cents: i64, currency: &str) -> String {
    format!("{:.2} {}", cents as f64 / 100.0, currency)
}

fn order_link(state: &AppState, store: &Store, order: &Order) -> Option<String> {
    let token = state.vault.decrypt(&order.access_token_enc).ok()?;
    Some(format!(
        "{}/s/{}/order/{}",
        state.config.public_url, store.slug, token
    ))
}

async fn enqueue(
    state: &AppState,
    store: &Store,
    order_id: Option<&str>,
    ticket_id: Option<&str>,
    kind: &str,
    recipient: &str,
    subject: &str,
    body: &str,
) -> Result<()> {
    if !configured(store) {
        return Ok(());
    }
    let subject_enc = state
        .vault
        .encrypt(subject)
        .context("encrypting e-mail subject")?;
    let body_enc = state
        .vault
        .encrypt(body)
        .context("encrypting e-mail body")?;
    let now = db::now();
    sqlx::query(
        "INSERT INTO email_outbox
         (id, store_id, order_id, ticket_id, kind, recipient, subject_enc, body_enc,
          status, attempts, next_attempt_at, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'pending', 0, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&store.id)
    .bind(order_id)
    .bind(ticket_id)
    .bind(kind)
    .bind(recipient)
    .bind(subject_enc)
    .bind(body_enc)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .context("queueing e-mail")?;
    Ok(())
}

/// Sends the "order received" message. Pending payment orders receive payment
/// instructions; free or already paid orders get the confirmation immediately.
pub async fn enqueue_order_created(state: &AppState, store: &Store, order: &Order) {
    if !store.email_order_enabled {
        return;
    }
    let Some(link) = order_link(state, store, order) else {
        return;
    };
    let subject = format!("Commande {} — {}", order.number, store.name);
    let mut body = format!(
        "Bonjour {},\n\nVotre commande {} est bien enregistrée chez {}.\n\nMontant : {}\n",
        if order.customer_name.is_empty() {
            "client"
        } else {
            &order.customer_name
        },
        order.number,
        store.name,
        money(order.total_cents, &order.currency)
    );
    if order.status == "pending" && order.payment_method == "manual" {
        body.push_str("\nPaiement à effectuer :\n");
        body.push_str(
            store
                .manual_instructions
                .as_deref()
                .unwrap_or("Le vendeur vous contactera avec les instructions de paiement."),
        );
        body.push('\n');
    }
    body.push_str(&format!(
        "\nSuivre la commande : {link}\n\nÀ bientôt,\n{}",
        store.name
    ));
    if let Err(e) = enqueue(
        state,
        store,
        Some(&order.id),
        None,
        "order_created",
        &order.customer_email,
        &subject,
        &body,
    )
    .await
    {
        tracing::warn!(error = %e, order_id = %order.id, "could not queue order e-mail");
    }
}

/// Sends the delivery contents after fulfillment, including license keys and
/// download links. The queued body is encrypted at rest.
pub async fn enqueue_delivery(state: &AppState, order: &Order) {
    let store = match sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&order.store_id)
        .fetch_optional(&state.db)
        .await
    {
        Ok(Some(store)) => store,
        _ => return,
    };
    if !store.email_delivery_enabled {
        return;
    }
    let Some(link) = order_link(state, &store, order) else {
        return;
    };
    let deliveries = match sqlx::query(
        "SELECT kind, content_enc, status FROM deliveries WHERE order_id = ? ORDER BY rowid ASC",
    )
    .bind(&order.id)
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, "could not load deliveries for e-mail");
            return;
        }
    };
    let mut body = format!(
        "Bonjour {},\n\nVotre commande {} est livrée. Merci pour votre achat chez {}.\n\n",
        if order.customer_name.is_empty() {
            "client"
        } else {
            &order.customer_name
        },
        order.number,
        store.name
    );
    for row in &deliveries {
        let status: String = row.get("status");
        if status != "delivered" {
            continue;
        }
        let kind: String = row.get("kind");
        let content = row
            .get::<Option<String>, _>("content_enc")
            .and_then(|enc| state.vault.decrypt(&enc).ok())
            .unwrap_or_else(|| "Livraison disponible dans votre espace commande.".into());
        body.push_str(&format!(
            "--- {} ---\n{}\n\n",
            if kind == "license" {
                "Licence"
            } else {
                "Livraison"
            },
            content.trim()
        ));
    }
    body.push_str(&format!(
        "Votre espace commande : {link}\n\nÀ bientôt,\n{}",
        store.name
    ));
    if let Err(e) = enqueue(
        state,
        &store,
        Some(&order.id),
        None,
        "order_delivered",
        &order.customer_email,
        &format!("Votre commande {} est livrée — {}", order.number, store.name),
        &body,
    )
    .await
    {
        tracing::warn!(error = %e, order_id = %order.id, "could not queue delivery e-mail");
    }
}

pub async fn enqueue_support_created(
    state: &AppState,
    store: &Store,
    ticket: &SupportTicket,
    message: &SupportMessage,
) {
    if !store.email_order_enabled {
        return;
    }
    let Some(recipient) = store.support_email.as_deref() else {
        return;
    };
    let body = format!(
        "Nouveau ticket de support\n\nDe : {} <{}>\nSujet : {}\n\n{}\n\nRépondre depuis la console CloudWare.",
        ticket.name, ticket.email, ticket.subject, message.body
    );
    if let Err(e) = enqueue(
        state,
        store,
        None,
        Some(&ticket.id),
        "support_created",
        recipient,
        &format!("[Support] {}", ticket.subject),
        &body,
    )
    .await
    {
        tracing::warn!(error = %e, ticket_id = %ticket.id, "could not queue support e-mail");
    }
}

pub async fn enqueue_support_reply(
    state: &AppState,
    store: &Store,
    ticket: &SupportTicket,
    body_text: &str,
) {
    if !store.email_order_enabled {
        return;
    }
    let body = format!(
        "Bonjour {},\n\nL'équipe {} a répondu à votre demande « {} » :\n\n{}\n\nVous pouvez poursuivre la conversation depuis le widget de support.",
        ticket.name, store.name, ticket.subject, body_text
    );
    if let Err(e) = enqueue(
        state,
        store,
        None,
        Some(&ticket.id),
        "support_reply",
        &ticket.email,
        &format!("Re: {} — {}", ticket.subject, store.name),
        &body,
    )
    .await
    {
        tracing::warn!(error = %e, ticket_id = %ticket.id, "could not queue support reply");
    }
}

/// Sends a one-off configuration test synchronously so the dashboard can show a
/// real SMTP error instead of pretending the configuration works.
pub async fn send_test(state: &AppState, store: &Store, recipient: &str) -> Result<(), AppError> {
    let subject = format!("Test SMTP CloudWare — {}", store.name);
    let body = "Votre configuration SMTP fonctionne. Cet e-mail a été envoyé depuis CloudWare.\n";
    send_raw(state, store, recipient, &subject, body).await
}

async fn send_raw(
    state: &AppState,
    store: &Store,
    recipient: &str,
    subject: &str,
    body: &str,
) -> Result<(), AppError> {
    if !configured(store) {
        return Err(AppError::validation("SMTP is not configured for this store."));
    }
    let host = store
        .smtp_host
        .as_deref()
        .ok_or_else(|| AppError::validation("SMTP host is missing."))?;
    let from_email = store
        .smtp_from_email
        .as_deref()
        .ok_or_else(|| AppError::validation("SMTP sender address is missing."))?;
    let from = Mailbox::new(
        store.smtp_from_name.clone(),
        from_email
            .parse()
            .map_err(|_| AppError::validation("SMTP sender address is invalid."))?,
    );
    let to = recipient
        .parse()
        .map_err(|_| AppError::validation("Recipient address is invalid."))?;
    let message = Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .body(body.to_string())
        .map_err(|e| AppError::internal(anyhow::Error::new(e).context("building e-mail")))?;

    let mut builder = match store.smtp_security.as_str() {
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(host)
            .map_err(|e| AppError::internal(anyhow::Error::new(e).context("SMTP TLS client")))?,
        "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
            .map_err(|e| AppError::internal(anyhow::Error::new(e).context("SMTP STARTTLS client")))?,
        "none" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host),
        other => {
            return Err(AppError::validation(format!(
                "Unsupported SMTP security mode `{other}`."
            )))
        }
    };
    builder = builder.timeout(Some(Duration::from_secs(20)));
    if let Some(port) = store.smtp_port {
        if !(1..=65535).contains(&port) {
            return Err(AppError::validation("SMTP port must be between 1 and 65535."));
        }
        builder = builder.port(port as u16);
    }
    if let Some(username) = store.smtp_username.as_deref().filter(|v| !v.is_empty()) {
        let password_enc = store
            .smtp_password_enc
            .as_deref()
            .ok_or_else(|| AppError::validation("SMTP password is missing."))?;
        let password = state
            .vault
            .decrypt(password_enc)
            .map_err(|e| AppError::internal(e.context("decrypting SMTP password")))?;
        builder = builder.credentials(Credentials::new(username.to_string(), password));
    }
    let mailer = builder.build();
    mailer
        .send(message)
        .await
        .map_err(|e| AppError::Payment(format!("SMTP delivery failed: {e}")))?;
    Ok(())
}

pub fn spawn_worker(state: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(5));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if let Err(e) = process_due(&state).await {
                tracing::warn!(error = %e, "email worker iteration failed");
            }
        }
    });
}

async fn process_due(state: &AppState) -> Result<()> {
    let rows = sqlx::query(
        "SELECT id, store_id, recipient, subject_enc, body_enc, attempts
         FROM email_outbox WHERE status = 'pending' AND next_attempt_at <= ?
         ORDER BY created_at ASC LIMIT 10",
    )
    .bind(db::now())
    .fetch_all(&state.db)
    .await?;

    for row in rows {
        let id: String = row.get("id");
        let store_id: String = row.get("store_id");
        let recipient: String = row.get("recipient");
        let attempts: i64 = row.get("attempts");
        let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
            .bind(&store_id)
            .fetch_optional(&state.db)
            .await?;
        let Some(store) = store else {
            mark_failed(state, &id, "store no longer exists").await?;
            continue;
        };
        if !configured(&store) {
            mark_failed(state, &id, "SMTP is no longer configured").await?;
            continue;
        }
        let subject = state.vault.decrypt(row.get("subject_enc"))?;
        let body = state.vault.decrypt(row.get("body_enc"))?;
        match send_raw(state, &store, &recipient, &subject, &body).await {
            Ok(()) => {
                sqlx::query(
                    "UPDATE email_outbox SET status = 'sent', attempts = attempts + 1,
                     sent_at = ?, last_error = NULL WHERE id = ?",
                )
                .bind(db::now())
                .bind(&id)
                .execute(&state.db)
                .await?;
            }
            Err(e) => {
                let next_attempt = attempts + 1;
                let backoff: i64 = match next_attempt {
                    1 => 30,
                    2 => 300,
                    3 => 1_800,
                    4 => 7_200,
                    _ => 0,
                };
                let message = e.to_string();
                if backoff == 0 || next_attempt >= 5 {
                    mark_failed(state, &id, &message).await?;
                } else {
                    sqlx::query(
                        "UPDATE email_outbox SET attempts = attempts + 1, next_attempt_at = ?, last_error = ? WHERE id = ?",
                    )
                    .bind(db::now_plus_seconds(backoff))
                    .bind(message.chars().take(500).collect::<String>())
                    .bind(&id)
                    .execute(&state.db)
                    .await?;
                }
            }
        }
    }
    Ok(())
}

async fn mark_failed(state: &AppState, id: &str, error: &str) -> Result<()> {
    sqlx::query(
        "UPDATE email_outbox SET status = 'failed', attempts = attempts + 1, last_error = ? WHERE id = ?",
    )
    .bind(error.chars().take(500).collect::<String>())
    .bind(id)
    .execute(&state.db)
    .await?;
    Ok(())
}

pub async fn outbox_value(state: &AppState, row: &crate::models::EmailOutboxRow) -> serde_json::Value {
    let subject = state.vault.decrypt(&row.subject_enc).ok();
    json!({
        "id": row.id,
        "kind": row.kind,
        "recipient": row.recipient,
        "subject": subject,
        "status": row.status,
        "attempts": row.attempts,
        "last_error": row.last_error,
        "created_at": row.created_at,
        "sent_at": row.sent_at,
    })
}
