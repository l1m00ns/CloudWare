use aes_gcm::aead::{Aead, KeyInit, OsRng as AeadOsRng};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use cloudware_core::{sign_certificate, LicenseCertificate, SignedLicense};
use ed25519_dalek::{SigningKey, VerifyingKey};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use subtle::ConstantTimeEq;

use crate::db;

type HmacSha256 = Hmac<Sha256>;

pub fn sha256_hex(input: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(input.as_ref()))
}

pub fn hmac_sha256_hex(secret: &[u8], payload: &[u8]) -> String {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(payload);
    hex::encode(mac.finalize().into_bytes())
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.ct_eq(b).into()
}

pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    buf
}

pub fn random_token(prefix: &str, n: usize) -> String {
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(random_bytes(n)))
}

/// Human-friendly license keys: 5 groups of 5 characters from an unambiguous
/// alphabet (no 0/O, 1/I/L). 25 chars ≈ 124 bits of entropy.
pub fn generate_license_key() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut out = String::with_capacity(28);
    let bytes = random_bytes(25);
    for (i, byte) in bytes.iter().enumerate() {
        if i > 0 && i % 5 == 0 {
            out.push('-');
        }
        out.push(ALPHABET[*byte as usize % ALPHABET.len()] as char);
    }
    out
}

pub fn mask_key(key: &str) -> String {
    let flat: String = key.chars().filter(|c| *c != '-').collect();
    if flat.len() <= 8 {
        return "••••".into();
    }
    format!("{}-••••-{}", &flat[..4], &flat[flat.len() - 4..])
}

pub fn normalize_license_key(key: &str) -> String {
    key.trim().to_ascii_uppercase()
}

pub fn token_eq_hash(raw: &str, stored_hash: &str) -> bool {
    sha256_hex(raw).as_bytes().ct_eq(stored_hash.as_bytes()).into()
}

/// Derives domain-separated keys from the 32-byte master key.
fn derive(master: &[u8; 32], info: &[u8]) -> [u8; 32] {
    let hk = Hkdf::<Sha256>::new(Some(b"cloudware/v1"), master);
    let mut out = [0u8; 32];
    hk.expand(info, &mut out).expect("32 bytes is a valid HKDF length");
    out
}

/// AES-256-GCM envelope. Stored format: `v1.<base64url(nonce || ciphertext)>`.
pub struct Vault {
    cipher: Aes256Gcm,
}

impl Vault {
    pub fn new(master: &[u8; 32]) -> Self {
        let key = derive(master, b"vault");
        Self {
            cipher: Aes256Gcm::new_from_slice(&key).expect("32-byte key"),
        }
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<String> {
        let mut nonce_bytes = [0u8; 12];
        AeadOsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = self
            .cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|_| anyhow!("encryption failed"))?;
        let mut blob = Vec::with_capacity(12 + ciphertext.len());
        blob.extend_from_slice(&nonce_bytes);
        blob.extend_from_slice(&ciphertext);
        Ok(format!("v1.{}", URL_SAFE_NO_PAD.encode(blob)))
    }

    pub fn decrypt(&self, envelope: &str) -> Result<String> {
        let b64 = envelope
            .strip_prefix("v1.")
            .ok_or_else(|| anyhow!("unsupported secret envelope version"))?;
        let blob = URL_SAFE_NO_PAD
            .decode(b64)
            .context("secret envelope is not valid base64")?;
        if blob.len() < 13 {
            return Err(anyhow!("secret envelope is truncated"));
        }
        let (nonce_bytes, ciphertext) = blob.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = self
            .cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| anyhow!("decryption failed (wrong master key or tampered data)"))?;
        String::from_utf8(plaintext).context("secret is not UTF-8")
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredSigningKey {
    key_id: String,
    secret_b64: String,
}

/// Ed25519 license signer. The private key is generated at first boot and stored
/// wrapped by the vault. Rotation is possible by writing a new settings row and
/// exposing all public keys; clients select by `kid`.
pub struct LicenseSigner {
    pub key_id: String,
    signing_key: SigningKey,
    pub public_key_b64: String,
}

impl LicenseSigner {
    pub async fn load_or_create(pool: &SqlitePool, vault: &Vault) -> Result<Self> {
        if let Some(envelope) = db::get_setting(pool, "license_signing_key").await? {
            let raw = vault.decrypt(&envelope)?;
            let stored: StoredSigningKey = serde_json::from_str(&raw)?;
            let secret = URL_SAFE_NO_PAD
                .decode(&stored.secret_b64)
                .context("stored signing key is invalid")?;
            let secret: [u8; 32] = secret
                .try_into()
                .map_err(|_| anyhow!("stored signing key must be 32 bytes"))?;
            let signing_key = SigningKey::from_bytes(&secret);
            let public_key_b64 = URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_bytes());
            return Ok(Self {
                key_id: stored.key_id,
                signing_key,
                public_key_b64,
            });
        }

        let mut secret = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut secret);
        let signing_key = SigningKey::from_bytes(&secret);
        let key_id = format!("cw-{}", &sha256_hex(signing_key.verifying_key().to_bytes())[..16]);
        let stored = StoredSigningKey {
            key_id: key_id.clone(),
            secret_b64: URL_SAFE_NO_PAD.encode(secret),
        };
        let envelope = vault.encrypt(&serde_json::to_string(&stored)?)?;
        db::set_setting(pool, "license_signing_key", &envelope).await?;
        tracing::info!(kid = %key_id, "generated CloudWare license signing key");
        let public_key_b64 = URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_bytes());
        Ok(Self {
            key_id,
            signing_key,
            public_key_b64,
        })
    }

    pub fn sign(&self, cert: &LicenseCertificate) -> Result<SignedLicense> {
        sign_certificate(&self.signing_key, self.key_id.clone(), cert)
            .map_err(|e| anyhow!("signing license: {e}"))
    }

    pub fn verifying_key(&self) -> Result<VerifyingKey> {
        Ok(self.signing_key.verifying_key())
    }
}

/// HMAC pepper used to derive non-reversible identifiers for IPs and HWIDs.
pub fn privacy_pepper(master: &[u8; 32]) -> [u8; 32] {
    derive(master, b"privacy-pepper")
}

pub fn hash_device(value: &str, pepper: &[u8; 32]) -> String {
    hmac_sha256_hex(pepper, value.trim().as_bytes())
}

pub fn mask_device(hash: &str) -> String {
    if hash.len() >= 12 {
        format!("…{}", &hash[hash.len() - 12..])
    } else {
        "…".into()
    }
}

pub struct ApiKeyPair {
    pub token: String,
    pub prefix: String,
    pub secret_hash: String,
}

pub fn generate_api_key() -> ApiKeyPair {
    let prefix = hex::encode(random_bytes(6));
    let secret = URL_SAFE_NO_PAD.encode(random_bytes(32));
    ApiKeyPair {
        token: format!("cw_{prefix}_{secret}"),
        secret_hash: sha256_hex(&secret),
        prefix,
    }
}

pub fn parse_api_key(token: &str) -> Option<(&str, &str)> {
    let rest = token.strip_prefix("cw_")?;
    let (prefix, secret) = rest.split_once('_')?;
    if prefix.is_empty() || secret.len() < 20 {
        return None;
    }
    Some((prefix, secret))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrip_and_tamper() {
        let master = [7u8; 32];
        let vault = Vault::new(&master);
        let sealed = vault.encrypt("sk_live_secret").unwrap();
        assert!(!sealed.contains("sk_live_secret"));
        assert_eq!(vault.decrypt(&sealed).unwrap(), "sk_live_secret");
        let mut tampered = sealed.clone();
        tampered.push('A');
        assert!(vault.decrypt(&tampered).is_err());
    }

    #[test]
    fn license_keys_are_unique_and_formatted() {
        let a = generate_license_key();
        let b = generate_license_key();
        assert_ne!(a, b);
        assert_eq!(a.len(), 29);
        assert_eq!(a.matches('-').count(), 4);
    }

    #[test]
    fn api_key_parse_roundtrip() {
        let pair = generate_api_key();
        let (prefix, secret) = parse_api_key(&pair.token).unwrap();
        assert_eq!(prefix, pair.prefix);
        assert_eq!(sha256_hex(secret), pair.secret_hash);
    }
}
