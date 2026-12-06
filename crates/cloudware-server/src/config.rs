use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;

use anyhow::{Context, Result};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use rand::RngCore;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_url: String,
    pub data_dir: PathBuf,
    pub public_url: String,
    pub secure_cookies: bool,
    pub cors_origins: Vec<String>,
    pub trust_proxy: bool,
    pub captcha_send_ip: bool,
    pub store_ip_hashes: bool,
    pub allow_private_webhooks: bool,
    pub domain_cname_target: Option<String>,
    pub master_key: [u8; 32],
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        let bind = SocketAddr::from_str(
            &std::env::var("CW_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into()),
        )
        .context("CW_BIND must be a valid socket address, e.g. 0.0.0.0:8080")?;

        let data_dir = PathBuf::from(std::env::var("CW_DATA_DIR").unwrap_or_else(|_| "data".into()));
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("creating data directory {}", data_dir.display()))?;
        std::fs::create_dir_all(data_dir.join("uploads")).ok();

        let database_url = std::env::var("CW_DATABASE_URL")
            .unwrap_or_else(|_| format!("sqlite://{}/cloudware.db", data_dir.display()));
        if let Some(path) = database_url.strip_prefix("sqlite://") {
            let path = path.split('?').next().unwrap_or(path);
            if path != ":memory:" {
                if let Some(parent) = std::path::Path::new(path).parent() {
                    std::fs::create_dir_all(parent).ok();
                }
            }
        }

        let public_url = std::env::var("CW_PUBLIC_URL")
            .unwrap_or_else(|_| "http://localhost:8080".into())
            .trim_end_matches('/')
            .to_string();

        let secure_cookies = env_bool("CW_SECURE_COOKIES", public_url.starts_with("https://"));
        let trust_proxy = env_bool("CW_TRUST_PROXY", false);
        // Privacy-first: captcha providers do not receive the visitor IP unless
        // the operator explicitly opts in. Verification still works without it.
        let captcha_send_ip = env_bool("CW_CAPTCHA_SEND_IP", false);
        // Default keeps pseudonymized IP fingerprints for fraud forensics.
        // Disabling them gives a true zero-IP-retention deployment at the
        // cost of IP blacklist rules and per-IP session history.
        let store_ip_hashes = env_bool("CW_STORE_IP_HASHES", true);
        // Webhooks are server-side requests: block private, loopback and
        // link-local targets unless the operator explicitly wants local
        // integrations (for example a bot on the same Docker network).
        let allow_private_webhooks = env_bool("CW_ALLOW_PRIVATE_WEBHOOKS", false);
        let domain_cname_target = std::env::var("CW_DOMAIN_CNAME_TARGET")
            .ok()
            .map(|value| {
                value
                    .trim()
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .trim_end_matches('/')
                    .trim_end_matches('.')
                    .to_ascii_lowercase()
            })
            .filter(|value| !value.is_empty());
        let cors_origins = std::env::var("CW_CORS_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173".into())
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        let master_key = load_master_key(&data_dir)?;

        Ok(Self {
            bind,
            database_url,
            data_dir,
            public_url,
            secure_cookies,
            cors_origins,
            trust_proxy,
            captcha_send_ip,
            store_ip_hashes,
            allow_private_webhooks,
            domain_cname_target,
            master_key,
        })
    }
}

fn env_bool(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(value) => matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        ),
        Err(_) => default,
    }
}

/// The master key wraps every replayable secret in the database. Prefer the env
/// var in production; the generated file is a convenience for self-hosters.
fn load_master_key(data_dir: &std::path::Path) -> Result<[u8; 32]> {
    if let Ok(raw) = std::env::var("CW_MASTER_KEY") {
        let raw = raw.trim();
        if !raw.is_empty() {
            return decode_key(raw).context(
                "CW_MASTER_KEY must be 32 bytes encoded as base64 (standard or url-safe)",
            );
        }
    }

    let path = data_dir.join("master.key");
    if path.exists() {
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        return decode_key(raw.trim())
            .with_context(|| format!("invalid master key in {}", path.display()));
    }

    let mut key = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut key);
    let encoded = STANDARD.encode(key);
    std::fs::write(&path, &encoded)
        .with_context(|| format!("writing {}", path.display()))?;
    tracing::warn!(
        path = %path.display(),
        "generated a new master key. BACK IT UP: without it, encrypted secrets are unrecoverable."
    );
    Ok(key)
}

fn decode_key(raw: &str) -> Result<[u8; 32]> {
    let bytes = STANDARD
        .decode(raw)
        .or_else(|_| URL_SAFE_NO_PAD.decode(raw))
        .context("base64 decode failed")?;
    bytes
        .try_into()
        .map_err(|v: Vec<u8>| anyhow::anyhow!("expected 32 bytes, got {}", v.len()))
}
