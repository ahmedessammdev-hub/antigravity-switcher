use std::io::{Read, Write};

use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::Sha256;

use crate::types::{parse_jwt_claims, AccountsStore, AuthData, AuthMode, OAuthPayload, StoredAccount};
use crate::auth::keyring::parse_oauth_payload_str;
use crate::auth::switcher::pick_palette_color;
use chrono::Utc;

const ENCRYPTED_MAGIC: &[u8; 6] = b"AGYSW1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const PBKDF2_ITERS: u32 = 600_000;
const SLIM_PREFIX: &str = "agysw-slim-v1:";

pub fn export_encrypted_bytes(store: &AccountsStore, password: &str) -> Result<Vec<u8>> {
    if password.trim().len() < 4 {
        bail!("Backup password must be at least 4 characters.");
    }
    let json = serde_json::to_vec(store)?;
    let compressed = gzip_compress(&json)?;

    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rng().fill_bytes(&mut salt);
    rand::rng().fill_bytes(&mut nonce_bytes);

    let mut key_bytes = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, PBKDF2_ITERS, &mut key_bytes);

    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key_bytes));
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, compressed.as_ref())
        .map_err(|_| anyhow::anyhow!("Failed to encrypt backup payload"))?;

    let mut out = Vec::with_capacity(ENCRYPTED_MAGIC.len() + SALT_LEN + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(ENCRYPTED_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn import_encrypted_bytes(bytes: &[u8], password: &str) -> Result<AccountsStore> {
    let header_len = ENCRYPTED_MAGIC.len() + SALT_LEN + NONCE_LEN;
    if bytes.len() <= header_len || &bytes[..ENCRYPTED_MAGIC.len()] != ENCRYPTED_MAGIC {
        bail!("Invalid Antigravity Switcher encrypted backup file.");
    }
    let salt_start = ENCRYPTED_MAGIC.len();
    let nonce_start = salt_start + SALT_LEN;
    let data_start = nonce_start + NONCE_LEN;

    let salt = &bytes[salt_start..nonce_start];
    let nonce_bytes = &bytes[nonce_start..data_start];
    let ciphertext = &bytes[data_start..];

    let mut key_bytes = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, PBKDF2_ITERS, &mut key_bytes);

    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key_bytes));
    let nonce = Nonce::from_slice(nonce_bytes);
    let compressed = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| anyhow::anyhow!("Wrong backup password or corrupted backup file."))?;

    let json = gzip_decompress(&compressed)?;
    serde_json::from_slice::<AccountsStore>(&json)
        .context("Failed to deserialize decrypted accounts backup")
}

pub fn export_slim_string(store: &AccountsStore) -> Result<String> {
    let json = serde_json::to_vec(store)?;
    let compressed = gzip_compress(&json)?;
    Ok(format!("{SLIM_PREFIX}{}", URL_SAFE_NO_PAD.encode(compressed)))
}

pub fn import_slim_string(text: &str) -> Result<AccountsStore> {
    let trimmed = text.trim();
    let encoded = trimmed
        .strip_prefix(SLIM_PREFIX)
        .context("Invalid slim backup string (missing agysw-slim-v1: prefix)")?;
    let compressed = URL_SAFE_NO_PAD
        .decode(encoded.trim())
        .context("Invalid base64url in slim backup string")?;
    let json = gzip_decompress(&compressed)?;
    serde_json::from_slice::<AccountsStore>(&json).context("Invalid JSON in slim backup")
}

/// Merges imported accounts into the current store without clobbering existing active state.
/// Returns number of added/updated accounts.
pub fn merge_stores(target: &mut AccountsStore, incoming: AccountsStore) -> (usize, usize) {
    let mut added = 0usize;
    let mut updated = 0usize;
    for mut acc in incoming.accounts {
        let existing_idx = target.accounts.iter().position(|existing| {
            existing.id == acc.id
                || (existing.email.is_some()
                    && existing
                        .email
                        .as_deref()
                        .zip(acc.email.as_deref())
                        .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
                    && existing.auth_mode == acc.auth_mode)
        });
        if let Some(idx) = existing_idx {
            let existing = &mut target.accounts[idx];
            existing.auth_data = acc.auth_data;
            if existing.plan_label.is_none() {
                existing.plan_label = acc.plan_label;
            }
            if existing.notes.is_empty() && !acc.notes.is_empty() {
                existing.notes = acc.notes;
            }
            existing.last_synced_at = Some(Utc::now());
            updated += 1;
        } else {
            let next_order = target.accounts.iter().map(|a| a.order).max().unwrap_or(-1) + 1;
            acc.order = next_order;
            target.accounts.push(acc);
            added += 1;
        }
    }
    (added, updated)
}

pub fn account_from_oauth_json(
    raw_json: &str,
    custom_name: Option<String>,
    plan_label: Option<String>,
    index_hint: usize,
) -> Result<StoredAccount> {
    let payload: OAuthPayload = parse_oauth_payload_str(raw_json)?;
    let claims = payload
        .id_token
        .as_deref()
        .map(parse_jwt_claims)
        .unwrap_or_default();
    let name = custom_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| claims.name.clone())
        .or_else(|| claims.email.clone())
        .unwrap_or_else(|| format!("Imported Account {}", index_hint + 1));

    Ok(StoredAccount {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        email: claims.email,
        display_name: claims.name,
        avatar_url: claims.picture,
        auth_mode: AuthMode::GoogleOAuth,
        plan_label: plan_label
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| Some("Google".to_string())),
        tags: vec!["imported".to_string()],
        notes: String::new(),
        color: pick_palette_color(index_hint),
        pinned: false,
        order: index_hint as i64,
        auth_data: AuthData::GoogleOAuth {
            access_token: payload.token.access_token,
            refresh_token: payload.token.refresh_token,
            token_type: payload.token.token_type,
            expiry: payload.token.expiry,
            id_token: payload.id_token,
            auth_method: payload.auth_method,
        },
        cached_quota: None,
        created_at: Utc::now(),
        last_used_at: None,
        last_synced_at: Some(Utc::now()),
        switch_count: 0,
    })
}

fn gzip_compress(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

fn gzip_decompress(data: &[u8]) -> Result<Vec<u8>> {
    let mut decoder = GzDecoder::new(data);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_and_slim_backup_roundtrip() {
        let mut store = AccountsStore::default();
        store.accounts.push(StoredAccount {
            id: "acc-1".into(),
            name: "Main".into(),
            email: Some("main@example.com".into()),
            display_name: None,
            avatar_url: None,
            auth_mode: AuthMode::GeminiApiKey,
            plan_label: Some("API".into()),
            tags: vec!["dev".into()],
            notes: "test".into(),
            color: "#4f46e5".into(),
            pinned: true,
            order: 0,
            auth_data: AuthData::GeminiApiKey {
                api_key: "AIzaTest123456789".into(),
            },
            cached_quota: None,
            created_at: Utc::now(),
            last_used_at: None,
            last_synced_at: None,
            switch_count: 2,
        });

        let enc = export_encrypted_bytes(&store, "secret-pass").unwrap();
        assert!(import_encrypted_bytes(&enc, "wrong-pass").is_err());
        let dec = import_encrypted_bytes(&enc, "secret-pass").unwrap();
        assert_eq!(dec.accounts.len(), 1);
        assert_eq!(dec.accounts[0].name, "Main");

        let slim = export_slim_string(&store).unwrap();
        assert!(slim.starts_with(SLIM_PREFIX));
        let parsed = import_slim_string(&slim).unwrap();
        assert_eq!(parsed.accounts[0].id, "acc-1");
    }
}
