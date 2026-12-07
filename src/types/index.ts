export type AuthMode = "google_o_auth" | "gemini_api_key" | "gcp_adc";
export type SwitchTarget = "unified" | "cli_only" | "shared_only";
export type ThemeMode = "system" | "light" | "dark";
export type LanguageMode = "en" | "ar";
export type ReopenPreference = "always" | "ask" | "never";
export type ClosePreference = "ask" | "auto_close" | "credentials_only";
export type TrayDisplayMode = "show" | "hidden";
export type ViewMode = "cards" | "list";
export type SortMode = "manual" | "quota_desc" | "last_used";
export type HealthStatus = "healthy" | "expiring" | "low_quota" | "needs_reauth" | "error" | "unknown";
export type RotationPool = "balanced" | "gemini" | "claude";

export interface QuotaBucket {
  bucket_id: string;
  pool: string;
  display_name: string;
  window: "5h" | "weekly" | "other" | string;
  remaining_percent: number;
  reset_time: string | null;
}

export interface ModelQuotaInfo {
  model_id: string;
  display_name: string;
  remaining_percent: number;
  reset_time: string | null;
  supports_thinking: boolean;
  recommended: boolean;
}

export interface AccountQuota {
  fetched_at: string;
  subscription_tier: string | null;
  project_id: string | null;
  five_hour_remaining_percent: number | null;
  five_hour_reset_at: string | null;
  weekly_remaining_percent: number | null;
  weekly_reset_at: string | null;
  claude_gpt_5h_remaining_percent: number | null;
  claude_gpt_5h_reset_at: string | null;
  claude_gpt_weekly_remaining_percent: number | null;
  claude_gpt_weekly_reset_at: string | null;
  effective_remaining_percent: number | null;
  buckets: QuotaBucket[];
  models: ModelQuotaInfo[];
  is_forbidden: boolean;
  needs_reauth: boolean;
  error: string | null;
}

export interface AccountSummary {
  id: string;
  name: string;
  email: string | null;
  display_name: string | null;
  avatar_url: string | null;
  auth_mode: AuthMode;
  plan_label: string | null;
  tags: string[];
  notes: string;
  color: string;
  pinned: boolean;
  order: number;
  is_active: boolean;
  is_previous: boolean;
  has_refresh_token: boolean;
  token_expiry: string | null;
  api_key_hint: string | null;
  gcp_project_id: string | null;
  quota: AccountQuota | null;
  health_status: HealthStatus | string;
  created_at: string;
  last_used_at: string | null;
  last_synced_at: string | null;
  switch_count: number;
}

export interface AppSettings {
  theme: ThemeMode;
  language: LanguageMode;
  reopen_preference: ReopenPreference;
  close_preference: ClosePreference;
  tray_display_mode: TrayDisplayMode;
  default_switch_target: SwitchTarget;
  auto_sync_before_switch: boolean;
  masked_account_ids: string[];
  custom_app_path: string | null;
  custom_ide_path: string | null;
  auto_refresh_minutes: number;
  global_shortcut: string | null;
  start_minimized: boolean;
  view_mode: ViewMode | string;
  sort_mode: SortMode | string;
  notify_on_low_quota: boolean;
  low_quota_alert_percent: number;
  notify_on_reset: boolean;
  notify_on_reauth: boolean;
  hud_enabled: boolean;
  auto_warmup_on_launch: boolean;
  auto_warmup_on_reset: boolean;
  auto_warmup_pools: "both" | "gemini" | "claude" | string;
  live_poll_seconds: number;
  auto_backup_enabled: boolean;
  auto_backup_dir: string | null;
  auto_backup_interval_hours: number;
  auto_backup_keep_count: number;
  auto_backup_last_at: string | null;
  auto_backup_has_passphrase: boolean;
  auto_check_updates: boolean;
  skipped_update_version: string | null;
}

export interface SwitchHistoryEntry {
  id: string;
  timestamp: string;
  from_account_id: string | null;
  from_name: string | null;
  to_account_id: string;
  to_name: string;
  target: SwitchTarget;
  success: boolean;
  message: string;
  reopened_apps: string[];
}

export interface SurfaceProcessInfo {
  pid: number;
  name: string;
  executable: string;
  kind: string;
}

export interface ProcessCheckResult {
  running: boolean;
  count: number;
  processes: SurfaceProcessInfo[];
}

export interface CloseProcessesResult {
  closed_count: number;
  closed_executables: string[];
  failed_pids: number[];
}

export interface LiveSessionInfo {
  present: boolean;
  source: string | null;
  email: string | null;
  display_name: string | null;
  token_expiry: string | null;
  has_refresh_token: boolean;
  matched_account_id: string | null;
  matched_account_name: string | null;
}

export interface SurfaceDiagnostics {
  app_installed: boolean;
  app_path: string | null;
  app_running: boolean;
  ide_installed: boolean;
  ide_path: string | null;
  ide_running: boolean;
  cli_installed: boolean;
  cli_path: string | null;
  cli_session_initialized: boolean;
  running_processes: SurfaceProcessInfo[];
  credential_store_present: boolean;
  live_session: LiveSessionInfo;
  brain_conversation_count: number;
  brain_last_modified: string | null;
  total_accounts: number;
  total_switches: number;
  data_dir: string;
}

export interface SwitchOutcome {
  history_id: string;
  switched_to: AccountSummary;
  target: SwitchTarget;
  message: string;
  warnings: string[];
}

export interface PrepareSigninOutcome {
  captured_previous: AccountSummary | null;
  previous_email: string | null;
  launched_app: boolean;
  message: string;
}

export interface OAuthLoginInfo {
  auth_url: string;
  callback_port: number;
  redirect_uri: string;
}

export interface QuotaSnapshot {
  timestamp: string;
  account_id: string;
  gemini_5h: number | null;
  gemini_weekly: number | null;
  claude_5h: number | null;
  claude_weekly: number | null;
}

export interface ResetTimelineItem {
  account_id: string;
  account_name: string;
  is_active: boolean;
  pool: string;
  window: string;
  remaining_percent: number;
  reset_at: string;
  seconds_until_reset: number;
}

export interface BurnRateEstimate {
  pool: string;
  current_percent: number;
  percent_per_hour: number;
  eta_minutes: number | null;
  sample_count: number;
}

export interface QuotaAnalytics {
  healthy_account_count: number;
  combined_gemini_5h: number;
  combined_gemini_weekly: number;
  combined_claude_5h: number;
  combined_claude_weekly: number;
  active_gemini_burn: BurnRateEstimate | null;
  active_claude_burn: BurnRateEstimate | null;
  reset_timeline: ResetTimelineItem[];
  recent_snapshots: QuotaSnapshot[];
}

export interface AutoBackupStatus {
  ran: boolean;
  file_path: string | null;
  account_count: number;
  pruned_count: number;
  timestamp: string;
  message: string;
}

export interface WarmupPoolResult {
  pool: "gemini" | "claude_gpt" | string;
  status: "warmed" | "skipped" | "failed" | string;
  model_used: string | null;
  new_reset_at: string | null;
  detail: string | null;
}

export interface WarmupOutcome {
  account_id: string;
  account_name: string;
  warmed_pools: string[];
  results: WarmupPoolResult[];
  skipped_reason: string | null;
  error: string | null;
}

export interface UpdateInfo {
  available: boolean;
  current_version: string;
  latest_version: string | null;
  notes: string | null;
  published_at: string | null;
  skipped: boolean;
}

export interface UpdateDownloadProgress {
  event: "started" | "progress" | "installing" | "finished" | string;
  downloaded: number;
  total: number | null;
  percent: number | null;
}
