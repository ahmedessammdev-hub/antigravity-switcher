pub mod diagnostics;
pub mod process;

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{bail, Context, Result};
use chrono::Utc;
use tauri::{AppHandle, Emitter, Manager};

use crate::auth::analytics;
use crate::auth::backup::{
    account_from_oauth_json, export_encrypted_bytes, export_slim_string, import_encrypted_bytes,
    import_slim_string, merge_stores,
};
use crate::auth::dpapi;
use crate::auth::keyring::WindowsCredentialBackend;
use crate::auth::oauth;
use crate::auth::oauth_server::{self, PendingAccountMeta};
use crate::auth::quota;
use crate::auth::storage::{
    append_history, append_quota_snapshot, clear_history, get_home_dir, load_accounts_store,
    load_alert_state, load_history, load_quota_history, load_settings, save_accounts_store,
    save_alert_state, save_settings, sync_live_session_into_store, update_history_reopened_apps,
};
use crate::auth::switcher::{
    capture_live_account, pick_palette_color, prepare_new_account_signin, read_best_live_oauth,
    switch_account_core,
};
use crate::types::{
    parse_jwt_claims, AccountQuota, AccountSummary, AppSettings, AuthData, AuthMode,
    AutoBackupStatus, CloseProcessesResult, LiveSessionInfo, OAuthLoginInfo, PrepareSigninOutcome,
    ProcessCheckResult, QuotaAnalytics, QuotaSnapshot, StoredAccount, SurfaceDiagnostics,
    SwitchHistoryEntry, SwitchOutcome, SwitchTarget, UpdateInfo, WarmupOutcome, WarmupPoolResult,
};

pub const ACCOUNTS_CHANGED_EVENT: &str = "accounts-changed";
pub const SETTINGS_CHANGED_EVENT: &str = "settings-changed";
pub const TRAY_REFRESH_EVENT: &str = "tray-refresh";

static STORE_LOCK: Mutex<()> = Mutex::new(());

fn default_backend() -> Result<WindowsCredentialBackend> {
    WindowsCredentialBackend::from_env()
}

pub fn op_list_accounts() -> Result<Vec<AccountSummary>> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    let active = store.active_account_id.as_deref();
    let prev = store.previous_account_id.as_deref();
    let mut items: Vec<AccountSummary> = store
        .accounts
        .iter()
        .map(|a| a.to_summary(active, prev))
        .collect();
    items.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(a.order.cmp(&b.order)));
    Ok(items)
}

pub fn op_get_active_account() -> Result<Option<AccountSummary>> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    let active = store.active_account_id.as_deref();
    let prev = store.previous_account_id.as_deref();
    Ok(active.and_then(|id| {
        store
            .accounts
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.to_summary(active, prev))
    }))
}

pub fn op_capture_active_account(
    name: Option<String>,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
) -> Result<AccountSummary> {
    let _g = STORE_LOCK.lock().unwrap();
    let backend = default_backend()?;
    let mut store = load_accounts_store()?;
    let acc = capture_live_account(
        &backend,
        &mut store,
        name,
        plan_label,
        tags.unwrap_or_default(),
        notes.unwrap_or_default(),
        color,
    )?;
    save_accounts_store(&store)?;
    Ok(acc.to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    ))
}

pub fn op_add_api_key_account(
    name: String,
    api_key: String,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
) -> Result<AccountSummary> {
    let _g = STORE_LOCK.lock().unwrap();
    let trimmed_key = api_key.trim();
    if trimmed_key.is_empty() {
        bail!("API Key cannot be empty.");
    }
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        bail!("Account name cannot be empty.");
    }
    let mut store = load_accounts_store()?;
    let max_order = store.accounts.iter().map(|a| a.order).max().unwrap_or(-1);
    let acc = StoredAccount {
        id: uuid::Uuid::new_v4().to_string(),
        name: trimmed_name.to_string(),
        email: None,
        display_name: None,
        avatar_url: None,
        auth_mode: AuthMode::GeminiApiKey,
        plan_label: plan_label
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| Some("API Key".to_string())),
        tags: tags.unwrap_or_default(),
        notes: notes.unwrap_or_default(),
        color: color.unwrap_or_else(|| pick_palette_color(store.accounts.len())),
        pinned: false,
        order: max_order + 1,
        auth_data: AuthData::GeminiApiKey {
            api_key: trimmed_key.to_string(),
        },
        cached_quota: None,
        created_at: Utc::now(),
        last_used_at: None,
        last_synced_at: None,
        switch_count: 0,
    };
    let summary = acc.to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    );
    store.accounts.push(acc);
    save_accounts_store(&store)?;
    Ok(summary)
}

pub fn op_add_gcp_adc_account(
    name: String,
    project_id: String,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
) -> Result<AccountSummary> {
    let _g = STORE_LOCK.lock().unwrap();
    let trimmed_project = project_id.trim();
    if trimmed_project.is_empty() {
        bail!("Google Cloud Project ID cannot be empty.");
    }
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        bail!("Account name cannot be empty.");
    }
    let mut store = load_accounts_store()?;
    let max_order = store.accounts.iter().map(|a| a.order).max().unwrap_or(-1);
    let acc = StoredAccount {
        id: uuid::Uuid::new_v4().to_string(),
        name: trimmed_name.to_string(),
        email: None,
        display_name: None,
        avatar_url: None,
        auth_mode: AuthMode::GcpAdc,
        plan_label: plan_label
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| Some("Vertex / ADC".to_string())),
        tags: tags.unwrap_or_default(),
        notes: notes.unwrap_or_default(),
        color: color.unwrap_or_else(|| pick_palette_color(store.accounts.len())),
        pinned: false,
        order: max_order + 1,
        auth_data: AuthData::GcpAdc {
            project_id: trimmed_project.to_string(),
            adc_json: None,
        },
        cached_quota: None,
        created_at: Utc::now(),
        last_used_at: None,
        last_synced_at: None,
        switch_count: 0,
    };
    let summary = acc.to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    );
    store.accounts.push(acc);
    save_accounts_store(&store)?;
    Ok(summary)
}

pub fn op_import_oauth_token_file(
    file_path: String,
    name: Option<String>,
    plan_label: Option<String>,
) -> Result<AccountSummary> {
    let _g = STORE_LOCK.lock().unwrap();
    let raw = fs::read_to_string(&file_path)
        .with_context(|| format!("Failed to read OAuth token file: {file_path}"))?;
    let mut store = load_accounts_store()?;
    let acc = account_from_oauth_json(&raw, name, plan_label, store.accounts.len())?;
    let mut incoming = crate::types::AccountsStore::default();
    let acc_id = acc.id.clone();
    let acc_email = acc.email.clone();
    incoming.accounts.push(acc);
    merge_stores(&mut store, incoming);
    save_accounts_store(&store)?;
    let found = store
        .accounts
        .iter()
        .find(|a| {
            a.id == acc_id
                || (acc_email.is_some()
                    && a.email
                        .as_deref()
                        .zip(acc_email.as_deref())
                        .is_some_and(|(x, y)| x.eq_ignore_ascii_case(y)))
        })
        .context("Imported account missing after merge")?;
    Ok(found.to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    ))
}

pub fn op_update_account(
    account_id: String,
    name: String,
    plan_label: Option<String>,
    tags: Vec<String>,
    notes: String,
    color: String,
    pinned: bool,
) -> Result<AccountSummary> {
    let _g = STORE_LOCK.lock().unwrap();
    let trimmed = name.trim();
    if trimmed.is_empty() {
        bail!("Account name cannot be empty.");
    }
    let mut store = load_accounts_store()?;
    let acc = store
        .accounts
        .iter_mut()
        .find(|a| a.id == account_id)
        .with_context(|| format!("Account '{account_id}' not found"))?;
    acc.name = trimmed.to_string();
    acc.plan_label = plan_label.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    acc.tags = tags
        .into_iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    acc.notes = notes;
    if !color.trim().is_empty() {
        acc.color = color.trim().to_string();
    }
    acc.pinned = pinned;
    let summary = acc.to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    );
    save_accounts_store(&store)?;
    Ok(summary)
}

pub fn op_rename_account(account_id: String, new_name: String) -> Result<AccountSummary> {
    let _g = STORE_LOCK.lock().unwrap();
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        bail!("Account name cannot be empty.");
    }
    let mut store = load_accounts_store()?;
    let acc = store
        .accounts
        .iter_mut()
        .find(|a| a.id == account_id)
        .with_context(|| format!("Account '{account_id}' not found"))?;
    acc.name = trimmed.to_string();
    let summary = acc.to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    );
    save_accounts_store(&store)?;
    Ok(summary)
}

pub fn op_toggle_pin_account(account_id: String) -> Result<AccountSummary> {
    let _g = STORE_LOCK.lock().unwrap();
    let mut store = load_accounts_store()?;
    let acc = store
        .accounts
        .iter_mut()
        .find(|a| a.id == account_id)
        .with_context(|| format!("Account '{account_id}' not found"))?;
    acc.pinned = !acc.pinned;
    let summary = acc.to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    );
    save_accounts_store(&store)?;
    Ok(summary)
}

pub fn op_delete_account(account_id: String) -> Result<()> {
    let _g = STORE_LOCK.lock().unwrap();
    let mut store = load_accounts_store()?;
    let before = store.accounts.len();
    store.accounts.retain(|a| a.id != account_id);
    if store.accounts.len() == before {
        bail!("Account '{account_id}' not found");
    }
    if store.active_account_id.as_deref() == Some(account_id.as_str()) {
        store.active_account_id = None;
    }
    if store.previous_account_id.as_deref() == Some(account_id.as_str()) {
        store.previous_account_id = None;
    }
    save_accounts_store(&store)?;
    Ok(())
}

pub fn op_reorder_accounts(ordered_ids: Vec<String>) -> Result<()> {
    let _g = STORE_LOCK.lock().unwrap();
    let mut store = load_accounts_store()?;
    for (idx, id) in ordered_ids.iter().enumerate() {
        if let Some(acc) = store.accounts.iter_mut().find(|a| &a.id == id) {
            acc.order = idx as i64;
        }
    }
    save_accounts_store(&store)?;
    Ok(())
}

pub async fn op_switch_account_async(
    account_id: String,
    target: Option<SwitchTarget>,
) -> Result<SwitchOutcome> {
    let mut refresh_warning: Option<String> = None;
    let maybe_auth = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        store
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| a.auth_data.clone())
    };
    if let Some(mut auth_data) = maybe_auth {
        match oauth::ensure_fresh_oauth_data(&mut auth_data, false).await {
            Ok(true) => {
                let _g = STORE_LOCK.lock().unwrap();
                let mut store = load_accounts_store()?;
                if let Some(acc) = store.accounts.iter_mut().find(|a| a.id == account_id) {
                    acc.auth_data = auth_data;
                    acc.last_synced_at = Some(Utc::now());
                    save_accounts_store(&store)?;
                }
            }
            Ok(false) => {}
            Err(err) => {
                refresh_warning = Some(format!(
                    "Token refresh skipped ({err}); switched using saved credentials."
                ));
            }
        }
    }

    let mut outcome = op_switch_account(account_id, target)?;
    if let Some(w) = refresh_warning {
        outcome.warnings.push(w);
    }
    Ok(outcome)
}

pub async fn op_rollback_account_async(target: Option<SwitchTarget>) -> Result<SwitchOutcome> {
    let prev_id = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        store
            .previous_account_id
            .context("No previous account recorded for rollback.")?
    };
    op_switch_account_async(prev_id, target).await
}

pub async fn op_capture_active_account_async(
    name: Option<String>,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
) -> Result<AccountSummary> {
    let mut summary = op_capture_active_account(name, plan_label, tags, notes, color)?;
    if summary.email.is_none() && summary.auth_mode == AuthMode::GoogleOAuth {
        let access_opt = {
            let _g = STORE_LOCK.lock().unwrap();
            let store = load_accounts_store()?;
            store
                .accounts
                .iter()
                .find(|a| a.id == summary.id)
                .and_then(|a| match &a.auth_data {
                    AuthData::GoogleOAuth { access_token, .. } => Some(access_token.clone()),
                    _ => None,
                })
        };
        if let Some(access) = access_opt {
            if let Ok(info) = oauth::fetch_userinfo(&access).await {
                let _g = STORE_LOCK.lock().unwrap();
                let mut store = load_accounts_store()?;
                if let Some(acc) = store.accounts.iter_mut().find(|a| a.id == summary.id) {
                    if acc.email.is_none() {
                        acc.email = info.email.clone();
                    }
                    if acc.display_name.is_none() {
                        acc.display_name = info.best_name();
                    }
                    if acc.avatar_url.is_none() {
                        acc.avatar_url = info.picture.clone();
                    }
                    if acc.name.starts_with("Antigravity ") {
                        if let Some(better) = acc.display_name.clone().or_else(|| acc.email.clone()) {
                            acc.name = better;
                        }
                    }
                    summary = acc.to_summary(
                        store.active_account_id.as_deref(),
                        store.previous_account_id.as_deref(),
                    );
                    save_accounts_store(&store)?;
                }
            }
        }
    }
    if summary.auth_mode == AuthMode::GoogleOAuth {
        if let Ok(updated) = op_fetch_account_quota(summary.id.clone()).await {
            summary = updated;
        }
    }
    Ok(summary)
}

pub async fn op_start_oauth_login(
    name: Option<String>,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
    open_browser: bool,
    reauth_account_id: Option<String>,
    login_hint: Option<String>,
) -> Result<OAuthLoginInfo> {
    let resolved_hint = if login_hint.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        login_hint
    } else if let Some(ref rid) = reauth_account_id {
        let _g = STORE_LOCK.lock().unwrap();
        load_accounts_store()
            .ok()
            .and_then(|s| s.accounts.into_iter().find(|a| a.id == *rid))
            .and_then(|a| a.email)
    } else {
        None
    };

    let meta = PendingAccountMeta {
        name,
        plan_label,
        tags: tags.unwrap_or_default(),
        notes: notes.unwrap_or_default(),
        color,
        reauth_account_id,
        login_hint: resolved_hint,
    };
    oauth_server::start_oauth_flow(meta, open_browser).await
}

pub async fn op_complete_oauth_login() -> Result<AccountSummary> {
    let count_hint = {
        let _g = STORE_LOCK.lock().unwrap();
        load_accounts_store()?.accounts.len()
    };
    let done = oauth_server::complete_oauth_flow(count_hint).await?;
    let completed = done.account;
    let reauth_target_id = done.reauth_account_id;

    let _g = STORE_LOCK.lock().unwrap();
    let mut store = load_accounts_store()?;

    let existing_idx = reauth_target_id
        .as_deref()
        .and_then(|rid| store.accounts.iter().position(|a| a.id == rid))
        .or_else(|| {
            completed.email.as_deref().and_then(|email| {
                store.accounts.iter().position(|a| {
                    matches!(a.auth_data, AuthData::GoogleOAuth { .. })
                        && a.email
                            .as_deref()
                            .is_some_and(|e| e.eq_ignore_ascii_case(email))
                })
            })
        });

    let saved_id = if let Some(idx) = existing_idx {
        let existing = &mut store.accounts[idx];
        existing.auth_data = completed.auth_data;
        if existing.email.is_none() {
            existing.email = completed.email;
        }
        if !completed.name.trim().is_empty()
            && !completed.name.starts_with("Antigravity ")
            && existing.name.starts_with("Antigravity ")
        {
            existing.name = completed.name;
        }
        if existing.display_name.is_none() {
            existing.display_name = completed.display_name;
        }
        if completed.avatar_url.is_some() {
            existing.avatar_url = completed.avatar_url;
        }
        if !completed.tags.is_empty() {
            existing.tags = completed.tags;
        }
        if !completed.notes.trim().is_empty() {
            existing.notes = completed.notes;
        }
        if completed.cached_quota.is_some() {
            existing.cached_quota = completed.cached_quota;
        }
        if let Some(ref tier) = existing
            .cached_quota
            .as_ref()
            .and_then(|q| q.subscription_tier.clone())
        {
            existing.plan_label = Some(tier.clone());
        }
        existing.last_synced_at = Some(Utc::now());
        existing.id.clone()
    } else {
        let max_order = store.accounts.iter().map(|a| a.order).max().unwrap_or(-1);
        let mut acc = completed;
        acc.order = max_order + 1;
        let id = acc.id.clone();
        store.accounts.push(acc);
        id
    };

    save_accounts_store(&store)?;
    if let Some(acc) = store.accounts.iter().find(|a| a.id == saved_id) {
        if let Some(ref q) = acc.cached_quota {
            let _ = append_quota_snapshot(QuotaSnapshot {
                timestamp: q.fetched_at,
                account_id: acc.id.clone(),
                gemini_5h: q.five_hour_remaining_percent,
                gemini_weekly: q.weekly_remaining_percent,
                claude_5h: q.claude_gpt_5h_remaining_percent,
                claude_weekly: q.claude_gpt_weekly_remaining_percent,
            });
        }
    }
    let active = store.active_account_id.as_deref();
    let prev = store.previous_account_id.as_deref();
    store
        .accounts
        .iter()
        .find(|a| a.id == saved_id)
        .map(|a| a.to_summary(active, prev))
        .context("Saved OAuth account not found")
}

pub fn op_submit_oauth_callback(callback_url: String) -> Result<()> {
    oauth_server::submit_manual_callback_url(&callback_url)
}

pub fn op_cancel_oauth_login() {
    oauth_server::cancel_oauth_flow();
}

pub async fn op_refresh_account_token(account_id: String) -> Result<AccountSummary> {
    let mut auth_data = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        store
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .with_context(|| format!("Account '{account_id}' not found"))?
            .auth_data
            .clone()
    };

    if !matches!(auth_data, AuthData::GoogleOAuth { .. }) {
        bail!("Only Google OAuth accounts support token refresh.");
    }

    oauth::ensure_fresh_oauth_data(&mut auth_data, true).await?;
    let userinfo = if let AuthData::GoogleOAuth { ref access_token, .. } = auth_data {
        oauth::fetch_userinfo(access_token).await.ok()
    } else {
        None
    };

    let _g = STORE_LOCK.lock().unwrap();
    let mut store = load_accounts_store()?;
    let active_id = store.active_account_id.clone();
    let prev_id = store.previous_account_id.clone();
    let acc = store
        .accounts
        .iter_mut()
        .find(|a| a.id == account_id)
        .with_context(|| format!("Account '{account_id}' not found"))?;
    acc.auth_data = auth_data;
    if let Some(info) = userinfo {
        if acc.email.is_none() {
            acc.email = info.email.clone();
        }
        if acc.display_name.is_none() {
            acc.display_name = info.best_name();
        }
        if info.picture.is_some() {
            acc.avatar_url = info.picture;
        }
    }
    acc.last_synced_at = Some(Utc::now());
    let summary = acc.to_summary(active_id.as_deref(), prev_id.as_deref());
    save_accounts_store(&store)?;
    Ok(summary)
}

pub async fn op_fetch_account_quota(account_id: String) -> Result<AccountSummary> {
    let (mut auth_data, cached_proj) = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        let acc = store
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .with_context(|| format!("Account '{account_id}' not found"))?;
        let proj = acc
            .cached_quota
            .as_ref()
            .and_then(|q| q.project_id.clone());
        (acc.auth_data.clone(), proj)
    };

    if !matches!(auth_data, AuthData::GoogleOAuth { .. }) {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        let active = store.active_account_id.as_deref();
        let prev = store.previous_account_id.as_deref();
        return store
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| a.to_summary(active, prev))
            .context("Account not found");
    }

    let refresh_res = oauth::ensure_fresh_oauth_data(&mut auth_data, false).await;
    let new_quota = match refresh_res {
        Ok(_) => {
            if let AuthData::GoogleOAuth {
                ref access_token, ..
            } = auth_data
            {
                quota::fetch_account_quota(access_token, cached_proj.as_deref()).await
            } else {
                unreachable!()
            }
        }
        Err(err) => {
            let err_str = err.to_string();
            let needs_reauth = err_str.contains("invalid_grant") || err_str.contains("401");
            AccountQuota {
                fetched_at: Utc::now(),
                subscription_tier: None,
                project_id: cached_proj,
                five_hour_remaining_percent: None,
                five_hour_reset_at: None,
                weekly_remaining_percent: None,
                weekly_reset_at: None,
                claude_gpt_5h_remaining_percent: None,
                claude_gpt_5h_reset_at: None,
                claude_gpt_weekly_remaining_percent: None,
                claude_gpt_weekly_reset_at: None,
                effective_remaining_percent: None,
                buckets: Vec::new(),
                models: Vec::new(),
                is_forbidden: false,
                needs_reauth,
                error: Some(err_str),
            }
        }
    };

    let userinfo = if !new_quota.needs_reauth {
        if let AuthData::GoogleOAuth {
            ref access_token, ..
        } = auth_data
        {
            oauth::fetch_userinfo(access_token).await.ok()
        } else {
            None
        }
    } else {
        None
    };

    let _g = STORE_LOCK.lock().unwrap();
    let mut store = load_accounts_store()?;
    let active_id = store.active_account_id.clone();
    let prev_id = store.previous_account_id.clone();
    let acc = store
        .accounts
        .iter_mut()
        .find(|a| a.id == account_id)
        .with_context(|| format!("Account '{account_id}' not found"))?;
    acc.auth_data = auth_data;
    if let Some(ref tier) = new_quota.subscription_tier {
        acc.plan_label = Some(tier.clone());
    }
    if let Some(info) = userinfo {
        if acc.email.is_none() {
            acc.email = info.email.clone();
        }
        if acc.display_name.is_none() {
            acc.display_name = info.best_name();
        }
        if info.picture.is_some() {
            acc.avatar_url = info.picture;
        }
    }
    let snap_opt = if !new_quota.needs_reauth && !new_quota.is_forbidden {
        Some(QuotaSnapshot {
            timestamp: new_quota.fetched_at,
            account_id: acc.id.clone(),
            gemini_5h: new_quota.five_hour_remaining_percent,
            gemini_weekly: new_quota.weekly_remaining_percent,
            claude_5h: new_quota.claude_gpt_5h_remaining_percent,
            claude_weekly: new_quota.claude_gpt_weekly_remaining_percent,
        })
    } else {
        None
    };
    acc.cached_quota = Some(new_quota);
    acc.last_synced_at = Some(Utc::now());
    let summary = acc.to_summary(active_id.as_deref(), prev_id.as_deref());
    save_accounts_store(&store)?;
    if let Some(snap) = snap_opt {
        let _ = append_quota_snapshot(snap);
    }
    Ok(summary)
}

fn evaluate_and_dispatch_alerts() {
    let (store, settings, mut state) = {
        let _g = STORE_LOCK.lock().unwrap();
        let Ok(store) = load_accounts_store() else {
            return;
        };
        let settings = load_settings().unwrap_or_default();
        let state = load_alert_state().unwrap_or_default();
        (store, settings, state)
    };
    let alerts = analytics::evaluate_quota_alerts(&store, &settings, &mut state);
    {
        let _g = STORE_LOCK.lock().unwrap();
        let _ = save_alert_state(&state);
    }
    for alert in alerts {
        analytics::dispatch_windows_notification(&alert.title, &alert.body);
    }
}

pub async fn op_refresh_all_quotas() -> Result<Vec<AccountSummary>> {
    let oauth_ids: Vec<String> = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        store
            .accounts
            .iter()
            .filter(|a| a.auth_mode == AuthMode::GoogleOAuth)
            .map(|a| a.id.clone())
            .collect()
    };

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
    let mut handles = Vec::new();
    for id in oauth_ids {
        let permit = sem.clone().acquire_owned().await?;
        handles.push(tokio::spawn(async move {
            let _p = permit;
            let _ = op_fetch_account_quota(id).await;
        }));
    }
    for h in handles {
        let _ = h.await;
    }

    evaluate_and_dispatch_alerts();
    op_list_accounts()
}

pub fn op_record_switch_reopen(history_id: String, reopened_apps: Vec<String>) -> Result<()> {
    let _g = STORE_LOCK.lock().unwrap();
    update_history_reopened_apps(&history_id, reopened_apps)
}

pub fn op_get_account_cli_snippet(account_id: String) -> Result<String> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    let acc = store
        .accounts
        .iter()
        .find(|a| a.id == account_id)
        .with_context(|| format!("Account '{account_id}' not found"))?;
    match &acc.auth_data {
        AuthData::GeminiApiKey { api_key } => Ok(format!(
            "$env:GEMINI_API_KEY=\"{api_key}\"\n# Then run: agy"
        )),
        AuthData::GcpAdc { project_id, .. } => Ok(format!(
            "gcloud auth application-default login --project \"{project_id}\"\n$env:AGY_ADC_AUTH=\"true\""
        )),
        AuthData::GoogleOAuth { .. } => Ok(acc
            .email
            .clone()
            .unwrap_or_else(|| acc.name.clone())),
    }
}

pub fn op_switch_account(
    account_id: String,
    target: Option<SwitchTarget>,
) -> Result<SwitchOutcome> {
    let _g = STORE_LOCK.lock().unwrap();
    let backend = default_backend()?;
    let settings = load_settings().unwrap_or_default();
    let mut store = load_accounts_store()?;
    let scope = target.unwrap_or(settings.default_switch_target);
    if scope != SwitchTarget::CliOnly {
        if let Ok(home) = get_home_dir() {
            let _ = process::recover_corrupt_antigravity_state(&home);
        }
    }
    let (outcome, history_entry) = switch_account_core(
        &backend,
        &mut store,
        &account_id,
        scope,
        settings.auto_sync_before_switch,
    )?;
    save_accounts_store(&store)?;
    append_history(history_entry)?;
    Ok(outcome)
}

pub fn op_rollback_account(target: Option<SwitchTarget>) -> Result<SwitchOutcome> {
    let _g = STORE_LOCK.lock().unwrap();
    let backend = default_backend()?;
    let settings = load_settings().unwrap_or_default();
    let mut store = load_accounts_store()?;
    let prev_id = store
        .previous_account_id
        .clone()
        .context("No previous account recorded for rollback.")?;
    let scope = target.unwrap_or(settings.default_switch_target);
    let (outcome, history_entry) = switch_account_core(
        &backend,
        &mut store,
        &prev_id,
        scope,
        settings.auto_sync_before_switch,
    )?;
    save_accounts_store(&store)?;
    append_history(history_entry)?;
    Ok(outcome)
}

pub fn op_sync_active_account() -> Result<Option<AccountSummary>> {
    let _g = STORE_LOCK.lock().unwrap();
    let backend = default_backend()?;
    let mut store = load_accounts_store()?;
    let (live_opt, _) = read_best_live_oauth(&backend)?;
    let Some(live) = live_opt else {
        return Ok(None);
    };
    let Some(synced_id) = sync_live_session_into_store(&mut store, &live) else {
        return Ok(None);
    };
    save_accounts_store(&store)?;
    let active = store.active_account_id.as_deref();
    let prev = store.previous_account_id.as_deref();
    Ok(store
        .accounts
        .iter()
        .find(|a| a.id == synced_id)
        .map(|a| a.to_summary(active, prev)))
}

pub fn op_prepare_new_signin(launch_app: bool) -> Result<PrepareSigninOutcome> {
    let _g = STORE_LOCK.lock().unwrap();
    let backend = default_backend()?;
    let settings = load_settings().unwrap_or_default();
    let mut store = load_accounts_store()?;
    let (captured_previous, previous_email) = prepare_new_account_signin(&backend, &mut store)?;
    save_accounts_store(&store)?;

    let mut launched_app = false;
    if launch_app {
        let installs = process::detect_installations(&settings);
        if let Some(app_path) = installs.app_path {
            if process::launch_executable(&app_path).is_ok() {
                launched_app = true;
            }
        }
    }

    Ok(PrepareSigninOutcome {
        captured_previous,
        previous_email,
        launched_app,
        message: if launched_app {
            "Saved previous session, cleared active credential, and launched Antigravity for sign-in."
                .into()
        } else {
            "Saved previous session and cleared active credential. Sign in inside Antigravity, then click Capture."
                .into()
        },
    })
}

pub fn op_poll_live_session() -> Result<LiveSessionInfo> {
    let _g = STORE_LOCK.lock().unwrap();
    let backend = default_backend()?;
    let store = load_accounts_store().unwrap_or_default();
    let (live_opt, source) = read_best_live_oauth(&backend)?;
    let Some(live) = live_opt else {
        return Ok(LiveSessionInfo {
            present: false,
            source: None,
            email: None,
            display_name: None,
            token_expiry: None,
            has_refresh_token: false,
            matched_account_id: None,
            matched_account_name: None,
        });
    };
    let claims = live
        .id_token
        .as_deref()
        .map(parse_jwt_claims)
        .unwrap_or_default();
    let matched = claims.email.as_deref().and_then(|email| {
        store.accounts.iter().find(|a| {
            a.email
                .as_deref()
                .is_some_and(|e| e.eq_ignore_ascii_case(email))
        })
    });
    Ok(LiveSessionInfo {
        present: true,
        source: source.map(str::to_string),
        email: claims.email,
        display_name: claims.name,
        token_expiry: Some(live.token.expiry),
        has_refresh_token: !live.token.refresh_token.trim().is_empty(),
        matched_account_id: matched.map(|m| m.id.clone()),
        matched_account_name: matched.map(|m| m.name.clone()),
    })
}

pub fn op_get_diagnostics() -> Result<SurfaceDiagnostics> {
    let backend = default_backend()?;
    let settings = load_settings().unwrap_or_default();
    Ok(diagnostics::collect_diagnostics(&backend, &settings))
}

pub fn op_get_switch_history() -> Result<Vec<SwitchHistoryEntry>> {
    load_history()
}

pub fn op_clear_switch_history() -> Result<()> {
    clear_history()
}

pub fn op_get_settings() -> Result<AppSettings> {
    Ok(load_settings()?.sanitized_for_client())
}

pub fn op_update_settings(mut settings: AppSettings) -> Result<AppSettings> {
    let _g = STORE_LOCK.lock().unwrap();
    let existing = load_settings().unwrap_or_default();
    // Preserve DPAPI-protected auto-backup passphrase and last_at metadata from disk
    settings.auto_backup_passphrase_dpapi = existing.auto_backup_passphrase_dpapi;
    if settings.auto_backup_last_at.is_none() {
        settings.auto_backup_last_at = existing.auto_backup_last_at;
    }
    settings.auto_backup_has_passphrase = settings
        .auto_backup_passphrase_dpapi
        .as_deref()
        .is_some_and(|v| !v.trim().is_empty());
    save_settings(&settings)?;
    Ok(settings.sanitized_for_client())
}

pub fn op_set_auto_backup_passphrase(passphrase: String) -> Result<AppSettings> {
    let trimmed = passphrase.trim();
    if trimmed.len() < 4 {
        bail!("Auto-backup passphrase must be at least 4 characters.");
    }
    let _g = STORE_LOCK.lock().unwrap();
    let mut settings = load_settings().unwrap_or_default();
    let protected = dpapi::protect_secret(trimmed)?;
    settings.auto_backup_passphrase_dpapi = Some(protected);
    settings.auto_backup_has_passphrase = true;
    save_settings(&settings)?;
    Ok(settings.sanitized_for_client())
}

pub fn op_run_auto_backup(force: bool) -> Result<AutoBackupStatus> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    let mut settings = load_settings().unwrap_or_default();
    let status = analytics::run_scheduled_auto_backup(&store, &settings, force, Utc::now())?;
    if status.ran {
        settings.auto_backup_last_at = Some(status.timestamp);
        let _ = save_settings(&settings);
    }
    Ok(status)
}

pub fn op_get_quota_analytics() -> Result<QuotaAnalytics> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    let snapshots = load_quota_history().unwrap_or_default();
    Ok(analytics::compute_quota_analytics(&store, &snapshots, Utc::now()))
}

pub fn op_get_next_ready_account(pool: Option<String>) -> Result<Option<AccountSummary>> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    let settings = load_settings().unwrap_or_default();
    let min_pct = settings.low_quota_alert_percent as f64;
    let pool_str = pool.as_deref().unwrap_or("balanced");
    let found = analytics::pick_next_ready_account(&store, pool_str, min_pct);
    Ok(found.map(|a| {
        a.to_summary(
            store.active_account_id.as_deref(),
            store.previous_account_id.as_deref(),
        )
    }))
}

pub async fn op_switch_next_ready_async(
    pool: Option<String>,
    target: Option<SwitchTarget>,
) -> Result<SwitchOutcome> {
    let next = op_get_next_ready_account(pool)?
        .context("No other ready Google account above the quota threshold was found.")?;
    op_switch_account_async(next.id, target).await
}

pub fn op_send_test_notification() -> Result<()> {
    let settings = load_settings().unwrap_or_default();
    if settings.language == crate::types::LanguageMode::Ar {
        analytics::dispatch_windows_notification(
            "Antigravity Switcher — إشعار تجريبي",
            "إشعارات انخفاض الرصيد ومنبّه التجديد تعمل بنجاح على جهازك.",
        );
    } else {
        analytics::dispatch_windows_notification(
            "Antigravity Switcher — Test Notification",
            "Low-quota alerts and reset alarms are active on Windows.",
        );
    }
    Ok(())
}

/// Silently syncs live tokens and refreshes the active account's quota + alerts.
/// Used by automatic live polling & window focus events so users never need to click Refresh.
pub async fn op_poll_active_live_quota() -> Result<Option<AccountSummary>> {
    let _ = op_sync_active_account();
    let active_id = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        store
            .active_account_id
            .as_deref()
            .and_then(|aid| {
                store
                    .accounts
                    .iter()
                    .find(|a| a.id == aid && a.auth_mode == AuthMode::GoogleOAuth)
                    .map(|a| a.id.clone())
            })
    };
    let Some(aid) = active_id else {
        return Ok(None);
    };
    let summary = op_fetch_account_quota(aid).await?;
    evaluate_and_dispatch_alerts();
    Ok(Some(summary))
}

/// Pre-starts the 5-hour quota sliding window for idle 100% pools on an account
/// using Antigravity's SSE streamGenerateContent endpoint, returning transparent per-pool results.
pub async fn op_warmup_account(
    account_id: String,
    pools_override: Option<String>,
    force: bool,
) -> Result<WarmupOutcome> {
    let (acc_name, mut auth_data, cached_quota, pools_pref) = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        let settings = load_settings().unwrap_or_default();
        let acc = store
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .with_context(|| format!("Account '{account_id}' not found"))?;
        if acc.auth_mode != AuthMode::GoogleOAuth {
            return Ok(WarmupOutcome {
                account_id: acc.id.clone(),
                account_name: acc.name.clone(),
                warmed_pools: Vec::new(),
                results: Vec::new(),
                skipped_reason: Some("Not a Google OAuth account.".to_string()),
                error: None,
            });
        }
        (
            acc.name.clone(),
            acc.auth_data.clone(),
            acc.cached_quota.clone(),
            pools_override.unwrap_or(settings.auto_warmup_pools),
        )
    };

    // Always ensure we have fresh quota, live models catalog, and real project_id before warming up
    let needs_fresh_catalog = match cached_quota.as_ref() {
        None => true,
        Some(q) => q.models.is_empty() || q.project_id.is_none(),
    };
    let quota_info = if needs_fresh_catalog {
        let refreshed = op_fetch_account_quota(account_id.clone()).await?;
        // Reload potentially refreshed OAuth token as well
        {
            let _g = STORE_LOCK.lock().unwrap();
            if let Ok(store) = load_accounts_store() {
                if let Some(a) = store.accounts.iter().find(|a| a.id == account_id) {
                    auth_data = a.auth_data.clone();
                }
            }
        }
        match refreshed.quota {
            Some(q) => q,
            None => {
                return Ok(WarmupOutcome {
                    account_id,
                    account_name: acc_name,
                    warmed_pools: Vec::new(),
                    results: Vec::new(),
                    skipped_reason: Some("Quota could not be loaded.".to_string()),
                    error: None,
                });
            }
        }
    } else {
        cached_quota.unwrap()
    };

    if quota_info.needs_reauth || quota_info.is_forbidden {
        return Ok(WarmupOutcome {
            account_id,
            account_name: acc_name,
            warmed_pools: Vec::new(),
            results: Vec::new(),
            skipped_reason: Some("Account needs re-authentication.".to_string()),
            error: Some("Account needs re-authentication.".to_string()),
        });
    }

    let now = Utc::now();
    let target_pools: Vec<&str> = match pools_pref.trim().to_ascii_lowercase().as_str() {
        "gemini" => vec!["gemini"],
        "claude" | "claude_gpt" => vec!["claude_gpt"],
        _ => vec!["gemini", "claude_gpt"],
    };

    let mut results: Vec<WarmupPoolResult> = Vec::new();
    let mut pools_to_ping: Vec<&str> = Vec::new();

    for pool in &target_pools {
        let current_reset = match *pool {
            "claude_gpt" => quota_info.claude_gpt_5h_reset_at.clone(),
            _ => quota_info.five_hour_reset_at.clone(),
        };
        if !force && !quota::pool_needs_5h_warmup(&quota_info, pool, now) {
            let reason = if current_reset.is_some() {
                "5h timer already ticking".to_string()
            } else {
                "Pool not idle at 100% (use Force to ping anyway)".to_string()
            };
            results.push(WarmupPoolResult {
                pool: (*pool).to_string(),
                status: "skipped".to_string(),
                model_used: None,
                new_reset_at: current_reset,
                detail: Some(reason),
            });
        } else {
            pools_to_ping.push(*pool);
        }
    }

    if pools_to_ping.is_empty() {
        return Ok(WarmupOutcome {
            account_id,
            account_name: acc_name,
            warmed_pools: Vec::new(),
            results,
            skipped_reason: Some("5h windows already active.".to_string()),
            error: None,
        });
    }

    if let Err(err) = oauth::ensure_fresh_oauth_data(&mut auth_data, false).await {
        let err_str = err.to_string();
        for pool in pools_to_ping {
            results.push(WarmupPoolResult {
                pool: pool.to_string(),
                status: "failed".to_string(),
                model_used: None,
                new_reset_at: None,
                detail: Some(err_str.clone()),
            });
        }
        return Ok(WarmupOutcome {
            account_id,
            account_name: acc_name,
            warmed_pools: Vec::new(),
            results,
            skipped_reason: None,
            error: Some(err_str),
        });
    }

    let access_token = match &auth_data {
        AuthData::GoogleOAuth { access_token, .. } => access_token.clone(),
        _ => bail!("Not a Google OAuth account"),
    };

    // Ensure real cloudaicompanionProject ID from loadCodeAssist (required for inference)
    let resolved_project =
        quota::ensure_project_id(&access_token, quota_info.project_id.as_deref()).await;

    let mut warmed = Vec::new();
    let mut errors = Vec::new();

    for pool in pools_to_ping {
        let candidates = quota::select_warmup_models(&quota_info.models, pool);
        match quota::send_warmup_ping(&access_token, resolved_project.as_deref(), &candidates).await
        {
            Ok(used_model) => {
                warmed.push(pool.to_string());
                results.push(WarmupPoolResult {
                    pool: pool.to_string(),
                    status: "warmed".to_string(),
                    model_used: Some(used_model),
                    new_reset_at: None,
                    detail: Some("5h window started".to_string()),
                });
            }
            Err(e) => {
                errors.push(format!("{pool}: {e}"));
                results.push(WarmupPoolResult {
                    pool: pool.to_string(),
                    status: "failed".to_string(),
                    model_used: None,
                    new_reset_at: None,
                    detail: Some(e),
                });
            }
        }
    }

    if !warmed.is_empty() {
        // Brief pause so Google's quota summary propagates the newly started 5h reset timer
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        if let Ok(updated) = op_fetch_account_quota(account_id.clone()).await {
            if let Some(q) = updated.quota {
                for r in &mut results {
                    if r.status == "warmed" {
                        r.new_reset_at = match r.pool.as_str() {
                            "claude_gpt" => q.claude_gpt_5h_reset_at.clone(),
                            _ => q.five_hour_reset_at.clone(),
                        };
                    }
                }
            }
        }
    }

    Ok(WarmupOutcome {
        account_id,
        account_name: acc_name,
        warmed_pools: warmed,
        results,
        skipped_reason: None,
        error: if errors.is_empty() {
            None
        } else {
            Some(errors.join(" | "))
        },
    })
}

pub async fn op_warmup_selected_accounts(
    account_ids: Option<Vec<String>>,
    pools_override: Option<String>,
    force: bool,
) -> Result<Vec<WarmupOutcome>> {
    let target_ids: Vec<String> = {
        let _g = STORE_LOCK.lock().unwrap();
        let store = load_accounts_store()?;
        let filter_set: Option<std::collections::HashSet<String>> = account_ids
            .filter(|v| !v.is_empty())
            .map(|v| v.into_iter().collect());
        store
            .accounts
            .iter()
            .filter(|a| a.auth_mode == AuthMode::GoogleOAuth)
            .filter(|a| filter_set.as_ref().is_none_or(|set| set.contains(&a.id)))
            .map(|a| a.id.clone())
            .collect()
    };

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(3));
    let mut handles = Vec::new();
    for id in target_ids {
        let permit = sem.clone().acquire_owned().await?;
        let pools_clone = pools_override.clone();
        handles.push(tokio::spawn(async move {
            let _p = permit;
            op_warmup_account(id, pools_clone, force).await
        }));
    }

    let mut outcomes = Vec::new();
    for h in handles {
        if let Ok(Ok(res)) = h.await {
            outcomes.push(res);
        }
    }
    Ok(outcomes)
}

pub async fn op_warmup_all_accounts(force: bool) -> Result<Vec<WarmupOutcome>> {
    op_warmup_selected_accounts(None, None, force).await
}

pub fn op_export_encrypted_backup(file_path: String, password: String) -> Result<usize> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    let bytes = export_encrypted_bytes(&store, &password)?;
    fs::write(&file_path, &bytes)
        .with_context(|| format!("Failed to write encrypted backup to {file_path}"))?;
    Ok(store.accounts.len())
}

pub fn op_import_encrypted_backup(file_path: String, password: String) -> Result<(usize, usize)> {
    let _g = STORE_LOCK.lock().unwrap();
    let bytes = fs::read(&file_path)
        .with_context(|| format!("Failed to read encrypted backup {file_path}"))?;
    let incoming = import_encrypted_bytes(&bytes, &password)?;
    let mut store = load_accounts_store()?;
    let counts = merge_stores(&mut store, incoming);
    save_accounts_store(&store)?;
    Ok(counts)
}

pub fn op_export_slim_text() -> Result<String> {
    let _g = STORE_LOCK.lock().unwrap();
    let store = load_accounts_store()?;
    export_slim_string(&store)
}

pub fn op_import_slim_text(text: String) -> Result<(usize, usize)> {
    let _g = STORE_LOCK.lock().unwrap();
    let incoming = import_slim_string(&text)?;
    let mut store = load_accounts_store()?;
    let counts = merge_stores(&mut store, incoming);
    save_accounts_store(&store)?;
    Ok(counts)
}

pub fn op_skip_update_version(version: String) -> Result<AppSettings> {
    let _g = STORE_LOCK.lock().unwrap();
    let mut settings = load_settings().unwrap_or_default();
    let cleaned = version.trim().trim_start_matches('v').trim_start_matches('V').to_string();
    settings.skipped_update_version = if cleaned.is_empty() { None } else { Some(cleaned) };
    save_settings(&settings)?;
    Ok(settings.sanitized_for_client())
}

pub fn op_get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

pub fn op_launch_antigravity_app(kind: String) -> Result<String> {
    let settings = load_settings().unwrap_or_default();
    let installs = process::detect_installations(&settings);
    let path: PathBuf = match kind.as_str() {
        "ide" => installs
            .ide_path
            .context("Antigravity IDE executable not found.")?,
        _ => installs
            .app_path
            .context("Antigravity App executable not found.")?,
    };
    process::launch_executable(&path)?;
    Ok(path.to_string_lossy().to_string())
}

// ============================================================
// Tauri Command Wrappers
// ============================================================

fn emit_accounts_changed(app: &AppHandle) {
    let _ = app.emit(ACCOUNTS_CHANGED_EVENT, ());
    let _ = app.emit(TRAY_REFRESH_EVENT, ());
    let _ = crate::tray::refresh_menu(app);
}

#[tauri::command]
pub fn list_accounts() -> Result<Vec<AccountSummary>, String> {
    op_list_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_active_account() -> Result<Option<AccountSummary>, String> {
    op_get_active_account().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn capture_active_account(
    app: AppHandle,
    name: Option<String>,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
) -> Result<AccountSummary, String> {
    let res = op_capture_active_account_async(name, plan_label, tags, notes, color)
        .await
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub async fn start_oauth_login(
    name: Option<String>,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
    open_browser: Option<bool>,
    reauth_account_id: Option<String>,
    login_hint: Option<String>,
) -> Result<OAuthLoginInfo, String> {
    op_start_oauth_login(
        name,
        plan_label,
        tags,
        notes,
        color,
        open_browser.unwrap_or(true),
        reauth_account_id,
        login_hint,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn complete_oauth_login(app: AppHandle) -> Result<AccountSummary, String> {
    let res = op_complete_oauth_login().await.map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn submit_oauth_callback(callback_url: String) -> Result<(), String> {
    op_submit_oauth_callback(callback_url).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cancel_oauth_login() {
    op_cancel_oauth_login();
}

#[tauri::command]
pub async fn refresh_account_token(
    app: AppHandle,
    account_id: String,
) -> Result<AccountSummary, String> {
    let res = op_refresh_account_token(account_id)
        .await
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn add_api_key_account(
    app: AppHandle,
    name: String,
    api_key: String,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
) -> Result<AccountSummary, String> {
    let res = op_add_api_key_account(name, api_key, plan_label, tags, notes, color)
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn add_gcp_adc_account(
    app: AppHandle,
    name: String,
    project_id: String,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
) -> Result<AccountSummary, String> {
    let res = op_add_gcp_adc_account(name, project_id, plan_label, tags, notes, color)
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn import_oauth_token_file(
    app: AppHandle,
    file_path: String,
    name: Option<String>,
    plan_label: Option<String>,
) -> Result<AccountSummary, String> {
    let res = op_import_oauth_token_file(file_path, name, plan_label)
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn update_account(
    app: AppHandle,
    account_id: String,
    name: String,
    plan_label: Option<String>,
    tags: Vec<String>,
    notes: String,
    color: String,
    pinned: bool,
) -> Result<AccountSummary, String> {
    let res = op_update_account(account_id, name, plan_label, tags, notes, color, pinned)
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn rename_account(
    app: AppHandle,
    account_id: String,
    new_name: String,
) -> Result<AccountSummary, String> {
    let res = op_rename_account(account_id, new_name).map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn toggle_pin_account(app: AppHandle, account_id: String) -> Result<AccountSummary, String> {
    let res = op_toggle_pin_account(account_id).map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn delete_account(app: AppHandle, account_id: String) -> Result<(), String> {
    op_delete_account(account_id).map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn reorder_accounts(app: AppHandle, ordered_ids: Vec<String>) -> Result<(), String> {
    op_reorder_accounts(ordered_ids).map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn switch_account(
    app: AppHandle,
    account_id: String,
    target: Option<SwitchTarget>,
) -> Result<SwitchOutcome, String> {
    let res = op_switch_account_async(account_id, target)
        .await
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub async fn rollback_account(
    app: AppHandle,
    target: Option<SwitchTarget>,
) -> Result<SwitchOutcome, String> {
    let res = op_rollback_account_async(target)
        .await
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn sync_active_account(app: AppHandle) -> Result<Option<AccountSummary>, String> {
    let res = op_sync_active_account().map_err(|e| e.to_string())?;
    if res.is_some() {
        emit_accounts_changed(&app);
    }
    Ok(res)
}

#[tauri::command]
pub fn prepare_new_signin(
    app: AppHandle,
    launch_app: bool,
) -> Result<PrepareSigninOutcome, String> {
    let res = op_prepare_new_signin(launch_app).map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn poll_live_session() -> Result<LiveSessionInfo, String> {
    op_poll_live_session().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn check_processes() -> ProcessCheckResult {
    process::check_running_processes()
}

#[tauri::command]
pub fn close_processes(force: bool) -> Result<CloseProcessesResult, String> {
    process::close_running_processes(force).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reopen_apps(executables: Vec<String>) -> Vec<String> {
    process::reopen_executables(&executables)
}

#[tauri::command]
pub fn launch_antigravity_app(kind: String) -> Result<String, String> {
    op_launch_antigravity_app(kind).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_diagnostics() -> Result<SurfaceDiagnostics, String> {
    op_get_diagnostics().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_switch_history() -> Result<Vec<SwitchHistoryEntry>, String> {
    op_get_switch_history().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_switch_history() -> Result<(), String> {
    op_clear_switch_history().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_settings() -> Result<AppSettings, String> {
    op_get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_settings(app: AppHandle, settings: AppSettings) -> Result<AppSettings, String> {
    let res = op_update_settings(settings).map_err(|e| e.to_string())?;
    let _ = app.emit(SETTINGS_CHANGED_EVENT, &res);
    let _ = crate::tray::apply_tray_visibility(&app, res.tray_display_mode);
    let _ = crate::tray::set_hud_visible(&app, res.hud_enabled, false);
    let _ = crate::register_global_shortcut(&app, res.global_shortcut.as_deref());
    Ok(res)
}

#[tauri::command]
pub fn get_quota_analytics() -> Result<QuotaAnalytics, String> {
    op_get_quota_analytics().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_next_ready_account(pool: Option<String>) -> Result<Option<AccountSummary>, String> {
    op_get_next_ready_account(pool).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn switch_next_ready(
    app: AppHandle,
    pool: Option<String>,
    target: Option<SwitchTarget>,
) -> Result<SwitchOutcome, String> {
    let res = op_switch_next_ready_async(pool, target)
        .await
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn set_auto_backup_passphrase(
    app: AppHandle,
    passphrase: String,
) -> Result<AppSettings, String> {
    let res = op_set_auto_backup_passphrase(passphrase).map_err(|e| e.to_string())?;
    let _ = app.emit(SETTINGS_CHANGED_EVENT, &res);
    Ok(res)
}

#[tauri::command]
pub fn run_auto_backup_now(app: AppHandle) -> Result<AutoBackupStatus, String> {
    let status = op_run_auto_backup(true).map_err(|e| e.to_string())?;
    if let Ok(s) = op_get_settings() {
        let _ = app.emit(SETTINGS_CHANGED_EVENT, &s);
    }
    Ok(status)
}

#[tauri::command]
pub fn send_test_notification() -> Result<(), String> {
    op_send_test_notification().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn poll_active_live_quota(app: AppHandle) -> Result<Option<AccountSummary>, String> {
    let res = op_poll_active_live_quota()
        .await
        .map_err(|e| e.to_string())?;
    if res.is_some() {
        emit_accounts_changed(&app);
    }
    Ok(res)
}

#[tauri::command]
pub async fn warmup_account(
    app: AppHandle,
    account_id: String,
    pools: Option<String>,
    force: Option<bool>,
) -> Result<WarmupOutcome, String> {
    let res = op_warmup_account(account_id, pools, force.unwrap_or(false))
        .await
        .map_err(|e| e.to_string())?;
    if !res.warmed_pools.is_empty() {
        emit_accounts_changed(&app);
    }
    Ok(res)
}

#[tauri::command]
pub async fn warmup_all_accounts(
    app: AppHandle,
    force: Option<bool>,
) -> Result<Vec<WarmupOutcome>, String> {
    let res = op_warmup_all_accounts(force.unwrap_or(false))
        .await
        .map_err(|e| e.to_string())?;
    if res.iter().any(|o| !o.warmed_pools.is_empty()) {
        emit_accounts_changed(&app);
    }
    Ok(res)
}

#[tauri::command]
pub async fn warmup_accounts(
    app: AppHandle,
    account_ids: Option<Vec<String>>,
    pools: Option<String>,
    force: Option<bool>,
) -> Result<Vec<WarmupOutcome>, String> {
    let res = op_warmup_selected_accounts(account_ids, pools, force.unwrap_or(false))
        .await
        .map_err(|e| e.to_string())?;
    if res.iter().any(|o| !o.warmed_pools.is_empty()) {
        emit_accounts_changed(&app);
    }
    Ok(res)
}

#[tauri::command]
pub fn toggle_hud_window(app: AppHandle) -> Result<bool, String> {
    crate::tray::toggle_hud_window(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_hud_visible(app: AppHandle, visible: bool) -> Result<bool, String> {
    crate::tray::set_hud_visible(&app, visible, true).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_hud_visible(app: AppHandle) -> bool {
    crate::tray::is_hud_visible(&app)
}

#[tauri::command]
pub async fn fetch_account_quota(
    app: AppHandle,
    account_id: String,
) -> Result<AccountSummary, String> {
    let res = op_fetch_account_quota(account_id)
        .await
        .map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub async fn refresh_all_quotas(app: AppHandle) -> Result<Vec<AccountSummary>, String> {
    let res = op_refresh_all_quotas().await.map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn record_switch_reopen(
    history_id: String,
    reopened_apps: Vec<String>,
) -> Result<(), String> {
    op_record_switch_reopen(history_id, reopened_apps).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_account_cli_snippet(account_id: String) -> Result<String, String> {
    op_get_account_cli_snippet(account_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    if enabled {
        app.autolaunch().enable().map_err(|e| e.to_string())?;
    } else {
        app.autolaunch().disable().map_err(|e| e.to_string())?;
    }
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_encrypted_backup(file_path: String, password: String) -> Result<usize, String> {
    op_export_encrypted_backup(file_path, password).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_encrypted_backup(
    app: AppHandle,
    file_path: String,
    password: String,
) -> Result<(usize, usize), String> {
    let res = op_import_encrypted_backup(file_path, password).map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn export_slim_text() -> Result<String, String> {
    op_export_slim_text().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_slim_text(app: AppHandle, text: String) -> Result<(usize, usize), String> {
    let res = op_import_slim_text(text).map_err(|e| e.to_string())?;
    emit_accounts_changed(&app);
    Ok(res)
}

#[tauri::command]
pub fn open_main_window(app: AppHandle) -> Result<(), String> {
    restore_main_window(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn hide_tray_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("tray") {
        let _ = win.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    respect_skipped: Option<bool>,
) -> Result<UpdateInfo, String> {
    crate::updater::check_update(&app, respect_skipped.unwrap_or(false))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_and_install_update(app: AppHandle) -> Result<(), String> {
    crate::updater::download_and_install(&app)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn skip_update_version(app: AppHandle, version: String) -> Result<AppSettings, String> {
    let res = op_skip_update_version(version).map_err(|e| e.to_string())?;
    let _ = app.emit(SETTINGS_CHANGED_EVENT, &res);
    Ok(res)
}

#[tauri::command]
pub fn get_app_version() -> String {
    op_get_app_version()
}

pub fn restore_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(tray_win) = app.get_webview_window("tray") {
        let _ = tray_win.hide();
    }
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
    Ok(())
}
