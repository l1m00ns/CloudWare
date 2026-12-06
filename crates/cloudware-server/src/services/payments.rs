//! Additional hosted-checkout gateways: PayPal, Mollie and Coinbase Commerce.
//!
//! CloudWare never stores card data. Each provider redirects the buyer to its
//! own hosted checkout and confirms the payment through a signed (or
//! server-fetched) webhook.

use axum::http::HeaderMap;
use serde_json::{json, Value};

use crate::crypto::{constant_time_eq, hmac_sha256_hex};
use crate::error::AppError;
use crate::models::{Order, Store};
use crate::services::fulfillment;
use crate::state::AppState;

pub struct CheckoutSession {
    pub reference: String,
    pub url: String,
}

fn money_value(cents: i64) -> String {
    format!("{:.2}", cents as f64 / 100.0)
}

fn paypal_base(store: &Store) -> &'static str {
    if store.paypal_mode == "sandbox" {
        "https://api-m.sandbox.paypal.com"
    } else {
        "https://api-m.paypal.com"
    }
}

async fn paypal_token(state: &AppState, store: &Store) -> Result<String, AppError> {
    let client_id = store
        .paypal_client_id
        .as_deref()
        .ok_or_else(|| AppError::validation("PayPal is not configured."))?;
    let secret_enc = store
        .paypal_secret_enc
        .as_deref()
        .ok_or_else(|| AppError::validation("PayPal is not configured."))?;
    let secret = state
        .vault
        .decrypt(secret_enc)
        .map_err(|e| AppError::internal(e.context("decrypting PayPal secret")))?;
    let response = state
        .http
        .post(format!("{}/v1/oauth2/token", paypal_base(store)))
        .basic_auth(client_id, Some(&secret))
        .header("content-type", "application/x-www-form-urlencoded")
        .body("grant_type=client_credentials")
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("PayPal OAuth is unreachable: {e}")))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| AppError::Payment(format!("Invalid PayPal OAuth response: {e}")))?;
    if !status.is_success() {
        return Err(AppError::Payment(
            body.get("error_description")
                .and_then(|v| v.as_str())
                .unwrap_or("PayPal refused the credentials.")
                .to_string(),
        ));
    }
    body.get("access_token")
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Payment("PayPal did not return an access token.".into()))
}

pub async fn create_paypal(
    state: &AppState,
    store: &Store,
    order: &Order,
    access_token: &str,
) -> Result<CheckoutSession, AppError> {
    let token = paypal_token(state, store).await?;
    let base = paypal_base(store);
    let body = json!({
        "intent": "CAPTURE",
        "purchase_units": [{
            "reference_id": order.id,
            "custom_id": order.id,
            "invoice_id": order.number,
            "description": format!("{} — {}", store.name, order.number),
            "amount": {
                "currency_code": order.currency,
                "value": money_value(order.total_cents)
            }
        }],
        "application_context": {
            "brand_name": store.name,
            "user_action": "PAY_NOW",
            "return_url": format!("{}/s/{}/order/{}?paid=1", state.config.public_url, store.slug, access_token),
            "cancel_url": format!("{}/s/{}", state.config.public_url, store.slug)
        }
    });
    let response = state
        .http
        .post(format!("{base}/v2/checkout/orders"))
        .bearer_auth(&token)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("PayPal is unreachable: {e}")))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| AppError::Payment(format!("Invalid PayPal response: {e}")))?;
    if !status.is_success() {
        return Err(AppError::Payment(
            body.get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("PayPal refused the order.")
                .to_string(),
        ));
    }
    let reference = body
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Payment("PayPal did not return an order id.".into()))?;
    let url = body
        .get("links")
        .and_then(|v| v.as_array())
        .and_then(|links| {
            links.iter().find_map(|link| {
                let rel = link.get("rel").and_then(|v| v.as_str())?;
                if matches!(rel, "approve" | "payer-action") {
                    link.get("href").and_then(|v| v.as_str())
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| AppError::Payment("PayPal did not return a checkout URL.".into()))?;
    Ok(CheckoutSession {
        reference: reference.to_string(),
        url: url.to_string(),
    })
}

pub async fn capture_paypal(
    state: &AppState,
    store: &Store,
    paypal_order_id: &str,
) -> Result<(), AppError> {
    let token = paypal_token(state, store).await?;
    let response = state
        .http
        .post(format!(
            "{}/v2/checkout/orders/{paypal_order_id}/capture",
            paypal_base(store)
        ))
        .bearer_auth(&token)
        .json(&json!({}))
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("PayPal capture is unreachable: {e}")))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let body: Value = response.json().await.unwrap_or(Value::Null);
    let issue = body
        .pointer("/details/0/issue")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    if issue == "ORDER_ALREADY_CAPTURED" {
        return Ok(());
    }
    Err(AppError::Payment(format!(
        "PayPal capture failed ({issue})."
    )))
}

fn amount_matches(
    value: &str,
    actual_currency: &str,
    expected_currency: &str,
    expected_cents: i64,
) -> bool {
    let Ok(amount) = value.parse::<f64>() else {
        return false;
    };
    let expected = expected_cents as f64 / 100.0;
    (amount - expected).abs() < 0.005 && actual_currency.eq_ignore_ascii_case(expected_currency)
}

pub async fn handle_paypal_webhook(
    state: &AppState,
    store: &Store,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(), AppError> {
    let webhook_id = store
        .paypal_webhook_id
        .as_deref()
        .ok_or_else(|| AppError::bad_request("PayPal webhooks are not configured."))?;
    let event: Value = serde_json::from_slice(body)
        .map_err(|_| AppError::bad_request("Invalid PayPal webhook payload."))?;
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string()
    };
    let transmission_id = header("paypal-transmission-id");
    let transmission_time = header("paypal-transmission-time");
    let transmission_sig = header("paypal-transmission-sig");
    let cert_url = header("paypal-cert-url");
    let auth_algo = header("paypal-auth-algo");
    if transmission_id.is_empty() || transmission_sig.is_empty() {
        return Err(AppError::unauthorized("Missing PayPal webhook signature."));
    }
    let token = paypal_token(state, store).await?;
    let verification = json!({
        "auth_algo": auth_algo,
        "cert_url": cert_url,
        "transmission_id": transmission_id,
        "transmission_sig": transmission_sig,
        "transmission_time": transmission_time,
        "webhook_id": webhook_id,
        "webhook_event": event
    });
    let response = state
        .http
        .post(format!(
            "{}/v1/notifications/verify-webhook-signature",
            paypal_base(store)
        ))
        .bearer_auth(&token)
        .json(&verification)
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("PayPal verification is unreachable: {e}")))?;
    let verified: Value = response
        .json()
        .await
        .map_err(|_| AppError::Payment("Invalid PayPal verification response.".into()))?;
    if verified.get("verification_status").and_then(|v| v.as_str()) != Some("SUCCESS") {
        return Err(AppError::unauthorized("Invalid PayPal webhook signature."));
    }

    let event_type = event
        .get("event_type")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let paypal_order_id = event
        .pointer("/resource/supplementary_data/related_ids/order_id")
        .and_then(|v| v.as_str())
        .or_else(|| {
            event
                .pointer("/resource/purchase_units/0/payments/captures/0/id")
                .and_then(|_| event.pointer("/resource/id").and_then(|v| v.as_str()))
        })
        .or_else(|| event.pointer("/resource/id").and_then(|v| v.as_str()))
        .unwrap_or_default();
    if paypal_order_id.is_empty() {
        return Ok(());
    }
    let order = sqlx::query_as::<_, Order>(
        "SELECT * FROM orders WHERE store_id = ? AND payment_ref = ?",
    )
    .bind(&store.id)
    .bind(paypal_order_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading PayPal order"))?;
    let Some(order) = order else {
        tracing::warn!(paypal_order_id, event_type, "PayPal webhook for unknown order");
        return Ok(());
    };

    match event_type {
        "CHECKOUT.ORDER.APPROVED" => {
            capture_paypal(state, store, paypal_order_id).await?;
            if ["pending", "fulfilling", "failed"].contains(&order.status.as_str()) {
                fulfillment::mark_paid_and_fulfill(&state, &order.id).await?;
            }
        }
        "PAYMENT.CAPTURE.COMPLETED" | "CHECKOUT.ORDER.COMPLETED" => {
            let value = event
                .pointer("/resource/amount/value")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let currency = event
                .pointer("/resource/amount/currency_code")
                .and_then(|v| v.as_str())
                .unwrap_or(&order.currency);
            if value.is_empty()
                || !amount_matches(value, currency, &order.currency, order.total_cents)
            {
                tracing::warn!(order_id = %order.id, value, "PayPal amount mismatch");
                return Err(AppError::unauthorized("PayPal amount mismatch."));
            }
            if ["pending", "fulfilling", "failed"].contains(&order.status.as_str()) {
                fulfillment::mark_paid_and_fulfill(&state, &order.id).await?;
            }
        }
        "CHECKOUT.ORDER.CANCELLED" | "PAYMENT.CAPTURE.DENIED" => {
            if order.status == "pending" {
                let _ = fulfillment::cancel_pending_order(&state, &order.id).await;
            }
        }
        _ => {}
    }
    Ok(())
}

pub async fn create_mollie(
    state: &AppState,
    store: &Store,
    order: &Order,
    access_token: &str,
) -> Result<CheckoutSession, AppError> {
    let key_enc = store
        .mollie_api_key_enc
        .as_deref()
        .ok_or_else(|| AppError::validation("Mollie is not configured."))?;
    let key = state
        .vault
        .decrypt(key_enc)
        .map_err(|e| AppError::internal(e.context("decrypting Mollie key")))?;
    let body = json!({
        "amount": { "currency": order.currency, "value": money_value(order.total_cents) },
        "description": format!("{} — {}", store.name, order.number),
        "redirectUrl": format!("{}/s/{}/order/{}?paid=1", state.config.public_url, store.slug, access_token),
        "webhookUrl": format!("{}/api/public/payments/mollie/{}", state.config.public_url, store.id),
        "metadata": { "order_id": order.id, "store_id": store.id },
        "locale": "fr_FR"
    });
    let response = state
        .http
        .post("https://api.mollie.com/v2/payments")
        .bearer_auth(&key)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("Mollie is unreachable: {e}")))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| AppError::Payment(format!("Invalid Mollie response: {e}")))?;
    if !status.is_success() {
        return Err(AppError::Payment(
            body.pointer("/detail")
                .and_then(|v| v.as_str())
                .unwrap_or("Mollie refused the payment.")
                .to_string(),
        ));
    }
    let reference = body
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Payment("Mollie did not return a payment id.".into()))?;
    let url = body
        .pointer("/_links/checkout/href")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Payment("Mollie did not return a checkout URL.".into()))?;
    Ok(CheckoutSession {
        reference: reference.to_string(),
        url: url.to_string(),
    })
}

pub async fn handle_mollie_webhook(
    state: &AppState,
    store: &Store,
    payment_id: &str,
) -> Result<(), AppError> {
    let key_enc = store
        .mollie_api_key_enc
        .as_deref()
        .ok_or_else(|| AppError::bad_request("Mollie is not configured."))?;
    let key = state
        .vault
        .decrypt(key_enc)
        .map_err(|e| AppError::internal(e.context("decrypting Mollie key")))?;
    let response = state
        .http
        .get(format!("https://api.mollie.com/v2/payments/{payment_id}"))
        .bearer_auth(&key)
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("Mollie is unreachable: {e}")))?;
    if !response.status().is_success() {
        return Err(AppError::unauthorized("Mollie payment lookup failed."));
    }
    let body: Value = response
        .json()
        .await
        .map_err(|_| AppError::Payment("Invalid Mollie payment response.".into()))?;
    let order_id = body
        .pointer("/metadata/order_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::unauthorized("Mollie payment has no order metadata."))?;
    let order = sqlx::query_as::<_, Order>(
        "SELECT * FROM orders WHERE id = ? AND store_id = ? AND payment_ref = ?",
    )
    .bind(order_id)
    .bind(&store.id)
    .bind(payment_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading Mollie order"))?
    .ok_or_else(|| AppError::unauthorized("Mollie payment does not match this store."))?;
    let status = body
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let amount = body
        .pointer("/amount/value")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let currency = body
        .pointer("/amount/currency")
        .and_then(|v| v.as_str())
        .unwrap_or(&order.currency);
    match status {
        "paid" => {
            if !amount_matches(amount, currency, &order.currency, order.total_cents) {
                return Err(AppError::unauthorized("Mollie amount mismatch."));
            }
            if ["pending", "fulfilling", "failed"].contains(&order.status.as_str()) {
                fulfillment::mark_paid_and_fulfill(&state, &order.id).await?;
            }
        }
        "canceled" | "expired" | "failed" => {
            if order.status == "pending" {
                let _ = fulfillment::cancel_pending_order(&state, &order.id).await;
            }
        }
        _ => {}
    }
    Ok(())
}

pub async fn create_coinbase(
    state: &AppState,
    store: &Store,
    order: &Order,
    access_token: &str,
) -> Result<CheckoutSession, AppError> {
    let key_enc = store
        .coinbase_api_key_enc
        .as_deref()
        .ok_or_else(|| AppError::validation("Coinbase Commerce is not configured."))?;
    let key = state
        .vault
        .decrypt(key_enc)
        .map_err(|e| AppError::internal(e.context("decrypting Coinbase key")))?;
    let body = json!({
        "name": format!("{} — {}", store.name, order.number),
        "description": format!("Commande {} — {}", order.number, store.name),
        "pricing_type": "fixed_price",
        "local_price": { "amount": money_value(order.total_cents), "currency": order.currency },
        "metadata": { "order_id": order.id, "store_id": store.id },
        "redirect_url": format!("{}/s/{}/order/{}?paid=1", state.config.public_url, store.slug, access_token),
        "cancel_url": format!("{}/s/{}", state.config.public_url, store.slug)
    });
    let response = state
        .http
        .post("https://api.commerce.coinbase.com/charges")
        .header("X-CC-Api-Key", key)
        .header("X-CC-Version", "2018-03-22")
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Payment(format!("Coinbase Commerce is unreachable: {e}")))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|e| AppError::Payment(format!("Invalid Coinbase response: {e}")))?;
    if !status.is_success() {
        return Err(AppError::Payment(
            body.pointer("/error/message")
                .and_then(|v| v.as_str())
                .unwrap_or("Coinbase Commerce refused the charge.")
                .to_string(),
        ));
    }
    let reference = body
        .pointer("/data/code")
        .or_else(|| body.pointer("/data/id"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Payment("Coinbase did not return a charge id.".into()))?;
    let url = body
        .pointer("/data/hosted_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Payment("Coinbase did not return a checkout URL.".into()))?;
    Ok(CheckoutSession {
        reference: reference.to_string(),
        url: url.to_string(),
    })
}

fn verify_coinbase_signature(header: &str, body: &[u8], secret: &str) -> bool {
    let expected = hmac_sha256_hex(secret.as_bytes(), body);
    constant_time_eq(header.trim().as_bytes(), expected.as_bytes())
}

pub async fn handle_coinbase_webhook(
    state: &AppState,
    store: &Store,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(), AppError> {
    let secret_enc = store
        .coinbase_webhook_secret_enc
        .as_deref()
        .ok_or_else(|| AppError::bad_request("Coinbase webhooks are not configured."))?;
    let secret = state
        .vault
        .decrypt(secret_enc)
        .map_err(|e| AppError::internal(e.context("decrypting Coinbase webhook secret")))?;
    let signature = headers
        .get("x-cc-webhook-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("Missing Coinbase signature."))?;
    if !verify_coinbase_signature(signature, body, &secret) {
        return Err(AppError::unauthorized("Invalid Coinbase signature."));
    }
    let event: Value = serde_json::from_slice(body)
        .map_err(|_| AppError::bad_request("Invalid Coinbase payload."))?;
    let event_type = event
        .get("event")
        .and_then(|v| v.get("type"))
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let order_id = event
        .pointer("/event/data/metadata/order_id")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    if order_id.is_empty() {
        return Ok(());
    }
    let order = sqlx::query_as::<_, Order>(
        "SELECT * FROM orders WHERE id = ? AND store_id = ?",
    )
    .bind(order_id)
    .bind(&store.id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading Coinbase order"))?
    .ok_or_else(|| AppError::unauthorized("Coinbase charge does not match this store."))?;
    let charge_code = event
        .pointer("/event/data/code")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    if !charge_code.is_empty() && order.payment_ref.as_deref() != Some(charge_code) {
        return Err(AppError::unauthorized("Coinbase charge does not match this order."));
    }
    match event_type {
        "charge:confirmed" | "charge:resolved" => {
            let amount = event
                .pointer("/event/data/pricing/local/amount")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let currency = event
                .pointer("/event/data/pricing/local/currency")
                .and_then(|v| v.as_str())
                .unwrap_or(&order.currency);
            if amount.is_empty()
                || !amount_matches(amount, currency, &order.currency, order.total_cents)
            {
                tracing::warn!(order_id = %order.id, amount, currency, "Coinbase amount mismatch");
                return Err(AppError::unauthorized("Coinbase amount mismatch."));
            }
            if ["pending", "fulfilling", "failed"].contains(&order.status.as_str()) {
                fulfillment::mark_paid_and_fulfill(&state, &order.id).await?;
            }
        }
        "charge:failed" | "charge:delayed" => {
            if event_type == "charge:failed" && order.status == "pending" {
                let _ = fulfillment::cancel_pending_order(&state, &order.id).await;
            }
        }
        _ => {}
    }
    Ok(())
}

pub async fn start(
    state: &AppState,
    store: &Store,
    order: &Order,
    access_token: &str,
) -> Result<CheckoutSession, AppError> {
    match order.payment_method.as_str() {
        "paypal" => create_paypal(state, store, order, access_token).await,
        "mollie" => create_mollie(state, store, order, access_token).await,
        "coinbase" => create_coinbase(state, store, order, access_token).await,
        other => Err(AppError::validation(format!(
            "Unsupported payment method `{other}`."
        ))),
    }
}
