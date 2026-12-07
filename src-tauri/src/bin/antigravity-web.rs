use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use antigravity_switcher_lib::commands;
use antigravity_switcher_lib::types::{AppSettings, SwitchTarget, UpdateInfo};
use serde::Deserialize;
use tiny_http::{Header, Method, Response, Server, StatusCode};

fn resolve_dist_dir() -> PathBuf {
    if let Ok(dir) = env::var("ANTIGRAVITY_SWITCHER_WEB_DIST") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return p;
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            for candidate in [
                parent.join("dist"),
                parent.join("../dist"),
                parent.join("../../dist"),
                parent.join("../../../dist"),
            ] {
                if candidate.is_dir() {
                    return candidate;
                }
            }
        }
    }
    PathBuf::from("dist")
}

fn content_type_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn json_response(status: u16, body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_status_code(StatusCode(status))
        .with_header(Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap())
}

fn ok_json<T: serde::Serialize>(val: T) -> Response<std::io::Cursor<Vec<u8>>> {
    match serde_json::to_string(&val) {
        Ok(s) => json_response(200, s),
        Err(e) => err_json(500, e.to_string()),
    }
}

fn err_json(status: u16, msg: impl Into<String>) -> Response<std::io::Cursor<Vec<u8>>> {
    let payload = serde_json::json!({ "error": msg.into() }).to_string();
    json_response(status, payload)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CaptureArgs {
    name: Option<String>,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiKeyArgs {
    name: String,
    api_key: String,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GcpAdcArgs {
    name: String,
    project_id: String,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportFileArgs {
    file_path: String,
    name: Option<String>,
    plan_label: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateAccountArgs {
    account_id: String,
    name: String,
    plan_label: Option<String>,
    tags: Vec<String>,
    notes: String,
    color: String,
    pinned: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenameArgs {
    account_id: String,
    new_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccountIdArgs {
    account_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReorderArgs {
    ordered_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SwitchArgs {
    account_id: String,
    target: Option<SwitchTarget>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RollbackArgs {
    target: Option<SwitchTarget>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrepareSigninArgs {
    launch_app: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CloseProcessesArgs {
    force: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReopenAppsArgs {
    executables: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LaunchAppArgs {
    kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateSettingsArgs {
    settings: AppSettings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupFileArgs {
    file_path: String,
    password: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StartOAuthArgs {
    name: Option<String>,
    plan_label: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    color: Option<String>,
    open_browser: Option<bool>,
    reauth_account_id: Option<String>,
    login_hint: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct NextReadyArgs {
    pool: Option<String>,
    target: Option<SwitchTarget>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PassphraseArgs {
    passphrase: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WarmupAccountArgs {
    account_id: String,
    pools: Option<String>,
    force: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WarmupAllArgs {
    pools: Option<String>,
    force: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WarmupSelectedArgs {
    account_ids: Vec<String>,
    pools: Option<String>,
    force: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WarmupAccountsArgs {
    account_ids: Option<Vec<String>>,
    pools: Option<String>,
    force: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SkipUpdateArgs {
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SubmitCallbackArgs {
    callback_url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordReopenArgs {
    history_id: String,
    reopened_apps: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportSlimArgs {
    text: String,
}

fn dispatch_invoke(
    rt: &tokio::runtime::Runtime,
    cmd: &str,
    body: &str,
) -> Response<std::io::Cursor<Vec<u8>>> {
    let body_or_obj = if body.trim().is_empty() { "{}" } else { body };
    macro_rules! parse {
        ($t:ty) => {
            match serde_json::from_str::<$t>(body_or_obj) {
                Ok(v) => v,
                Err(e) => return err_json(400, format!("Invalid arguments: {e}")),
            }
        };
    }

    let res: Result<serde_json::Value, String> = match cmd {
        "list_accounts" => commands::op_list_accounts()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "get_active_account" => commands::op_get_active_account()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "capture_active_account" => {
            let a = parse!(CaptureArgs);
            rt.block_on(commands::op_capture_active_account_async(
                a.name,
                a.plan_label,
                a.tags,
                a.notes,
                a.color,
            ))
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "start_oauth_login" => {
            let a = parse!(StartOAuthArgs);
            rt.block_on(commands::op_start_oauth_login(
                a.name,
                a.plan_label,
                a.tags,
                a.notes,
                a.color,
                a.open_browser.unwrap_or(true),
                a.reauth_account_id,
                a.login_hint,
            ))
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "complete_oauth_login" => rt
            .block_on(commands::op_complete_oauth_login())
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "submit_oauth_callback" => {
            let a = parse!(SubmitCallbackArgs);
            commands::op_submit_oauth_callback(a.callback_url)
                .map(|_| serde_json::Value::Null)
                .map_err(|e| e.to_string())
        }
        "cancel_oauth_login" => {
            commands::op_cancel_oauth_login();
            Ok(serde_json::Value::Null)
        }
        "refresh_account_token" => {
            let a = parse!(AccountIdArgs);
            rt.block_on(commands::op_refresh_account_token(a.account_id))
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "fetch_account_quota" => {
            let a = parse!(AccountIdArgs);
            rt.block_on(commands::op_fetch_account_quota(a.account_id))
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "refresh_all_quotas" => rt
            .block_on(commands::op_refresh_all_quotas())
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "record_switch_reopen" => {
            let a = parse!(RecordReopenArgs);
            commands::op_record_switch_reopen(a.history_id, a.reopened_apps)
                .map(|_| serde_json::Value::Null)
                .map_err(|e| e.to_string())
        }
        "get_account_cli_snippet" => {
            let a = parse!(AccountIdArgs);
            commands::op_get_account_cli_snippet(a.account_id)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "get_autostart_enabled" => Ok(serde_json::Value::Bool(false)),
        "set_autostart_enabled" => Ok(serde_json::Value::Bool(false)),
        "add_api_key_account" => {
            let a = parse!(ApiKeyArgs);
            commands::op_add_api_key_account(
                a.name,
                a.api_key,
                a.plan_label,
                a.tags,
                a.notes,
                a.color,
            )
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "add_gcp_adc_account" => {
            let a = parse!(GcpAdcArgs);
            commands::op_add_gcp_adc_account(
                a.name,
                a.project_id,
                a.plan_label,
                a.tags,
                a.notes,
                a.color,
            )
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "import_oauth_token_file" => {
            let a = parse!(ImportFileArgs);
            commands::op_import_oauth_token_file(a.file_path, a.name, a.plan_label)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "update_account" => {
            let a = parse!(UpdateAccountArgs);
            commands::op_update_account(
                a.account_id,
                a.name,
                a.plan_label,
                a.tags,
                a.notes,
                a.color,
                a.pinned,
            )
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "rename_account" => {
            let a = parse!(RenameArgs);
            commands::op_rename_account(a.account_id, a.new_name)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "toggle_pin_account" => {
            let a = parse!(AccountIdArgs);
            commands::op_toggle_pin_account(a.account_id)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "delete_account" => {
            let a = parse!(AccountIdArgs);
            commands::op_delete_account(a.account_id)
                .map(|_| serde_json::Value::Null)
                .map_err(|e| e.to_string())
        }
        "reorder_accounts" => {
            let a = parse!(ReorderArgs);
            commands::op_reorder_accounts(a.ordered_ids)
                .map(|_| serde_json::Value::Null)
                .map_err(|e| e.to_string())
        }
        "switch_account" => {
            let a = parse!(SwitchArgs);
            rt.block_on(commands::op_switch_account_async(a.account_id, a.target))
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "rollback_account" => {
            let a = parse!(RollbackArgs);
            rt.block_on(commands::op_rollback_account_async(a.target))
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "sync_active_account" => commands::op_sync_active_account()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "prepare_new_signin" => {
            let a = parse!(PrepareSigninArgs);
            commands::op_prepare_new_signin(a.launch_app)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "poll_live_session" => commands::op_poll_live_session()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "check_processes" => Ok(serde_json::to_value(commands::process::check_running_processes())
            .unwrap_or(serde_json::Value::Null)),
        "close_processes" => {
            let a = parse!(CloseProcessesArgs);
            commands::process::close_running_processes(a.force)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "reopen_apps" => {
            let a = parse!(ReopenAppsArgs);
            Ok(serde_json::to_value(commands::process::reopen_executables(&a.executables))
                .unwrap_or(serde_json::Value::Null))
        }
        "launch_antigravity_app" => {
            let a = parse!(LaunchAppArgs);
            commands::op_launch_antigravity_app(a.kind)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "get_diagnostics" => commands::op_get_diagnostics()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "get_switch_history" => commands::op_get_switch_history()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "clear_switch_history" => commands::op_clear_switch_history()
            .map(|_| serde_json::Value::Null)
            .map_err(|e| e.to_string()),
        "get_settings" => commands::op_get_settings()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "update_settings" => {
            let a = parse!(UpdateSettingsArgs);
            commands::op_update_settings(a.settings)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "get_quota_analytics" => commands::op_get_quota_analytics()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "get_next_ready_account" => {
            let a = parse!(NextReadyArgs);
            commands::op_get_next_ready_account(a.pool)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "switch_next_ready" => {
            let a = parse!(NextReadyArgs);
            rt.block_on(commands::op_switch_next_ready_async(a.pool, a.target))
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "set_auto_backup_passphrase" => {
            let a = parse!(PassphraseArgs);
            commands::op_set_auto_backup_passphrase(a.passphrase)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "run_auto_backup_now" => commands::op_run_auto_backup(true)
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "send_test_notification" => commands::op_send_test_notification()
            .map(|_| serde_json::Value::Null)
            .map_err(|e| e.to_string()),
        "poll_active_live_quota" => rt
            .block_on(commands::op_poll_active_live_quota())
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "warmup_account" => {
            let a = parse!(WarmupAccountArgs);
            rt.block_on(commands::op_warmup_account(
                a.account_id,
                a.pools,
                a.force.unwrap_or(false),
            ))
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "warmup_all_accounts" => {
            let a = parse!(WarmupAllArgs);
            rt.block_on(commands::op_warmup_selected_accounts(
                None,
                a.pools,
                a.force.unwrap_or(false),
            ))
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "warmup_selected_accounts" => {
            let a = parse!(WarmupSelectedArgs);
            rt.block_on(commands::op_warmup_selected_accounts(
                Some(a.account_ids),
                a.pools,
                a.force.unwrap_or(false),
            ))
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "warmup_accounts" => {
            let a = parse!(WarmupAccountsArgs);
            rt.block_on(commands::op_warmup_selected_accounts(
                a.account_ids,
                a.pools,
                a.force.unwrap_or(false),
            ))
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string())
        }
        "toggle_hud_window" | "set_hud_visible" | "get_hud_visible" => {
            Ok(serde_json::Value::Bool(false))
        }
        "get_app_version" => Ok(serde_json::Value::String(commands::op_get_app_version())),
        "check_for_update" => serde_json::to_value(UpdateInfo {
            available: false,
            current_version: commands::op_get_app_version(),
            latest_version: None,
            notes: None,
            published_at: None,
            skipped: false,
        })
        .map_err(|e| e.to_string()),
        "skip_update_version" => {
            let a = parse!(SkipUpdateArgs);
            commands::op_skip_update_version(a.version)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "download_and_install_update" => {
            Err("In-app auto-update is supported in the Desktop App.".to_string())
        }
        "export_encrypted_backup" => {
            let a = parse!(BackupFileArgs);
            commands::op_export_encrypted_backup(a.file_path, a.password)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "import_encrypted_backup" => {
            let a = parse!(BackupFileArgs);
            commands::op_import_encrypted_backup(a.file_path, a.password)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        "export_slim_text" => commands::op_export_slim_text()
            .and_then(|v| Ok(serde_json::to_value(v)?))
            .map_err(|e| e.to_string()),
        "import_slim_text" => {
            let a = parse!(ImportSlimArgs);
            commands::op_import_slim_text(a.text)
                .and_then(|v| Ok(serde_json::to_value(v)?))
                .map_err(|e| e.to_string())
        }
        other => return err_json(404, format!("Unknown command: {other}")),
    };

    match res {
        Ok(val) => ok_json(val),
        Err(msg) => err_json(400, msg),
    }
}

fn main() {
    let host = env::var("ANTIGRAVITY_SWITCHER_WEB_HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = env::var("ANTIGRAVITY_SWITCHER_WEB_PORT").unwrap_or_else(|_| "3215".into());
    let addr = format!("{host}:{port}");
    let dist_dir = resolve_dist_dir();

    let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
    let server = Server::http(&addr).expect("Failed to bind Antigravity Switcher Web server");
    println!("Antigravity Switcher Web running at http://{addr}");
    println!("Serving frontend assets from {}", dist_dir.display());

    for mut request in server.incoming_requests() {
        let url_path = request.url().split('?').next().unwrap_or("/").to_string();
        if let Some(cmd) = url_path.strip_prefix("/api/invoke/").map(str::to_string) {
            if request.method() != &Method::Post && request.method() != &Method::Get {
                let _ = request.respond(err_json(405, "Method not allowed"));
                continue;
            }
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            let resp = dispatch_invoke(&rt, &cmd, &body);
            let _ = request.respond(resp);
            continue;
        }

        let rel = if url_path == "/" {
            "index.html"
        } else {
            url_path.trim_start_matches('/')
        };
        if rel.contains("..") {
            let _ = request.respond(err_json(403, "Forbidden"));
            continue;
        }
        let mut target = dist_dir.join(rel);
        if !target.is_file() {
            target = dist_dir.join("index.html");
        }
        if target.is_file() {
            if let Ok(bytes) = fs::read(&target) {
                let ct = content_type_for(&target);
                let resp = Response::from_data(bytes)
                    .with_header(Header::from_bytes("Content-Type", ct).unwrap());
                let _ = request.respond(resp);
                continue;
            }
        }
        let _ = request.respond(
            Response::from_string("Frontend dist/ not found. Run `npm run build` first.")
                .with_status_code(StatusCode(404)),
        );
    }
}
