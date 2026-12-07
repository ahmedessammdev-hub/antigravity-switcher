use std::fs;
use std::time::UNIX_EPOCH;

use chrono::{DateTime, Utc};

use crate::auth::keyring::CredentialBackend;
use crate::auth::storage::{get_data_dir, get_home_dir, load_accounts_store, load_history};
use crate::auth::switcher::read_best_live_oauth;
use crate::commands::process::{check_running_processes, detect_installations};
use crate::types::{parse_jwt_claims, AppSettings, LiveSessionInfo, SurfaceDiagnostics};

pub fn collect_diagnostics(
    backend: &dyn CredentialBackend,
    settings: &AppSettings,
) -> SurfaceDiagnostics {
    let installs = detect_installations(settings);
    let proc_check = check_running_processes();
    let store = load_accounts_store().unwrap_or_default();
    let history = load_history().unwrap_or_default();

    let app_running = proc_check
        .processes
        .iter()
        .any(|p| p.kind == "app" || p.kind == "language_server");
    let ide_running = proc_check.processes.iter().any(|p| p.kind == "ide");

    let (live_oauth, live_source) = read_best_live_oauth(backend).unwrap_or((None, None));
    let live_session = if let Some(ref oauth) = live_oauth {
        let claims = oauth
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
        LiveSessionInfo {
            present: true,
            source: live_source.map(str::to_string),
            email: claims.email,
            display_name: claims.name,
            token_expiry: Some(oauth.token.expiry.clone()),
            has_refresh_token: !oauth.token.refresh_token.trim().is_empty(),
            matched_account_id: matched.map(|m| m.id.clone()),
            matched_account_name: matched.map(|m| m.name.clone()),
        }
    } else {
        LiveSessionInfo {
            present: false,
            source: None,
            email: None,
            display_name: None,
            token_expiry: None,
            has_refresh_token: false,
            matched_account_id: None,
            matched_account_name: None,
        }
    };

    let (brain_conversation_count, brain_last_modified) = count_brain_conversations();
    let total_switches = store
        .accounts
        .iter()
        .map(|a| a.switch_count)
        .sum::<u64>()
        .max(history.len() as u64);

    let data_dir = get_data_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    SurfaceDiagnostics {
        app_installed: installs.app_path.is_some(),
        app_path: installs.app_path.map(|p| p.to_string_lossy().to_string()),
        app_running,
        ide_installed: installs.ide_path.is_some(),
        ide_path: installs.ide_path.map(|p| p.to_string_lossy().to_string()),
        ide_running,
        cli_installed: installs.cli_path.is_some(),
        cli_path: installs.cli_path.map(|p| p.to_string_lossy().to_string()),
        cli_session_initialized: backend.cli_session_exists(),
        running_processes: proc_check.processes,
        credential_store_present: live_oauth.is_some(),
        live_session,
        brain_conversation_count,
        brain_last_modified,
        total_accounts: store.accounts.len(),
        total_switches,
        data_dir,
    }
}

fn count_brain_conversations() -> (usize, Option<DateTime<Utc>>) {
    let Ok(home) = get_home_dir() else {
        return (0, None);
    };
    let brain_dir = home.join(".gemini").join("antigravity").join("brain");
    if !brain_dir.is_dir() {
        return (0, None);
    }
    let Ok(entries) = fs::read_dir(&brain_dir) else {
        return (0, None);
    };

    let mut count = 0usize;
    let mut latest: Option<DateTime<Utc>> = None;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                count += 1;
                if let Ok(modified) = meta.modified() {
                    if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                        if let Some(dt) = DateTime::<Utc>::from_timestamp(dur.as_secs() as i64, 0) {
                            latest = Some(match latest {
                                Some(prev) if prev > dt => prev,
                                _ => dt,
                            });
                        }
                    }
                }
            }
        }
    }
    (count, latest)
}
