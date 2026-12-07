use anyhow::{bail, Context, Result};
use chrono::Utc;

use crate::auth::keyring::CredentialBackend;
use crate::auth::storage::sync_live_session_into_store;
use crate::types::{
    parse_jwt_claims, AccountSummary, AccountsStore, AuthData, AuthMode, OAuthPayload,
    OAuthTokenDetails, StoredAccount, SwitchHistoryEntry, SwitchOutcome, SwitchTarget,
};

pub fn auth_data_to_oauth_payload(auth: &AuthData) -> Option<OAuthPayload> {
    match auth {
        AuthData::GoogleOAuth {
            access_token,
            refresh_token,
            token_type,
            expiry,
            id_token,
            auth_method,
        } => Some(OAuthPayload {
            token: OAuthTokenDetails {
                access_token: access_token.clone(),
                token_type: token_type.clone(),
                refresh_token: refresh_token.clone(),
                expiry: expiry.clone(),
            },
            auth_method: auth_method.clone(),
            id_token: id_token.clone(),
        }),
        _ => None,
    }
}

pub fn read_best_live_oauth(backend: &dyn CredentialBackend) -> Result<(Option<OAuthPayload>, Option<&'static str>)> {
    if let Some(app_oauth) = backend.read_antigravity_oauth()? {
        return Ok((Some(app_oauth), Some("windows_credential_manager")));
    }
    if let Some(cli_oauth) = backend.read_cli_session()? {
        return Ok((Some(cli_oauth), Some("antigravity_cli")));
    }
    Ok((None, None))
}

pub fn capture_live_account(
    backend: &dyn CredentialBackend,
    store: &mut AccountsStore,
    custom_name: Option<String>,
    plan_label: Option<String>,
    tags: Vec<String>,
    notes: String,
    color: Option<String>,
) -> Result<StoredAccount> {
    let (live_opt, _) = read_best_live_oauth(backend)?;
    let live = live_opt.context(
        "No active Antigravity OAuth session found in Windows Credential Manager or CLI.",
    )?;

    let claims = live
        .id_token
        .as_deref()
        .map(parse_jwt_claims)
        .unwrap_or_default();

    let now = Utc::now();
    let inferred_name = custom_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| claims.name.clone())
        .or_else(|| claims.email.clone())
        .unwrap_or_else(|| format!("Antigravity {}", store.accounts.len() + 1));

    // Update existing account if email matches
    if let Some(email) = claims.email.as_deref() {
        if let Some(existing) = store.accounts.iter_mut().find(|a| {
            matches!(a.auth_data, AuthData::GoogleOAuth { .. })
                && a.email
                    .as_deref()
                    .is_some_and(|e| e.eq_ignore_ascii_case(email))
        }) {
            existing.auth_data = AuthData::GoogleOAuth {
                access_token: live.token.access_token,
                refresh_token: live.token.refresh_token,
                token_type: live.token.token_type,
                expiry: live.token.expiry,
                id_token: live.id_token,
                auth_method: live.auth_method,
            };
            if existing.display_name.is_none() {
                existing.display_name = claims.name;
            }
            if existing.avatar_url.is_none() {
                existing.avatar_url = claims.picture;
            }
            if let Some(p) = plan_label {
                if !p.trim().is_empty() {
                    existing.plan_label = Some(p.trim().to_string());
                }
            }
            if !tags.is_empty() {
                existing.tags = tags;
            }
            if !notes.trim().is_empty() {
                existing.notes = notes;
            }
            if let Some(c) = color {
                if !c.trim().is_empty() {
                    existing.color = c;
                }
            }
            existing.last_synced_at = Some(now);
            existing.last_used_at = Some(now);
            let updated = existing.clone();
            store.active_account_id = Some(updated.id.clone());
            return Ok(updated);
        }
    }

    let max_order = store.accounts.iter().map(|a| a.order).max().unwrap_or(-1);
    let account = StoredAccount {
        id: uuid::Uuid::new_v4().to_string(),
        name: inferred_name,
        email: claims.email,
        display_name: claims.name,
        avatar_url: claims.picture,
        auth_mode: AuthMode::GoogleOAuth,
        plan_label: plan_label
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| Some("Google".to_string())),
        tags,
        notes,
        color: color.unwrap_or_else(|| pick_palette_color(store.accounts.len())),
        pinned: false,
        order: max_order + 1,
        auth_data: AuthData::GoogleOAuth {
            access_token: live.token.access_token,
            refresh_token: live.token.refresh_token,
            token_type: live.token.token_type,
            expiry: live.token.expiry,
            id_token: live.id_token,
            auth_method: live.auth_method,
        },
        cached_quota: None,
        created_at: now,
        last_used_at: Some(now),
        last_synced_at: Some(now),
        switch_count: 1,
    };

    store.active_account_id = Some(account.id.clone());
    store.accounts.push(account.clone());
    Ok(account)
}

pub fn pick_palette_color(index: usize) -> String {
    const PALETTE: &[&str] = &[
        "#4f46e5", "#0891b2", "#059669", "#d97706", "#db2777", "#7c3aed", "#2563eb", "#0d9488",
    ];
    PALETTE[index % PALETTE.len()].to_string()
}

pub fn switch_account_core(
    backend: &dyn CredentialBackend,
    store: &mut AccountsStore,
    target_id: &str,
    target_scope: SwitchTarget,
    auto_sync_before_switch: bool,
) -> Result<(SwitchOutcome, SwitchHistoryEntry)> {
    if auto_sync_before_switch {
        if let Ok((Some(live), _)) = read_best_live_oauth(backend) {
            let _ = sync_live_session_into_store(store, &live);
        }
    }

    let from_id = store.active_account_id.clone();
    let from_name = from_id
        .as_deref()
        .and_then(|id| store.accounts.iter().find(|a| a.id == id))
        .map(|a| a.name.clone());

    let idx = store
        .accounts
        .iter()
        .position(|a| a.id == target_id)
        .with_context(|| format!("Account '{target_id}' not found"))?;

    let target_account = store.accounts[idx].clone();
    let mut warnings = Vec::new();

    match &target_account.auth_data {
        AuthData::GoogleOAuth { .. } => {
            let payload = auth_data_to_oauth_payload(&target_account.auth_data)
                .context("Invalid OAuth account data")?;
            backend.update_adc_setting(false)?;
            backend.update_cli_provider_setting(None)?;

            match target_scope {
                SwitchTarget::Unified => {
                    backend.write_antigravity_oauth(&payload)?;
                    let synced_cli = backend.write_cli_session(&payload)?;
                    if !synced_cli {
                        warnings.push(
                            "Antigravity CLI (~/.gemini/antigravity-cli) is not initialized yet; switched App/IDE credential store only."
                                .to_string(),
                        );
                    }
                }
                SwitchTarget::SharedOnly => {
                    backend.write_antigravity_oauth(&payload)?;
                }
                SwitchTarget::CliOnly => {
                    let synced_cli = backend.write_cli_session(&payload)?;
                    if !synced_cli {
                        bail!("No initialized Antigravity CLI directory (~/.gemini/antigravity-cli) found.");
                    }
                }
            }
        }
        AuthData::GeminiApiKey { .. } => {
            backend.update_adc_setting(false)?;
            backend.update_cli_provider_setting(Some("gemini"))?;
            warnings.push(
                "Gemini API Key profile sets modelProvider=\"gemini\" in CLI settings. Set GEMINI_API_KEY in your shell or App API Keys settings."
                    .to_string(),
            );
        }
        AuthData::GcpAdc { .. } => {
            backend.update_cli_provider_setting(None)?;
            backend.update_adc_setting(true)?;
            warnings.push(
                "Enabled Application Default Credentials (enableAdc: true) in ~/.gemini/config/config.json."
                    .to_string(),
            );
        }
    }

    let now = Utc::now();
    if from_id.as_deref() != Some(target_id) {
        store.previous_account_id = from_id.clone();
    }
    store.active_account_id = Some(target_id.to_string());
    if let Some(acc) = store.accounts.get_mut(idx) {
        acc.last_used_at = Some(now);
        acc.switch_count = acc.switch_count.saturating_add(1);
    }

    let summary: AccountSummary = store.accounts[idx].to_summary(
        store.active_account_id.as_deref(),
        store.previous_account_id.as_deref(),
    );

    let history_id = uuid::Uuid::new_v4().to_string();
    let msg = format!("Switched to {} ({:?})", summary.name, target_scope);
    let history_entry = SwitchHistoryEntry {
        id: history_id.clone(),
        timestamp: now,
        from_account_id: from_id,
        from_name,
        to_account_id: summary.id.clone(),
        to_name: summary.name.clone(),
        target: target_scope,
        success: true,
        message: msg.clone(),
        reopened_apps: Vec::new(),
    };

    let outcome = SwitchOutcome {
        history_id,
        switched_to: summary,
        target: target_scope,
        message: msg,
        warnings,
    };

    Ok((outcome, history_entry))
}

pub fn prepare_new_account_signin(
    backend: &dyn CredentialBackend,
    store: &mut AccountsStore,
) -> Result<(Option<AccountSummary>, Option<String>)> {
    let mut captured_summary: Option<AccountSummary> = None;
    let mut previous_email: Option<String> = None;

    if let Ok((Some(live), _)) = read_best_live_oauth(backend) {
        let claims = live
            .id_token
            .as_deref()
            .map(parse_jwt_claims)
            .unwrap_or_default();
        previous_email = claims.email.clone();
        let saved = capture_live_account(
            backend,
            store,
            None,
            None,
            Vec::new(),
            String::new(),
            None,
        )?;
        captured_summary = Some(saved.to_summary(
            store.active_account_id.as_deref(),
            store.previous_account_id.as_deref(),
        ));
    }

    backend.delete_antigravity_oauth()?;
    backend.delete_cli_session()?;

    Ok((captured_summary, previous_email))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::keyring::MemoryCredentialBackend;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};

    fn oauth(email: &str, access: &str, refresh: &str) -> OAuthPayload {
        let h = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256"}"#);
        let p = URL_SAFE_NO_PAD.encode(format!(r#"{{"email":"{email}","name":"{email}"}}"#));
        OAuthPayload {
            token: OAuthTokenDetails {
                access_token: access.into(),
                token_type: "Bearer".into(),
                refresh_token: refresh.into(),
                expiry: "2027-01-01T00:00:00Z".into(),
            },
            auth_method: "consumer".into(),
            id_token: Some(format!("{h}.{p}.sig")),
        }
    }

    #[test]
    fn capture_switch_sync_and_rollback_preserve_rotated_tokens() {
        let backend = MemoryCredentialBackend::default();
        *backend.cli_initialized.lock().unwrap() = true;
        *backend.app_oauth.lock().unwrap() = Some(oauth("one@example.com", "acc1", "ref1"));

        let mut store = AccountsStore::default();
        let acc1 = capture_live_account(
            &backend,
            &mut store,
            Some("Account One".into()),
            Some("Pro".into()),
            vec!["work".into()],
            String::new(),
            None,
        )
        .unwrap();

        // Simulate user logging into second account
        *backend.app_oauth.lock().unwrap() = Some(oauth("two@example.com", "acc2", "ref2"));
        let acc2 = capture_live_account(
            &backend,
            &mut store,
            Some("Account Two".into()),
            None,
            vec![],
            String::new(),
            None,
        )
        .unwrap();

        // Simulate token rotation on active Account Two before switching back to Account One
        *backend.app_oauth.lock().unwrap() = Some(oauth("two@example.com", "acc2-rotated", "ref2-rotated"));

        let (outcome, _hist) = switch_account_core(
            &backend,
            &mut store,
            &acc1.id,
            SwitchTarget::Unified,
            true,
        )
        .unwrap();

        assert_eq!(outcome.switched_to.id, acc1.id);
        assert_eq!(store.previous_account_id.as_deref(), Some(acc2.id.as_str()));

        // Verify Account Two's rotated refresh token was preserved in store
        let saved_two = store.accounts.iter().find(|a| a.id == acc2.id).unwrap();
        match &saved_two.auth_data {
            AuthData::GoogleOAuth { refresh_token, .. } => {
                assert_eq!(refresh_token, "ref2-rotated");
            }
            _ => panic!("expected oauth"),
        }

        // Verify backend now holds Account One for both App & CLI
        assert_eq!(
            backend.app_oauth.lock().unwrap().as_ref().unwrap().token.access_token,
            "acc1"
        );
        assert_eq!(
            backend.cli_oauth.lock().unwrap().as_ref().unwrap().token.access_token,
            "acc1"
        );
    }
}
