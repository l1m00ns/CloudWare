use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct User {
    pub id: String,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub name: String,
    pub role: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Store {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub currency: String,
    pub support_email: Option<String>,
    pub logo_url: Option<String>,
    pub brand_color: String,
    pub status: String,
    pub stripe_publishable_key: Option<String>,
    #[serde(skip_serializing)]
    pub stripe_secret_enc: Option<String>,
    #[serde(skip_serializing)]
    pub stripe_webhook_secret_enc: Option<String>,
    pub manual_instructions: Option<String>,
    pub paypal_client_id: Option<String>,
    #[serde(skip_serializing)]
    pub paypal_secret_enc: Option<String>,
    pub paypal_webhook_id: Option<String>,
    pub paypal_mode: String,
    #[serde(skip_serializing)]
    pub mollie_api_key_enc: Option<String>,
    #[serde(skip_serializing)]
    pub coinbase_api_key_enc: Option<String>,
    #[serde(skip_serializing)]
    pub coinbase_webhook_secret_enc: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i64>,
    pub smtp_username: Option<String>,
    #[serde(skip_serializing)]
    pub smtp_password_enc: Option<String>,
    pub smtp_from_email: Option<String>,
    pub smtp_from_name: Option<String>,
    pub smtp_security: String,
    pub email_order_enabled: bool,
    pub email_delivery_enabled: bool,
    pub captcha_provider: String,
    pub captcha_site_key: Option<String>,
    #[serde(skip_serializing)]
    pub captcha_secret_enc: Option<String>,
    #[serde(skip_serializing)]
    pub discord_webhook_enc: Option<String>,
    #[serde(skip_serializing)]
    pub telegram_bot_token_enc: Option<String>,
    pub telegram_chat_id: Option<String>,
    pub support_widget_enabled: bool,
    pub embed_enabled: bool,
    pub theme_json: String,
    pub theme_preset: String,
    pub custom_css: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Store {
    pub fn stripe_configured(&self) -> bool {
        self.stripe_secret_enc.is_some()
    }

    pub fn paypal_configured(&self) -> bool {
        self.paypal_client_id.is_some()
            && self.paypal_secret_enc.is_some()
            && self.paypal_webhook_id.is_some()
    }

    pub fn mollie_configured(&self) -> bool {
        self.mollie_api_key_enc.is_some()
    }

    pub fn coinbase_configured(&self) -> bool {
        self.coinbase_api_key_enc.is_some() && self.coinbase_webhook_secret_enc.is_some()
    }

    pub fn smtp_configured(&self) -> bool {
        self.smtp_host.is_some() && self.smtp_from_email.is_some()
    }

    pub fn captcha_configured(&self) -> bool {
        self.captcha_provider != "none"
            && self.captcha_site_key.is_some()
            && self.captcha_secret_enc.is_some()
    }

    pub fn payment_methods(&self) -> Vec<&'static str> {
        let mut methods = vec!["manual"];
        if self.stripe_configured() {
            methods.push("stripe");
        }
        if self.paypal_configured() {
            methods.push("paypal");
        }
        if self.mollie_configured() {
            methods.push("mollie");
        }
        if self.coinbase_configured() {
            methods.push("coinbase");
        }
        methods
    }
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Product {
    pub id: String,
    pub store_id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub status: String,
    pub image_url: Option<String>,
    pub external_source: Option<String>,
    pub external_id: Option<String>,
    pub featured: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ProductFile {
    pub id: String,
    pub store_id: String,
    pub name: String,
    pub original_name: String,
    pub storage_path: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Variant {
    pub id: String,
    pub product_id: String,
    pub name: String,
    pub sku: Option<String>,
    pub price_cents: i64,
    pub currency: String,
    pub stock: Option<i64>,
    pub delivery_type: String,
    pub static_content: Option<String>,
    pub file_id: Option<String>,
    pub license_app_id: Option<String>,
    pub license_duration_hours: Option<i64>,
    pub license_max_devices: i64,
    pub license_features: String,
    pub dynamic_url: Option<String>,
    pub max_downloads: i64,
    pub download_expiry_hours: i64,
    pub sort_order: i64,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct InventoryItem {
    pub id: String,
    pub variant_id: String,
    #[serde(skip_serializing)]
    pub value_enc: String,
    pub status: String,
    pub order_id: Option<String>,
    pub created_at: String,
    pub delivered_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Coupon {
    pub id: String,
    pub store_id: String,
    pub code: String,
    pub discount_type: String,
    pub amount: i64,
    pub min_order_cents: i64,
    pub max_uses: Option<i64>,
    pub times_used: i64,
    pub active: bool,
    pub expires_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Application {
    pub id: String,
    pub store_id: String,
    pub name: String,
    pub slug: String,
    #[serde(skip_serializing)]
    pub app_secret_hash: String,
    pub version: String,
    pub status: String,
    pub hwid_lock: bool,
    pub force_hwid: bool,
    pub min_hwid_len: i64,
    pub trial_enabled: bool,
    pub trial_days: i64,
    pub update_url: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AppLicense {
    pub id: String,
    pub app_id: String,
    #[serde(skip_serializing)]
    pub key_hash: String,
    pub key_masked: String,
    #[serde(skip_serializing)]
    pub key_enc: String,
    pub status: String,
    pub license_type: String,
    pub duration_hours: Option<i64>,
    pub max_devices: i64,
    pub note: String,
    pub customer_email: Option<String>,
    pub order_id: Option<String>,
    pub plan: String,
    pub features: String,
    pub activated_at: Option<String>,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AppDevice {
    pub id: String,
    pub license_id: String,
    pub hwid_hash: String,
    pub hwid_masked: String,
    pub first_seen: String,
    pub last_seen: String,
    pub last_ip_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AppSession {
    pub id: String,
    pub license_id: String,
    pub device_id: String,
    #[serde(skip_serializing)]
    pub token_hash: String,
    pub app_version: Option<String>,
    pub created_at: String,
    pub last_seen_at: String,
    pub expires_at: String,
    pub revoked_at: Option<String>,
    pub ip_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Order {
    pub id: String,
    pub store_id: String,
    pub number: String,
    pub customer_email: String,
    pub customer_name: String,
    pub status: String,
    pub currency: String,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
    pub payment_method: String,
    pub payment_ref: Option<String>,
    pub payment_url: Option<String>,
    #[serde(skip_serializing)]
    pub access_token_hash: String,
    #[serde(skip_serializing)]
    pub access_token_enc: String,
    pub idempotency_key: Option<String>,
    pub coupon_code: Option<String>,
    pub notes: String,
    pub ip_hash: Option<String>,
    pub created_at: String,
    pub paid_at: Option<String>,
    pub fulfilled_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct OrderItem {
    pub id: String,
    pub order_id: String,
    pub product_id: String,
    pub variant_id: String,
    pub product_name: String,
    pub variant_name: String,
    pub delivery_type: String,
    pub unit_price_cents: i64,
    pub quantity: i64,
    pub total_cents: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Delivery {
    pub id: String,
    pub order_id: String,
    pub order_item_id: String,
    pub kind: String,
    pub status: String,
    #[serde(skip_serializing)]
    pub content_enc: Option<String>,
    pub file_id: Option<String>,
    #[serde(skip_serializing)]
    pub download_token_hash: Option<String>,
    #[serde(skip_serializing)]
    pub download_token_enc: Option<String>,
    pub download_count: i64,
    pub max_downloads: Option<i64>,
    pub expires_at: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct WebhookEndpoint {
    pub id: String,
    pub store_id: String,
    pub url: String,
    pub description: String,
    #[serde(skip_serializing)]
    pub secret_enc: String,
    pub events: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct WebhookDeliveryRow {
    pub id: String,
    pub endpoint_id: String,
    pub event: String,
    pub payload: String,
    pub status: String,
    pub attempts: i64,
    pub next_attempt_at: String,
    pub response_status: Option<i64>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub delivered_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ApiKey {
    pub id: String,
    pub store_id: String,
    pub name: String,
    pub prefix: String,
    #[serde(skip_serializing)]
    pub secret_hash: String,
    pub scopes: String,
    pub last_used_at: Option<String>,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AppVersion {
    pub id: String,
    pub app_id: String,
    pub version: String,
    pub channel: String,
    pub download_url: String,
    pub notes: String,
    pub mandatory: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AppVariable {
    pub id: String,
    pub app_id: String,
    pub key: String,
    pub value: String,
    pub sensitive: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AuditLog {
    pub id: String,
    pub store_id: Option<String>,
    pub actor_type: String,
    pub actor_id: String,
    pub action: String,
    pub target: Option<String>,
    pub metadata: String,
    pub ip_hash: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct StoreDomain {
    pub id: String,
    pub store_id: String,
    pub domain: String,
    #[serde(skip_serializing)]
    pub verification_token: String,
    pub status: String,
    pub last_error: Option<String>,
    pub last_checked_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct SupportTicket {
    pub id: String,
    pub store_id: String,
    #[serde(skip_serializing)]
    pub access_token_hash: String,
    pub email: String,
    pub name: String,
    pub subject: String,
    pub status: String,
    pub priority: String,
    pub source: String,
    pub created_at: String,
    pub updated_at: String,
    pub last_message_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct SupportMessage {
    pub id: String,
    pub ticket_id: String,
    pub author_type: String,
    pub author_name: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct EmailOutboxRow {
    pub id: String,
    pub store_id: String,
    pub order_id: Option<String>,
    pub ticket_id: Option<String>,
    pub kind: String,
    pub recipient: String,
    #[serde(skip_serializing)]
    pub subject_enc: String,
    #[serde(skip_serializing)]
    pub body_enc: String,
    pub status: String,
    pub attempts: i64,
    pub next_attempt_at: String,
    pub last_error: Option<String>,
    pub created_at: String,
    pub sent_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct BlacklistEntry {
    pub id: String,
    pub store_id: String,
    pub kind: String,
    pub value: String,
    pub reason: String,
    pub created_at: String,
}
