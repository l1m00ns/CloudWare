//! Minimal, dependency-light Rust SDK for CloudWare licensing.
//!
//! ```no_run
//! # async fn run() -> Result<(), cloudware_sdk::Error> {
//! use cloudware_sdk::CloudWareClient;
//! let client = CloudWareClient::new("https://cloud.example.com", "app_uuid", "cwa_secret");
//! let activation = client.activate("XXXX-YYYY", "my-stable-hwid").await?;
//! activation.verify(&client, chrono::Utc::now())?;
//! // Keep activation.session_token, call heartbeat every 30s and exit the app on error.
//! let beat = client.heartbeat(&activation.session_token).await?;
//! beat.verify(&client, chrono::Utc::now())?;
//! # Ok(()) }
//! ```

use chrono::{DateTime, Utc};
use cloudware_core::{verify_certificate, LicenseCertificate, SignedLicense, VerifyError};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("CloudWare returned HTTP {status}: {message}")]
    Api { status: u16, message: String },
    #[error("unexpected response: {0}")]
    Protocol(String),
    #[error("certificate rejected: {0}")]
    Certificate(#[from] VerifyError),
}

#[derive(Debug, Clone, Deserialize)]
pub struct SigningKey {
    pub kid: String,
    pub algorithm: String,
    pub public_key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LicenseSummary {
    pub id: String,
    pub key_masked: String,
    pub status: String,
    pub plan: String,
    pub features: Vec<String>,
    pub expires_at: Option<String>,
    pub days_remaining: Option<i64>,
    pub max_devices: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionSummary {
    pub token: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Activation {
    pub license: LicenseSummary,
    pub session: SessionSummary,
    pub certificate: SignedLicense,
    pub signing_key: SigningKey,
    #[serde(default)]
    pub application: Value,
    #[serde(skip)]
    pub session_token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Heartbeat {
    pub certificate: SignedLicense,
    pub signing_key: SigningKey,
    pub session_expires_at: String,
    pub license: Value,
}

#[derive(Debug, Clone, Deserialize)]
struct ApiErrorEnvelope {
    error: ApiErrorBody,
}

#[derive(Debug, Clone, Deserialize)]
struct ApiErrorBody {
    message: String,
}

#[derive(Debug, Clone)]
pub struct CloudWareClient {
    base_url: String,
    app_id: String,
    app_secret: String,
    http: reqwest::Client,
}

impl CloudWareClient {
    pub fn new(
        base_url: impl Into<String>,
        app_id: impl Into<String>,
        app_secret: impl Into<String>,
    ) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            app_id: app_id.into(),
            app_secret: app_secret.into(),
            http: reqwest::Client::builder()
                .user_agent(concat!("cloudware-sdk/", env!("CARGO_PKG_VERSION")))
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("HTTP client"),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1/client/apps/{}{}", self.base_url, self.app_id, path)
    }

    async fn decode_error(response: reqwest::Response) -> Error {
        let status = response.status().as_u16();
        let message = response
            .json::<ApiErrorEnvelope>()
            .await
            .map(|e| e.error.message)
            .unwrap_or_else(|_| "request rejected".into());
        Error::Api { status, message }
    }

    pub async fn activate(&self, license_key: &str, hwid: &str) -> Result<Activation, Error> {
        let response = self
            .http
            .post(self.url("/activate"))
            .header("x-app-secret", &self.app_secret)
            .json(&serde_json::json!({ "license_key": license_key, "hwid": hwid }))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(Self::decode_error(response).await);
        }
        let mut activation: Activation = response.json().await?;
        activation.session_token = activation.session.token.clone();
        Ok(activation)
    }

    pub async fn heartbeat(&self, session_token: &str) -> Result<Heartbeat, Error> {
        let response = self
            .http
            .post(self.url("/heartbeat"))
            .header("x-app-secret", &self.app_secret)
            .bearer_auth(session_token)
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(Self::decode_error(response).await);
        }
        Ok(response.json().await?)
    }

    pub async fn deactivate(&self, session_token: &str) -> Result<(), Error> {
        let response = self
            .http
            .post(self.url("/deactivate"))
            .header("x-app-secret", &self.app_secret)
            .bearer_auth(session_token)
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(Self::decode_error(response).await);
        }
        Ok(())
    }

    pub async fn trial(&self, hwid: &str) -> Result<Activation, Error> {
        let response = self
            .http
            .post(self.url("/trial"))
            .header("x-app-secret", &self.app_secret)
            .json(&serde_json::json!({ "hwid": hwid }))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(Self::decode_error(response).await);
        }
        let mut activation: Activation = response.json().await?;
        activation.session_token = activation.session.token.clone();
        Ok(activation)
    }

    /// Verifies the Ed25519 signature and validity window offline.
    pub fn verify(
        &self,
        signed: &SignedLicense,
        signing_key: &SigningKey,
        now: DateTime<Utc>,
    ) -> Result<LicenseCertificate, Error> {
        if signing_key.algorithm != "Ed25519" {
            return Err(Error::Protocol(format!(
                "unsupported signing algorithm {}",
                signing_key.algorithm
            )));
        }
        Ok(verify_certificate(
            signed,
            &signing_key.public_key,
            Some(&signing_key.kid),
            now,
        )?)
    }

    /// Background heartbeat loop. The callback decides what to do when access is
    /// revoked; most apps should terminate immediately and show a message.
    pub async fn run_heartbeat<F>(
        &self,
        session_token: String,
        every: std::time::Duration,
        mut on_error: F,
    ) where
        F: FnMut(Error) + Send + 'static,
    {
        let mut interval = tokio::time::interval(every);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            match self.heartbeat(&session_token).await {
                Ok(_) => {}
                Err(error) => {
                    on_error(error);
                    break;
                }
            }
        }
    }
}

impl Activation {
    pub fn verify(
        &self,
        client: &CloudWareClient,
        now: DateTime<Utc>,
    ) -> Result<LicenseCertificate, Error> {
        client.verify(&self.certificate, &self.signing_key, now)
    }

    pub fn session_token(&self) -> &str {
        &self.session_token
    }
}

impl Heartbeat {
    pub fn verify(
        &self,
        client: &CloudWareClient,
        now: DateTime<Utc>,
    ) -> Result<LicenseCertificate, Error> {
        client.verify(&self.certificate, &self.signing_key, now)
    }
}
