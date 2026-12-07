import { useCallback, useEffect, useRef, useState } from "react";
import { invokeBackend, listenEvent } from "../lib/platform";
import { applyLanguageDirection, t } from "../lib/i18n";
import { applyTheme } from "../lib/theme";
import type {
  AccountSummary,
  AppSettings,
  CloseProcessesResult,
  ProcessCheckResult,
  QuotaAnalytics,
  RotationPool,
  SurfaceDiagnostics,
  SwitchHistoryEntry,
  SwitchOutcome,
  SwitchTarget,
  UpdateInfo,
  WarmupOutcome,
} from "../types";

const DEFAULT_SETTINGS: AppSettings = {
  theme: "system",
  language: "en",
  reopen_preference: "always",
  close_preference: "ask",
  tray_display_mode: "show",
  default_switch_target: "unified",
  auto_sync_before_switch: true,
  masked_account_ids: [],
  custom_app_path: null,
  custom_ide_path: null,
  auto_refresh_minutes: 5,
  global_shortcut: "Ctrl+Alt+A",
  start_minimized: false,
  view_mode: "cards",
  sort_mode: "manual",
  notify_on_low_quota: true,
  low_quota_alert_percent: 15,
  notify_on_reset: true,
  notify_on_reauth: true,
  hud_enabled: false,
  auto_warmup_on_launch: true,
  auto_warmup_on_reset: true,
  auto_warmup_pools: "both",
  live_poll_seconds: 60,
  auto_backup_enabled: false,
  auto_backup_dir: null,
  auto_backup_interval_hours: 24,
  auto_backup_keep_count: 7,
  auto_backup_last_at: null,
  auto_backup_has_passphrase: false,
  auto_check_updates: true,
  skipped_update_version: null,
};

export interface BlockedSwitchState {
  account: AccountSummary;
  target: SwitchTarget;
  processes: ProcessCheckResult;
}

export type SwitchPipelineStage =
  | null
  | "sync"
  | "refresh"
  | "close"
  | "write"
  | "reopen";

export function useSwitcher() {
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [diagnostics, setDiagnostics] = useState<SurfaceDiagnostics | null>(null);
  const [history, setHistory] = useState<SwitchHistoryEntry[]>([]);
  const [analytics, setAnalytics] = useState<QuotaAnalytics | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [refreshingId, setRefreshingId] = useState<string | null>(null);
  const [refreshingAll, setRefreshingAll] = useState(false);
  const [warmingUp, setWarmingUp] = useState(false);
  const [switchStage, setSwitchStage] = useState<SwitchPipelineStage>(null);
  const [switchTargetName, setSwitchTargetName] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [blockedSwitch, setBlockedSwitch] = useState<BlockedSwitchState | null>(null);
  const [availableUpdate, setAvailableUpdate] = useState<UpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const startupQuotaTriggered = useRef(false);
  const lastLivePollMs = useRef(0);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => {
      setToast((prev) => (prev === msg ? null : prev));
    }, 3500);
  }, []);

  const refreshAll = useCallback(async () => {
    try {
      const [accs, sets, diag, hist, anl] = await Promise.all([
        invokeBackend<AccountSummary[]>("list_accounts"),
        invokeBackend<AppSettings>("get_settings"),
        invokeBackend<SurfaceDiagnostics>("get_diagnostics"),
        invokeBackend<SwitchHistoryEntry[]>("get_switch_history"),
        invokeBackend<QuotaAnalytics>("get_quota_analytics").catch(() => null),
      ]);
      setAccounts(accs);
      setSettings(sets);
      setDiagnostics(diag);
      setHistory(hist);
      setAnalytics(anl);
      applyTheme(sets.theme);
      applyLanguageDirection(sets.language);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshAll().then(async () => {
      if (startupQuotaTriggered.current) return;
      startupQuotaTriggered.current = true;
      try {
        const list = await invokeBackend<AccountSummary[]>("list_accounts");
        const needsCheck = list.some(
          (a) =>
            a.auth_mode === "google_o_auth" &&
            (!a.quota ||
              (!a.quota.needs_reauth &&
                !a.quota.is_forbidden &&
                (a.quota.effective_remaining_percent === null ||
                  (a.quota.claude_gpt_5h_remaining_percent === null &&
                    a.quota.claude_gpt_weekly_remaining_percent === null)))),
        );
        if (needsCheck) {
          setRefreshingAll(true);
          try {
            await invokeBackend<AccountSummary[]>("refresh_all_quotas");
            await refreshAll();
          } finally {
            setRefreshingAll(false);
          }
        }
      } catch {
        // ignore startup background refresh failure
      }
    });
    let unlistenAcc: (() => void) | undefined;
    let unlistenSet: (() => void) | undefined;
    let unlistenUpd: (() => void) | undefined;
    void listenEvent("accounts-changed", () => void refreshAll()).then((fn) => {
      unlistenAcc = fn;
    });
    void listenEvent("settings-changed", () => void refreshAll()).then((fn) => {
      unlistenSet = fn;
    });
    void listenEvent("update-available", (raw) => {
      const info = raw as UpdateInfo;
      if (info?.available && !info.skipped) {
        setAvailableUpdate(info);
      }
    }).then((fn) => {
      unlistenUpd = fn;
    });

    // Silent live sync when user returns to window after using Antigravity (no Refresh click needed!)
    const onFocusSync = () => {
      if (document.visibilityState === "hidden") return;
      const now = Date.now();
      if (now - lastLivePollMs.current < 25_000) return;
      lastLivePollMs.current = now;
      void invokeBackend<AccountSummary | null>("poll_active_live_quota")
        .then(() => refreshAll())
        .catch(() => {});
    };
    window.addEventListener("focus", onFocusSync);
    document.addEventListener("visibilitychange", onFocusSync);

    return () => {
      unlistenAcc?.();
      unlistenSet?.();
      unlistenUpd?.();
      window.removeEventListener("focus", onFocusSync);
      document.removeEventListener("visibilitychange", onFocusSync);
    };
  }, [refreshAll]);

  const updateSettings = useCallback(async (next: AppSettings) => {
    const saved = await invokeBackend<AppSettings>("update_settings", { settings: next });
    setSettings(saved);
    applyTheme(saved.theme);
    applyLanguageDirection(saved.language);
    return saved;
  }, []);

  const executeSwitch = useCallback(
    async (
      account: AccountSummary,
      target: SwitchTarget,
      closeFirst: boolean,
      reopenAfter: boolean,
    ) => {
      setBusyId(account.id);
      setSwitchTargetName(account.name);
      try {
        let reopenExes: string[] = [];
        if (closeFirst) {
          setSwitchStage("close");
          const closed = await invokeBackend<CloseProcessesResult>("close_processes", {
            force: false,
          });
          if (reopenAfter) {
            reopenExes = closed.closed_executables;
          }
        } else {
          setSwitchStage("sync");
        }

        setSwitchStage("write");
        const outcome = await invokeBackend<SwitchOutcome>("switch_account", {
          accountId: account.id,
          target,
        });

        if (reopenExes.length > 0) {
          setSwitchStage("reopen");
          const reopened = await invokeBackend<string[]>("reopen_apps", {
            executables: reopenExes,
          });
          if (reopened.length > 0 && outcome.history_id) {
            await invokeBackend("record_switch_reopen", {
              historyId: outcome.history_id,
              reopenedApps: reopened,
            }).catch(() => {});
          }
        }

        showToast(
          outcome.warnings.length > 0
            ? `${t(settings.language, "toastSwitched")}: ${outcome.switched_to.name} (${outcome.warnings[0]})`
            : `${t(settings.language, "toastSwitched")}: ${outcome.switched_to.name}`,
        );
        await refreshAll();
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setBusyId(null);
        setSwitchStage(null);
        setSwitchTargetName(null);
      }
    },
    [refreshAll, settings.language, showToast],
  );

  const requestSwitch = useCallback(
    async (account: AccountSummary, targetOverride?: SwitchTarget) => {
      const target = targetOverride ?? settings.default_switch_target;
      if (target === "cli_only" || settings.close_preference === "credentials_only") {
        await executeSwitch(account, target, false, false);
        return;
      }
      const procCheck = await invokeBackend<ProcessCheckResult>("check_processes");
      if (!procCheck.running) {
        await executeSwitch(account, target, false, false);
        return;
      }
      if (settings.close_preference === "auto_close") {
        await executeSwitch(
          account,
          target,
          true,
          settings.reopen_preference === "always",
        );
        return;
      }
      setBlockedSwitch({ account, target, processes: procCheck });
    },
    [
      executeSwitch,
      settings.close_preference,
      settings.default_switch_target,
      settings.reopen_preference,
    ],
  );

  const resolveBlockedSwitch = useCallback(
    async (mode: "close" | "close_reopen" | "creds_only") => {
      if (!blockedSwitch) return;
      const { account, target } = blockedSwitch;
      setBlockedSwitch(null);
      if (mode === "creds_only") {
        await executeSwitch(account, target, false, false);
        return;
      }
      await executeSwitch(account, target, true, mode === "close_reopen");
    },
    [blockedSwitch, executeSwitch],
  );

  const captureActive = useCallback(
    async (opts?: {
      name?: string;
      planLabel?: string;
      tags?: string[];
      notes?: string;
      color?: string;
    }) => {
      const saved = await invokeBackend<AccountSummary>("capture_active_account", {
        name: opts?.name ?? null,
        planLabel: opts?.planLabel ?? null,
        tags: opts?.tags ?? null,
        notes: opts?.notes ?? null,
        color: opts?.color ?? null,
      });
      showToast(`${t(settings.language, "toastCaptured")}: ${saved.name}`);
      await refreshAll();
      return saved;
    },
    [refreshAll, settings.language, showToast],
  );

  const refreshAccountQuota = useCallback(
    async (account: AccountSummary) => {
      setRefreshingId(account.id);
      try {
        const updated = await invokeBackend<AccountSummary>("fetch_account_quota", {
          accountId: account.id,
        });
        showToast(`${t(settings.language, "toastUpdated")}: ${updated.name}`);
        await refreshAll();
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setRefreshingId(null);
      }
    },
    [refreshAll, settings.language, showToast],
  );

  const refreshAllQuotas = useCallback(async () => {
    setRefreshingAll(true);
    try {
      await invokeBackend<AccountSummary[]>("refresh_all_quotas");
      showToast(t(settings.language, "toastRefreshedAll"));
      await refreshAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRefreshingAll(false);
    }
  }, [refreshAll, settings.language, showToast]);

  const rollback = useCallback(async () => {
    const prev = accounts.find((a) => a.is_previous);
    if (prev) {
      await requestSwitch(prev, settings.default_switch_target);
      return;
    }
    try {
      const outcome = await invokeBackend<SwitchOutcome>("rollback_account", {
        target: settings.default_switch_target,
      });
      showToast(`${t(settings.language, "toastSwitched")}: ${outcome.switched_to.name}`);
      await refreshAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }, [accounts, refreshAll, requestSwitch, settings.default_switch_target, settings.language, showToast]);

  const toggleMask = useCallback(
    async (accountId: string) => {
      const exists = settings.masked_account_ids.includes(accountId);
      const masked_account_ids = exists
        ? settings.masked_account_ids.filter((id) => id !== accountId)
        : [...settings.masked_account_ids, accountId];
      await updateSettings({ ...settings, masked_account_ids });
    },
    [settings, updateSettings],
  );

  const rotateNextReady = useCallback(
    async (pool: RotationPool = "balanced") => {
      try {
        const next = await invokeBackend<AccountSummary | null>("get_next_ready_account", {
          pool,
        });
        if (!next) {
          showToast(t(settings.language, "noNextReadyMsg"));
          return;
        }
        await requestSwitch(next, settings.default_switch_target);
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      }
    },
    [requestSwitch, settings.default_switch_target, settings.language, showToast],
  );

  const warmupAccounts = useCallback(
    async (opts: { accountIds: string[] | null; pools: string; force: boolean }) => {
      setWarmingUp(true);
      try {
        const outcomes = await invokeBackend<WarmupOutcome[]>("warmup_accounts", {
          accountIds: opts.accountIds,
          pools: opts.pools,
          force: opts.force,
        });
        const warmedCount = outcomes.reduce((sum, o) => sum + o.warmed_pools.length, 0);
        const failedCount = outcomes.reduce(
          (sum, o) => sum + (o.results?.filter((r) => r.status === "failed").length ?? 0),
          0,
        );
        if (warmedCount > 0 && failedCount === 0) {
          showToast(`${t(settings.language, "warmupDoneMsg")} (${warmedCount})`);
        } else if (failedCount > 0) {
          showToast(
            `${t(settings.language, "warmupDoneMsg")}: ${warmedCount} · ${t(settings.language, "warmupFailedLabel")}: ${failedCount}`,
          );
        } else {
          showToast(t(settings.language, "warmupAlreadyActiveMsg"));
        }
        await refreshAll();
        return outcomes;
      } finally {
        setWarmingUp(false);
      }
    },
    [refreshAll, settings.language, showToast],
  );

  const warmupAll = useCallback(async () => {
    await warmupAccounts({
      accountIds: null,
      pools: settings.auto_warmup_pools,
      force: false,
    });
  }, [settings.auto_warmup_pools, warmupAccounts]);

  const warmupOne = useCallback(
    async (account: AccountSummary) => {
      await warmupAccounts({
        accountIds: [account.id],
        pools: settings.auto_warmup_pools,
        force: false,
      });
    },
    [settings.auto_warmup_pools, warmupAccounts],
  );

  const toggleHud = useCallback(async () => {
    try {
      await invokeBackend<boolean>("toggle_hud_window");
      await refreshAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }, [refreshAll]);

  const checkForUpdates = useCallback(
    async (manual = true): Promise<UpdateInfo | null> => {
      setCheckingUpdate(true);
      try {
        const info = await invokeBackend<UpdateInfo>("check_for_update", {
          respectSkipped: !manual,
        });
        if (info.available && (!info.skipped || manual)) {
          setAvailableUpdate(info);
        } else if (manual) {
          showToast(
            `${t(settings.language, "updateUpToDate")} (v${info.current_version})`,
          );
        }
        return info;
      } catch (err) {
        if (manual) {
          setError(err instanceof Error ? err.message : String(err));
        }
        return null;
      } finally {
        setCheckingUpdate(false);
      }
    },
    [settings.language, showToast],
  );

  const skipUpdateVersion = useCallback(
    async (version: string) => {
      try {
        const saved = await invokeBackend<AppSettings>("skip_update_version", {
          version,
        });
        setSettings(saved);
        setAvailableUpdate(null);
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      }
    },
    [],
  );

  return {
    accounts,
    settings,
    diagnostics,
    history,
    analytics,
    loading,
    busyId,
    refreshingId,
    refreshingAll,
    warmingUp,
    switchStage,
    switchTargetName,
    error,
    setError,
    toast,
    showToast,
    blockedSwitch,
    setBlockedSwitch,
    availableUpdate,
    setAvailableUpdate,
    checkingUpdate,
    refreshAll,
    updateSettings,
    requestSwitch,
    resolveBlockedSwitch,
    captureActive,
    refreshAccountQuota,
    refreshAllQuotas,
    rollback,
    toggleMask,
    rotateNextReady,
    warmupAccounts,
    warmupAll,
    warmupOne,
    toggleHud,
    checkForUpdates,
    skipUpdateVersion,
  };
}
