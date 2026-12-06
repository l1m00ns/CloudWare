use chrono::{DateTime, Utc};
use cloudware_core::LicenseCertificate;
use sqlx::SqlitePool;

use crate::crypto::{
    constant_time_eq, generate_license_key, hash_device, mask_device, mask_key,
    normalize_license_key, random_bytes, sha256_hex, Vault,
};
use crate::db;
use crate::error::AppError;
use crate::models::{AppLicense, AppSession, Application, AppDevice};
use crate::state::AppState;

pub fn duration_hours(license_type: &str, duration: Option<i64>) -> Result<Option<i64>, AppError> {
    match license_type {
        "lifetime" => Ok(None),
        "hours" | "days" | "weeks" | "months" => {
            let amount = duration.filter(|d| *d > 0).ok_or_else(|| {
                AppError::validation("A positive `duration` is required for this license type.")
            })?;
            let multiplier = match license_type {
                "hours" => 1,
                "days" => 24,
                "weeks" => 24 * 7,
                "months" => 24 * 30,
                _ => unreachable!(),
            };
            amount
                .checked_mul(multiplier)
                .filter(|h| *h <= 24 * 365 * 50)
                .map(Some)
                .ok_or_else(|| AppError::validation("License duration is too large."))
        }
        other => Err(AppError::validation(format!(
            "Unknown license type `{other}`."
        ))),
    }
}

pub fn parse_features(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

pub struct NewLicense {
    pub app_id: String,
    pub key: String,
    pub license_type: String,
    pub duration_hours: Option<i64>,
    pub max_devices: i64,
    pub note: String,
    pub customer_email: Option<String>,
    pub order_id: Option<String>,
    pub plan: String,
    pub features: Vec<String>,
    pub status: String,
}

/// Inserts a license inside an existing SQLite transaction. Fulfilment uses
/// this so the inventory assignment, license and delivery commit atomically.
pub async fn insert_license_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    vault: &Vault,
    new: NewLicense,
) -> Result<String, AppError> {
    let normalized = normalize_license_key(&new.key);
    let id = uuid::Uuid::new_v4().to_string();
    let now = db::now();
    let key_enc = vault
        .encrypt(&normalized)
        .map_err(|e| AppError::internal(e.context("encrypting license key")))?;
    sqlx::query(
        "INSERT INTO app_licenses
         (id, app_id, key_hash, key_masked, key_enc, status, license_type, duration_hours,
          max_devices, note, customer_email, order_id, plan, features, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&new.app_id)
    .bind(sha256_hex(&normalized))
    .bind(mask_key(&normalized))
    .bind(key_enc)
    .bind(&new.status)
    .bind(&new.license_type)
    .bind(new.duration_hours)
    .bind(new.max_devices.max(1))
    .bind(&new.note)
    .bind(&new.customer_email)
    .bind(&new.order_id)
    .bind(&new.plan)
    .bind(serde_json::to_string(&new.features)?)
    .bind(&now)
    .bind(&now)
    .execute(&mut **tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating license"))?;
    Ok(id)
}

pub async fn insert_license(
    pool: &SqlitePool,
    vault: &Vault,
    new: NewLicense,
) -> Result<AppLicense, AppError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting license transaction"))?;
    let id = insert_license_tx(&mut tx, vault, new).await?;
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing license"))?;
    get_license(pool, &id).await
}

pub async fn create_license(
    state: &AppState,
    app: &Application,
    license_type: &str,
    duration: Option<i64>,
    max_devices: i64,
    note: &str,
    customer_email: Option<String>,
    order_id: Option<String>,
    plan: &str,
    features: Vec<String>,
) -> Result<AppLicense, AppError> {
    let hours = duration_hours(license_type, duration)?;
    let new = NewLicense {
        app_id: app.id.clone(),
        key: generate_license_key(),
        license_type: license_type.to_string(),
        duration_hours: hours,
        max_devices,
        note: note.to_string(),
        customer_email,
        order_id,
        plan: plan.to_string(),
        features,
        status: "inactive".into(),
    };
    insert_license(&state.db, &state.vault, new).await
}

pub async fn get_license(pool: &SqlitePool, id: &str) -> Result<AppLicense, AppError> {
    sqlx::query_as::<_, AppLicense>("SELECT * FROM app_licenses WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::from_db(e, "loading license"))?
        .ok_or_else(|| AppError::not_found("License not found."))
}

pub async fn get_license_by_key(
    pool: &SqlitePool,
    app_id: &str,
    key: &str,
) -> Result<AppLicense, AppError> {
    let hash = sha256_hex(normalize_license_key(key));
    sqlx::query_as::<_, AppLicense>(
        "SELECT * FROM app_licenses WHERE app_id = ? AND key_hash = ?",
    )
    .bind(app_id)
    .bind(hash)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::from_db(e, "loading license"))?
    .ok_or_else(|| AppError::not_found("License key not found."))
}

pub fn reveal_license_key(vault: &Vault, license: &AppLicense) -> Result<String, AppError> {
    vault
        .decrypt(&license.key_enc)
        .map_err(|e| AppError::internal(e.context("decrypting license key")))
}

pub async fn app_by_id(pool: &SqlitePool, app_id: &str) -> Result<Application, AppError> {
    sqlx::query_as::<_, Application>("SELECT * FROM applications WHERE id = ?")
        .bind(app_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::from_db(e, "loading application"))?
        .ok_or_else(|| AppError::not_found("Application not found."))
}

pub async fn verify_app_secret(app: &Application, provided: &str) -> Result<(), AppError> {
    let hash = sha256_hex(provided.trim());
    if !constant_time_eq(hash.as_bytes(), app.app_secret_hash.as_bytes()) {
        return Err(AppError::unauthorized("Invalid application secret."));
    }
    if app.status != "active" {
        return Err(AppError::forbidden("This application is paused."));
    }
    Ok(())
}

/// Ensures the license is currently usable. Returns the effective expiry.
pub async fn validate_license(
    pool: &SqlitePool,
    license: &AppLicense,
) -> Result<DateTime<Utc>, AppError> {
    let now = Utc::now();
    if license.status == "banned" || license.status == "revoked" {
        return Err(AppError::forbidden("This license has been revoked."));
    }
    if license.status == "paused" {
        return Err(AppError::forbidden("This license is paused."));
    }
    if license.status == "expired" {
        return Err(AppError::forbidden("This license has expired."));
    }
    let expires = license
        .expires_at
        .as_ref()
        .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
        .map(|d| d.with_timezone(&Utc));
    if let Some(expires_at) = expires {
        if expires_at <= now {
            sqlx::query("UPDATE app_licenses SET status = 'expired', updated_at = ? WHERE id = ? AND status IN ('active','inactive')")
                .bind(db::now())
                .bind(&license.id)
                .execute(pool)
                .await
                .map_err(|e| AppError::from_db(e, "expiring license"))?;
            return Err(AppError::forbidden("This license has expired."));
        }
    }
    Ok(expires.unwrap_or_else(|| now + chrono::Duration::days(365 * 50)))
}

pub async fn register_device(
    state: &AppState,
    app: &Application,
    license: &AppLicense,
    hwid: &str,
    ip_hash: Option<&str>,
) -> Result<AppDevice, AppError> {
    let trimmed = hwid.trim();
    if trimmed.is_empty() {
        if app.force_hwid {
            return Err(AppError::validation("A hardware ID is required."));
        }
    } else if trimmed.len() < app.min_hwid_len.max(1) as usize {
        return Err(AppError::validation(format!(
            "Hardware ID must be at least {} characters.",
            app.min_hwid_len.max(1)
        )));
    }
    let effective = if trimmed.is_empty() { "unbound" } else { trimmed };
    let hwid_hash = hash_device(effective, &state.hwid_pepper);
    let now = db::now();

    if let Some(device) = sqlx::query_as::<_, AppDevice>(
        "SELECT * FROM app_devices WHERE license_id = ? AND hwid_hash = ?",
    )
    .bind(&license.id)
    .bind(&hwid_hash)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading device"))?
    {
        sqlx::query("UPDATE app_devices SET last_seen = ?, last_ip_hash = ? WHERE id = ?")
            .bind(&now)
            .bind(ip_hash)
            .bind(&device.id)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "updating device"))?;
        return Ok(device);
    }

    if app.hwid_lock {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM app_devices WHERE license_id = ?")
            .bind(&license.id)
            .fetch_one(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "counting devices"))?;
        if count >= license.max_devices {
            return Err(AppError::BadRequest {
                code: "device_limit_reached",
                message: format!(
                    "Device limit reached ({}). Reset the HWID from the customer area or the dashboard.",
                    license.max_devices
                ),
            });
        }
    }

    let device_id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO app_devices (id, license_id, hwid_hash, hwid_masked, first_seen, last_seen, last_ip_hash)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&device_id)
    .bind(&license.id)
    .bind(&hwid_hash)
    .bind(mask_device(&hwid_hash))
    .bind(&now)
    .bind(&now)
    .bind(ip_hash)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "registering device"))?;

    sqlx::query_as::<_, AppDevice>("SELECT * FROM app_devices WHERE id = ?")
        .bind(device_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading device"))
}

pub struct ActivatedLicense {
    pub license: AppLicense,
    pub device: AppDevice,
    pub session: AppSession,
    pub session_token: String,
    pub expires_at: Option<DateTime<Utc>>,
}

pub async fn activate(
    state: &AppState,
    app: &Application,
    license: AppLicense,
    hwid: &str,
    app_version: Option<&str>,
    ip_hash: Option<&str>,
) -> Result<ActivatedLicense, AppError> {
    if license.status == "banned" || license.status == "revoked" {
        return Err(AppError::forbidden("This license has been revoked."));
    }
    if license.status == "paused" {
        return Err(AppError::forbidden("This license is paused."));
    }
    if license.status == "expired" {
        return Err(AppError::forbidden("This license has expired."));
    }
    validate_license(&state.db, &license).await?;

    // Bind the device before starting the clock: a refused activation must not
    // consume a day of the customer's license.
    let device = register_device(state, app, &license, hwid, ip_hash).await?;

    // First activation starts the clock.
    if license.activated_at.is_none() {
        let now = Utc::now();
        let expires_at = license
            .duration_hours
            .map(|hours| now + chrono::Duration::hours(hours));
        sqlx::query(
            "UPDATE app_licenses SET status = 'active', activated_at = ?, expires_at = ?, updated_at = ?
             WHERE id = ? AND activated_at IS NULL",
        )
        .bind(now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .bind(expires_at.map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)))
        .bind(db::now())
        .bind(&license.id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "activating license"))?;
    } else if license.status == "inactive" {
        sqlx::query("UPDATE app_licenses SET status = 'active', updated_at = ? WHERE id = ?")
            .bind(db::now())
            .bind(&license.id)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "activating license"))?;
    }

    // A maximum of 5 concurrent sessions per license; old ones are revoked.
    let sessions: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM app_sessions WHERE license_id = ? AND revoked_at IS NULL ORDER BY last_seen_at ASC",
    )
    .bind(&license.id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading sessions"))?;
    if sessions.len() >= 5 {
        for id in sessions.iter().take(sessions.len() - 4) {
            sqlx::query("UPDATE app_sessions SET revoked_at = ? WHERE id = ?")
                .bind(db::now())
                .bind(id)
                .execute(&state.db)
                .await
                .ok();
        }
    }

    let token = format!("cws_{}", base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        random_bytes(32),
    ));
    let session_id = uuid::Uuid::new_v4().to_string();
    let now = db::now();
    let session_expires = db::now_plus_hours(24);
    sqlx::query(
        "INSERT INTO app_sessions (id, license_id, device_id, token_hash, app_version, created_at, last_seen_at, expires_at, ip_hash)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&session_id)
    .bind(&license.id)
    .bind(&device.id)
    .bind(sha256_hex(&token))
    .bind(app_version)
    .bind(&now)
    .bind(&now)
    .bind(&session_expires)
    .bind(ip_hash)
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating license session"))?;

    let license = get_license(&state.db, &license.id).await?;
    let final_expiry = license
        .expires_at
        .as_ref()
        .and_then(|v| DateTime::parse_from_rfc3339(v).ok())
        .map(|d| d.with_timezone(&Utc));
    let session = sqlx::query_as::<_, AppSession>("SELECT * FROM app_sessions WHERE id = ?")
        .bind(&session_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading license session"))?;

    Ok(ActivatedLicense {
        license,
        device,
        session,
        session_token: token,
        expires_at: final_expiry,
    })
}

pub async fn build_certificate(
    state: &AppState,
    app: &Application,
    license: &AppLicense,
    device: Option<&AppDevice>,
    session_id: Option<&str>,
) -> Result<cloudware_core::SignedLicense, AppError> {
    let now = Utc::now();
    let cert = LicenseCertificate {
        v: cloudware_core::CERTIFICATE_VERSION,
        kid: state.signer.key_id.clone(),
        license_id: license.id.clone(),
        app_id: app.id.clone(),
        app_name: app.name.clone(),
        key_masked: license.key_masked.clone(),
        status: license.status.clone(),
        plan: license.plan.clone(),
        features: parse_features(&license.features),
        hwid: device.map(|d| d.hwid_masked.clone()),
        session_id: session_id.map(ToOwned::to_owned),
        issued_at: now,
        expires_at: license
            .expires_at
            .as_ref()
            .and_then(|v| DateTime::parse_from_rfc3339(v).ok())
            .map(|d| d.with_timezone(&Utc)),
        nonce: hex::encode(random_bytes(12)),
    };
    state.signer.sign(&cert).map_err(AppError::internal)
}

pub async fn revoke_sessions(pool: &SqlitePool, license_id: &str) {
    sqlx::query(
        "UPDATE app_sessions SET revoked_at = ? WHERE license_id = ? AND revoked_at IS NULL",
    )
    .bind(db::now())
    .bind(license_id)
    .execute(pool)
    .await
    .ok();
}

pub async fn reset_hwid(
    pool: &SqlitePool,
    license_id: &str,
    new_hwid_masked: Option<String>,
    actor: &str,
) -> Result<u64, AppError> {
    let deleted = sqlx::query("DELETE FROM app_devices WHERE license_id = ?")
        .bind(license_id)
        .execute(pool)
        .await
        .map_err(|e| AppError::from_db(e, "resetting devices"))?
        .rows_affected();
    revoke_sessions(pool, license_id).await;
    sqlx::query(
        "INSERT INTO app_hwid_resets (id, license_id, old_hwid_masked, new_hwid_masked, actor, status, created_at)
         VALUES (?, ?, NULL, ?, ?, 'approved', ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(license_id)
    .bind(new_hwid_masked)
    .bind(actor)
    .bind(db::now())
    .execute(pool)
    .await
    .map_err(|e| AppError::from_db(e, "recording HWID reset"))?;
    Ok(deleted)
}

pub fn license_status_label(status: &str) -> &str {
    status
}
