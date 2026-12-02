use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use locci_secrets_core::error::{Result, SecretsError};

// ── Key derivation ────────────────────────────────────────────────────────────
//
// HKDF-SHA256 stretches the master key into a 32-byte AES key.
// This is cryptographically sound — the master key can be any length/entropy
// and HKDF always produces a uniform key regardless.
//
// The `info` label ("locci-secrets-v1") domain-separates this key from any
// other keys derived from the same master in the future.

fn derive_key(master_key: &str) -> [u8; 32] {
    use hkdf::Hkdf;
    use sha2::Sha256;

    let hk = Hkdf::<Sha256>::new(
        None,                        // no salt — master key provides the entropy
        master_key.as_bytes(),
    );
    let mut key = [0u8; 32];
    hk.expand(b"locci-secrets-v1", &mut key)
        .expect("HKDF expand failed — output length is valid");
    key
}

// ── Encrypt / Decrypt ─────────────────────────────────────────────────────────

pub fn encrypt(plaintext: &str, master_key: &str) -> Result<String> {
    let raw_key    = derive_key(master_key);
    let key        = Key::<Aes256Gcm>::from_slice(&raw_key);
    let cipher     = Aes256Gcm::new(key);
    let nonce      = Aes256Gcm::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_bytes())
        .map_err(|e| SecretsError::Encryption(e.to_string()))?;

    // Storage format: base64(12-byte nonce || ciphertext)
    let mut combined = nonce.to_vec();
    combined.extend_from_slice(&ciphertext);
    Ok(B64.encode(combined))
}

pub fn decrypt(encoded: &str, master_key: &str) -> Result<String> {
    let raw_key  = derive_key(master_key);
    let key      = Key::<Aes256Gcm>::from_slice(&raw_key);
    let cipher   = Aes256Gcm::new(key);

    let combined = B64.decode(encoded)
        .map_err(|e| SecretsError::Decryption(e.to_string()))?;

    if combined.len() < 12 {
        return Err(SecretsError::Decryption("ciphertext too short".into()));
    }

    let (nonce_bytes, ciphertext) = combined.split_at(12);
    let nonce     = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| SecretsError::Decryption(e.to_string()))?;

    String::from_utf8(plaintext)
        .map_err(|e| SecretsError::Decryption(e.to_string()))
}

// ── Token helpers ─────────────────────────────────────────────────────────────

pub fn hash_token(raw: &str) -> Result<String> {
    use argon2::{password_hash::{PasswordHasher, SaltString}, Argon2};
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(raw.as_bytes(), &salt)
        .map_err(|e| SecretsError::Encryption(e.to_string()))?;
    Ok(hash.to_string())
}

pub fn verify_token(raw: &str, hash: &str) -> bool {
    use argon2::{password_hash::{PasswordHash, PasswordVerifier}, Argon2};
    let parsed = match PasswordHash::new(hash) {
        Ok(h)  => h,
        Err(_) => return false,
    };
    Argon2::default().verify_password(raw.as_bytes(), &parsed).is_ok()
}

/// Generate a token: lsk_<8-char lookup_key><32-char secret>
/// Returns (raw_token, lookup_key)
pub fn generate_token() -> (String, String) {
    use rand::RngCore;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    let mut lookup_bytes = [0u8; 6];   // → 8 base64url chars
    let mut secret_bytes = [0u8; 24];  // → 32 base64url chars
    rand::thread_rng().fill_bytes(&mut lookup_bytes);
    rand::thread_rng().fill_bytes(&mut secret_bytes);

    let lookup_key = URL_SAFE_NO_PAD.encode(lookup_bytes);
    let secret     = URL_SAFE_NO_PAD.encode(secret_bytes);
    let raw        = format!("lsk_{}{}", lookup_key, secret);

    (raw, lookup_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Issue #1: create hashes the full raw token, and auth verifies the full bearer string.
    #[test]
    fn full_token_roundtrips_through_hash_and_verify() {
        let (raw, lookup_key) = generate_token();
        assert_eq!(&raw[4..12], lookup_key);
        let hash = hash_token(&raw).unwrap();
        assert!(verify_token(&raw, &hash));
        assert!(!verify_token(&raw[12..], &hash), "secret part alone must not verify");
    }
}
