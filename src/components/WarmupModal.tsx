import { useMemo, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Flame,
  Loader2,
  MinusCircle,
  X,
} from "lucide-react";
import { formatResetCountdown, quotaTone } from "../lib/format";
import { t } from "../lib/i18n";
import { AvatarBadge } from "./AvatarBadge";
import type { AccountSummary, LanguageMode, WarmupOutcome, WarmupPoolResult } from "../types";

interface WarmupModalProps {
  lang: LanguageMode;
  accounts: AccountSummary[];
  defaultPools: string;
  initialAccountId?: string | null;
  onClose: () => void;
  onRunWarmup: (opts: {
    accountIds: string[] | null;
    pools: string;
    force: boolean;
  }) => Promise<WarmupOutcome[]>;
}

function isPoolIdle100(
  pct: number | null | undefined,
  resetAt: string | null | undefined,
): boolean {
  if (pct === null || pct === undefined || pct < 99) return false;
  if (!resetAt || !resetAt.trim()) return true;
  const ms = Date.parse(resetAt);
  return Number.isNaN(ms) || ms <= Date.now();
}

export function WarmupModal({
  lang,
  accounts,
  defaultPools,
  initialAccountId = null,
  onClose,
  onRunWarmup,
}: WarmupModalProps) {
  const oauthAccounts = useMemo(
    () => accounts.filter((a) => a.auth_mode === "google_o_auth"),
    [accounts],
  );

  const [scope, setScope] = useState<"all" | "specific">(
    initialAccountId ? "specific" : "all",
  );
  const [selectedIds, setSelectedIds] = useState<string[]>(() => {
    if (initialAccountId) return [initialAccountId];
    return oauthAccounts
      .filter((a) => !a.quota?.needs_reauth && !a.quota?.is_forbidden)
      .map((a) => a.id);
  });
  const [pools, setPools] = useState<string>(
    defaultPools === "gemini" || defaultPools === "claude" ? defaultPools : "both",
  );
  const [force, setForce] = useState<boolean>(Boolean(initialAccountId));
  const [running, setRunning] = useState(false);
  const [outcomes, setOutcomes] = useState<WarmupOutcome[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const toggleId = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id],
    );
  };

  const selectIdleOnly = () => {
    const idle = oauthAccounts
      .filter((a) => {
        if (a.quota?.needs_reauth || a.quota?.is_forbidden) return false;
        const gIdle = isPoolIdle100(
          a.quota?.five_hour_remaining_percent,
          a.quota?.five_hour_reset_at,
        );
        const cIdle = isPoolIdle100(
          a.quota?.claude_gpt_5h_remaining_percent,
          a.quota?.claude_gpt_5h_reset_at,
        );
        return gIdle || cIdle;
      })
      .map((a) => a.id);
    setSelectedIds(idle);
  };

  const handleRun = async () => {
    if (scope === "specific" && selectedIds.length === 0) return;
    setRunning(true);
    setError(null);
    setOutcomes(null);
    try {
      const res = await onRunWarmup({
        accountIds: scope === "all" ? null : selectedIds,
        pools,
        force,
      });
      setOutcomes(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  const renderPoolBadge = (r: WarmupPoolResult) => {
    const poolLabel = r.pool === "claude_gpt" ? "Claude & GPT" : "Gemini";
    const resetTxt = formatResetCountdown(r.new_reset_at, lang);

    if (r.status === "warmed") {
      return (
        <div
          key={r.pool}
          className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-emerald-50 dark:bg-emerald-950/40 border border-emerald-200/80 dark:border-emerald-900/60 text-xs"
        >
          <span className="inline-flex items-center gap-1.5 font-semibold text-emerald-700 dark:text-emerald-300">
            <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
            <span>{poolLabel}</span>
            {r.model_used && (
              <span className="font-mono text-[11px] opacity-80">({r.model_used})</span>
            )}
          </span>
          <span className="text-emerald-700 dark:text-emerald-300 tabular-nums">
            {resetTxt
              ? `${t(lang, "quotaResetsIn")} ${resetTxt}`
              : t(lang, "warmupPoolStarted")}
          </span>
        </div>
      );
    }

    if (r.status === "failed") {
      return (
        <div
          key={r.pool}
          className="px-2.5 py-1.5 rounded-lg bg-rose-50 dark:bg-rose-950/40 border border-rose-200/80 dark:border-rose-900/60 text-xs space-y-0.5"
        >
          <div className="flex items-center gap-1.5 font-semibold text-rose-700 dark:text-rose-300">
            <AlertCircle className="w-3.5 h-3.5 shrink-0" />
            <span>
              {poolLabel} — {t(lang, "warmupFailedLabel")}
            </span>
          </div>
          {r.detail && (
            <p className="text-[11px] text-rose-600 dark:text-rose-400 break-words">
              {r.detail}
            </p>
          )}
        </div>
      );
    }

    return (
      <div
        key={r.pool}
        className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-zinc-100/80 dark:bg-[#191D2A] border border-zinc-200/70 dark:border-[#252B3B] text-xs text-zinc-600 dark:text-zinc-300"
      >
        <span className="inline-flex items-center gap-1.5 font-medium">
          <MinusCircle className="w-3.5 h-3.5 shrink-0 text-zinc-400" />
          <span>{poolLabel}</span>
        </span>
        <span className="text-[11px] text-zinc-500 dark:text-zinc-400">
          {resetTxt
            ? `${t(lang, "quotaResetsIn")} ${resetTxt}`
            : r.detail ?? t(lang, "warmupSkippedLabel")}
        </span>
      </div>
    );
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-[1px] p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-xl rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] shadow-2xl overflow-hidden flex flex-col max-h-[88vh]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-4 border-b border-zinc-200 dark:border-[#232735] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Flame className="w-4 h-4 text-amber-500" />
            <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
              {t(lang, "warmupModalTitle")}
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded-lg text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-200 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4 overflow-y-auto text-xs">
          <p className="text-zinc-600 dark:text-zinc-400 leading-relaxed">
            {t(lang, "warmupModalDesc")}
          </p>

          {/* Scope Toggle: Warmup All vs Warmup Specific */}
          <div className="space-y-1.5">
            <label className="block font-semibold text-zinc-700 dark:text-zinc-200">
              {t(lang, "warmupScopeLabel")}
            </label>
            <div className="grid grid-cols-2 gap-1.5 p-1 rounded-lg bg-zinc-100 dark:bg-[#0B0D12] border border-zinc-200 dark:border-[#232735]">
              <button
                type="button"
                onClick={() => setScope("all")}
                className={`py-2 px-3 rounded-md font-semibold transition cursor-pointer ${
                  scope === "all"
                    ? "bg-white dark:bg-[#1E2333] text-zinc-900 dark:text-white shadow-xs"
                    : "text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-white"
                }`}
              >
                {t(lang, "warmupScopeAll")} ({oauthAccounts.length})
              </button>
              <button
                type="button"
                onClick={() => setScope("specific")}
                className={`py-2 px-3 rounded-md font-semibold transition cursor-pointer ${
                  scope === "specific"
                    ? "bg-white dark:bg-[#1E2333] text-zinc-900 dark:text-white shadow-xs"
                    : "text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-white"
                }`}
              >
                {t(lang, "warmupScopeSpecific")} ({selectedIds.length})
              </button>
            </div>
          </div>

          {/* Specific Account Checklist */}
          {scope === "specific" && (
            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-zinc-500 dark:text-zinc-400">
                  {t(lang, "warmupSelectAccountsHint")}
                </span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={selectIdleOnly}
                    className="text-indigo-600 dark:text-indigo-400 hover:underline font-medium cursor-pointer"
                  >
                    {t(lang, "warmupSelectIdleBtn")}
                  </button>
                  <button
                    type="button"
                    onClick={() => setSelectedIds(oauthAccounts.map((a) => a.id))}
                    className="text-zinc-600 dark:text-zinc-300 hover:underline font-medium cursor-pointer"
                  >
                    {t(lang, "allTags")}
                  </button>
                  <button
                    type="button"
                    onClick={() => setSelectedIds([])}
                    className="text-zinc-500 hover:underline cursor-pointer"
                  >
                    {t(lang, "warmupClearBtn")}
                  </button>
                </div>
              </div>

              <div className="max-h-48 overflow-y-auto rounded-lg border border-zinc-200 dark:border-[#232735] divide-y divide-zinc-100 dark:divide-[#1F2433]">
                {oauthAccounts.map((acc) => {
                  const checked = selectedIds.includes(acc.id);
                  const gPct = acc.quota?.five_hour_remaining_percent;
                  const cPct = acc.quota?.claude_gpt_5h_remaining_percent;
                  const gReset = formatResetCountdown(acc.quota?.five_hour_reset_at, lang);
                  const cReset = formatResetCountdown(acc.quota?.claude_gpt_5h_reset_at, lang);
                  const gIdle = isPoolIdle100(gPct, acc.quota?.five_hour_reset_at);
                  const cIdle = isPoolIdle100(cPct, acc.quota?.claude_gpt_5h_reset_at);
                  const broken = Boolean(acc.quota?.needs_reauth || acc.quota?.is_forbidden);

                  return (
                    <label
                      key={acc.id}
                      className={`flex items-center justify-between gap-3 px-3 py-2 cursor-pointer transition ${
                        checked
                          ? "bg-indigo-50/50 dark:bg-indigo-950/25"
                          : "hover:bg-zinc-50 dark:hover:bg-[#171B26]"
                      } ${broken ? "opacity-60" : ""}`}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={() => toggleId(acc.id)}
                        />
                        <AvatarBadge
                          name={acc.name}
                          email={acc.email}
                          avatarUrl={acc.avatar_url}
                          color={acc.color}
                          size="sm"
                        />
                        <div className="min-w-0">
                          <p className="font-semibold text-zinc-900 dark:text-zinc-100 truncate">
                            {acc.name}
                          </p>
                          <p className="text-[11px] text-zinc-500 dark:text-zinc-400 truncate">
                            {acc.email ?? "—"}
                          </p>
                        </div>
                      </div>

                      <div className="flex items-center gap-1.5 shrink-0 tabular-nums text-[11px]">
                        <span
                          className={`px-1.5 py-0.5 rounded font-medium ${
                            gIdle
                              ? "bg-amber-100 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300"
                              : "bg-zinc-100 dark:bg-[#1E2333] " + quotaTone(gPct).text
                          }`}
                        >
                          G: {gPct !== null && gPct !== undefined ? `${Math.round(gPct)}%` : "—"}
                          {gReset ? ` · ${gReset}` : gIdle ? " (idle)" : ""}
                        </span>
                        <span
                          className={`px-1.5 py-0.5 rounded font-medium ${
                            cIdle
                              ? "bg-amber-100 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300"
                              : "bg-zinc-100 dark:bg-[#1E2333] " + quotaTone(cPct).text
                          }`}
                        >
                          C: {cPct !== null && cPct !== undefined ? `${Math.round(cPct)}%` : "—"}
                          {cReset ? ` · ${cReset}` : cIdle ? " (idle)" : ""}
                        </span>
                      </div>
                    </label>
                  );
                })}
              </div>
            </div>
          )}

          {/* Target Pools Selector */}
          <div className="space-y-1.5">
            <label className="block font-semibold text-zinc-700 dark:text-zinc-200">
              {t(lang, "autoWarmupPoolsLabel")}
            </label>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  ["both", t(lang, "warmupPoolsBoth")],
                  ["gemini", t(lang, "warmupPoolsGemini")],
                  ["claude", t(lang, "warmupPoolsClaude")],
                ] as const
              ).map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  onClick={() => setPools(val)}
                  className={`py-2 px-2 rounded-lg border text-center font-medium transition cursor-pointer ${
                    pools === val
                      ? "border-indigo-500 bg-indigo-50 dark:bg-indigo-950/50 text-indigo-700 dark:text-indigo-300 font-semibold"
                      : "border-zinc-200 dark:border-[#232735] text-zinc-600 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A]"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          {/* Force Warmup Toggle */}
          <label className="flex items-start gap-2.5 text-zinc-700 dark:text-zinc-300 cursor-pointer pt-0.5">
            <input
              type="checkbox"
              checked={force}
              onChange={(e) => setForce(e.target.checked)}
              className="mt-0.5"
            />
            <span>{t(lang, "warmupForceLabel")}</span>
          </label>

          {error && (
            <div className="p-3 rounded-lg bg-rose-50 dark:bg-rose-950/50 border border-rose-200 dark:border-rose-900 text-rose-700 dark:text-rose-300">
              {error}
            </div>
          )}

          {/* Live Per-Account, Per-Pool Results */}
          {outcomes && outcomes.length > 0 && (
            <div className="space-y-2 pt-2 border-t border-zinc-200 dark:border-[#232735]">
              <p className="font-semibold text-zinc-800 dark:text-zinc-200">
                {t(lang, "warmupResultsHeading")}
              </p>
              <div className="space-y-2">
                {outcomes.map((o) => (
                  <div
                    key={o.account_id}
                    className="rounded-lg border border-zinc-200 dark:border-[#232735] bg-zinc-50/60 dark:bg-[#0B0D12]/70 p-3 space-y-2"
                  >
                    <p className="font-semibold text-zinc-900 dark:text-white">
                      {o.account_name}
                    </p>
                    {o.results && o.results.length > 0 ? (
                      <div className="space-y-1.5">
                        {o.results.map((r) => renderPoolBadge(r))}
                      </div>
                    ) : (
                      <p className="text-zinc-500 dark:text-zinc-400">
                        {o.error ?? o.skipped_reason ?? t(lang, "warmupSkippedLabel")}
                      </p>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        <div className="px-5 py-3.5 border-t border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12] flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="px-3.5 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-[#1A1E2A] cursor-pointer"
          >
            {t(lang, "closeBtn")}
          </button>
          <button
            type="button"
            disabled={running || (scope === "specific" && selectedIds.length === 0)}
            onClick={() => void handleRun()}
            className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-amber-600 hover:bg-amber-700 text-white text-xs font-semibold transition cursor-pointer disabled:opacity-50"
          >
            {running ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Flame className="w-3.5 h-3.5" />
            )}
            <span>
              {running
                ? t(lang, "warmupRunningBtn")
                : scope === "all"
                  ? t(lang, "warmupRunAllBtn")
                  : t(lang, "warmupRunSelectedBtn")}
            </span>
          </button>
        </div>
      </div>
    </div>
  );
}
