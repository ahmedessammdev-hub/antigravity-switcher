//! Signed GitHub Releases Auto-Updater powered by `tauri-plugin-updater` v2.

use anyhow::{Context, Result};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

use crate::auth::storage::load_settings;
use crate::types::{UpdateDownloadProgress, UpdateInfo};

pub const UPDATE_AVAILABLE_EVENT: &str = "update-available";
pub const UPDATE_PROGRESS_EVENT: &str = "update-download-progress";

pub fn normalize_version_tag(v: &str) -> String {
    v.trim().trim_start_matches('v').trim_start_matches('V').to_string()
}

pub fn is_version_skipped(latest: &str, skipped: Option<&str>) -> bool {
    let Some(sk) = skipped else {
        return false;
    };
    let n_latest = normalize_version_tag(latest);
    let n_skipped = normalize_version_tag(sk);
    !n_latest.is_empty() && n_latest == n_skipped
}

pub fn build_latest_json_manifest(
    version: &str,
    notes: &str,
    pub_date: &str,
    download_url: &str,
    signature: &str,
) -> serde_json::Value {
    serde_json::json!({
        "version": normalize_version_tag(version),
        "notes": notes,
        "pub_date": pub_date,
        "platforms": {
            "windows-x86_64": {
                "signature": signature.trim(),
                "url": download_url.trim(),
            }
        }
    })
}

pub async fn check_update(app: &AppHandle, respect_skipped: bool) -> Result<UpdateInfo> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let settings = load_settings().unwrap_or_default();
    let updater = app.updater().context("Updater plugin not initialized")?;
    let maybe_update = updater.check().await.context("Failed to check for updates")?;

    match maybe_update {
        Some(update) => {
            let latest = normalize_version_tag(&update.version);
            let skipped = respect_skipped
                && is_version_skipped(&latest, settings.skipped_update_version.as_deref());
            Ok(UpdateInfo {
                available: true,
                current_version: current,
                latest_version: Some(latest),
                notes: update.body.clone(),
                published_at: update.date.map(|d| d.to_string()),
                skipped,
            })
        }
        None => Ok(UpdateInfo {
            available: false,
            current_version: current,
            latest_version: None,
            notes: None,
            published_at: None,
            skipped: false,
        }),
    }
}

pub async fn download_and_install(app: &AppHandle) -> Result<()> {
    let updater = app.updater().context("Updater plugin not initialized")?;
    let update = updater
        .check()
        .await
        .context("Failed to re-verify available update")?
        .context("No newer update is currently available.")?;

    let mut downloaded_total: u64 = 0;
    let handle_progress = app.clone();
    let handle_install = app.clone();

    let _ = app.emit(
        UPDATE_PROGRESS_EVENT,
        UpdateDownloadProgress {
            event: "started".to_string(),
            downloaded: 0,
            total: None,
            percent: Some(0.0),
        },
    );

    update
        .download_and_install(
            move |chunk_len, content_len| {
                downloaded_total = downloaded_total.saturating_add(chunk_len as u64);
                let pct = content_len.and_then(|tot| {
                    if tot > 0 {
                        Some(((downloaded_total as f64 / tot as f64) * 100.0).min(100.0))
                    } else {
                        None
                    }
                });
                let _ = handle_progress.emit(
                    UPDATE_PROGRESS_EVENT,
                    UpdateDownloadProgress {
                        event: "progress".to_string(),
                        downloaded: downloaded_total,
                        total: content_len,
                        percent: pct,
                    },
                );
            },
            move || {
                let _ = handle_install.emit(
                    UPDATE_PROGRESS_EVENT,
                    UpdateDownloadProgress {
                        event: "installing".to_string(),
                        downloaded: 0,
                        total: None,
                        percent: Some(100.0),
                    },
                );
            },
        )
        .await
        .context("Failed to download or verify signed update package")?;

    let _ = app.emit(
        UPDATE_PROGRESS_EVENT,
        UpdateDownloadProgress {
            event: "finished".to_string(),
            downloaded: 0,
            total: None,
            percent: Some(100.0),
        },
    );

    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_skip_normalizes_v_prefix() {
        assert!(is_version_skipped("2.5.0", Some("v2.5.0")));
        assert!(is_version_skipped("v2.5.0", Some("2.5.0")));
        assert!(!is_version_skipped("2.5.1", Some("2.5.0")));
        assert!(!is_version_skipped("2.5.0", None));
    }

    #[test]
    fn latest_json_manifest_matches_tauri_v2_schema() {
        let m = build_latest_json_manifest(
            "v2.4.0",
            "Release notes body",
            "2026-12-07T12:00:00Z",
            "https://github.com/ahmedessammdev-hub/antigravity-switcher/releases/download/v2.4.0/Antigravity-Switcher_2.4.0_x64-setup.exe",
            "sig-base64",
        );
        assert_eq!(m["version"], "2.4.0");
        assert_eq!(m["notes"], "Release notes body");
        assert_eq!(m["pub_date"], "2026-12-07T12:00:00Z");
        assert_eq!(m["platforms"]["windows-x86_64"]["signature"], "sig-base64");
        assert!(m["platforms"]["windows-x86_64"]["url"]
            .as_str()
            .unwrap()
            .ends_with("Antigravity-Switcher_2.4.0_x64-setup.exe"));
    }
}
