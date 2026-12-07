//! Quota analytics (combined capacity, burn rate & ETA, reset timeline),
//! smart rotation queue, Windows desktop notifications (low quota, reset alarm, re-auth),
//! and scheduled encrypted auto-backups.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Duration, Utc};

use crate::auth::{backup, dpapi};
use crate::types::{
    AccountsStore, AlertState, AppSettings, AuthData, AuthMode, AutoBackupStatus,
    BurnRateEstimate, LanguageMode, QuotaAnalytics, QuotaSnapshot, ResetTimelineItem,
    StoredAccount,
};

const AUTO_BACKUP_PREFIX: &str = "antigravity-switcher-auto-";
const AUTO_BACKUP_EXT: &str = ".agysw";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaNotification {
    pub kind: String,
    pub title: String,
    pub body: String,
}

fn account_has_refresh_token(acc: &StoredAccount) -> bool {
    match &acc.auth_data {
        AuthData::GoogleOAuth { refresh_token, .. } => !refresh_token.trim().is_empty(),
        _ => false,
    }
}

/// Returns the governing remaining percentage for the requested pool ("gemini", "claude", "balanced").
pub fn score_account_for_pool(acc: &StoredAccount, pool: &str) -> Option<f64> {
    let q = acc.cached_quota.as_ref()?;
    if q.needs_reauth || q.is_forbidden {
        return None;
    }
    let min_opt = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    };
    let gemini = min_opt(q.five_hour_remaining_percent, q.weekly_remaining_percent);
    let claude = min_opt(
        q.claude_gpt_5h_remaining_percent,
        q.claude_gpt_weekly_remaining_percent,
    );

    match pool.trim().to_ascii_lowercase().as_str() {
        "gemini" => gemini,
        "claude" | "claude_gpt" | "gpt" | "3p" => claude,
        _ => q.effective_remaining_percent.or_else(|| min_opt(gemini, claude)),
    }
}

/// Smart Rotation Queue: walks Google OAuth accounts in `(pinned desc, order asc)` order
/// starting right after the currently active account, wrapping around circularly,
/// skipping active, needs_reauth, forbidden, or accounts at/below `min_percent`.
pub fn pick_next_ready_account<'a>(
    store: &'a AccountsStore,
    pool: &str,
    min_percent: f64,
) -> Option<&'a StoredAccount> {
    let mut ordered: Vec<&StoredAccount> = store
        .accounts
        .iter()
        .filter(|a| a.auth_mode == AuthMode::GoogleOAuth)
        .collect();
    if ordered.is_empty() {
        return None;
    }
    ordered.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(a.order.cmp(&b.order)));

    let active_idx = store
        .active_account_id
        .as_deref()
        .and_then(|aid| ordered.iter().position(|a| a.id == aid));

    let len = ordered.len();
    let start = active_idx.map(|i| (i + 1) % len).unwrap_or(0);

    for offset in 0..len {
        let acc = ordered[(start + offset) % len];
        if store.active_account_id.as_deref() == Some(acc.id.as_str()) {
            continue;
        }
        if !account_has_refresh_token(acc) {
            continue;
        }
        if let Some(ref q) = acc.cached_quota {
            if q.needs_reauth || q.is_forbidden {
                continue;
            }
            if let Some(score) = score_account_for_pool(acc, pool) {
                if score <= min_percent {
                    continue;
                }
            }
        }
        return Some(acc);
    }
    None
}

/// Picks the highest-quota ready account for the given pool, optionally excluding an account ID.
pub fn pick_best_account_for_pool<'a>(
    store: &'a AccountsStore,
    pool: &str,
    exclude_id: Option<&str>,
) -> Option<(&'a StoredAccount, f64)> {
    let mut best: Option<(&StoredAccount, f64)> = None;
    for acc in &store.accounts {
        if acc.auth_mode != AuthMode::GoogleOAuth {
            continue;
        }
        if exclude_id == Some(acc.id.as_str()) {
            continue;
        }
        if !account_has_refresh_token(acc) {
            continue;
        }
        let Some(score) = score_account_for_pool(acc, pool) else {
            continue;
        };
        match best {
            Some((_, b_score)) if b_score >= score => {}
            _ => best = Some((acc, score)),
        }
    }
    best
}

fn estimate_burn_rate(
    pool_name: &str,
    current_percent: Option<f64>,
    samples: &[(DateTime<Utc>, f64)],
) -> Option<BurnRateEstimate> {
    let current = current_percent?;
    if samples.len() < 2 {
        return Some(BurnRateEstimate {
            pool: pool_name.to_string(),
            current_percent: current,
            percent_per_hour: 0.0,
            eta_minutes: None,
            sample_count: samples.len(),
        });
    }

    let mut total_drop = 0.0_f64;
    let mut total_hours = 0.0_f64;
    for pair in samples.windows(2) {
        let (t1, v1) = pair[0];
        let (t2, v2) = pair[1];
        let dt_secs = (t2 - t1).num_seconds();
        if dt_secs <= 30 || dt_secs > 6 * 3600 {
            continue;
        }
        let drop = v1 - v2;
        if drop > 0.0 {
            total_drop += drop;
            total_hours += (dt_secs as f64) / 3600.0;
        }
    }

    if total_drop < 0.5 || total_hours < 0.01 {
        return Some(BurnRateEstimate {
            pool: pool_name.to_string(),
            current_percent: current,
            percent_per_hour: 0.0,
            eta_minutes: None,
            sample_count: samples.len(),
        });
    }

    let rate = ((total_drop / total_hours) * 10.0).round() / 10.0;
    let eta = if rate > 0.1 && current > 0.0 {
        Some(((current / rate) * 60.0).round() as i64)
    } else if current <= 0.0 {
        Some(0)
    } else {
        None
    };

    Some(BurnRateEstimate {
        pool: pool_name.to_string(),
        current_percent: current,
        percent_per_hour: rate,
        eta_minutes: eta,
        sample_count: samples.len(),
    })
}

pub fn compute_quota_analytics(
    store: &AccountsStore,
    snapshots: &[QuotaSnapshot],
    now: DateTime<Utc>,
) -> QuotaAnalytics {
    let mut healthy_account_count = 0usize;
    let mut combined_gemini_5h = 0.0_f64;
    let mut combined_gemini_weekly = 0.0_f64;
    let mut combined_claude_5h = 0.0_f64;
    let mut combined_claude_weekly = 0.0_f64;
    let mut reset_timeline: Vec<ResetTimelineItem> = Vec::new();

    for acc in &store.accounts {
        if acc.auth_mode != AuthMode::GoogleOAuth {
            continue;
        }
        let Some(ref q) = acc.cached_quota else {
            continue;
        };
        if q.needs_reauth || q.is_forbidden {
            continue;
        }

        let has_any = q.five_hour_remaining_percent.is_some()
            || q.weekly_remaining_percent.is_some()
            || q.claude_gpt_5h_remaining_percent.is_some()
            || q.claude_gpt_weekly_remaining_percent.is_some();
        if has_any {
            healthy_account_count += 1;
        }

        if let Some(v) = q.five_hour_remaining_percent {
            combined_gemini_5h += v;
        }
        if let Some(v) = q.weekly_remaining_percent {
            combined_gemini_weekly += v;
        }
        if let Some(v) = q.claude_gpt_5h_remaining_percent {
            combined_claude_5h += v;
        }
        if let Some(v) = q.claude_gpt_weekly_remaining_percent {
            combined_claude_weekly += v;
        }

        let is_active = store.active_account_id.as_deref() == Some(acc.id.as_str());
        let candidates = [
            ("gemini", "5h", q.five_hour_remaining_percent, &q.five_hour_reset_at),
            ("gemini", "weekly", q.weekly_remaining_percent, &q.weekly_reset_at),
            (
                "claude_gpt",
                "5h",
                q.claude_gpt_5h_remaining_percent,
                &q.claude_gpt_5h_reset_at,
            ),
            (
                "claude_gpt",
                "weekly",
                q.claude_gpt_weekly_remaining_percent,
                &q.claude_gpt_weekly_reset_at,
            ),
        ];

        for (pool, window, pct_opt, reset_opt) in candidates {
            let (Some(pct), Some(reset_str)) = (pct_opt, reset_opt.as_deref()) else {
                continue;
            };
            let Ok(parsed) = DateTime::parse_from_rfc3339(reset_str) else {
                continue;
            };
            let secs = (parsed.with_timezone(&Utc) - now).num_seconds();
            if secs < -300 {
                continue;
            }
            reset_timeline.push(ResetTimelineItem {
                account_id: acc.id.clone(),
                account_name: acc.name.clone(),
                is_active,
                pool: pool.to_string(),
                window: window.to_string(),
                remaining_percent: pct,
                reset_at: reset_str.to_string(),
                seconds_until_reset: secs.max(0),
            });
        }
    }

    reset_timeline.sort_by_key(|item| item.seconds_until_reset);

    let cutoff = now - Duration::hours(6);
    let active_acc = store
        .active_account_id
        .as_deref()
        .and_then(|aid| store.accounts.iter().find(|a| a.id == aid));

    let (active_gemini_burn, active_claude_burn, recent_snapshots) = if let Some(active) = active_acc {
        let mut acct_snaps: Vec<QuotaSnapshot> = snapshots
            .iter()
            .filter(|s| s.account_id == active.id)
            .cloned()
            .collect();
        acct_snaps.sort_by_key(|s| s.timestamp);

        let g_samples: Vec<(DateTime<Utc>, f64)> = acct_snaps
            .iter()
            .filter(|s| s.timestamp >= cutoff)
            .filter_map(|s| s.gemini_5h.map(|v| (s.timestamp, v)))
            .collect();
        let c_samples: Vec<(DateTime<Utc>, f64)> = acct_snaps
            .iter()
            .filter(|s| s.timestamp >= cutoff)
            .filter_map(|s| s.claude_5h.map(|v| (s.timestamp, v)))
            .collect();

        let g_cur = active
            .cached_quota
            .as_ref()
            .and_then(|q| q.five_hour_remaining_percent);
        let c_cur = active
            .cached_quota
            .as_ref()
            .and_then(|q| q.claude_gpt_5h_remaining_percent);

        let g_burn = estimate_burn_rate("gemini", g_cur, &g_samples);
        let c_burn = estimate_burn_rate("claude_gpt", c_cur, &c_samples);

        if acct_snaps.len() > 40 {
            let skip = acct_snaps.len() - 40;
            acct_snaps.drain(0..skip);
        }

        (g_burn, c_burn, acct_snaps)
    } else {
        (None, None, Vec::new())
    };

    QuotaAnalytics {
        healthy_account_count,
        combined_gemini_5h: combined_gemini_5h.round(),
        combined_gemini_weekly: combined_gemini_weekly.round(),
        combined_claude_5h: combined_claude_5h.round(),
        combined_claude_weekly: combined_claude_weekly.round(),
        active_gemini_burn,
        active_claude_burn,
        reset_timeline,
        recent_snapshots,
    }
}

/// Evaluates Low Quota, Reset Alarm, and Proactive Re-auth transitions cleanly without spamming.
pub fn evaluate_quota_alerts(
    store: &AccountsStore,
    settings: &AppSettings,
    state: &mut AlertState,
) -> Vec<QuotaNotification> {
    let mut out = Vec::new();
    let is_ar = settings.language == LanguageMode::Ar;
    let threshold = settings.low_quota_alert_percent as f64;

    for acc in &store.accounts {
        if acc.auth_mode != AuthMode::GoogleOAuth {
            continue;
        }
        let Some(ref q) = acc.cached_quota else {
            continue;
        };

        let rec = state.per_account.entry(acc.id.clone()).or_default();

        // 1. Proactive Re-auth check
        if q.needs_reauth || q.is_forbidden {
            if settings.notify_on_reauth && !rec.reauth_alert_sent {
                out.push(QuotaNotification {
                    kind: "reauth".to_string(),
                    title: if is_ar {
                        format!("إعادة توثيق مطلوبة: {}", acc.name)
                    } else {
                        format!("Re-authentication Needed: {}", acc.name)
                    },
                    body: if is_ar {
                        "انتهت صلاحية التوكن لهذا الحساب. افتح Antigravity Switcher واضغط إعادة التوثيق بضغطة واحدة.".to_string()
                    } else {
                        "This account's OAuth session expired. Open Antigravity Switcher and click Re-authenticate.".to_string()
                    },
                });
                rec.reauth_alert_sent = true;
            }
            continue;
        } else {
            rec.reauth_alert_sent = false;
        }

        // 2. Reset Alarm: previously exhausted (<= 5%) and now recovered (>= 80%)
        if settings.notify_on_reset {
            let checks = [
                (rec.last_gemini_5h, q.five_hour_remaining_percent, "Gemini", "5h"),
                (rec.last_gemini_weekly, q.weekly_remaining_percent, "Gemini", "Weekly"),
                (rec.last_claude_5h, q.claude_gpt_5h_remaining_percent, "Claude & GPT", "5h"),
                (
                    rec.last_claude_weekly,
                    q.claude_gpt_weekly_remaining_percent,
                    "Claude & GPT",
                    "Weekly",
                ),
            ];
            for (prev_opt, cur_opt, pool_label, win_label) in checks {
                if let (Some(prev_val), Some(cur_val)) = (prev_opt, cur_opt) {
                    if prev_val <= 5.0 && cur_val >= 80.0 {
                        out.push(QuotaNotification {
                            kind: "reset".to_string(),
                            title: if is_ar {
                                format!("تجدّد الرصيد: {}", acc.name)
                            } else {
                                format!("Quota Reset Ready: {}", acc.name)
                            },
                            body: if is_ar {
                                format!(
                                    "رصيد {pool_label} ({win_label}) عاد إلى {:.0}% وجاهز للاستخدام الآن.",
                                    cur_val
                                )
                            } else {
                                format!(
                                    "{pool_label} ({win_label}) limit recovered to {:.0}% and is ready to use.",
                                    cur_val
                                )
                            },
                        });
                    }
                }
            }
        }

        // 3. Low Quota Alert for Active Account
        let is_active = store.active_account_id.as_deref() == Some(acc.id.as_str());
        if is_active && settings.notify_on_low_quota && settings.low_quota_alert_percent > 0 {
            let lowest = [
                q.five_hour_remaining_percent,
                q.weekly_remaining_percent,
                q.claude_gpt_5h_remaining_percent,
                q.claude_gpt_weekly_remaining_percent,
            ]
            .into_iter()
            .flatten()
            .fold(None::<f64>, |acc_min, v| {
                Some(acc_min.map_or(v, |m| m.min(v)))
            });

            if let Some(low_val) = lowest {
                if low_val <= threshold {
                    if !rec.low_alert_sent {
                        let suggestion =
                            pick_best_account_for_pool(store, "balanced", Some(&acc.id)).map(
                                |(alt, pct)| {
                                    if is_ar {
                                        format!(" المقترح البديل: {} ({:.0}%).", alt.name, pct)
                                    } else {
                                        format!(" Suggested switch: {} ({:.0}%).", alt.name, pct)
                                    }
                                },
                            );
                        out.push(QuotaNotification {
                            kind: "low_quota".to_string(),
                            title: if is_ar {
                                format!("تنبيه انخفاض الرصيد: {}", acc.name)
                            } else {
                                format!("Low Quota Alert: {}", acc.name)
                            },
                            body: if is_ar {
                                format!(
                                    "وصل الرصيد المتبقي إلى {:.0}%.{}",
                                    low_val,
                                    suggestion.unwrap_or_default()
                                )
                            } else {
                                format!(
                                    "Remaining quota dropped to {:.0}%.{}",
                                    low_val,
                                    suggestion.unwrap_or_default()
                                )
                            },
                        });
                        rec.low_alert_sent = true;
                    }
                } else if low_val >= threshold + 10.0 {
                    rec.low_alert_sent = false;
                }
            }
        }

        // Update persisted state values
        if q.five_hour_remaining_percent.is_some() {
            rec.last_gemini_5h = q.five_hour_remaining_percent;
        }
        if q.weekly_remaining_percent.is_some() {
            rec.last_gemini_weekly = q.weekly_remaining_percent;
        }
        if q.claude_gpt_5h_remaining_percent.is_some() {
            rec.last_claude_5h = q.claude_gpt_5h_remaining_percent;
        }
        if q.claude_gpt_weekly_remaining_percent.is_some() {
            rec.last_claude_weekly = q.claude_gpt_weekly_remaining_percent;
        }
    }

    out
}

#[cfg_attr(test, allow(dead_code))]
fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Dispatches a native Windows 10/11 Action Center Toast notification asynchronously
/// without blocking the caller or flashing any console window.
pub fn dispatch_windows_notification(title: &str, body: &str) {
    #[cfg(all(target_os = "windows", not(test)))]
    {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        use std::os::windows::process::CommandExt;

        let safe_title = xml_escape(title);
        let safe_body = xml_escape(body);
        let ps_script = format!(
            r#"$ErrorActionPreference='SilentlyContinue';
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null;
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument;
$xml.LoadXml('<toast><visual><binding template="ToastGeneric"><text>{safe_title}</text><text>{safe_body}</text></binding></visual></toast>');
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml);
$notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\WindowsPowerShell\v1.0\powershell.exe');
$notifier.Show($toast);"#
        );

        let utf16: Vec<u8> = ps_script
            .encode_utf16()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        let encoded = STANDARD.encode(utf16);

        std::thread::spawn(move || {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-EncodedCommand",
                    &encoded,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        });
    }
    #[cfg(not(all(target_os = "windows", not(test))))]
    {
        let _ = (title, body);
    }
}

/// Executes a scheduled encrypted `.agysw` auto-backup and prunes old files beyond `keep_count`.
pub fn run_scheduled_auto_backup(
    store: &AccountsStore,
    settings: &AppSettings,
    force: bool,
    now: DateTime<Utc>,
) -> Result<AutoBackupStatus> {
    if !force && !settings.auto_backup_enabled {
        return Ok(AutoBackupStatus {
            ran: false,
            file_path: None,
            account_count: store.accounts.len(),
            pruned_count: 0,
            timestamp: now,
            message: "Auto-backup is disabled.".to_string(),
        });
    }

    let dir_str = settings
        .auto_backup_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("Auto-backup folder is not configured.")?;

    let enc_pass = settings
        .auto_backup_passphrase_dpapi
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("Auto-backup encryption passphrase is not set.")?;

    if !force {
        if let Some(last) = settings.auto_backup_last_at {
            let interval_hours = settings.auto_backup_interval_hours.max(1) as i64;
            if now - last < Duration::hours(interval_hours) {
                return Ok(AutoBackupStatus {
                    ran: false,
                    file_path: None,
                    account_count: store.accounts.len(),
                    pruned_count: 0,
                    timestamp: now,
                    message: "Auto-backup is not due yet.".to_string(),
                });
            }
        }
    }

    let passphrase = dpapi::unprotect_secret(enc_pass)
        .context("Failed to decrypt stored auto-backup passphrase")?;
    if passphrase.trim().len() < 4 {
        bail!("Auto-backup passphrase must be at least 4 characters.");
    }

    let dir = PathBuf::from(dir_str);
    fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create auto-backup folder {}", dir.display()))?;

    let stamp = now.format("%Y%m%d-%H%M%S");
    let target_file = dir.join(format!("{AUTO_BACKUP_PREFIX}{stamp}{AUTO_BACKUP_EXT}"));
    let bytes = backup::export_encrypted_bytes(store, &passphrase)?;
    crate::auth::storage::write_atomic(&target_file, &bytes)?;
    let count = store.accounts.len();

    let keep = settings.auto_backup_keep_count.max(1) as usize;
    let pruned = prune_old_auto_backups(&dir, keep)?;

    Ok(AutoBackupStatus {
        ran: true,
        file_path: Some(target_file.to_string_lossy().to_string()),
        account_count: count,
        pruned_count: pruned,
        timestamp: now,
        message: format!("Saved encrypted backup ({count} accounts)."),
    })
}

fn prune_old_auto_backups(dir: &Path, keep: usize) -> Result<usize> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| {
                        n.starts_with(AUTO_BACKUP_PREFIX) && n.ends_with(AUTO_BACKUP_EXT)
                    })
        })
        .collect();

    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    let mut pruned = 0usize;
    if files.len() > keep {
        for old in &files[keep..] {
            if fs::remove_file(old).is_ok() {
                pruned += 1;
            }
        }
    }
    Ok(pruned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::AccountQuota;

    fn make_acc(
        id: &str,
        name: &str,
        order: i64,
        g5: Option<f64>,
        gw: Option<f64>,
        c5: Option<f64>,
        cw: Option<f64>,
        needs_reauth: bool,
    ) -> StoredAccount {
        let now = Utc::now();
        let eff = match (g5, gw) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        StoredAccount {
            id: id.into(),
            name: name.into(),
            email: Some(format!("{id}@example.com")),
            display_name: Some(name.into()),
            avatar_url: None,
            auth_mode: AuthMode::GoogleOAuth,
            plan_label: Some("Google AI Pro".into()),
            tags: Vec::new(),
            notes: String::new(),
            color: "#4f46e5".into(),
            pinned: false,
            order,
            auth_data: AuthData::GoogleOAuth {
                access_token: "at".into(),
                refresh_token: "rt".into(),
                token_type: "Bearer".into(),
                expiry: (now + Duration::hours(1)).to_rfc3339(),
                id_token: None,
                auth_method: "consumer".into(),
            },
            cached_quota: Some(AccountQuota {
                fetched_at: now,
                subscription_tier: Some("Google AI Pro".into()),
                project_id: None,
                five_hour_remaining_percent: g5,
                five_hour_reset_at: Some((now + Duration::hours(2)).to_rfc3339()),
                weekly_remaining_percent: gw,
                weekly_reset_at: Some((now + Duration::days(3)).to_rfc3339()),
                claude_gpt_5h_remaining_percent: c5,
                claude_gpt_5h_reset_at: None,
                claude_gpt_weekly_remaining_percent: cw,
                claude_gpt_weekly_reset_at: None,
                effective_remaining_percent: eff,
                buckets: Vec::new(),
                models: Vec::new(),
                is_forbidden: false,
                needs_reauth,
                error: None,
            }),
            created_at: now,
            last_used_at: Some(now),
            last_synced_at: Some(now),
            switch_count: 0,
        }
    }

    #[test]
    fn rotation_queue_skips_active_low_and_reauth_accounts() {
        let store = AccountsStore {
            version: 1,
            active_account_id: Some("a1".into()),
            previous_account_id: None,
            accounts: vec![
                make_acc("a1", "One", 0, Some(80.0), Some(90.0), Some(100.0), Some(100.0), false),
                make_acc("a2", "Two Low", 1, Some(10.0), Some(50.0), Some(100.0), Some(100.0), false),
                make_acc("a3", "Three Expired", 2, Some(90.0), Some(90.0), Some(90.0), Some(90.0), true),
                make_acc("a4", "Four Ready", 3, Some(85.0), Some(70.0), Some(95.0), Some(95.0), false),
            ],
        };

        let next_bal = pick_next_ready_account(&store, "balanced", 15.0).unwrap();
        assert_eq!(next_bal.id, "a4");

        // For Claude pool, a2 actually has 100% Claude even though Gemini is low!
        let next_claude = pick_next_ready_account(&store, "claude", 15.0).unwrap();
        assert_eq!(next_claude.id, "a2");
    }

    #[test]
    fn analytics_computes_combined_capacity_burn_rate_and_reset_timeline() {
        let now = Utc::now();
        let store = AccountsStore {
            version: 1,
            active_account_id: Some("a1".into()),
            previous_account_id: None,
            accounts: vec![
                make_acc("a1", "Active", 0, Some(60.0), Some(80.0), Some(100.0), Some(100.0), false),
                make_acc("a2", "Backup", 1, Some(100.0), Some(90.0), Some(100.0), Some(100.0), false),
            ],
        };

        let snapshots = vec![
            QuotaSnapshot {
                timestamp: now - Duration::hours(2),
                account_id: "a1".into(),
                gemini_5h: Some(100.0),
                gemini_weekly: Some(90.0),
                claude_5h: Some(100.0),
                claude_weekly: Some(100.0),
            },
            QuotaSnapshot {
                timestamp: now - Duration::hours(1),
                account_id: "a1".into(),
                gemini_5h: Some(80.0),
                gemini_weekly: Some(85.0),
                claude_5h: Some(100.0),
                claude_weekly: Some(100.0),
            },
            QuotaSnapshot {
                timestamp: now,
                account_id: "a1".into(),
                gemini_5h: Some(60.0),
                gemini_weekly: Some(80.0),
                claude_5h: Some(100.0),
                claude_weekly: Some(100.0),
            },
        ];

        let analytics = compute_quota_analytics(&store, &snapshots, now);
        assert_eq!(analytics.healthy_account_count, 2);
        assert_eq!(analytics.combined_gemini_5h, 160.0);
        assert_eq!(analytics.combined_claude_5h, 200.0);
        let g_burn = analytics.active_gemini_burn.unwrap();
        assert_eq!(g_burn.percent_per_hour, 20.0);
        assert_eq!(g_burn.eta_minutes, Some(180)); // 60% / 20%/hr = 3h = 180m
        assert!(!analytics.reset_timeline.is_empty());
        assert!(
            analytics.reset_timeline[0].seconds_until_reset
                <= analytics.reset_timeline.last().unwrap().seconds_until_reset
        );
    }

    #[test]
    fn alerts_fire_once_for_low_quota_reset_alarm_and_reauth() {
        let mut settings = AppSettings::default();
        settings.low_quota_alert_percent = 15;
        let mut state = AlertState::default();

        // 1) Initial exhausted active account -> fires low quota suggesting a2
        let store1 = AccountsStore {
            version: 1,
            active_account_id: Some("a1".into()),
            previous_account_id: None,
            accounts: vec![
                make_acc("a1", "Main", 0, Some(0.0), Some(50.0), Some(100.0), Some(100.0), false),
                make_acc("a2", "Alt", 1, Some(95.0), Some(95.0), Some(100.0), Some(100.0), false),
            ],
        };
        let n1 = evaluate_quota_alerts(&store1, &settings, &mut state);
        assert_eq!(n1.len(), 1);
        assert_eq!(n1[0].kind, "low_quota");
        assert!(n1[0].body.contains("Alt"));

        // Second evaluation with same state must NOT spam
        let n1_dup = evaluate_quota_alerts(&store1, &settings, &mut state);
        assert!(n1_dup.is_empty());

        // 2) a1 resets back to 100% -> Reset Alarm fires! And a2 expires -> Reauth fires!
        let store2 = AccountsStore {
            version: 1,
            active_account_id: Some("a1".into()),
            previous_account_id: None,
            accounts: vec![
                make_acc("a1", "Main", 0, Some(100.0), Some(50.0), Some(100.0), Some(100.0), false),
                make_acc("a2", "Alt", 1, Some(95.0), Some(95.0), Some(100.0), Some(100.0), true),
            ],
        };
        let n2 = evaluate_quota_alerts(&store2, &settings, &mut state);
        assert!(n2.iter().any(|n| n.kind == "reset"));
        assert!(n2.iter().any(|n| n.kind == "reauth"));
    }

    #[test]
    fn scheduled_auto_backup_writes_and_prunes_old_files() {
        let tmp = std::env::temp_dir().join(format!("agysw-autobak-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let store = AccountsStore {
            version: 1,
            active_account_id: Some("a1".into()),
            previous_account_id: None,
            accounts: vec![make_acc(
                "a1",
                "Main",
                0,
                Some(80.0),
                Some(80.0),
                Some(100.0),
                Some(100.0),
                false,
            )],
        };
        let mut settings = AppSettings::default();
        settings.auto_backup_enabled = true;
        settings.auto_backup_dir = Some(tmp.to_string_lossy().to_string());
        settings.auto_backup_keep_count = 2;
        settings.auto_backup_passphrase_dpapi =
            Some(dpapi::protect_secret("secret-pass-123").unwrap());

        let t0 = Utc::now();
        let r1 = run_scheduled_auto_backup(&store, &settings, true, t0 - Duration::hours(48)).unwrap();
        assert!(r1.ran);
        let r2 = run_scheduled_auto_backup(&store, &settings, true, t0 - Duration::hours(24)).unwrap();
        assert!(r2.ran);
        let r3 = run_scheduled_auto_backup(&store, &settings, true, t0).unwrap();
        assert!(r3.ran);
        assert_eq!(r3.pruned_count, 1);

        let remaining: Vec<_> = fs::read_dir(&tmp).unwrap().filter_map(|e| e.ok()).collect();
        assert_eq!(remaining.len(), 2);

        let _ = fs::remove_dir_all(&tmp);
    }
}
