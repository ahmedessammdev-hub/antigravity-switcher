pub mod auth;
pub mod commands;
#[cfg(desktop)]
pub mod tray;
pub mod types;
#[cfg(desktop)]
pub mod updater;

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, WindowEvent};

pub fn register_global_shortcut(app: &AppHandle, shortcut: Option<&str>) -> Result<(), String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
        let gs = app.global_shortcut();
        let _ = gs.unregister_all();
        if let Some(combo) = shortcut.map(str::trim).filter(|s| !s.is_empty()) {
            gs.on_shortcut(combo, |app_handle, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    tray::show_tray_near_corner(app_handle);
                }
            })
            .map_err(|e| format!("Failed to register global shortcut '{combo}': {e}"))?;
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = commands::restore_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            #[cfg(desktop)]
            {
                let settings = auth::storage::load_settings().unwrap_or_default();
                tray::setup(app.handle())?;
                let _ = register_global_shortcut(app.handle(), settings.global_shortcut.as_deref());

                if settings.start_minimized {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.hide();
                    }
                }

                // Background quota auto-refresh scheduler (with immediate startup check for unchecked accounts)
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let needs_initial = auth::storage::load_accounts_store()
                        .map(|s| {
                            s.accounts.iter().any(|a| {
                                a.auth_mode == types::AuthMode::GoogleOAuth
                                    && match a.cached_quota.as_ref() {
                                        None => true,
                                        Some(q) => {
                                            !q.needs_reauth
                                                && !q.is_forbidden
                                                && (q.effective_remaining_percent.is_none()
                                                    || (q.claude_gpt_5h_remaining_percent.is_none()
                                                        && q.claude_gpt_weekly_remaining_percent
                                                            .is_none()))
                                        }
                                    }
                            })
                        })
                        .unwrap_or(false);
                    if needs_initial && commands::op_refresh_all_quotas().await.is_ok() {
                        let _ = handle.emit(commands::ACCOUNTS_CHANGED_EVENT, ());
                        let _ = handle.emit(commands::TRAY_REFRESH_EVENT, ());
                        let _ = tray::refresh_menu(&handle);
                    }

                    // Auto-start 5h sessions on launch for idle 100% accounts (like Codex Switcher warm-up)
                    let launch_settings = auth::storage::load_settings().unwrap_or_default();
                    if launch_settings.auto_warmup_on_launch {
                        if let Ok(outcomes) = commands::op_warmup_all_accounts(false).await {
                            if outcomes.iter().any(|o| !o.warmed_pools.is_empty()) {
                                let _ = handle.emit(commands::ACCOUNTS_CHANGED_EVENT, ());
                                let _ = handle.emit(commands::TRAY_REFRESH_EVENT, ());
                                let _ = tray::refresh_menu(&handle);
                            }
                        }
                    }

                    let mut elapsed_full_secs: u64 = 0;
                    let mut elapsed_live_secs: u64 = 0;
                    let mut elapsed_update_secs: u64 = 0;
                    let mut initial_update_checked = false;
                    let mut last_notified_update_version: Option<String> = None;
                    let mut ticker = tokio::time::interval(Duration::from_secs(30));
                    ticker.tick().await;
                    loop {
                        ticker.tick().await;
                        elapsed_full_secs += 30;
                        elapsed_live_secs += 30;
                        elapsed_update_secs += 30;
                        let current = auth::storage::load_settings().unwrap_or_default();

                        // Signed GitHub update check (5s+ after startup, then every 6 hours)
                        if current.auto_check_updates
                            && (!initial_update_checked || elapsed_update_secs >= 21_600)
                        {
                            initial_update_checked = true;
                            elapsed_update_secs = 0;
                            if let Ok(info) = updater::check_update(&handle, true).await {
                                if info.available && !info.skipped {
                                    let _ = handle.emit(updater::UPDATE_AVAILABLE_EVENT, &info);
                                    if let Some(ref latest_ver) = info.latest_version {
                                        if last_notified_update_version.as_deref()
                                            != Some(latest_ver.as_str())
                                        {
                                            last_notified_update_version = Some(latest_ver.clone());
                                            let is_ar =
                                                current.language == types::LanguageMode::Ar;
                                            let (title, body) = if is_ar {
                                                (
                                                    format!("تحديث جديد متاح v{latest_ver}"),
                                                    "افتح Antigravity Switcher واضغط تحديث الآن للتثبيت التلقائي بضغطة واحدة.".to_string(),
                                                )
                                            } else {
                                                (
                                                    format!("Update Available: v{latest_ver}"),
                                                    "Open Antigravity Switcher and click Update Now to install automatically.".to_string(),
                                                )
                                            };
                                            auth::analytics::dispatch_windows_notification(
                                                &title, &body,
                                            );
                                        }
                                    }
                                }
                            }
                        }

                        // Scheduled encrypted auto-backup check
                        if current.auto_backup_enabled {
                            if let Ok(status) = commands::op_run_auto_backup(false) {
                                if status.ran {
                                    if let Ok(updated) = commands::op_get_settings() {
                                        let _ = handle.emit(commands::SETTINGS_CHANGED_EVENT, &updated);
                                    }
                                }
                            }
                        }

                        // Fast live active-account quota & token polling (no manual Refresh needed!)
                        let live_interval = current.live_poll_seconds.max(30) as u64;
                        if current.live_poll_seconds > 0 && elapsed_live_secs >= live_interval {
                            elapsed_live_secs = 0;
                            if let Ok(Some(_)) = commands::op_poll_active_live_quota().await {
                                let _ = handle.emit(commands::ACCOUNTS_CHANGED_EVENT, ());
                                let _ = handle.emit(commands::TRAY_REFRESH_EVENT, ());
                                let _ = tray::refresh_menu(&handle);
                            }
                        }

                        // Full all-accounts quota sync + post-reset 5h auto-warmup
                        if current.auto_refresh_minutes == 0 {
                            elapsed_full_secs = 0;
                            continue;
                        }
                        let interval_secs = (current.auto_refresh_minutes as u64) * 60;
                        if elapsed_full_secs >= interval_secs {
                            elapsed_full_secs = 0;
                            if commands::op_refresh_all_quotas().await.is_ok() {
                                if current.auto_warmup_on_reset {
                                    let _ = commands::op_warmup_all_accounts(false).await;
                                }
                                let _ = handle.emit(commands::ACCOUNTS_CHANGED_EVENT, ());
                                let _ = handle.emit(commands::TRAY_REFRESH_EVENT, ());
                                let _ = tray::refresh_menu(&handle);
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_accounts,
            commands::get_active_account,
            commands::capture_active_account,
            commands::start_oauth_login,
            commands::complete_oauth_login,
            commands::submit_oauth_callback,
            commands::cancel_oauth_login,
            commands::refresh_account_token,
            commands::fetch_account_quota,
            commands::refresh_all_quotas,
            commands::record_switch_reopen,
            commands::get_account_cli_snippet,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            commands::add_api_key_account,
            commands::add_gcp_adc_account,
            commands::import_oauth_token_file,
            commands::update_account,
            commands::rename_account,
            commands::toggle_pin_account,
            commands::delete_account,
            commands::reorder_accounts,
            commands::switch_account,
            commands::rollback_account,
            commands::sync_active_account,
            commands::prepare_new_signin,
            commands::poll_live_session,
            commands::check_processes,
            commands::close_processes,
            commands::reopen_apps,
            commands::launch_antigravity_app,
            commands::get_diagnostics,
            commands::get_switch_history,
            commands::clear_switch_history,
            commands::get_settings,
            commands::update_settings,
            commands::get_quota_analytics,
            commands::get_next_ready_account,
            commands::switch_next_ready,
            commands::set_auto_backup_passphrase,
            commands::run_auto_backup_now,
            commands::send_test_notification,
            commands::poll_active_live_quota,
            commands::warmup_account,
            commands::warmup_all_accounts,
            commands::warmup_accounts,
            commands::toggle_hud_window,
            commands::set_hud_visible,
            commands::get_hud_visible,
            commands::export_encrypted_backup,
            commands::import_encrypted_backup,
            commands::export_slim_text,
            commands::import_slim_text,
            commands::open_main_window,
            commands::hide_tray_window,
            commands::quit_app,
            commands::check_for_update,
            commands::download_and_install_update,
            commands::skip_update_version,
            commands::get_app_version,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Antigravity Switcher");
}
