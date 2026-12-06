//! CloudWare license certificates.
//!
//! A certificate is a small JSON document signed with Ed25519 by the CloudWare
//! server. Clients can verify it offline with the public key served at
//! `GET /api/v1/public/signing-keys`, without calling home. Revocation is an
//! online property: the short-lived assertion issued by heartbeat is the
//! authoritative check.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

pub const CERTIFICATE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LicenseCertificate {
    /// Certificate format version.
    pub v: u32,
    /// Signing key identifier (`kid`).
    pub kid: String,
    pub license_id: String,
    pub app_id: String,
    pub app_name: String,
    pub key_masked: String,
    pub status: String,
    pub plan: String,
    pub features: Vec<String>,
    pub hwid: Option<String>,
    pub session_id: Option<String>,
    pub issued_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub nonce: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedLicense {
    pub certificate: LicenseCertificate,
    /// Base64url (no padding) Ed25519 signature over the canonical certificate bytes.
    pub signature: String,
}

#[derive(Debug, thiserror::Error)]
pub enum VerifyError {
    #[error("malformed certificate: {0}")]
    Malformed(String),
    #[error("unsupported certificate version {0}")]
    UnsupportedVersion(u32),
    #[error("invalid signature")]
    InvalidSignature,
    #[error("license expired at {0}")]
    Expired(String),
    #[error("license not valid before {0}")]
    NotYetValid(String),
    #[error("key id mismatch: expected {expected}, got {actual}")]
    KeyIdMismatch { expected: String, actual: String },
}

/// Canonical bytes that the server signs. Any change to serialization is a
/// breaking protocol change and must bump `CERTIFICATE_VERSION`.
pub fn canonical_bytes(cert: &LicenseCertificate) -> Result<Vec<u8>, VerifyError> {
    serde_json::to_vec(cert).map_err(|e| VerifyError::Malformed(e.to_string()))
}

pub fn sign_certificate(
    signing_key: &SigningKey,
    kid: impl Into<String>,
    cert: &LicenseCertificate,
) -> Result<SignedLicense, VerifyError> {
    let mut cert = cert.clone();
    cert.kid = kid.into();
    let bytes = canonical_bytes(&cert)?;
    let signature = signing_key.sign(&bytes);
    Ok(SignedLicense {
        certificate: cert,
        signature: URL_SAFE_NO_PAD.encode(signature.to_bytes()),
    })
}

/// Verify signature, version and validity window (but not revocation).
pub fn verify_certificate(
    signed: &SignedLicense,
    public_key_b64: &str,
    expected_kid: Option<&str>,
    now: DateTime<Utc>,
) -> Result<LicenseCertificate, VerifyError> {
    let cert = &signed.certificate;
    if cert.v != CERTIFICATE_VERSION {
        return Err(VerifyError::UnsupportedVersion(cert.v));
    }
    if let Some(expected) = expected_kid {
        if cert.kid != expected {
            return Err(VerifyError::KeyIdMismatch {
                expected: expected.to_string(),
                actual: cert.kid.clone(),
            });
        }
    }
    let key_bytes = URL_SAFE_NO_PAD
        .decode(public_key_b64)
        .map_err(|e| VerifyError::Malformed(format!("public key: {e}")))?;
    let key_bytes: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| VerifyError::Malformed("public key must be 32 bytes".into()))?;
    let verifying_key = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|e| VerifyError::Malformed(format!("public key: {e}")))?;

    let sig_bytes = URL_SAFE_NO_PAD
        .decode(&signed.signature)
        .map_err(|e| VerifyError::Malformed(format!("signature: {e}")))?;
    let sig_bytes: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| VerifyError::Malformed("signature must be 64 bytes".into()))?;
    let signature = Signature::from_bytes(&sig_bytes);
    let bytes = canonical_bytes(cert)?;
    verifying_key
        .verify_strict(&bytes, &signature)
        .map_err(|_| VerifyError::InvalidSignature)?;

    if let Some(expires_at) = cert.expires_at {
        if expires_at <= now {
            return Err(VerifyError::Expired(expires_at.to_rfc3339()));
        }
    }
    if cert.issued_at > now + chrono::Duration::minutes(5) {
        return Err(VerifyError::NotYetValid(cert.issued_at.to_rfc3339()));
    }
    Ok(cert.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;
    use rand::RngCore;

    fn test_key() -> SigningKey {
        let mut secret = [0u8; 32];
        OsRng.fill_bytes(&mut secret);
        SigningKey::from_bytes(&secret)
    }

    fn cert() -> LicenseCertificate {
        LicenseCertificate {
            v: CERTIFICATE_VERSION,
            kid: "test".into(),
            license_id: "lic_1".into(),
            app_id: "app_1".into(),
            app_name: "Demo".into(),
            key_masked: "XXXX-****-ABCD".into(),
            status: "active".into(),
            plan: "pro".into(),
            features: vec!["api".into()],
            hwid: Some("abc".into()),
            session_id: Some("ses_1".into()),
            issued_at: Utc::now(),
            expires_at: Some(Utc::now() + chrono::Duration::days(30)),
            nonce: "n".into(),
        }
    }

    #[test]
    fn sign_and_verify_roundtrip() {
        let sk = test_key();
        let pk = URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes());
        let signed = sign_certificate(&sk, "test", &cert()).unwrap();
        let verified = verify_certificate(&signed, &pk, Some("test"), Utc::now()).unwrap();
        assert_eq!(verified.license_id, "lic_1");
    }

    #[test]
    fn tampering_is_detected() {
        let sk = test_key();
        let pk = URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes());
        let mut signed = sign_certificate(&sk, "test", &cert()).unwrap();
        signed.certificate.plan = "enterprise".into();
        assert!(matches!(
            verify_certificate(&signed, &pk, None, Utc::now()),
            Err(VerifyError::InvalidSignature)
        ));
    }

    #[test]
    fn expiry_is_enforced() {
        let sk = test_key();
        let pk = URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes());
        let mut c = cert();
        c.expires_at = Some(Utc::now() - chrono::Duration::seconds(1));
        let signed = sign_certificate(&sk, "test", &c).unwrap();
        assert!(matches!(
            verify_certificate(&signed, &pk, None, Utc::now()),
            Err(VerifyError::Expired(_))
        ));
    }
}
