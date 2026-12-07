use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::Utc;

use crate::auth::dpapi;
use crate::types::{
    parse_jwt_claims, AccountsStore, AlertState, AppSettings, AuthData, OAuthPayload,
    QuotaSnapshot, SwitchHistoryEntry,
};

const MAX_HISTORY_ENTRIES: usize = 200;
const MAX_QUOTA_SNAPSHOTS: usize = 600;

pub fn get_home_dir() -> Result<PathBuf> {
    if let Ok(home) = std::env::var("ANTIGRAVITY_SWITCHER_HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    dirs::home_dir().context("Could not determine user home directory")
}

pub fn get_data_dir() -> Result<PathBuf> {
    if let Ok(custom) = std::env::var("ANTIGRAVITY_SWITCHER_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed).join(".antigravity-switcher"));
        }
    }
    Ok(dirs::home_dir()
        .context("Could not determine user home directory")?
        .join(".antigravity-switcher"))
}

pub fn get_accounts_file() -> Result<PathBuf> {
    Ok(get_data_dir()?.join("accounts.json"))
}

pub fn get_settings_file() -> Result<PathBuf> {
    Ok(get_data_dir()?.join("settings.json"))
}

pub fn get_history_file() -> Result<PathBuf> {
    Ok(get_data_dir()?.join("switch_history.json"))
}

pub fn get_quota_history_file() -> Result<PathBuf> {
    Ok(get_data_dir()?.join("quota_history.json"))
}

pub fn get_alert_state_file() -> Result<PathBuf> {
    Ok(get_data_dir()?.join("alert_state.json"))
}

pub fn ensure_regular_or_missing(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                bail!(
                    "Refusing to operate on non-regular file or symlink: {}",
                    path.display()
                );
            }
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).with_context(|| format!("Failed to inspect {}", path.display())),
    }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    ensure_regular_or_missing(path)?;
    let parent = path
        .parent()
        .context("Target path has no parent directory")?;
    fs::create_dir_all(parent)
        .with_context(|| format!("Failed to create directory {}", parent.display()))?;

    let tmp_name = format!(
        ".{}.tmp-{}-{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file"),
        std::process::id(),
        uuid::Uuid::new_v4()
    );
    let tmp_path = parent.join(tmp_name);
    {
        let mut file = fs::File::create(&tmp_path)
            .with_context(|| format!("Failed to create temp file {}", tmp_path.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }

    if path.exists() {
        let backup_path = parent.join(format!(
            ".{}.bak",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
        ));
        let _ = fs::remove_file(&backup_path);
        if let Err(err) = fs::rename(&tmp_path, path) {
            // Fallback replace on Windows if rename-over-existing returns error
            let _ = fs::rename(path, &backup_path);
            if let Err(err2) = fs::rename(&tmp_path, path) {
                let _ = fs::rename(&backup_path, path);
                let _ = fs::remove_file(&tmp_path);
                return Err(err2).context(format!("Failed to replace {} ({err})", path.display()));
            }
            let _ = fs::remove_file(&backup_path);
        }
    } else {
        fs::rename(&tmp_path, path)
            .with_context(|| format!("Failed to commit {}", path.display()))?;
    }
    Ok(())
}

fn protect_auth_data(auth: &mut AuthData) -> Result<()> {
    match auth {
        AuthData::GoogleOAuth {
            access_token,
            refresh_token,
            id_token,
            ..
        } => {
            *access_token = dpapi::protect_secret(access_token)?;
            *refresh_token = dpapi::protect_secret(refresh_token)?;
            if let Some(id) = id_token.as_mut() {
                *id = dpapi::protect_secret(id)?;
            }
        }
        AuthData::GeminiApiKey { api_key } => {
            *api_key = dpapi::protect_secret(api_key)?;
        }
        AuthData::GcpAdc { adc_json, .. } => {
            if let Some(raw) = adc_json.as_mut() {
                *raw = dpapi::protect_secret(raw)?;
            }
        }
    }
    Ok(())
}

fn unprotect_auth_data(auth: &mut AuthData) -> Result<()> {
    match auth {
        AuthData::GoogleOAuth {
            access_token,
            refresh_token,
            id_token,
            ..
        } => {
            *access_token = dpapi::unprotect_secret(access_token)?;
            *refresh_token = dpapi::unprotect_secret(refresh_token)?;
            if let Some(id) = id_token.as_mut() {
                *id = dpapi::unprotect_secret(id)?;
            }
        }
        AuthData::GeminiApiKey { api_key } => {
            *api_key = dpapi::unprotect_secret(api_key)?;
        }
        AuthData::GcpAdc { adc_json, .. } => {
            if let Some(raw) = adc_json.as_mut() {
                *raw = dpapi::unprotect_secret(raw)?;
            }
        }
    }
    Ok(())
}

pub fn load_accounts_store() -> Result<AccountsStore> {
    load_accounts_store_at(&get_accounts_file()?)
}

pub fn load_accounts_store_at(path: &Path) -> Result<AccountsStore> {
    if !path.exists() {
        return Ok(AccountsStore::default());
    }
    ensure_regular_or_missing(path)?;
    let text = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    if text.trim().is_empty() {
        return Ok(AccountsStore::default());
    }
    let mut store: AccountsStore = serde_json::from_str(&text)
        .with_context(|| format!("Failed to parse accounts JSON at {}", path.display()))?;
    for acc in &mut store.accounts {
        unprotect_auth_data(&mut acc.auth_data)?;
    }
    Ok(store)
}

pub fn save_accounts_store(store: &AccountsStore) -> Result<()> {
    save_accounts_store_at(&get_accounts_file()?, store)
}

pub fn save_accounts_store_at(path: &Path, store: &AccountsStore) -> Result<()> {
    let mut protected = store.clone();
    for acc in &mut protected.accounts {
        protect_auth_data(&mut acc.auth_data)?;
    }
    let json = serde_json::to_string_pretty(&protected)?;
    write_atomic(path, json.as_bytes())
}

pub fn load_settings() -> Result<AppSettings> {
    load_settings_at(&get_settings_file()?)
}

pub fn load_settings_at(path: &Path) -> Result<AppSettings> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    ensure_regular_or_missing(path)?;
    let text = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    if text.trim().is_empty() {
        return Ok(AppSettings::default());
    }
    serde_json::from_str(&text)
        .with_context(|| format!("Failed to parse settings JSON at {}", path.display()))
}

pub fn save_settings(settings: &AppSettings) -> Result<()> {
    save_settings_at(&get_settings_file()?, settings)
}

pub fn save_settings_at(path: &Path, settings: &AppSettings) -> Result<()> {
    let json = serde_json::to_string_pretty(settings)?;
    write_atomic(path, json.as_bytes())
}

pub fn load_history() -> Result<Vec<SwitchHistoryEntry>> {
    load_history_at(&get_history_file()?)
}

pub fn load_history_at(path: &Path) -> Result<Vec<SwitchHistoryEntry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    ensure_regular_or_missing(path)?;
    let text = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&text)
        .with_context(|| format!("Failed to parse history JSON at {}", path.display()))
}

pub fn append_history(entry: SwitchHistoryEntry) -> Result<()> {
    append_history_at(&get_history_file()?, entry)
}

pub fn append_history_at(path: &Path, entry: SwitchHistoryEntry) -> Result<()> {
    let mut entries = load_history_at(path).unwrap_or_default();
    entries.insert(0, entry);
    if entries.len() > MAX_HISTORY_ENTRIES {
        entries.truncate(MAX_HISTORY_ENTRIES);
    }
    let json = serde_json::to_string_pretty(&entries)?;
    write_atomic(path, json.as_bytes())
}

pub fn clear_history() -> Result<()> {
    let path = get_history_file()?;
    write_atomic(&path, b"[]")
}

pub fn update_history_reopened_apps(history_id: &str, reopened: Vec<String>) -> Result<()> {
    let path = get_history_file()?;
    let mut entries = load_history_at(&path).unwrap_or_default();
    if let Some(entry) = entries.iter_mut().find(|e| e.id == history_id) {
        entry.reopened_apps = reopened;
        let json = serde_json::to_string_pretty(&entries)?;
        write_atomic(&path, json.as_bytes())?;
    }
    Ok(())
}

pub fn load_quota_history() -> Result<Vec<QuotaSnapshot>> {
    load_quota_history_at(&get_quota_history_file()?)
}

pub fn load_quota_history_at(path: &Path) -> Result<Vec<QuotaSnapshot>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    ensure_regular_or_missing(path)?;
    let text = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

pub fn append_quota_snapshot(snapshot: QuotaSnapshot) -> Result<()> {
    append_quota_snapshot_at(&get_quota_history_file()?, snapshot)
}

pub fn append_quota_snapshot_at(path: &Path, snapshot: QuotaSnapshot) -> Result<()> {
    let mut list = load_quota_history_at(path).unwrap_or_default();
    // Deduplicate identical consecutive snapshots taken within 2 minutes for the same account
    let is_dup = list
        .iter()
        .rev()
        .find(|s| s.account_id == snapshot.account_id)
        .is_some_and(|prev| {
            (snapshot.timestamp - prev.timestamp).num_seconds() < 120
                && prev.gemini_5h == snapshot.gemini_5h
                && prev.gemini_weekly == snapshot.gemini_weekly
                && prev.claude_5h == snapshot.claude_5h
                && prev.claude_weekly == snapshot.claude_weekly
        });
    if is_dup {
        return Ok(());
    }
    list.push(snapshot);
    if list.len() > MAX_QUOTA_SNAPSHOTS {
        let drop_n = list.len() - MAX_QUOTA_SNAPSHOTS;
        list.drain(0..drop_n);
    }
    let json = serde_json::to_string(&list)?;
    write_atomic(path, json.as_bytes())
}

pub fn load_alert_state() -> Result<AlertState> {
    let path = get_alert_state_file()?;
    if !path.exists() {
        return Ok(AlertState::default());
    }
    ensure_regular_or_missing(&path)?;
    let text = fs::read_to_string(&path).unwrap_or_default();
    if text.trim().is_empty() {
        return Ok(AlertState::default());
    }
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

pub fn save_alert_state(state: &AlertState) -> Result<()> {
    let path = get_alert_state_file()?;
    let json = serde_json::to_string_pretty(state)?;
    write_atomic(&path, json.as_bytes())
}

/// Syncs rotated OAuth tokens from the live session back into the matching stored account
/// so switching away never loses refreshed credentials.
pub fn sync_live_session_into_store(store: &mut AccountsStore, live: &OAuthPayload) -> Option<String> {
    let live_claims = live
        .id_token
        .as_deref()
        .map(parse_jwt_claims)
        .unwrap_or_default();

    let target_idx = if let Some(active_id) = store.active_account_id.as_deref() {
        store.accounts.iter().position(|acc| {
            if acc.id != active_id {
                return false;
            }
            match (&acc.email, &live_claims.email) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                (None, _) | (_, None) => matches!(acc.auth_data, AuthData::GoogleOAuth { .. }),
            }
        })
    } else {
        None
    }
    .or_else(|| {
        let email = live_claims.email.as_deref()?;
        store.accounts.iter().position(|acc| {
            matches!(acc.auth_data, AuthData::GoogleOAuth { .. })
                && acc
                    .email
                    .as_deref()
                    .is_some_and(|e| e.eq_ignore_ascii_case(email))
        })
    });

    let idx = target_idx?;
    let acc = &mut store.accounts[idx];
    if let AuthData::GoogleOAuth {
        access_token,
        refresh_token,
        token_type,
        expiry,
        id_token,
        auth_method,
    } = &mut acc.auth_data
    {
        let changed = *access_token != live.token.access_token
            || (!live.token.refresh_token.is_empty() && *refresh_token != live.token.refresh_token)
            || *expiry != live.token.expiry
            || (live.id_token.is_some() && *id_token != live.id_token);
        if changed {
            *access_token = live.token.access_token.clone();
            if !live.token.refresh_token.is_empty() {
                *refresh_token = live.token.refresh_token.clone();
            }
            *token_type = live.token.token_type.clone();
            *expiry = live.token.expiry.clone();
            if live.id_token.is_some() {
                *id_token = live.id_token.clone();
            }
            *auth_method = live.auth_method.clone();
            acc.last_synced_at = Some(Utc::now());
        }
        if acc.email.is_none() {
            acc.email = live_claims.email;
        }
        if acc.display_name.is_none() {
            acc.display_name = live_claims.name;
        }
        if acc.avatar_url.is_none() {
            acc.avatar_url = live_claims.picture;
        }
        return Some(acc.id.clone());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{AuthMode, OAuthTokenDetails, StoredAccount};
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};

    fn make_jwt(email: &str) -> String {
        let h = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256"}"#);
        let p = URL_SAFE_NO_PAD.encode(format!(r#"{{"email":"{email}","name":"Tester"}}"#));
        format!("{h}.{p}.sig")
    }

    #[test]
    fn sync_updates_rotated_tokens_for_matching_account() {
        let mut store = AccountsStore {
            version: 1,
            active_account_id: Some("a1".into()),
            previous_account_id: None,
            accounts: vec![StoredAccount {
                id: "a1".into(),
                name: "Primary".into(),
                email: Some("me@example.com".into()),
                display_name: None,
                avatar_url: None,
                auth_mode: AuthMode::GoogleOAuth,
                plan_label: None,
                tags: vec![],
                notes: String::new(),
                color: "#4f46e5".into(),
                pinned: false,
                order: 0,
                auth_data: AuthData::GoogleOAuth {
                    access_token: "old-access".into(),
                    refresh_token: "old-refresh".into(),
                    token_type: "Bearer".into(),
                    expiry: "2026-01-01T00:00:00Z".into(),
                    id_token: Some(make_jwt("me@example.com")),
                    auth_method: "consumer".into(),
                },
                cached_quota: None,
                created_at: Utc::now(),
                last_used_at: None,
                last_synced_at: None,
                switch_count: 1,
            }],
        };

        let live = OAuthPayload {
            token: OAuthTokenDetails {
                access_token: "new-access".into(),
                token_type: "Bearer".into(),
                refresh_token: "new-refresh".into(),
                expiry: "2026-12-31T00:00:00Z".into(),
            },
            auth_method: "consumer".into(),
            id_token: Some(make_jwt("me@example.com")),
        };

        let synced_id = sync_live_session_into_store(&mut store, &live);
        assert_eq!(synced_id.as_deref(), Some("a1"));
        match &store.accounts[0].auth_data {
            AuthData::GoogleOAuth {
                access_token,
                refresh_token,
                ..
            } => {
                assert_eq!(access_token, "new-access");
                assert_eq!(refresh_token, "new-refresh");
            }
            _ => panic!("expected OAuth"),
        }
    }

    #[test]
    fn atomic_save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("agysw_test_{}", uuid::Uuid::new_v4()));
        let path = dir.join("accounts.json");
        let store = AccountsStore::default();
        save_accounts_store_at(&path, &store).unwrap();
        let loaded = load_accounts_store_at(&path).unwrap();
        assert_eq!(loaded.version, 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
