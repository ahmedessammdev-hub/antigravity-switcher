use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    GoogleOAuth,
    GeminiApiKey,
    GcpAdc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SwitchTarget {
    #[default]
    Unified,
    CliOnly,
    SharedOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuthData {
    GoogleOAuth {
        access_token: String,
        refresh_token: String,
        #[serde(default = "default_bearer")]
        token_type: String,
        expiry: String,
        #[serde(default)]
        id_token: Option<String>,
        #[serde(default = "default_auth_method")]
        auth_method: String,
    },
    GeminiApiKey {
        api_key: String,
    },
    GcpAdc {
        project_id: String,
        #[serde(default)]
        adc_json: Option<String>,
    },
}

fn default_bearer() -> String {
    "Bearer".to_string()
}

fn default_auth_method() -> String {
    "consumer".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaBucket {
    pub bucket_id: String,
    #[serde(default)]
    pub pool: String,
    pub display_name: String,
    pub window: String,
    pub remaining_percent: f64,
    #[serde(default)]
    pub reset_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelQuotaInfo {
    pub model_id: String,
    pub display_name: String,
    pub remaining_percent: f64,
    #[serde(default)]
    pub reset_time: Option<String>,
    #[serde(default)]
    pub supports_thinking: bool,
    #[serde(default)]
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountQuota {
    pub fetched_at: DateTime<Utc>,
    #[serde(default)]
    pub subscription_tier: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub five_hour_remaining_percent: Option<f64>,
    #[serde(default)]
    pub five_hour_reset_at: Option<String>,
    #[serde(default)]
    pub weekly_remaining_percent: Option<f64>,
    #[serde(default)]
    pub weekly_reset_at: Option<String>,
    #[serde(default)]
    pub claude_gpt_5h_remaining_percent: Option<f64>,
    #[serde(default)]
    pub claude_gpt_5h_reset_at: Option<String>,
    #[serde(default)]
    pub claude_gpt_weekly_remaining_percent: Option<f64>,
    #[serde(default)]
    pub claude_gpt_weekly_reset_at: Option<String>,
    #[serde(default)]
    pub effective_remaining_percent: Option<f64>,
    #[serde(default)]
    pub buckets: Vec<QuotaBucket>,
    #[serde(default)]
    pub models: Vec<ModelQuotaInfo>,
    #[serde(default)]
    pub is_forbidden: bool,
    #[serde(default)]
    pub needs_reauth: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAccount {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    pub auth_mode: AuthMode,
    #[serde(default)]
    pub plan_label: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub order: i64,
    pub auth_data: AuthData,
    #[serde(default)]
    pub cached_quota: Option<AccountQuota>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub last_used_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_synced_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub switch_count: u64,
}

fn default_color() -> String {
    "#4f46e5".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSummary {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub auth_mode: AuthMode,
    pub plan_label: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
    pub color: String,
    pub pinned: bool,
    pub order: i64,
    pub is_active: bool,
    pub is_previous: bool,
    pub has_refresh_token: bool,
    pub token_expiry: Option<String>,
    pub api_key_hint: Option<String>,
    pub gcp_project_id: Option<String>,
    pub quota: Option<AccountQuota>,
    pub health_status: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub last_synced_at: Option<DateTime<Utc>>,
    pub switch_count: u64,
}

impl StoredAccount {
    pub fn to_summary(&self, active_id: Option<&str>, previous_id: Option<&str>) -> AccountSummary {
        let (has_refresh_token, token_expiry, api_key_hint, gcp_project_id) = match &self.auth_data
        {
            AuthData::GoogleOAuth {
                refresh_token,
                expiry,
                ..
            } => (
                !refresh_token.trim().is_empty(),
                Some(expiry.clone()),
                None,
                None,
            ),
            AuthData::GeminiApiKey { api_key } => (
                false,
                None,
                Some(redact_secret(api_key)),
                None,
            ),
            AuthData::GcpAdc { project_id, .. } => {
                (false, None, None, Some(project_id.clone()))
            }
        };

        let health_status = if let Some(ref q) = self.cached_quota {
            let has_any_quota = q.effective_remaining_percent.is_some()
                || q.five_hour_remaining_percent.is_some()
                || q.weekly_remaining_percent.is_some()
                || q.claude_gpt_5h_remaining_percent.is_some()
                || q.claude_gpt_weekly_remaining_percent.is_some();
            if q.needs_reauth || q.is_forbidden {
                "needs_reauth".to_string()
            } else if q.effective_remaining_percent.is_some_and(|p| p <= 15.0) {
                "low_quota".to_string()
            } else if q.error.is_some() && !has_any_quota {
                "error".to_string()
            } else if !has_any_quota {
                "unknown".to_string()
            } else {
                "healthy".to_string()
            }
        } else if self.auth_mode == AuthMode::GoogleOAuth {
            if !has_refresh_token {
                "needs_reauth".to_string()
            } else {
                "unknown".to_string()
            }
        } else {
            "healthy".to_string()
        };

        AccountSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            email: self.email.clone(),
            display_name: self.display_name.clone(),
            avatar_url: self.avatar_url.clone(),
            auth_mode: self.auth_mode,
            plan_label: self
                .cached_quota
                .as_ref()
                .and_then(|q| q.subscription_tier.clone())
                .or_else(|| self.plan_label.clone()),
            tags: self.tags.clone(),
            notes: self.notes.clone(),
            color: self.color.clone(),
            pinned: self.pinned,
            order: self.order,
            is_active: active_id == Some(self.id.as_str()),
            is_previous: previous_id == Some(self.id.as_str()),
            has_refresh_token,
            token_expiry,
            api_key_hint,
            gcp_project_id,
            quota: self.cached_quota.clone(),
            health_status,
            created_at: self.created_at,
            last_used_at: self.last_used_at,
            last_synced_at: self.last_synced_at,
            switch_count: self.switch_count,
        }
    }
}

pub fn redact_secret(secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = trimmed.chars().take(4).collect();
    let suffix: String = trimmed
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{prefix}••••{suffix}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountsStore {
    #[serde(default = "default_store_version")]
    pub version: u32,
    #[serde(default)]
    pub active_account_id: Option<String>,
    #[serde(default)]
    pub previous_account_id: Option<String>,
    #[serde(default)]
    pub accounts: Vec<StoredAccount>,
}

fn default_store_version() -> u32 {
    1
}

impl Default for AccountsStore {
    fn default() -> Self {
        Self {
            version: 1,
            active_account_id: None,
            previous_account_id: None,
            accounts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LanguageMode {
    #[default]
    En,
    Ar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReopenPreference {
    #[default]
    Always,
    Ask,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ClosePreference {
    #[default]
    Ask,
    AutoClose,
    CredentialsOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrayDisplayMode {
    #[default]
    Show,
    Hidden,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub language: LanguageMode,
    pub reopen_preference: ReopenPreference,
    pub close_preference: ClosePreference,
    pub tray_display_mode: TrayDisplayMode,
    pub default_switch_target: SwitchTarget,
    pub auto_sync_before_switch: bool,
    pub masked_account_ids: Vec<String>,
    pub custom_app_path: Option<String>,
    pub custom_ide_path: Option<String>,
    pub auto_refresh_minutes: u32,
    pub global_shortcut: Option<String>,
    pub start_minimized: bool,
    pub view_mode: String,
    pub sort_mode: String,
    // v2.2.0: Smart Windows notifications
    pub notify_on_low_quota: bool,
    pub low_quota_alert_percent: u8,
    pub notify_on_reset: bool,
    pub notify_on_reauth: bool,
    // v2.2.0: Mini Floating HUD
    pub hud_enabled: bool,
    // v2.2.0: Automatic 5h session warm-up & live active polling
    pub auto_warmup_on_launch: bool,
    pub auto_warmup_on_reset: bool,
    pub auto_warmup_pools: String,
    pub live_poll_seconds: u32,
    // v2.2.0: Scheduled encrypted auto-backup
    pub auto_backup_enabled: bool,
    pub auto_backup_dir: Option<String>,
    pub auto_backup_interval_hours: u32,
    pub auto_backup_keep_count: u32,
    pub auto_backup_last_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_backup_passphrase_dpapi: Option<String>,
    #[serde(default)]
    pub auto_backup_has_passphrase: bool,
    // v2.4.0: Signed GitHub Auto-Updater
    pub auto_check_updates: bool,
    pub skipped_update_version: Option<String>,
}

impl AppSettings {
    /// Returns a UI-safe clone with DPAPI ciphertext stripped and boolean flag populated.
    pub fn sanitized_for_client(&self) -> Self {
        let mut s = self.clone();
        s.auto_backup_has_passphrase = self
            .auto_backup_passphrase_dpapi
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty());
        s.auto_backup_passphrase_dpapi = None;
        s
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: LanguageMode::En,
            reopen_preference: ReopenPreference::Always,
            close_preference: ClosePreference::Ask,
            tray_display_mode: TrayDisplayMode::Show,
            default_switch_target: SwitchTarget::Unified,
            auto_sync_before_switch: true,
            masked_account_ids: Vec::new(),
            custom_app_path: None,
            custom_ide_path: None,
            auto_refresh_minutes: 5,
            global_shortcut: Some("Ctrl+Alt+A".to_string()),
            start_minimized: false,
            view_mode: "cards".to_string(),
            sort_mode: "manual".to_string(),
            notify_on_low_quota: true,
            low_quota_alert_percent: 15,
            notify_on_reset: true,
            notify_on_reauth: true,
            hud_enabled: false,
            auto_warmup_on_launch: true,
            auto_warmup_on_reset: true,
            auto_warmup_pools: "both".to_string(),
            live_poll_seconds: 60,
            auto_backup_enabled: false,
            auto_backup_dir: None,
            auto_backup_interval_hours: 24,
            auto_backup_keep_count: 7,
            auto_backup_last_at: None,
            auto_backup_passphrase_dpapi: None,
            auto_backup_has_passphrase: false,
            auto_check_updates: true,
            skipped_update_version: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchHistoryEntry {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub from_account_id: Option<String>,
    pub from_name: Option<String>,
    pub to_account_id: String,
    pub to_name: String,
    pub target: SwitchTarget,
    pub success: bool,
    pub message: String,
    #[serde(default)]
    pub reopened_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceProcessInfo {
    pub pid: u32,
    pub name: String,
    pub executable: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessCheckResult {
    pub running: bool,
    pub count: usize,
    pub processes: Vec<SurfaceProcessInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseProcessesResult {
    pub closed_count: usize,
    pub closed_executables: Vec<String>,
    pub failed_pids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveSessionInfo {
    pub present: bool,
    pub source: Option<String>,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub token_expiry: Option<String>,
    pub has_refresh_token: bool,
    pub matched_account_id: Option<String>,
    pub matched_account_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceDiagnostics {
    pub app_installed: bool,
    pub app_path: Option<String>,
    pub app_running: bool,
    pub ide_installed: bool,
    pub ide_path: Option<String>,
    pub ide_running: bool,
    pub cli_installed: bool,
    pub cli_path: Option<String>,
    pub cli_session_initialized: bool,
    pub running_processes: Vec<SurfaceProcessInfo>,
    pub credential_store_present: bool,
    pub live_session: LiveSessionInfo,
    pub brain_conversation_count: usize,
    pub brain_last_modified: Option<DateTime<Utc>>,
    pub total_accounts: usize,
    pub total_switches: u64,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchOutcome {
    pub history_id: String,
    pub switched_to: AccountSummary,
    pub target: SwitchTarget,
    pub message: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepareSigninOutcome {
    pub captured_previous: Option<AccountSummary>,
    pub previous_email: Option<String>,
    pub launched_app: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaSnapshot {
    pub timestamp: DateTime<Utc>,
    pub account_id: String,
    pub gemini_5h: Option<f64>,
    pub gemini_weekly: Option<f64>,
    pub claude_5h: Option<f64>,
    pub claude_weekly: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResetTimelineItem {
    pub account_id: String,
    pub account_name: String,
    pub is_active: bool,
    pub pool: String,
    pub window: String,
    pub remaining_percent: f64,
    pub reset_at: String,
    pub seconds_until_reset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurnRateEstimate {
    pub pool: String,
    pub current_percent: f64,
    pub percent_per_hour: f64,
    pub eta_minutes: Option<i64>,
    pub sample_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaAnalytics {
    pub healthy_account_count: usize,
    pub combined_gemini_5h: f64,
    pub combined_gemini_weekly: f64,
    pub combined_claude_5h: f64,
    pub combined_claude_weekly: f64,
    pub active_gemini_burn: Option<BurnRateEstimate>,
    pub active_claude_burn: Option<BurnRateEstimate>,
    pub reset_timeline: Vec<ResetTimelineItem>,
    pub recent_snapshots: Vec<QuotaSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoBackupStatus {
    pub ran: bool,
    pub file_path: Option<String>,
    pub account_count: usize,
    pub pruned_count: usize,
    pub timestamp: DateTime<Utc>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarmupPoolResult {
    pub pool: String,
    pub status: String, // "warmed" | "skipped" | "failed"
    pub model_used: Option<String>,
    pub new_reset_at: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarmupOutcome {
    pub account_id: String,
    pub account_name: String,
    pub warmed_pools: Vec<String>,
    #[serde(default)]
    pub results: Vec<WarmupPoolResult>,
    pub skipped_reason: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    pub skipped: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDownloadProgress {
    pub event: String, // "started" | "progress" | "installing" | "finished"
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AccountAlertRecord {
    pub last_gemini_5h: Option<f64>,
    pub last_gemini_weekly: Option<f64>,
    pub last_claude_5h: Option<f64>,
    pub last_claude_weekly: Option<f64>,
    pub low_alert_sent: bool,
    pub reauth_alert_sent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AlertState {
    #[serde(default)]
    pub per_account: std::collections::HashMap<String, AccountAlertRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct JwtClaims {
    pub email: Option<String>,
    pub name: Option<String>,
    pub picture: Option<String>,
    pub sub: Option<String>,
    pub exp: Option<i64>,
}

pub fn parse_jwt_claims(id_token: &str) -> JwtClaims {
    let parts: Vec<&str> = id_token.split('.').collect();
    if parts.len() < 2 {
        return JwtClaims::default();
    }
    let Ok(decoded) = URL_SAFE_NO_PAD.decode(parts[1].trim()) else {
        return JwtClaims::default();
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&decoded) else {
        return JwtClaims::default();
    };
    JwtClaims {
        email: val.get("email").and_then(|v| v.as_str()).map(str::to_string),
        name: val.get("name").and_then(|v| v.as_str()).map(str::to_string),
        picture: val
            .get("picture")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        sub: val.get("sub").and_then(|v| v.as_str()).map(str::to_string),
        exp: val.get("exp").and_then(|v| v.as_i64()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthPayload {
    pub token: OAuthTokenDetails,
    #[serde(default = "default_auth_method")]
    pub auth_method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokenDetails {
    pub access_token: String,
    #[serde(default = "default_bearer")]
    pub token_type: String,
    pub refresh_token: String,
    pub expiry: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthLoginInfo {
    pub auth_url: String,
    pub callback_port: u16,
    pub redirect_uri: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_claims_decode_valid_payload() {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256"}"#);
        let payload = URL_SAFE_NO_PAD.encode(
            r#"{"email":"dev@example.com","name":"Dev User","sub":"12345","exp":1900000000}"#,
        );
        let token = format!("{header}.{payload}.sig");
        let claims = parse_jwt_claims(&token);
        assert_eq!(claims.email.as_deref(), Some("dev@example.com"));
        assert_eq!(claims.name.as_deref(), Some("Dev User"));
        assert_eq!(claims.sub.as_deref(), Some("12345"));
        assert_eq!(claims.exp, Some(1900000000));
    }

    #[test]
    fn summary_never_leaks_raw_secrets() {
        let acc = StoredAccount {
            id: "1".into(),
            name: "Work".into(),
            email: Some("work@example.com".into()),
            display_name: None,
            avatar_url: None,
            auth_mode: AuthMode::GeminiApiKey,
            plan_label: None,
            tags: vec![],
            notes: String::new(),
            color: "#4f46e5".into(),
            pinned: false,
            order: 0,
            auth_data: AuthData::GeminiApiKey {
                api_key: "AIzaSySecretKey1234567890".into(),
            },
            cached_quota: None,
            created_at: Utc::now(),
            last_used_at: None,
            last_synced_at: None,
            switch_count: 0,
        };
        let summary = acc.to_summary(Some("1"), None);
        let json = serde_json::to_string(&summary).unwrap();
        assert!(!json.contains("AIzaSySecretKey1234567890"));
        assert_eq!(summary.api_key_hint.as_deref(), Some("AIza••••7890"));
    }
}
