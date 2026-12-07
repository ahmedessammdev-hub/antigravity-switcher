use tauri::{
    image::Image,
    menu::{CheckMenuItemBuilder, Menu, MenuItemBuilder, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

use crate::auth::storage::{load_accounts_store, load_settings, save_settings};
use crate::commands::{
    op_capture_active_account_async, op_refresh_all_quotas, op_switch_account_async,
    op_switch_next_ready_async, restore_main_window, ACCOUNTS_CHANGED_EVENT,
    SETTINGS_CHANGED_EVENT, TRAY_REFRESH_EVENT,
};
use crate::types::{AccountsStore, StoredAccount, TrayDisplayMode};

const TRAY_ID: &str = "antigravity-switcher-tray";
const ACCOUNT_PREFIX: &str = "account:";
const NEXT_READY_ID: &str = "next_ready";
const TOGGLE_HUD_ID: &str = "toggle_hud";
const CAPTURE_ID: &str = "capture";
const REFRESH_ALL_ID: &str = "refresh_all";
const OPEN_ID: &str = "open";
const QUIT_ID: &str = "quit";

const TRAY_WIDTH: f64 = 360.0;
const TRAY_HEIGHT: f64 = 490.0;
const HUD_WIDTH: f64 = 304.0;
const HUD_HEIGHT: f64 = 160.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayStatusTone {
    Healthy,
    Warning,
    Critical,
    Neutral,
}

fn active_account_ref(store: &AccountsStore) -> Option<&StoredAccount> {
    let active_id = store.active_account_id.as_deref()?;
    store.accounts.iter().find(|a| a.id == active_id)
}

fn active_status_tone(store: &AccountsStore) -> TrayStatusTone {
    let Some(acc) = active_account_ref(store) else {
        return TrayStatusTone::Neutral;
    };
    let Some(ref q) = acc.cached_quota else {
        return TrayStatusTone::Neutral;
    };
    if q.needs_reauth || q.is_forbidden {
        return TrayStatusTone::Critical;
    }
    let Some(eff) = q.effective_remaining_percent else {
        return if q.error.is_some() {
            TrayStatusTone::Critical
        } else {
            TrayStatusTone::Neutral
        };
    };
    if eff <= 15.0 {
        TrayStatusTone::Critical
    } else if eff <= 40.0 {
        TrayStatusTone::Warning
    } else {
        TrayStatusTone::Healthy
    }
}

/// Formats a live Windows System Tray tooltip showing active account & both quota pools.
/// Safely capped under Windows NOTIFYICONDATAW 127-character limit.
pub fn build_tray_tooltip(store: &AccountsStore) -> String {
    let Some(acc) = active_account_ref(store) else {
        return "Antigravity Switcher v2.2 — No active account".to_string();
    };
    let quota_str = if let Some(ref q) = acc.cached_quota {
        if q.needs_reauth || q.is_forbidden {
            "Re-auth needed".to_string()
        } else {
            let mut segs = Vec::new();
            let g5 = q.five_hour_remaining_percent.map(|p| format!("{:.0}%", p));
            let gw = q.weekly_remaining_percent.map(|p| format!("{:.0}%", p));
            match (g5, gw) {
                (Some(a), Some(b)) => segs.push(format!("Gemini {a}/{b}")),
                (Some(a), None) => segs.push(format!("Gemini {a}")),
                (None, Some(b)) => segs.push(format!("Gemini W:{b}")),
                (None, None) => {}
            }
            let c5 = q.claude_gpt_5h_remaining_percent.map(|p| format!("{:.0}%", p));
            let cw = q.claude_gpt_weekly_remaining_percent.map(|p| format!("{:.0}%", p));
            match (c5, cw) {
                (Some(a), Some(b)) if a == b => segs.push(format!("Claude {a}")),
                (Some(a), Some(b)) => segs.push(format!("Claude {a}/{b}")),
                (Some(a), None) => segs.push(format!("Claude {a}")),
                (None, Some(b)) => segs.push(format!("Claude W:{b}")),
                (None, None) => {}
            }
            if segs.is_empty() {
                "Quota unchecked".to_string()
            } else {
                segs.join(" · ")
            }
        }
    } else {
        "Quota unchecked".to_string()
    };

    let full = format!("{} · {}", acc.name, quota_str);
    let chars: Vec<char> = full.chars().collect();
    if chars.len() > 120 {
        chars[..119].iter().collect::<String>() + "…"
    } else {
        full
    }
}

/// Procedurally renders a crisp 32x32 RGBA tray icon with our brand mark and
/// live status dot (Green = healthy, Amber = warning, Rose = low/re-auth, Slate = unchecked).
fn render_dynamic_tray_icon(tone: TrayStatusTone) -> Image<'static> {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    let dot_rgb: [u8; 3] = match tone {
        TrayStatusTone::Healthy => [52, 211, 153],  // emerald-400
        TrayStatusTone::Warning => [245, 158, 11],  // amber-500
        TrayStatusTone::Critical => [244, 63, 94],  // rose-500
        TrayStatusTone::Neutral => [148, 163, 184], // slate-400
    };

    let set_px = |buf: &mut [u8], x: usize, y: usize, r: u8, g: u8, b: u8, a: u8| {
        if x < SIZE && y < SIZE {
            let i = (y * SIZE + x) * 4;
            buf[i] = r;
            buf[i + 1] = g;
            buf[i + 2] = b;
            buf[i + 3] = a;
        }
    };

    // Rounded indigo tile (x: 1..31, y: 1..31, radius 7)
    for y in 1..(SIZE - 1) {
        for x in 1..(SIZE - 1) {
            let dx = if x < 8 {
                8.0 - x as f32
            } else if x > 23 {
                x as f32 - 23.0
            } else {
                0.0
            };
            let dy = if y < 8 {
                8.0 - y as f32
            } else if y > 23 {
                y as f32 - 23.0
            } else {
                0.0
            };
            if dx * dx + dy * dy <= 7.2 * 7.2 {
                set_px(&mut rgba, x, y, 79, 70, 229, 255); // indigo-600
            }
        }
    }

    // Crisp white "A" monogram
    for y in 7..24 {
        let t = (y - 7) as f32 / 16.0;
        let half_w = 1.2 + t * 6.8;
        let cx = 15.5_f32;
        for x in 6..26 {
            let xf = x as f32;
            let on_left = (xf - (cx - half_w)).abs() <= 1.45;
            let on_right = (xf - (cx + half_w)).abs() <= 1.45;
            let on_bar = (17..=19).contains(&y) && (xf - cx).abs() <= half_w;
            if on_left || on_right || on_bar {
                set_px(&mut rgba, x, y, 255, 255, 255, 255);
            }
        }
    }

    // Accent bar underneath "A"
    for y in 26..28 {
        for x in 8..24 {
            set_px(&mut rgba, x, y, 165, 180, 252, 255); // indigo-300
        }
    }

    // Status dot in top-right corner with dark ring for contrast
    let dcx = 25.0_f32;
    let dcy = 7.0_f32;
    for y in 0..15 {
        for x in 17..SIZE {
            let dist = ((x as f32 - dcx).powi(2) + (y as f32 - dcy).powi(2)).sqrt();
            if dist <= 4.3 {
                set_px(&mut rgba, x, y, dot_rgb[0], dot_rgb[1], dot_rgb[2], 255);
            } else if dist <= 5.8 {
                set_px(&mut rgba, x, y, 15, 23, 42, 255);
            }
        }
    }

    Image::new_owned(rgba, SIZE as u32, SIZE as u32)
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    create_tray_window(app)?;
    create_hud_window(app)?;
    let store = load_accounts_store().unwrap_or_default();
    let settings = load_settings().unwrap_or_default();
    let menu = build_menu(app, &store)?;
    let icon = render_dynamic_tray_icon(active_status_tone(&store));
    let tooltip = build_tray_tooltip(&store);

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(&tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref().to_string();
            if id == OPEN_ID {
                let _ = restore_main_window(app);
            } else if id == QUIT_ID {
                app.exit(0);
            } else if id == TOGGLE_HUD_ID {
                let _ = toggle_hud_window(app);
            } else if id == NEXT_READY_ID {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if op_switch_next_ready_async(None, None).await.is_ok() {
                        let _ = handle.emit(ACCOUNTS_CHANGED_EVENT, ());
                        let _ = handle.emit(TRAY_REFRESH_EVENT, ());
                        let _ = refresh_menu(&handle);
                    }
                });
            } else if id == CAPTURE_ID {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if op_capture_active_account_async(None, None, None, None, None)
                        .await
                        .is_ok()
                    {
                        let _ = handle.emit(ACCOUNTS_CHANGED_EVENT, ());
                        let _ = handle.emit(TRAY_REFRESH_EVENT, ());
                        let _ = refresh_menu(&handle);
                    }
                });
            } else if id == REFRESH_ALL_ID {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if op_refresh_all_quotas().await.is_ok() {
                        let _ = handle.emit(ACCOUNTS_CHANGED_EVENT, ());
                        let _ = handle.emit(TRAY_REFRESH_EVENT, ());
                        let _ = refresh_menu(&handle);
                    }
                });
            } else if let Some(account_id) = id.strip_prefix(ACCOUNT_PREFIX) {
                let acc_id = account_id.to_string();
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if op_switch_account_async(acc_id, None).await.is_ok() {
                        let _ = handle.emit(ACCOUNTS_CHANGED_EVENT, ());
                        let _ = handle.emit(TRAY_REFRESH_EVENT, ());
                        let _ = refresh_menu(&handle);
                    }
                });
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                toggle_tray_window(tray.app_handle(), position);
            }
        })
        .build(app)?;

    if settings.tray_display_mode == TrayDisplayMode::Hidden {
        let _ = tray.set_visible(false);
    }

    if settings.hud_enabled {
        let _ = set_hud_visible(app, true, false);
    }

    Ok(())
}

pub fn apply_tray_visibility(app: &AppHandle, mode: TrayDisplayMode) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_visible(mode == TrayDisplayMode::Show)?;
    }
    Ok(())
}

pub fn refresh_menu(app: &AppHandle) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    let store = load_accounts_store().unwrap_or_default();
    let menu = build_menu(app, &store)?;
    tray.set_menu(Some(menu))?;
    let _ = tray.set_tooltip(Some(build_tray_tooltip(&store)));
    let _ = tray.set_icon(Some(render_dynamic_tray_icon(active_status_tone(&store))));
    Ok(())
}

fn build_menu(app: &AppHandle, store: &AccountsStore) -> tauri::Result<Menu<tauri::Wry>> {
    let mut builder = tauri::menu::MenuBuilder::new(app);
    if store.accounts.is_empty() {
        let empty = MenuItemBuilder::with_id("empty", "No saved accounts")
            .enabled(false)
            .build(app)?;
        builder = builder.item(&empty);
    } else {
        let mut sorted = store.accounts.clone();
        sorted.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(a.order.cmp(&b.order)));
        for acc in sorted {
            let quota_tag = match acc.cached_quota.as_ref() {
                Some(q) => {
                    let h5 = q
                        .five_hour_remaining_percent
                        .map(|p| format!("G:{}%", p.round() as i64));
                    let c5 = q
                        .claude_gpt_5h_remaining_percent
                        .map(|p| format!("C:{}%", p.round() as i64));
                    match (h5, c5) {
                        (Some(a), Some(b)) => format!(" [{a} · {b}]"),
                        (Some(a), None) => format!(" [{a}]"),
                        (None, Some(b)) => format!(" [{b}]"),
                        (None, None) => String::new(),
                    }
                }
                None => String::new(),
            };
            let label = match &acc.email {
                Some(email) => format!("{} ({email}){quota_tag}", acc.name),
                None => format!("{}{quota_tag}", acc.name),
            };
            let is_active = store.active_account_id.as_deref() == Some(acc.id.as_str());
            let item = CheckMenuItemBuilder::with_id(format!("{ACCOUNT_PREFIX}{}", acc.id), label)
                .checked(is_active)
                .build(app)?;
            builder = builder.item(&item);
        }
    }

    let hud_visible = is_hud_visible(app);
    let sep1 = PredefinedMenuItem::separator(app)?;
    let next_ready =
        MenuItemBuilder::with_id(NEXT_READY_ID, "Switch to Next Ready Account").build(app)?;
    let toggle_hud = MenuItemBuilder::with_id(
        TOGGLE_HUD_ID,
        if hud_visible {
            "Hide Floating HUD"
        } else {
            "Show Floating HUD"
        },
    )
    .build(app)?;
    let refresh_all =
        MenuItemBuilder::with_id(REFRESH_ALL_ID, "Refresh All Quotas").build(app)?;
    let capture = MenuItemBuilder::with_id(CAPTURE_ID, "Capture Active Session").build(app)?;
    let open = MenuItemBuilder::with_id(OPEN_ID, "Open Antigravity Switcher").build(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItemBuilder::with_id(QUIT_ID, "Quit").build(app)?;

    builder
        .item(&sep1)
        .item(&next_ready)
        .item(&toggle_hud)
        .item(&refresh_all)
        .item(&capture)
        .item(&open)
        .item(&sep2)
        .item(&quit)
        .build()
}

fn create_tray_window(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window("tray").is_some() {
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, "tray", WebviewUrl::App("tray.html".into()))
        .title("Antigravity Switcher Tray")
        .inner_size(TRAY_WIDTH, TRAY_HEIGHT)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .build()?;

    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            if let Some(win) = handle.get_webview_window("tray") {
                let _ = win.hide();
            }
        }
    });

    Ok(())
}

fn create_hud_window(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window("hud").is_some() {
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("hud.html".into()))
        .title("Antigravity HUD")
        .inner_size(HUD_WIDTH, HUD_HEIGHT)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .build()?;

    if let Ok(Some(monitor)) = window.current_monitor() {
        let scale = window.scale_factor().unwrap_or(1.0);
        let win_w = (HUD_WIDTH * scale) as i32;
        let win_h = (HUD_HEIGHT * scale) as i32;
        let m_pos = monitor.position();
        let m_size = monitor.size();
        let x = m_pos.x + m_size.width as i32 - win_w - 20;
        let y = m_pos.y + m_size.height as i32 - win_h - 68;
        let _ = window.set_position(PhysicalPosition::new(x.max(m_pos.x + 8), y.max(m_pos.y + 8)));
    }

    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = set_hud_visible(&handle, false, true);
        }
    });

    Ok(())
}

pub fn is_hud_visible(app: &AppHandle) -> bool {
    app.get_webview_window("hud")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

pub fn set_hud_visible(app: &AppHandle, visible: bool, persist: bool) -> tauri::Result<bool> {
    if app.get_webview_window("hud").is_none() {
        let _ = create_hud_window(app);
    }
    if let Some(win) = app.get_webview_window("hud") {
        if visible {
            let _ = win.show();
            let _ = app.emit(TRAY_REFRESH_EVENT, ());
        } else {
            let _ = win.hide();
        }
    }
    if persist {
        if let Ok(mut s) = load_settings() {
            if s.hud_enabled != visible {
                s.hud_enabled = visible;
                let _ = save_settings(&s);
                let _ = app.emit(SETTINGS_CHANGED_EVENT, s.sanitized_for_client());
            }
        }
    }
    let _ = refresh_menu(app);
    Ok(visible)
}

pub fn toggle_hud_window(app: &AppHandle) -> tauri::Result<bool> {
    let next = !is_hud_visible(app);
    set_hud_visible(app, next, true)
}

pub fn show_tray_near_corner(app: &AppHandle) {
    let Some(win) = app.get_webview_window("tray") else {
        let _ = restore_main_window(app);
        return;
    };
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
        return;
    }
    let scale = win.scale_factor().unwrap_or(1.0);
    let win_w = (TRAY_WIDTH * scale) as i32;
    let win_h = (TRAY_HEIGHT * scale) as i32;
    if let Ok(Some(monitor)) = win.current_monitor() {
        let m_pos = monitor.position();
        let m_size = monitor.size();
        let x = m_pos.x + m_size.width as i32 - win_w - 16;
        let y = m_pos.y + m_size.height as i32 - win_h - 60;
        let _ = win.set_position(PhysicalPosition::new(x.max(m_pos.x + 8), y.max(m_pos.y + 8)));
    }
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit(TRAY_REFRESH_EVENT, ());
}

fn toggle_tray_window(app: &AppHandle, click_pos: PhysicalPosition<f64>) {
    let Some(win) = app.get_webview_window("tray") else {
        return;
    };
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
        return;
    }

    let scale = win.scale_factor().unwrap_or(1.0);
    let win_w = (TRAY_WIDTH * scale) as i32;
    let win_h = (TRAY_HEIGHT * scale) as i32;

    let mut x = click_pos.x as i32 - win_w / 2;
    let mut y = click_pos.y as i32 - win_h - 12;

    if let Ok(Some(monitor)) = win.current_monitor() {
        let m_pos = monitor.position();
        let m_size = monitor.size();
        let min_x = m_pos.x + 8;
        let max_x = m_pos.x + m_size.width as i32 - win_w - 8;
        let min_y = m_pos.y + 8;
        let max_y = m_pos.y + m_size.height as i32 - win_h - 48;
        x = x.clamp(min_x, max_x.max(min_x));
        if y < min_y {
            y = (click_pos.y as i32 + 12).clamp(min_y, max_y.max(min_y));
        }
    }

    let _ = win.set_position(PhysicalPosition::new(x, y));
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit(TRAY_REFRESH_EVENT, ());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{AccountQuota, AuthData, AuthMode};
    use chrono::Utc;

    #[test]
    fn tray_tooltip_and_icon_reflect_active_account_quota() {
        let now = Utc::now();
        let store = AccountsStore {
            version: 1,
            active_account_id: Some("a1".into()),
            previous_account_id: None,
            accounts: vec![StoredAccount {
                id: "a1".into(),
                name: "ahmed essam".into(),
                email: Some("ahmed@example.com".into()),
                display_name: None,
                avatar_url: None,
                auth_mode: AuthMode::GoogleOAuth,
                plan_label: Some("Google AI Pro".into()),
                tags: Vec::new(),
                notes: String::new(),
                color: "#4f46e5".into(),
                pinned: false,
                order: 0,
                auth_data: AuthData::GoogleOAuth {
                    access_token: "at".into(),
                    refresh_token: "rt".into(),
                    token_type: "Bearer".into(),
                    expiry: now.to_rfc3339(),
                    id_token: None,
                    auth_method: "consumer".into(),
                },
                cached_quota: Some(AccountQuota {
                    fetched_at: now,
                    subscription_tier: Some("Google AI Pro".into()),
                    project_id: None,
                    five_hour_remaining_percent: Some(82.0),
                    five_hour_reset_at: None,
                    weekly_remaining_percent: Some(58.0),
                    weekly_reset_at: None,
                    claude_gpt_5h_remaining_percent: Some(100.0),
                    claude_gpt_5h_reset_at: None,
                    claude_gpt_weekly_remaining_percent: Some(100.0),
                    claude_gpt_weekly_reset_at: None,
                    effective_remaining_percent: Some(58.0),
                    buckets: Vec::new(),
                    models: Vec::new(),
                    is_forbidden: false,
                    needs_reauth: false,
                    error: None,
                }),
                created_at: now,
                last_used_at: None,
                last_synced_at: None,
                switch_count: 0,
            }],
        };

        let tip = build_tray_tooltip(&store);
        assert_eq!(tip, "ahmed essam · Gemini 82%/58% · Claude 100%");
        assert_eq!(active_status_tone(&store), TrayStatusTone::Healthy);
        let img = render_dynamic_tray_icon(TrayStatusTone::Healthy);
        assert_eq!(img.width(), 32);
        assert_eq!(img.height(), 32);
        assert_eq!(img.rgba().len(), 32 * 32 * 4);
    }
}
