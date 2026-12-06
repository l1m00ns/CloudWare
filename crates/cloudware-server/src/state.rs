use std::sync::Arc;

use anyhow::Result;
use sqlx::SqlitePool;

use crate::config::Config;
use crate::crypto::{privacy_pepper, LicenseSigner, Vault};
use crate::db;

pub struct RateLimiter {
    inner: std::sync::Mutex<std::collections::HashMap<String, (u32, std::time::Instant)>>,
    max_entries: usize,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            inner: std::sync::Mutex::new(std::collections::HashMap::new()),
            max_entries: 20_000,
        }
    }

    /// Fixed-window counter. Returns false when the caller exceeded `limit`
    /// requests inside `window_secs`.
    pub fn check(&self, key: &str, limit: u32, window_secs: u64) -> bool {
        let now = std::time::Instant::now();
        let window = std::time::Duration::from_secs(window_secs);
        // Rate limiting is advisory. Recover from a poisoned mutex instead of
        // panicking an API process, and keep enforcing the limit.
        let mut map = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if map.len() > self.max_entries {
            map.retain(|_, (_, started)| now.duration_since(*started) < window);
            if map.len() > self.max_entries {
                map.clear();
            }
        }
        let entry = map
            .entry(key.to_string())
            .or_insert_with(|| (0, now));
        if now.duration_since(entry.1) >= window {
            *entry = (0, now);
        }
        entry.0 = entry.0.saturating_add(1);
        entry.0 <= limit
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: Arc<Config>,
    pub vault: Arc<Vault>,
    pub signer: Arc<LicenseSigner>,
    pub rate: Arc<RateLimiter>,
    pub http: reqwest::Client,
    pub hwid_pepper: Arc<[u8; 32]>,
}

impl AppState {
    pub async fn bootstrap(config: Config) -> Result<Self> {
        let db = db::connect(&config.database_url).await?;
        if !config.store_ip_hashes {
            let purged = purge_ip_fingerprints(&db).await?;
            if purged > 0 {
                tracing::info!(
                    rows = purged,
                    "zero IP retention enabled: purged existing IP fingerprints"
                );
            }
        }
        let vault = Arc::new(Vault::new(&config.master_key));
        let signer = Arc::new(LicenseSigner::load_or_create(&db, &vault).await?);
        let http = reqwest::Client::builder()
            .user_agent(concat!("CloudWare/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        Ok(Self {
            db,
            vault,
            signer,
            http,
            rate: Arc::new(RateLimiter::new()),
            hwid_pepper: Arc::new(privacy_pepper(&config.master_key)),
            config: Arc::new(config),
        })
    }

    pub fn ip_hash(&self, ip: &str) -> String {
        crate::crypto::hash_device(ip, &self.hwid_pepper)
    }

    /// Fingerprint suitable for persistence. In zero-retention mode
    /// (`CW_STORE_IP_HASHES=false`) no IP-derived value is written at all.
    /// The in-memory hash remains available for rate limiting and blacklist
    /// matching during the request.
    pub fn stored_ip_hash(&self, ip: &str) -> Option<String> {
        if !self.config.store_ip_hashes || ip == "unknown" {
            None
        } else {
            Some(self.ip_hash(ip))
        }
    }
}

async fn purge_ip_fingerprints(db: &SqlitePool) -> Result<u64> {
    let mut purged = 0;
    for statement in [
        "UPDATE sessions SET ip_hash = NULL WHERE ip_hash IS NOT NULL",
        "UPDATE audit_logs SET ip_hash = NULL WHERE ip_hash IS NOT NULL",
        "UPDATE orders SET ip_hash = NULL WHERE ip_hash IS NOT NULL",
        "UPDATE app_devices SET last_ip_hash = NULL WHERE last_ip_hash IS NOT NULL",
        "UPDATE app_sessions SET ip_hash = NULL WHERE ip_hash IS NOT NULL",
    ] {
        purged += sqlx::query(statement).execute(db).await?.rows_affected();
    }
    purged += sqlx::query("DELETE FROM blacklist_entries WHERE kind = 'ip'")
        .execute(db)
        .await?
        .rows_affected();
    Ok(purged)
}
