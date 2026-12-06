//! Cryptographic primitives for password hashing, signed cookies, and invitation tokens.

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use rand::RngCore;
use rand::rngs::OsRng;
use scrypt::Params as ScryptParams;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use unicode_normalization::UnicodeNormalization;

use crate::error::{AppError, AppResult};

type HmacSha256 = Hmac<Sha256>;

/// Result of verifying a plaintext password against a stored hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordVerification {
    pub valid: bool,
    /// True when verified against a legacy Better Auth scrypt hash that should be upgraded.
    pub needs_rehash: bool,
}

/// Generate `byte_len` cryptographically secure random bytes encoded as lowercase hex.
pub fn random_hex(byte_len: usize) -> String {
    let mut buf = vec![0_u8; byte_len];
    OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

/// Compute lowercase SHA-256 hex digest of an input string.
pub fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    hex::encode(digest)
}

/// Hash a password with Argon2id on a blocking worker thread.
pub async fn hash_password(password: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || hash_password_sync(&password))
        .await
        .map_err(|err| AppError::internal(anyhow::anyhow!("password hashing task failed: {err}")))?
}

/// Synchronously hash a password using Argon2id (OWASP default parameters).
pub fn hash_password_sync(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| AppError::internal(anyhow::anyhow!("argon2 hash failed: {err}")))
}

/// Verify a password against Argon2id or legacy Better Auth scrypt (`salt:hex`) on a blocking thread.
pub async fn verify_password(
    password: String,
    stored_hash: String,
) -> AppResult<PasswordVerification> {
    tokio::task::spawn_blocking(move || verify_password_sync(&password, &stored_hash))
        .await
        .map_err(|err| AppError::internal(anyhow::anyhow!("password verify task failed: {err}")))?
}

/// Synchronously verify a password against Argon2id or legacy Better Auth scrypt format.
pub fn verify_password_sync(password: &str, stored_hash: &str) -> AppResult<PasswordVerification> {
    if stored_hash.starts_with("$argon2") {
        let Ok(parsed) = PasswordHash::new(stored_hash) else {
            return Ok(PasswordVerification {
                valid: false,
                needs_rehash: false,
            });
        };
        let valid = Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
        return Ok(PasswordVerification {
            valid,
            needs_rehash: false,
        });
    }

    if let Some((salt_hex, key_hex)) = stored_hash.split_once(':')
        && salt_hex.len() == 32
        && key_hex.len() == 128
        && let Ok(expected_key) = hex::decode(key_hex)
    {
        // Matches @better-auth/utils scrypt config: N=16384 (log_n=14), r=16, p=1, dkLen=64.
        let params = ScryptParams::new(14, 16, 1, 64)
            .map_err(|err| AppError::internal(anyhow::anyhow!("invalid scrypt params: {err}")))?;
        let normalized: String = password.nfkc().collect();
        let mut derived = [0_u8; 64];
        scrypt::scrypt(
            normalized.as_bytes(),
            salt_hex.as_bytes(),
            &params,
            &mut derived,
        )
        .map_err(|err| AppError::internal(anyhow::anyhow!("scrypt verify failed: {err}")))?;
        let valid = bool::from(derived.ct_eq(&expected_key));
        return Ok(PasswordVerification {
            valid,
            needs_rehash: valid,
        });
    }

    Ok(PasswordVerification {
        valid: false,
        needs_rehash: false,
    })
}

/// Sign an opaque session token with HMAC-SHA256 for storage in a browser cookie.
pub fn sign_session_cookie(token: &str, secret: &str) -> AppResult<String> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|err| AppError::internal(anyhow::anyhow!("hmac init failed: {err}")))?;
    mac.update(token.as_bytes());
    let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{token}.{sig}"))
}

/// Verify an HMAC-signed cookie value and return the embedded raw token.
pub fn verify_session_cookie<'a>(cookie_value: &'a str, secret: &str) -> Option<&'a str> {
    let (token, sig_b64) = cookie_value.split_once('.')?;
    if token.is_empty() || sig_b64.is_empty() {
        return None;
    }
    let sig_bytes = URL_SAFE_NO_PAD.decode(sig_b64).ok()?;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(token.as_bytes());
    mac.verify_slice(&sig_bytes).ok()?;
    Some(token)
}
