use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{authorize_store, Auth, ClientIp};
use crate::crypto::{random_token, sha256_hex};
use crate::db;
use crate::error::AppError;
use crate::models::{Store, SupportMessage, SupportTicket};
use crate::services::{captcha, email, notifications};
use crate::state::AppState;
use crate::util::{normalize_email, valid_email};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/stores/{store_id}/support", get(list_tickets))
        .route(
            "/stores/{store_id}/support/{ticket_id}",
            get(ticket_detail).patch(update_ticket),
        )
        .route(
            "/stores/{store_id}/support/{ticket_id}/reply",
            post(reply_ticket),
        )
}

pub fn public_routes() -> Router<AppState> {
    Router::new()
        .route("/support/{slug}/tickets", post(create_ticket))
        .route(
            "/support/{slug}/tickets/{token}",
            get(public_ticket).post(public_reply),
        )
}

fn ticket_value(ticket: &SupportTicket, message_count: i64, last_message: Option<&str>) -> Value {
    json!({
        "id": ticket.id,
        "email": ticket.email,
        "name": ticket.name,
        "subject": ticket.subject,
        "status": ticket.status,
        "priority": ticket.priority,
        "source": ticket.source,
        "message_count": message_count,
        "last_message": last_message,
        "created_at": ticket.created_at,
        "updated_at": ticket.updated_at,
        "last_message_at": ticket.last_message_at,
    })
}

fn message_value(message: &SupportMessage) -> Value {
    json!({
        "id": message.id,
        "ticket_id": message.ticket_id,
        "author_type": message.author_type,
        "author_name": message.author_name,
        "body": message.body,
        "created_at": message.created_at,
    })
}

#[derive(Deserialize)]
struct TicketQuery {
    status: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
}

async fn list_tickets(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path(store_id): Path<String>,
    Query(query): Query<TicketQuery>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "support:read").await?;
    let status = query.status.unwrap_or_default();
    if !status.is_empty() && !["open", "pending", "closed"].contains(&status.as_str()) {
        return Err(AppError::validation("Unknown support status."));
    }
    let search = query.q.unwrap_or_default().trim().to_string();
    let limit = query.limit.unwrap_or(100).clamp(1, 200);
    let rows = sqlx::query(
        "SELECT t.*,
                (SELECT COUNT(*) FROM support_messages m WHERE m.ticket_id = t.id) AS message_count,
                (SELECT body FROM support_messages m WHERE m.ticket_id = t.id ORDER BY created_at DESC LIMIT 1) AS last_message
         FROM support_tickets t
         WHERE t.store_id = ?
           AND (? = '' OR t.status = ?)
           AND (? = '' OR t.subject LIKE '%' || ? || '%' OR t.email LIKE '%' || ? || '%' OR t.name LIKE '%' || ? || '%')
         ORDER BY CASE t.status WHEN 'open' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END,
                  t.last_message_at DESC
         LIMIT ?",
    )
    .bind(&store_id)
    .bind(&status)
    .bind(&status)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .bind(&search)
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading support tickets"))?;
    use sqlx::Row;
    let mut tickets = Vec::with_capacity(rows.len());
    for row in &rows {
        let ticket = SupportTicket {
            id: row.get("id"),
            store_id: row.get("store_id"),
            access_token_hash: row.get("access_token_hash"),
            email: row.get("email"),
            name: row.get("name"),
            subject: row.get("subject"),
            status: row.get("status"),
            priority: row.get("priority"),
            source: row.get("source"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            last_message_at: row.get("last_message_at"),
        };
        let count: i64 = row.get("message_count");
        let last: Option<String> = row.get("last_message");
        let preview = last.map(|value| value.chars().take(160).collect::<String>());
        tickets.push(ticket_value(&ticket, count, preview.as_deref()));
    }
    let counts = sqlx::query(
        "SELECT status, COUNT(*) AS n FROM support_tickets WHERE store_id = ? GROUP BY status",
    )
    .bind(&store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "counting support tickets"))?;
    let mut summary = json!({"open": 0, "pending": 0, "closed": 0});
    for row in &counts {
        let status: String = row.get("status");
        let count: i64 = row.get("n");
        summary[status] = json!(count);
    }
    Ok(Json(json!({"tickets": tickets, "counts": summary})))
}

async fn load_ticket(
    state: &AppState,
    store_id: &str,
    ticket_id: &str,
) -> Result<SupportTicket, AppError> {
    sqlx::query_as::<_, SupportTicket>(
        "SELECT * FROM support_tickets WHERE id = ? AND store_id = ?",
    )
    .bind(ticket_id)
    .bind(store_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading support ticket"))?
    .ok_or_else(|| AppError::not_found("Support ticket not found."))
}

async fn messages(state: &AppState, ticket_id: &str) -> Result<Vec<SupportMessage>, AppError> {
    sqlx::query_as::<_, SupportMessage>(
        "SELECT * FROM support_messages WHERE ticket_id = ? ORDER BY created_at ASC",
    )
    .bind(ticket_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading support messages"))
}

async fn ticket_detail(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, ticket_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "support:read").await?;
    let ticket = load_ticket(&state, &store_id, &ticket_id).await?;
    let messages = messages(&state, &ticket.id).await?;
    Ok(Json(json!({
        "ticket": ticket_value(&ticket, messages.len() as i64, None),
        "messages": messages.iter().map(message_value).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
struct ReplyRequest {
    body: String,
}

async fn reply_ticket(
    State(state): State<AppState>,
    Auth(auth): Auth,
    ClientIp(ip): ClientIp,
    Path((store_id, ticket_id)): Path<(String, String)>,
    Json(payload): Json<ReplyRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "support:write").await?;
    auth.user()?;
    let body = payload.body.trim().to_string();
    if body.len() < 1 || body.len() > 8000 {
        return Err(AppError::validation("Message must be between 1 and 8000 characters."));
    }
    let ticket = load_ticket(&state, &store_id, &ticket_id).await?;
    let now = db::now();
    let message_id = uuid::Uuid::new_v4().to_string();
    let author_name = auth
        .user()
        .map(|user| user.name.clone())
        .unwrap_or_else(|_| "Support".into());
    sqlx::query(
        "INSERT INTO support_messages (id, ticket_id, author_type, author_name, body, created_at)
         VALUES (?, ?, 'owner', ?, ?, ?)",
    )
    .bind(&message_id)
    .bind(&ticket.id)
    .bind(&author_name)
    .bind(&body)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "saving support reply"))?;
    sqlx::query(
        "UPDATE support_tickets SET status = 'pending', updated_at = ?, last_message_at = ? WHERE id = ?",
    )
    .bind(&now)
    .bind(&now)
    .bind(&ticket.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating support ticket"))?;
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&store_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    email::enqueue_support_reply(&state, &store, &ticket, &body).await;
    db::audit(
        &state.db,
        Some(&store_id),
        auth.actor_type(),
        auth.actor_id(),
        "support.replied",
        Some(&ticket.id),
        json!({"message_id": message_id}),
        state.stored_ip_hash(&ip).as_deref(),
    )
    .await;
    Ok(Json(json!({"ok": true, "message_id": message_id})))
}

#[derive(Deserialize)]
struct UpdateTicketRequest {
    status: Option<String>,
    priority: Option<String>,
}

async fn update_ticket(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Path((store_id, ticket_id)): Path<(String, String)>,
    Json(payload): Json<UpdateTicketRequest>,
) -> Result<Json<Value>, AppError> {
    authorize_store(&state, &auth, &store_id, "support:write").await?;
    let mut ticket = load_ticket(&state, &store_id, &ticket_id).await?;
    if let Some(status) = payload.status {
        if !["open", "pending", "closed"].contains(&status.as_str()) {
            return Err(AppError::validation("Unknown support status."));
        }
        ticket.status = status;
    }
    if let Some(priority) = payload.priority {
        if !["low", "normal", "high", "urgent"].contains(&priority.as_str()) {
            return Err(AppError::validation("Unknown support priority."));
        }
        ticket.priority = priority;
    }
    sqlx::query("UPDATE support_tickets SET status = ?, priority = ?, updated_at = ? WHERE id = ?")
        .bind(&ticket.status)
        .bind(&ticket.priority)
        .bind(db::now())
        .bind(&ticket.id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "updating support ticket"))?;
    Ok(Json(json!({"ok": true, "status": ticket.status, "priority": ticket.priority})))
}

#[derive(Deserialize)]
struct CreateTicketRequest {
    email: String,
    name: Option<String>,
    subject: String,
    message: String,
    captcha_token: Option<String>,
}

async fn create_ticket(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(slug): Path<String>,
    Json(payload): Json<CreateTicketRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    if !state.rate.check(&format!("support:{ip}"), 10, 300) {
        return Err(AppError::TooManyRequests(
            "Too many support requests. Try again later.".into(),
        ));
    }
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE slug = ?")
        .bind(&slug)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))?;
    if !store.support_widget_enabled {
        return Err(AppError::forbidden("Support is disabled for this store."));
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
    let subject = payload.subject.trim().to_string();
    if subject.len() < 3 || subject.len() > 160 {
        return Err(AppError::validation("Subject must be 3-160 characters."));
    }
    let body = payload.message.trim().to_string();
    if body.len() < 5 || body.len() > 8000 {
        return Err(AppError::validation("Message must be 5-8000 characters."));
    }
    let name = payload
        .name
        .unwrap_or_default()
        .trim()
        .chars()
        .take(120)
        .collect::<String>();
    let token = random_token("cwt_", 32);
    let ticket_id = uuid::Uuid::new_v4().to_string();
    let now = db::now();
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting support transaction"))?;
    sqlx::query(
        "INSERT INTO support_tickets
         (id, store_id, access_token_hash, email, name, subject, status, priority, source,
          created_at, updated_at, last_message_at)
         VALUES (?, ?, ?, ?, ?, ?, 'open', 'normal', 'widget', ?, ?, ?)",
    )
    .bind(&ticket_id)
    .bind(&store.id)
    .bind(sha256_hex(&token))
    .bind(&email)
    .bind(&name)
    .bind(&subject)
    .bind(&now)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating support ticket"))?;
    sqlx::query(
        "INSERT INTO support_messages (id, ticket_id, author_type, author_name, body, created_at)
         VALUES (?, ?, 'customer', ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&ticket_id)
    .bind(&name)
    .bind(&body)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating support message"))?;
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing support ticket"))?;
    let ticket = load_ticket(&state, &store.id, &ticket_id).await?;
    let first = messages(&state, &ticket.id)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::internal(anyhow::anyhow!("support message missing")))?;
    email::enqueue_support_created(&state, &store, &ticket, &first).await;
    notifications::support_created(&state, &store, &ticket).await;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "ticket": ticket_value(&ticket, 1, Some(&body.chars().take(160).collect::<String>())),
            "token": token,
            "warning": "Keep this token to follow your ticket. It is not shown again."
        })),
    ))
}

async fn load_public_ticket(
    state: &AppState,
    slug: &str,
    token: &str,
) -> Result<(Store, SupportTicket), AppError> {
    let row = sqlx::query(
        "SELECT t.*, s.slug AS store_slug FROM support_tickets t
         JOIN stores s ON s.id = t.store_id
         WHERE t.access_token_hash = ? AND s.slug = ?",
    )
    .bind(sha256_hex(token))
    .bind(slug)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading support ticket"))?
    .ok_or_else(|| AppError::not_found("Ticket not found."))?;
    use sqlx::Row;
    let ticket = SupportTicket {
        id: row.get("id"),
        store_id: row.get("store_id"),
        access_token_hash: row.get("access_token_hash"),
        email: row.get("email"),
        name: row.get("name"),
        subject: row.get("subject"),
        status: row.get("status"),
        priority: row.get("priority"),
        source: row.get("source"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        last_message_at: row.get("last_message_at"),
    };
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(&ticket.store_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading store"))?;
    Ok((store, ticket))
}

async fn public_ticket(
    State(state): State<AppState>,
    Path((slug, token)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    if token.len() < 20 {
        return Err(AppError::not_found("Ticket not found."));
    }
    let (store, ticket) = load_public_ticket(&state, &slug, &token).await?;
    let messages = messages(&state, &ticket.id).await?;
    Ok(Json(json!({
        "store": {
            "name": store.name,
            "slug": store.slug,
            "brand_color": store.brand_color,
            "support_email": store.support_email
        },
        "ticket": ticket_value(&ticket, messages.len() as i64, None),
        "messages": messages.iter().map(message_value).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
struct PublicReplyRequest {
    body: String,
    captcha_token: Option<String>,
}

async fn public_reply(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path((slug, token)): Path<(String, String)>,
    Json(payload): Json<PublicReplyRequest>,
) -> Result<Json<Value>, AppError> {
    if !state.rate.check(&format!("support-reply:{ip}"), 30, 300) {
        return Err(AppError::TooManyRequests("Too many messages.".into()));
    }
    if token.len() < 20 {
        return Err(AppError::not_found("Ticket not found."));
    }
    let (store, ticket) = load_public_ticket(&state, &slug, &token).await?;
    captcha::verify(
        &state,
        &store,
        payload.captcha_token.as_deref(),
        Some(&ip),
    )
    .await?;
    let body = payload.body.trim().to_string();
    if body.is_empty() || body.len() > 8000 {
        return Err(AppError::validation("Message must be 1-8000 characters."));
    }
    let now = db::now();
    let message_id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO support_messages (id, ticket_id, author_type, author_name, body, created_at)
         VALUES (?, ?, 'customer', ?, ?, ?)",
    )
    .bind(&message_id)
    .bind(&ticket.id)
    .bind(&ticket.name)
    .bind(&body)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "saving support message"))?;
    sqlx::query(
        "UPDATE support_tickets SET status = 'open', updated_at = ?, last_message_at = ? WHERE id = ?",
    )
    .bind(&now)
    .bind(&now)
    .bind(&ticket.id)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "updating support ticket"))?;
    Ok(Json(json!({"ok": true, "message_id": message_id})))
}
