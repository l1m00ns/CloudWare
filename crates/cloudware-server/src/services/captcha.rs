//! Server-side verification for Cloudflare Turnstile and hCaptcha.

use crate::error::AppError;
use crate::models::Store;
use crate::state::AppState;

pub async fn verify(
    state: &AppState,
    store: &Store,
    token: Option<&str>,
    remote_ip: Option<&str>,
) -> Result<(), AppError> {
    if !store.captcha_configured() {
        return Ok(());
    }
    let token = token
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.len() <= 4096)
        .ok_or_else(|| {
            AppError::validation("Complete the captcha challenge before continuing.")
        })?;
    let secret_enc = store
        .captcha_secret_enc
        .as_deref()
        .ok_or_else(|| AppError::validation("Captcha is not configured."))?;
    let secret = state
        .vault
        .decrypt(secret_enc)
        .map_err(|e| AppError::internal(e.context("decrypting captcha secret")))?;
    let endpoint = match store.captcha_provider.as_str() {
        "turnstile" => "https://challenges.cloudflare.com/turnstile/v0/siteverify",
        "hcaptcha" => "https://hcaptcha.com/siteverify",
        other => {
            return Err(AppError::validation(format!(
                "Unsupported captcha provider `{other}`."
            )))
        }
    };
    let mut form = vec![
        ("secret".to_string(), secret),
        ("response".to_string(), token.to_string()),
    ];
    // Do not disclose the visitor IP to Cloudflare/hCaptcha by default. Some
    // operators accept that trade-off; it is opt-in via CW_CAPTCHA_SEND_IP.
    if state.config.captcha_send_ip {
        if let Some(ip) = remote_ip.filter(|value| *value != "unknown") {
            form.push(("remoteip".to_string(), ip.to_string()));
        }
    }
    let response = state
        .http
        .post(endpoint)
        .form(&form)
        .send()
        .await
        .map_err(|e| AppError::validation(format!("Captcha verification is unavailable: {e}")))?;
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| AppError::validation("Captcha verification returned an invalid response."))?;
    if body.get("success").and_then(|value| value.as_bool()) == Some(true) {
        Ok(())
    } else {
        let codes = body
            .get("error-codes")
            .cloned()
            .unwrap_or_else(|| serde_json::json!([]));
        tracing::warn!(?codes, provider = %store.captcha_provider, "captcha rejected");
        Err(AppError::validation(
            "Captcha verification failed. Try again.",
        ))
    }
}
