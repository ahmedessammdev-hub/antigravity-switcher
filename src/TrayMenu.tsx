import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Check,
  ExternalLink,
  FastForward,
  PictureInPicture2,
  Power,
  RefreshCw,
  RotateCcw,
  Search,
  Zap,
} from "lucide-react";
import { AvatarBadge, BrandMark } from "./components/AvatarBadge";
import { quotaTone } from "./lib/format";
import { applyLanguageDirection, t } from "./lib/i18n";
import { invokeBackend, listenEvent } from "./lib/platform";
import { applyTheme } from "./lib/theme";
import type {
  AccountSummary,
  AppSettings,
  CloseProcessesResult,
  ProcessCheckResult,
  SwitchOutcome,
} from "./types";
import "./App.css";

export function TrayMenu() {
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [search, setSearch] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [pendingBlocked, setPendingBlocked] = useState<{
    account: AccountSummary;
    count: number;
  } | null>(null);

  const load = useCallback(async () => {
    try {
      const [accs, sets] = await Promise.all([
        invokeBackend<AccountSummary[]>("list_accounts"),
        invokeBackend<AppSettings>("get_settings"),
      ]);
      setAccounts(accs);
      setSettings(sets);
      applyTheme(sets.theme);
      applyLanguageDirection(sets.language);
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    void load();
    const unsubs: (() => void)[] = [];
    void listenEvent("tray-refresh", () => void load()).then((fn) => unsubs.push(fn));
    void listenEvent("accounts-changed", () => void load()).then((fn) => unsubs.push(fn));
    void listenEvent("settings-changed", () => void load()).then((fn) => unsubs.push(fn));
    return () => {
      for (const fn of unsubs) fn();
    };
  }, [load]);

  const lang = settings?.language ?? "en";

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return accounts;
    return accounts.filter(
      (a) =>
        a.name.toLowerCase().includes(q) ||
        (a.email?.toLowerCase().includes(q) ?? false),
    );
  }, [accounts, search]);

  const hasPrevious = useMemo(() => accounts.some((a) => a.is_previous), [accounts]);

  const executeSwitch = useCallback(
    async (acc: AccountSummary, closeFirst: boolean, reopenAfter: boolean) => {
      setBusyId(acc.id);
      setPendingBlocked(null);
      setStatusMsg(null);
      try {
        let reopenExes: string[] = [];
        if (closeFirst) {
          const closed = await invokeBackend<CloseProcessesResult>("close_processes", {
            force: false,
          });
          if (reopenAfter) reopenExes = closed.closed_executables;
        }
        const res = await invokeBackend<SwitchOutcome>("switch_account", {
          accountId: acc.id,
          target: settings?.default_switch_target ?? "unified",
        });
        if (reopenExes.length > 0) {
          const reopened = await invokeBackend<string[]>("reopen_apps", {
            executables: reopenExes,
          });
          if (reopened.length > 0 && res.history_id) {
            await invokeBackend("record_switch_reopen", {
              historyId: res.history_id,
              reopenedApps: reopened,
            }).catch(() => {});
          }
        }
        setStatusMsg(`${t(lang, "toastSwitched")}: ${res.switched_to.name}`);
        await load();
      } catch (err) {
        setStatusMsg(err instanceof Error ? err.message : String(err));
      } finally {
        setBusyId(null);
      }
    },
    [lang, load, settings?.default_switch_target],
  );

  const requestSwitch = useCallback(
    async (acc: AccountSummary) => {
      const target = settings?.default_switch_target ?? "unified";
      if (target === "cli_only" || settings?.close_preference === "credentials_only") {
        await executeSwitch(acc, false, false);
        return;
      }
      const procCheck = await invokeBackend<ProcessCheckResult>("check_processes");
      if (!procCheck.running) {
        await executeSwitch(acc, false, false);
        return;
      }
      if (settings?.close_preference === "auto_close") {
        await executeSwitch(acc, true, settings.reopen_preference === "always");
        return;
      }
      setPendingBlocked({ account: acc, count: procCheck.count });
    },
    [executeSwitch, settings],
  );

  useEffect(() => {
    setSelectedIdx(0);
  }, [search]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (pendingBlocked) {
          setPendingBlocked(null);
        } else {
          void invokeBackend("hide_tray_window");
        }
      } else if (e.key === "ArrowDown" && filtered.length) {
        e.preventDefault();
        setSelectedIdx((i) => (i + 1) % filtered.length);
      } else if (e.key === "ArrowUp" && filtered.length) {
        e.preventDefault();
        setSelectedIdx((i) => (i - 1 + filtered.length) % filtered.length);
      } else if (e.key === "Enter" && filtered[selectedIdx] && !pendingBlocked) {
        e.preventDefault();
        void requestSwitch(filtered[selectedIdx]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [filtered, pendingBlocked, requestSwitch, selectedIdx]);

  const handleRefreshAll = async () => {
    setRefreshing(true);
    try {
      await invokeBackend("refresh_all_quotas");
      setStatusMsg(t(lang, "toastRefreshedAll"));
      await load();
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setRefreshing(false);
    }
  };

  const handleRollback = async () => {
    const prev = accounts.find((a) => a.is_previous);
    if (prev) {
      await requestSwitch(prev);
    }
  };

  const handleNextReady = async () => {
    try {
      const next = await invokeBackend<AccountSummary | null>("get_next_ready_account", {
        pool: "balanced",
      });
      if (!next) {
        setStatusMsg(t(lang, "noNextReadyMsg"));
        return;
      }
      await requestSwitch(next);
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-white dark:bg-[#13161F] text-zinc-900 dark:text-zinc-100 border border-zinc-200 dark:border-[#232735]">
      <div className="px-3.5 py-2.5 border-b border-zinc-200 dark:border-[#232735] flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <BrandMark size={22} />
          <span className="text-[13px] font-bold">{t(lang, "appTitle")}</span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => void handleNextReady()}
            className="p-1.5 rounded-md text-indigo-600 dark:text-indigo-400 hover:bg-indigo-50 dark:hover:bg-indigo-950/40 cursor-pointer"
            title={t(lang, "nextReadyBtn")}
          >
            <FastForward className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={() => void invokeBackend("toggle_hud_window")}
            className="p-1.5 rounded-md text-zinc-500 hover:text-zinc-900 dark:hover:text-white cursor-pointer"
            title={t(lang, "hudToggleBtn")}
          >
            <PictureInPicture2 className="w-3.5 h-3.5" />
          </button>
          {hasPrevious && (
            <button
              type="button"
              onClick={() => void handleRollback()}
              className="p-1.5 rounded-md text-amber-600 dark:text-amber-400 hover:bg-amber-50 dark:hover:bg-amber-950/40 cursor-pointer"
              title={t(lang, "rollback")}
            >
              <RotateCcw className="w-3.5 h-3.5" />
            </button>
          )}
          <button
            type="button"
            disabled={refreshing}
            onClick={() => void handleRefreshAll()}
            className="p-1.5 rounded-md text-zinc-500 hover:text-zinc-900 dark:hover:text-white cursor-pointer disabled:opacity-50"
            title={t(lang, "refreshAllQuotas")}
          >
            <RefreshCw className={`w-3.5 h-3.5 ${refreshing ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      <div className="px-2.5 py-2 border-b border-zinc-100 dark:border-[#1F2433]">
        <div className="relative">
          <Search className="w-3.5 h-3.5 text-zinc-400 absolute top-1/2 -translate-y-1/2 start-2.5" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t(lang, "traySearchPlaceholder")}
            className="w-full ps-8 pe-2.5 py-1.5 rounded-lg bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200 dark:border-[#232735] text-xs outline-none focus:border-indigo-500"
          />
        </div>
      </div>

      {pendingBlocked && (
        <div className="p-3 bg-amber-50 dark:bg-amber-950/50 border-b border-amber-200 dark:border-amber-900 space-y-2 text-xs">
          <div className="flex items-center gap-1.5 font-semibold text-amber-800 dark:text-amber-200">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            <span>
              {t(lang, "blockedTitle")} ({pendingBlocked.count})
            </span>
          </div>
          <div className="flex flex-wrap gap-1.5">
            <button
              type="button"
              onClick={() => void executeSwitch(pendingBlocked.account, true, true)}
              className="flex-1 py-1.5 px-2 rounded-lg bg-indigo-600 text-white font-semibold cursor-pointer"
            >
              {t(lang, "closeSwitchReopen")}
            </button>
            <button
              type="button"
              onClick={() => void executeSwitch(pendingBlocked.account, false, false)}
              className="py-1.5 px-2 rounded-lg border border-amber-300 dark:border-amber-800 text-amber-900 dark:text-amber-200 font-medium cursor-pointer"
            >
              {t(lang, "targetShared")}
            </button>
          </div>
        </div>
      )}

      {statusMsg && (
        <div className="px-3.5 py-1.5 text-xs bg-indigo-50 dark:bg-indigo-950/60 text-indigo-700 dark:text-indigo-200 border-b border-indigo-100 dark:border-indigo-900 truncate">
          {statusMsg}
        </div>
      )}

      <div className="flex-1 overflow-y-auto p-2 space-y-1.5">
        {filtered.length === 0 ? (
          <div className="py-12 text-center text-xs text-zinc-500">
            {t(lang, "noAccountsTitle")}
          </div>
        ) : (
          filtered.map((acc, idx) => {
            const h5 = acc.quota?.five_hour_remaining_percent;
            const wk = acc.quota?.weekly_remaining_percent;
            const c5 = acc.quota?.claude_gpt_5h_remaining_percent;
            const cwk = acc.quota?.claude_gpt_weekly_remaining_percent;
            const focused = idx === selectedIdx;
            return (
              <button
                key={acc.id}
                type="button"
                disabled={busyId === acc.id}
                onMouseEnter={() => setSelectedIdx(idx)}
                onClick={() => void requestSwitch(acc)}
                className={`w-full rounded-xl border p-2.5 text-start transition cursor-pointer space-y-2 ${
                  acc.is_active
                    ? "border-indigo-500 bg-indigo-50/50 dark:bg-indigo-950/30"
                    : focused
                      ? "border-zinc-300 dark:border-[#32384D] bg-zinc-50 dark:bg-[#1A1E2A]"
                      : "border-zinc-200/80 dark:border-[#232735] hover:bg-zinc-50 dark:hover:bg-[#1A1E2A]"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2 min-w-0">
                    <AvatarBadge
                      name={acc.name}
                      email={acc.email}
                      avatarUrl={acc.avatar_url}
                      color={acc.color}
                      size="sm"
                    />
                    <div className="min-w-0">
                      <div className="text-xs font-semibold truncate flex items-center gap-1.5">
                        <span className="truncate">{acc.name}</span>
                        {acc.is_active && <Check className="w-3.5 h-3.5 text-emerald-500 shrink-0" />}
                      </div>
                      <p className="text-xs text-zinc-500 dark:text-zinc-400 truncate">
                        {acc.email ?? acc.gcp_project_id ?? acc.api_key_hint ?? "—"}
                      </p>
                    </div>
                  </div>
                  <Zap className="w-3.5 h-3.5 text-indigo-500 shrink-0" />
                </div>

                {acc.auth_mode === "google_o_auth" &&
                  ((h5 !== null && h5 !== undefined) ||
                    (wk !== null && wk !== undefined) ||
                    (c5 !== null && c5 !== undefined) ||
                    (cwk !== null && cwk !== undefined)) && (
                    <div className="space-y-1.5 text-xs tabular-nums">
                      <div className="grid grid-cols-2 gap-2">
                        <div className="space-y-0.5">
                          <div className="flex justify-between">
                            <span className="text-zinc-500">Gemini {t(lang, "quotaShort5h")}</span>
                            <span className={`font-semibold ${quotaTone(h5).text}`}>
                              {h5 !== null && h5 !== undefined ? `${Math.round(h5)}%` : "—"}
                            </span>
                          </div>
                          <div className="h-1 rounded-full bg-zinc-200 dark:bg-zinc-800 overflow-hidden">
                            <div
                              className={`h-full ${quotaTone(h5).bar}`}
                              style={{ width: `${Math.max(0, Math.min(100, h5 ?? 0))}%` }}
                            />
                          </div>
                        </div>
                        <div className="space-y-0.5">
                          <div className="flex justify-between">
                            <span className="text-zinc-500">Gemini W</span>
                            <span className={`font-semibold ${quotaTone(wk).text}`}>
                              {wk !== null && wk !== undefined ? `${Math.round(wk)}%` : "—"}
                            </span>
                          </div>
                          <div className="h-1 rounded-full bg-zinc-200 dark:bg-zinc-800 overflow-hidden">
                            <div
                              className={`h-full ${quotaTone(wk).bar}`}
                              style={{ width: `${Math.max(0, Math.min(100, wk ?? 0))}%` }}
                            />
                          </div>
                        </div>
                      </div>
                      {((c5 !== null && c5 !== undefined) || (cwk !== null && cwk !== undefined)) && (
                        <div className="flex items-center justify-between text-[11px] text-zinc-500 pt-0.5">
                          <span>{t(lang, "poolClaudeGpt")}</span>
                          <span>
                            <span className={`font-semibold ${quotaTone(c5).text}`}>
                              {c5 !== null && c5 !== undefined ? `${Math.round(c5)}%` : "—"}
                            </span>
                            <span className="mx-1 text-zinc-400">/</span>
                            <span className={`font-semibold ${quotaTone(cwk).text}`}>
                              {cwk !== null && cwk !== undefined ? `${Math.round(cwk)}%` : "—"}
                            </span>
                          </span>
                        </div>
                      )}
                    </div>
                  )}
              </button>
            );
          })
        )}
      </div>

      <div className="p-2 border-t border-zinc-200 dark:border-[#232735] flex items-center gap-1.5 bg-zinc-50 dark:bg-[#0B0D12]">
        <button
          type="button"
          onClick={() => void invokeBackend("open_main_window")}
          className="flex-1 inline-flex items-center justify-center gap-1.5 py-1.5 rounded-lg bg-indigo-600 text-white text-xs font-semibold hover:bg-indigo-700 cursor-pointer"
        >
          <ExternalLink className="w-3.5 h-3.5" />
          {t(lang, "trayOpenMain")}
        </button>
        <button
          type="button"
          onClick={() => void invokeBackend("quit_app")}
          className="p-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-zinc-500 hover:text-rose-500 cursor-pointer"
          title={t(lang, "trayQuit")}
        >
          <Power className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
}

export default TrayMenu;
