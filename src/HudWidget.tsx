import { useCallback, useEffect, useState } from "react";
import { ExternalLink, FastForward, RefreshCw, X } from "lucide-react";
import { formatResetCountdown, quotaTone } from "./lib/format";
import { applyLanguageDirection, t } from "./lib/i18n";
import { invokeBackend, listenEvent } from "./lib/platform";
import { applyTheme } from "./lib/theme";
import type { AccountSummary, AppSettings, LanguageMode } from "./types";
import "./App.css";

function MiniRing({ percent }: { percent: number | null | undefined }) {
  const size = 20;
  const stroke = 2.6;
  const r = (size - stroke) / 2;
  const circ = 2 * Math.PI * r;
  const known = percent !== null && percent !== undefined;
  const clamped = known ? Math.max(0, Math.min(100, percent)) : 0;
  const offset = circ - (clamped / 100) * circ;
  const color = !known
    ? "stroke-zinc-300 dark:stroke-zinc-700"
    : clamped <= 15
      ? "stroke-rose-500"
      : clamped <= 40
        ? "stroke-amber-500"
        : "stroke-emerald-500";

  return (
    <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} className="-rotate-90 shrink-0">
      <circle
        cx={size / 2}
        cy={size / 2}
        r={r}
        fill="none"
        strokeWidth={stroke}
        className="stroke-zinc-200 dark:stroke-zinc-800"
      />
      {known && (
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          strokeWidth={stroke}
          strokeDasharray={circ}
          strokeDashoffset={offset}
          strokeLinecap="round"
          className={color}
        />
      )}
    </svg>
  );
}

export function HudWidget() {
  const [active, setActive] = useState<AccountSummary | null>(null);
  const [lang, setLang] = useState<LanguageMode>("en");
  const [busy, setBusy] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [statusNote, setStatusNote] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [acc, settings] = await Promise.all([
        invokeBackend<AccountSummary | null>("get_active_account"),
        invokeBackend<AppSettings>("get_settings"),
      ]);
      setActive(acc);
      setLang(settings.language);
      applyTheme(settings.theme);
      applyLanguageDirection(settings.language);
    } catch {
      // ignore transient errors in HUD
    }
  }, []);

  useEffect(() => {
    void load();
    let u1: (() => void) | undefined;
    let u2: (() => void) | undefined;
    let u3: (() => void) | undefined;
    void listenEvent("accounts-changed", () => void load()).then((fn) => (u1 = fn));
    void listenEvent("tray-refresh", () => void load()).then((fn) => (u2 = fn));
    void listenEvent("settings-changed", () => void load()).then((fn) => (u3 = fn));
    return () => {
      u1?.();
      u2?.();
      u3?.();
    };
  }, [load]);

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      if (active) {
        await invokeBackend("fetch_account_quota", { accountId: active.id });
      } else {
        await invokeBackend("refresh_all_quotas");
      }
      await load();
    } finally {
      setRefreshing(false);
    }
  };

  const handleNextReady = async () => {
    setBusy(true);
    setStatusNote(null);
    try {
      const out = await invokeBackend<{ switched_to: AccountSummary }>("switch_next_ready", {
        pool: "balanced",
      });
      setStatusNote(`→ ${out.switched_to.name}`);
      setTimeout(() => setStatusNote(null), 2200);
      await load();
    } catch (err) {
      setStatusNote(err instanceof Error ? err.message : String(err));
      setTimeout(() => setStatusNote(null), 2800);
    } finally {
      setBusy(false);
    }
  };

  const g5 = active?.quota?.five_hour_remaining_percent;
  const gw = active?.quota?.weekly_remaining_percent;
  const c5 = active?.quota?.claude_gpt_5h_remaining_percent;
  const cw = active?.quota?.claude_gpt_weekly_remaining_percent;
  const nextReset = formatResetCountdown(
    active?.quota?.five_hour_reset_at ?? active?.quota?.weekly_reset_at,
    lang,
  );

  return (
    <div className="h-screen w-screen flex flex-col justify-between bg-white dark:bg-[#11141C] text-zinc-900 dark:text-zinc-100 border border-zinc-200 dark:border-[#262C3D] p-2.5">
      {/* Draggable Header */}
      <div
        data-tauri-drag-region
        className="flex items-center justify-between gap-2 cursor-move pb-1.5 border-b border-zinc-200/80 dark:border-[#222736]"
      >
        <div data-tauri-drag-region className="flex items-center gap-1.5 min-w-0">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              quotaTone(active?.quota?.effective_remaining_percent).bar
            }`}
          />
          <span
            data-tauri-drag-region
            className="text-xs font-bold truncate text-zinc-900 dark:text-white"
          >
            {active ? active.name : t(lang, "noActiveAccount")}
          </span>
          {active?.plan_label && (
            <span className="px-1.5 py-0.2 rounded bg-indigo-50 dark:bg-indigo-950/60 text-indigo-700 dark:text-indigo-300 text-[10px] font-medium shrink-0">
              {active.plan_label}
            </span>
          )}
        </div>

        <div className="flex items-center gap-0.5 shrink-0">
          <button
            type="button"
            disabled={refreshing}
            onClick={() => void handleRefresh()}
            className="p-1 rounded text-zinc-500 hover:text-zinc-900 dark:hover:text-white cursor-pointer"
            title={t(lang, "refreshTokenBtn")}
          >
            <RefreshCw className={`w-3 h-3 ${refreshing ? "animate-spin" : ""}`} />
          </button>
          <button
            type="button"
            onClick={() => void invokeBackend("open_main_window")}
            className="p-1 rounded text-zinc-500 hover:text-zinc-900 dark:hover:text-white cursor-pointer"
            title={t(lang, "trayOpenMain")}
          >
            <ExternalLink className="w-3 h-3" />
          </button>
          <button
            type="button"
            onClick={() => void invokeBackend("set_hud_visible", { visible: false })}
            className="p-1 rounded text-zinc-500 hover:text-rose-500 cursor-pointer"
            title={t(lang, "hudHide")}
          >
            <X className="w-3 h-3" />
          </button>
        </div>
      </div>

      {/* Dual Pool Rings */}
      <div className="grid grid-cols-2 gap-2 py-1.5 tabular-nums">
        <div className="rounded-lg bg-zinc-50 dark:bg-[#171B26] border border-zinc-200/70 dark:border-[#232838] px-2 py-1.5 flex items-center justify-between gap-1.5">
          <div className="min-w-0">
            <p className="text-[10px] font-semibold text-zinc-500 dark:text-zinc-400">Gemini</p>
            <p className="text-xs font-bold leading-tight">
              <span className={quotaTone(g5).text}>
                {g5 !== null && g5 !== undefined ? `${Math.round(g5)}%` : "—"}
              </span>
              <span className="text-zinc-400 mx-0.5">/</span>
              <span className={quotaTone(gw).text}>
                {gw !== null && gw !== undefined ? `${Math.round(gw)}%` : "—"}
              </span>
            </p>
          </div>
          <MiniRing percent={g5 ?? gw} />
        </div>

        <div className="rounded-lg bg-zinc-50 dark:bg-[#171B26] border border-zinc-200/70 dark:border-[#232838] px-2 py-1.5 flex items-center justify-between gap-1.5">
          <div className="min-w-0">
            <p className="text-[10px] font-semibold text-zinc-500 dark:text-zinc-400">Claude/GPT</p>
            <p className="text-xs font-bold leading-tight">
              <span className={quotaTone(c5).text}>
                {c5 !== null && c5 !== undefined ? `${Math.round(c5)}%` : "—"}
              </span>
              <span className="text-zinc-400 mx-0.5">/</span>
              <span className={quotaTone(cw).text}>
                {cw !== null && cw !== undefined ? `${Math.round(cw)}%` : "—"}
              </span>
            </p>
          </div>
          <MiniRing percent={c5 ?? cw} />
        </div>
      </div>

      {/* Footer: Reset countdown + Quick Rotate Next Ready */}
      <div className="flex items-center justify-between gap-2 pt-1">
        <span className="text-[11px] text-zinc-500 dark:text-zinc-400 truncate tabular-nums">
          {statusNote
            ? statusNote
            : nextReset
              ? `${t(lang, "quotaResetsIn")} ${nextReset}`
              : t(lang, "hudDragHint")}
        </span>
        <button
          type="button"
          disabled={busy}
          onClick={() => void handleNextReady()}
          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-indigo-600 hover:bg-indigo-700 text-white text-[11px] font-semibold transition cursor-pointer disabled:opacity-50 shrink-0"
        >
          <FastForward className="w-3 h-3" />
          {t(lang, "nextReadyBtn")}
        </button>
      </div>
    </div>
  );
}

export default HudWidget;
