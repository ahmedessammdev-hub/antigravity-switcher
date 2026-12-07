import { useEffect, useState } from "react";
import { Bell, CalendarClock, Copy, Download, FolderOpen, Play, RefreshCw, Shield, Sparkles, Upload } from "lucide-react";
import { formatRelativeTime } from "../lib/format";
import { t } from "../lib/i18n";
import { invokeBackend, isTauriRuntime } from "../lib/platform";
import type {
  AppSettings,
  AutoBackupStatus,
  ClosePreference,
  LanguageMode,
  ReopenPreference,
  SwitchTarget,
  ThemeMode,
  TrayDisplayMode,
} from "../types";

interface SettingsPanelProps {
  lang: LanguageMode;
  settings: AppSettings;
  checkingUpdate?: boolean;
  onSave: (next: AppSettings) => Promise<AppSettings>;
  onCheckUpdate?: () => Promise<void>;
  onNotify: (msg: string) => void;
  onRefreshAccounts: () => void;
}

export function SettingsPanel({
  lang,
  settings,
  checkingUpdate = false,
  onSave,
  onCheckUpdate,
  onNotify,
  onRefreshAccounts,
}: SettingsPanelProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [autostart, setAutostart] = useState(false);
  const [password, setPassword] = useState("");
  const [backupFilePath, setBackupFilePath] = useState("");
  const [autoPassphrase, setAutoPassphrase] = useState("");
  const [runningAutoBackup, setRunningAutoBackup] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  useEffect(() => {
    void invokeBackend<boolean>("get_autostart_enabled")
      .then((v) => setAutostart(Boolean(v)))
      .catch(() => {});
  }, []);

  const handleSave = async () => {
    setSaving(true);
    setError(null);
    try {
      await onSave(draft);
      if (isTauriRuntime()) {
        await invokeBackend("set_autostart_enabled", { enabled: autostart }).catch(() => {});
      }
      onNotify(t(draft.language, "toastSettingsSaved"));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleExportEncrypted = async () => {
    setError(null);
    try {
      let path = backupFilePath.trim();
      if (!path && isTauriRuntime()) {
        const { save } = await import("@tauri-apps/plugin-dialog");
        const picked = await save({
          defaultPath: "antigravity-accounts.agysw",
          filters: [{ name: "Antigravity Backup", extensions: ["agysw"] }],
        });
        if (!picked) return;
        path = picked;
      }
      if (!path) throw new Error("Specify a backup file path.");
      const count = await invokeBackend<number>("export_encrypted_backup", {
        filePath: path,
        password,
      });
      onNotify(`${t(lang, "exportEncrypted")} (${count})`);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleImportEncrypted = async () => {
    setError(null);
    try {
      let path = backupFilePath.trim();
      if (!path && isTauriRuntime()) {
        const { open } = await import("@tauri-apps/plugin-dialog");
        const picked = await open({
          multiple: false,
          filters: [{ name: "Antigravity Backup", extensions: ["agysw"] }],
        });
        if (typeof picked !== "string") return;
        path = picked;
      }
      if (!path) throw new Error("Specify a backup file path.");
      const [added, updated] = await invokeBackend<[number, number]>(
        "import_encrypted_backup",
        { filePath: path, password },
      );
      onNotify(`+${added} / ~${updated}`);
      onRefreshAccounts();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCopySlim = async () => {
    try {
      const slim = await invokeBackend<string>("export_slim_text");
      await navigator.clipboard.writeText(slim);
      onNotify(t(lang, "toastCopied"));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handlePickAutoBackupDir = async () => {
    setError(null);
    if (!isTauriRuntime()) return;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked === "string") {
        setDraft((prev) => ({ ...prev, auto_backup_dir: picked }));
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveAutoBackupPassphrase = async () => {
    setError(null);
    try {
      const updated = await invokeBackend<AppSettings>("set_auto_backup_passphrase", {
        passphrase: autoPassphrase,
      });
      setDraft(updated);
      setAutoPassphrase("");
      onNotify(t(lang, "autoBackupPassSaved"));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleRunAutoBackupNow = async () => {
    setError(null);
    setRunningAutoBackup(true);
    try {
      await onSave(draft);
      const status = await invokeBackend<AutoBackupStatus>("run_auto_backup_now");
      onNotify(status.message);
      const latest = await invokeBackend<AppSettings>("get_settings");
      setDraft(latest);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunningAutoBackup(false);
    }
  };

  const handleTestNotification = async () => {
    setError(null);
    try {
      await invokeBackend("send_test_notification");
      onNotify(t(lang, "testNotifSent"));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const inputCls =
    "w-full px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12] text-[13px] text-zinc-900 dark:text-zinc-100";

  return (
    <div className="max-w-3xl space-y-5">
      {error && (
        <div className="p-3 rounded-xl bg-rose-50 dark:bg-rose-950/50 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
          {error}
        </div>
      )}

      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-4">
        <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
          {t(lang, "settingsTitle")}
        </h2>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "themeLabel")}
            </label>
            <select
              value={draft.theme}
              onChange={(e) => setDraft({ ...draft, theme: e.target.value as ThemeMode })}
              className={inputCls}
            >
              <option value="system">{t(lang, "themeSystem")}</option>
              <option value="light">{t(lang, "themeLight")}</option>
              <option value="dark">{t(lang, "themeDark")}</option>
            </select>
          </div>

          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "languageLabel")}
            </label>
            <select
              value={draft.language}
              onChange={(e) =>
                setDraft({ ...draft, language: e.target.value as LanguageMode })
              }
              className={inputCls}
            >
              <option value="en">English</option>
              <option value="ar">العربية</option>
            </select>
          </div>

          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "switchTarget")}
            </label>
            <select
              value={draft.default_switch_target}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  default_switch_target: e.target.value as SwitchTarget,
                })
              }
              className={inputCls}
            >
              <option value="unified">{t(lang, "targetUnified")}</option>
              <option value="cli_only">{t(lang, "targetCli")}</option>
              <option value="shared_only">{t(lang, "targetShared")}</option>
            </select>
          </div>

          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "autoRefreshLabel")}
            </label>
            <select
              value={draft.auto_refresh_minutes}
              onChange={(e) =>
                setDraft({ ...draft, auto_refresh_minutes: Number(e.target.value) })
              }
              className={inputCls}
            >
              <option value={0}>{t(lang, "autoRefreshOff")}</option>
              <option value={5}>5 min</option>
              <option value={15}>15 min</option>
              <option value={30}>30 min</option>
            </select>
          </div>

          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "closePrefLabel")}
            </label>
            <select
              value={draft.close_preference}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  close_preference: e.target.value as ClosePreference,
                })
              }
              className={inputCls}
            >
              <option value="ask">{t(lang, "closeOptAsk")}</option>
              <option value="auto_close">{t(lang, "closeOptAuto")}</option>
              <option value="credentials_only">{t(lang, "closeOptCreds")}</option>
            </select>
          </div>

          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "reopenPrefLabel")}
            </label>
            <select
              value={draft.reopen_preference}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  reopen_preference: e.target.value as ReopenPreference,
                })
              }
              className={inputCls}
            >
              <option value="always">{t(lang, "reopenOptAlways")}</option>
              <option value="ask">{t(lang, "reopenOptAsk")}</option>
              <option value="never">{t(lang, "reopenOptNever")}</option>
            </select>
          </div>

          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "globalShortcutLabel")}
            </label>
            <input
              type="text"
              value={draft.global_shortcut ?? ""}
              onChange={(e) =>
                setDraft({ ...draft, global_shortcut: e.target.value || null })
              }
              placeholder="Ctrl+Alt+A"
              className={`${inputCls} font-mono-tabular`}
            />
          </div>

          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "trayLabel")}
            </label>
            <select
              value={draft.tray_display_mode}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  tray_display_mode: e.target.value as TrayDisplayMode,
                })
              }
              className={inputCls}
            >
              <option value="show">{t(lang, "trayShow")}</option>
              <option value="hidden">{t(lang, "trayHidden")}</option>
            </select>
          </div>
        </div>

        <div className="space-y-2.5 pt-2 text-[13px]">
          <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.auto_sync_before_switch}
              onChange={(e) =>
                setDraft({ ...draft, auto_sync_before_switch: e.target.checked })
              }
            />
            {t(lang, "autoSyncLabel")}
          </label>
          {isTauriRuntime() && (
            <>
              <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={autostart}
                  onChange={(e) => setAutostart(e.target.checked)}
                />
                {t(lang, "autostartLabel")}
              </label>
              <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={draft.start_minimized}
                  onChange={(e) =>
                    setDraft({ ...draft, start_minimized: e.target.checked })
                  }
                />
                {t(lang, "startMinimizedLabel")}
              </label>
              <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={draft.hud_enabled}
                  onChange={(e) =>
                    setDraft({ ...draft, hud_enabled: e.target.checked })
                  }
                />
                {t(lang, "hudEnabledLabel")}
              </label>
            </>
          )}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-2 text-xs">
          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "customAppPathLabel")}
            </label>
            <input
              type="text"
              value={draft.custom_app_path ?? ""}
              onChange={(e) =>
                setDraft({ ...draft, custom_app_path: e.target.value || null })
              }
              className={inputCls}
            />
          </div>
          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1.5">
              {t(lang, "customIdePathLabel")}
            </label>
            <input
              type="text"
              value={draft.custom_ide_path ?? ""}
              onChange={(e) =>
                setDraft({ ...draft, custom_ide_path: e.target.value || null })
              }
              className={inputCls}
            />
          </div>
        </div>

        <div className="pt-2 flex justify-end">
          <button
            type="button"
            disabled={saving}
            onClick={() => void handleSave()}
            className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
          >
            {t(lang, "saveChanges")}
          </button>
        </div>
      </section>

      {/* Smart Windows Notifications */}
      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-3.5 text-xs">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 font-bold text-sm text-zinc-900 dark:text-white">
            <Bell className="w-4 h-4 text-indigo-600 dark:text-indigo-400" />
            <span>{t(lang, "alertsSectionTitle")}</span>
          </div>
          <button
            type="button"
            onClick={() => void handleTestNotification()}
            className="px-2.5 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] font-medium cursor-pointer"
          >
            {t(lang, "testNotifBtn")}
          </button>
        </div>

        <div className="space-y-2.5 text-[13px]">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.notify_on_low_quota}
                onChange={(e) =>
                  setDraft({ ...draft, notify_on_low_quota: e.target.checked })
                }
              />
              {t(lang, "notifyLowQuotaLabel")}
            </label>
            <select
              value={draft.low_quota_alert_percent}
              onChange={(e) =>
                setDraft({ ...draft, low_quota_alert_percent: Number(e.target.value) })
              }
              className="px-2.5 py-1 rounded-lg border border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12] text-xs"
            >
              <option value={10}>≤ 10%</option>
              <option value={15}>≤ 15%</option>
              <option value={20}>≤ 20%</option>
              <option value={25}>≤ 25%</option>
              <option value={30}>≤ 30%</option>
            </select>
          </div>

          <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.notify_on_reset}
              onChange={(e) =>
                setDraft({ ...draft, notify_on_reset: e.target.checked })
              }
            />
            {t(lang, "notifyResetAlarmLabel")}
          </label>

          <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.notify_on_reauth}
              onChange={(e) =>
                setDraft({ ...draft, notify_on_reauth: e.target.checked })
              }
            />
            {t(lang, "notifyReauthLabel")}
          </label>

          <div className="pt-2 border-t border-zinc-100 dark:border-[#1F2433] space-y-2.5">
            <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.auto_warmup_on_launch}
                onChange={(e) =>
                  setDraft({ ...draft, auto_warmup_on_launch: e.target.checked })
                }
              />
              {t(lang, "autoWarmupLaunchLabel")}
            </label>

            <label className="flex items-center gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.auto_warmup_on_reset}
                onChange={(e) =>
                  setDraft({ ...draft, auto_warmup_on_reset: e.target.checked })
                }
              />
              {t(lang, "autoWarmupResetLabel")}
            </label>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1 text-xs">
              <div>
                <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1">
                  {t(lang, "autoWarmupPoolsLabel")}
                </label>
                <select
                  value={draft.auto_warmup_pools}
                  onChange={(e) =>
                    setDraft({ ...draft, auto_warmup_pools: e.target.value })
                  }
                  className={inputCls}
                >
                  <option value="both">{t(lang, "warmupPoolsBoth")}</option>
                  <option value="gemini">{t(lang, "warmupPoolsGemini")}</option>
                  <option value="claude">{t(lang, "warmupPoolsClaude")}</option>
                </select>
              </div>
              <div>
                <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1">
                  {t(lang, "livePollLabel")}
                </label>
                <select
                  value={draft.live_poll_seconds}
                  onChange={(e) =>
                    setDraft({ ...draft, live_poll_seconds: Number(e.target.value) })
                  }
                  className={inputCls}
                >
                  <option value={30}>{t(lang, "livePoll30s")}</option>
                  <option value={60}>{t(lang, "livePoll60s")}</option>
                  <option value={120}>{t(lang, "livePoll120s")}</option>
                  <option value={0}>{t(lang, "livePollOff")}</option>
                </select>
              </div>
            </div>
          </div>
        </div>

        <div className="pt-1 flex justify-end">
          <button
            type="button"
            disabled={saving}
            onClick={() => void handleSave()}
            className="px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
          >
            {t(lang, "saveChanges")}
          </button>
        </div>
      </section>

      {/* Scheduled Encrypted Auto-Backup */}
      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-3.5 text-xs">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 font-bold text-sm text-zinc-900 dark:text-white">
            <CalendarClock className="w-4 h-4 text-indigo-600 dark:text-indigo-400" />
            <span>{t(lang, "autoBackupSectionTitle")}</span>
          </div>
          {draft.auto_backup_last_at && (
            <span className="text-zinc-500 dark:text-zinc-400 tabular-nums">
              {t(lang, "autoBackupLastRun")}: {formatRelativeTime(draft.auto_backup_last_at, lang)}
            </span>
          )}
        </div>

        <label className="flex items-center gap-2.5 text-[13px] text-zinc-700 dark:text-zinc-300 cursor-pointer">
          <input
            type="checkbox"
            checked={draft.auto_backup_enabled}
            onChange={(e) =>
              setDraft({ ...draft, auto_backup_enabled: e.target.checked })
            }
          />
          {t(lang, "autoBackupEnableLabel")}
        </label>

        <div className="flex gap-2">
          <input
            type="text"
            value={draft.auto_backup_dir ?? ""}
            onChange={(e) =>
              setDraft({ ...draft, auto_backup_dir: e.target.value || null })
            }
            placeholder={t(lang, "autoBackupDirPlaceholder")}
            className={`${inputCls} flex-1`}
          />
          {isTauriRuntime() && (
            <button
              type="button"
              onClick={() => void handlePickAutoBackupDir()}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] font-medium shrink-0 cursor-pointer"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              {t(lang, "chooseFolderBtn")}
            </button>
          )}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1">
              {t(lang, "autoBackupFreqLabel")}
            </label>
            <select
              value={draft.auto_backup_interval_hours}
              onChange={(e) =>
                setDraft({ ...draft, auto_backup_interval_hours: Number(e.target.value) })
              }
              className={inputCls}
            >
              <option value={12}>{t(lang, "autoBackup12h")}</option>
              <option value={24}>{t(lang, "autoBackupDaily")}</option>
              <option value={168}>{t(lang, "autoBackupWeekly")}</option>
            </select>
          </div>
          <div>
            <label className="block font-medium text-zinc-600 dark:text-zinc-300 mb-1">
              {t(lang, "autoBackupKeepLabel")}
            </label>
            <select
              value={draft.auto_backup_keep_count}
              onChange={(e) =>
                setDraft({ ...draft, auto_backup_keep_count: Number(e.target.value) })
              }
              className={inputCls}
            >
              <option value={3}>3</option>
              <option value={7}>7</option>
              <option value={14}>14</option>
              <option value={30}>30</option>
            </select>
          </div>
        </div>

        <div className="flex flex-wrap gap-2 items-center">
          <input
            type="password"
            value={autoPassphrase}
            onChange={(e) => setAutoPassphrase(e.target.value)}
            placeholder={
              draft.auto_backup_has_passphrase
                ? t(lang, "autoBackupPassSetPlaceholder")
                : t(lang, "autoBackupPassPlaceholder")
            }
            className={`${inputCls} flex-1 min-w-[200px]`}
          />
          <button
            type="button"
            disabled={autoPassphrase.trim().length < 4}
            onClick={() => void handleSaveAutoBackupPassphrase()}
            className="px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] font-semibold disabled:opacity-40 cursor-pointer"
          >
            {t(lang, "autoBackupSetPassBtn")}
          </button>
          <button
            type="button"
            disabled={runningAutoBackup || !draft.auto_backup_dir || !draft.auto_backup_has_passphrase}
            onClick={() => void handleRunAutoBackupNow()}
            className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white font-semibold disabled:opacity-40 cursor-pointer"
          >
            <Play className="w-3.5 h-3.5" />
            {t(lang, "autoBackupRunNowBtn")}
          </button>
        </div>

        <div className="pt-1 flex items-center justify-between gap-2">
          <span className="text-[11px] text-zinc-500 dark:text-zinc-400">
            {draft.auto_backup_has_passphrase
              ? t(lang, "autoBackupPassSaved")
              : t(lang, "autoBackupPassMissing")}
          </span>
          <button
            type="button"
            disabled={saving}
            onClick={() => void handleSave()}
            className="px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
          >
            {t(lang, "saveChanges")}
          </button>
        </div>
      </section>

      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-3.5 text-xs">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 font-bold text-sm text-zinc-900 dark:text-white">
            <Shield className="w-4 h-4 text-indigo-600 dark:text-indigo-400" />
            <span>{t(lang, "backupSection")}</span>
          </div>
          <span className="px-2 py-0.5 rounded-md bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300 font-medium">
            {t(lang, "dpapiProtected")}
          </span>
        </div>

        <input
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          placeholder={t(lang, "backupPasswordPlaceholder")}
          className={inputCls}
        />

        {!isTauriRuntime() && (
          <input
            type="text"
            value={backupFilePath}
            onChange={(e) => setBackupFilePath(e.target.value)}
            placeholder="D:\antigravity-accounts.agysw"
            className={inputCls}
          />
        )}

        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void handleExportEncrypted()}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] font-medium cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" />
            {t(lang, "exportEncrypted")}
          </button>
          <button
            type="button"
            onClick={() => void handleImportEncrypted()}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] font-medium cursor-pointer"
          >
            <Upload className="w-3.5 h-3.5" />
            {t(lang, "importEncrypted")}
          </button>
          <button
            type="button"
            onClick={() => void handleCopySlim()}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] font-medium cursor-pointer"
          >
            <Copy className="w-3.5 h-3.5" />
            {t(lang, "exportSlim")}
          </button>
        </div>
      </section>

      {/* Signed GitHub Auto-Updates */}
      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-3 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 font-bold text-sm text-zinc-900 dark:text-white">
            <Sparkles className="w-4 h-4 text-indigo-600 dark:text-indigo-400" />
            <span>{t(lang, "updatesSectionTitle")}</span>
          </div>
          <span className="px-2 py-0.5 rounded-md bg-zinc-100 dark:bg-[#1E2333] text-zinc-600 dark:text-zinc-300 font-medium tabular-nums">
            v2.4.0
          </span>
        </div>

        <label className="flex items-center gap-2.5 text-[13px] text-zinc-700 dark:text-zinc-300 cursor-pointer">
          <input
            type="checkbox"
            checked={draft.auto_check_updates}
            onChange={(e) =>
              setDraft({ ...draft, auto_check_updates: e.target.checked })
            }
          />
          {t(lang, "autoCheckUpdatesLabel")}
        </label>

        <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
          {isTauriRuntime() && onCheckUpdate ? (
            <button
              type="button"
              disabled={checkingUpdate}
              onClick={() => void onCheckUpdate()}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] font-semibold cursor-pointer disabled:opacity-50"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdate ? "animate-spin" : ""}`} />
              <span>
                {checkingUpdate ? t(lang, "checkingUpdatesBtn") : t(lang, "checkUpdatesBtn")}
              </span>
            </button>
          ) : (
            <span className="text-zinc-500 dark:text-zinc-400">
              {t(lang, "updatesDesktopOnlyHint")}
            </span>
          )}

          <button
            type="button"
            disabled={saving}
            onClick={() => void handleSave()}
            className="px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
          >
            {t(lang, "saveChanges")}
          </button>
        </div>
      </section>
    </div>
  );
}
