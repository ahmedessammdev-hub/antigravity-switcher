import { Zap } from "lucide-react";
import {
  computeAggregateQuota,
  findBestAvailableAccount,
  formatResetCountdown,
  quotaTone,
} from "../lib/format";
import { t } from "../lib/i18n";
import type { AccountSummary, LanguageMode, QuotaAnalytics } from "../types";

interface QuotaSummaryStripProps {
  lang: LanguageMode;
  accounts: AccountSummary[];
  analytics: QuotaAnalytics | null;
  onSwitchBest: (acc: AccountSummary) => void;
}

export function QuotaSummaryStrip({
  lang,
  accounts,
  analytics,
  onSwitchBest,
}: QuotaSummaryStripProps) {
  const best = findBestAvailableAccount(accounts);
  const { avg5h, avgWeekly, nearestResetIso } = computeAggregateQuota(accounts);
  const nextReset = formatResetCountdown(nearestResetIso, lang);

  const tone5h = quotaTone(avg5h);
  const toneWk = quotaTone(avgWeekly);

  return (
    <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
      <div className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] px-4 py-3">
        <p className="text-xs font-medium text-zinc-500 dark:text-zinc-400">
          {t(lang, "kpiTotalAccounts")}
        </p>
        <div className="mt-1 flex items-baseline justify-between gap-2">
          <span className="text-2xl font-bold tabular-nums text-zinc-900 dark:text-zinc-100">
            {accounts.length}
          </span>
          {nextReset && (
            <span className="text-xs text-zinc-500 dark:text-zinc-400 tabular-nums">
              {t(lang, "kpiNextReset")}: {nextReset}
            </span>
          )}
        </div>
      </div>

      <div className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] px-4 py-3">
        <p className="text-xs font-medium text-zinc-500 dark:text-zinc-400">
          {t(lang, "kpiCombinedGemini")}
        </p>
        <div className="mt-1 flex items-baseline justify-between gap-2 tabular-nums">
          <span className={`text-2xl font-bold ${tone5h.text}`}>
            {analytics && analytics.healthy_account_count > 0
              ? `${Math.round(analytics.combined_gemini_5h)}%`
              : avg5h !== null
                ? `${Math.round(avg5h)}%`
                : "—"}
          </span>
          {avg5h !== null && (
            <span className="text-xs text-zinc-500 dark:text-zinc-400">
              avg {Math.round(avg5h)}%
            </span>
          )}
        </div>
      </div>

      <div className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] px-4 py-3">
        <p className="text-xs font-medium text-zinc-500 dark:text-zinc-400">
          {t(lang, "kpiCombinedClaude")}
        </p>
        <div className="mt-1 flex items-baseline justify-between gap-2 tabular-nums">
          <span className={`text-2xl font-bold ${toneWk.text}`}>
            {analytics && analytics.healthy_account_count > 0
              ? `${Math.round(analytics.combined_claude_5h)}%`
              : avgWeekly !== null
                ? `${Math.round(avgWeekly)}%`
                : "—"}
          </span>
          {avgWeekly !== null && (
            <span className="text-xs text-zinc-500 dark:text-zinc-400">
              W {Math.round(avgWeekly)}%
            </span>
          )}
        </div>
      </div>

      <div className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] px-4 py-3 flex flex-col justify-between">
        <p className="text-xs font-medium text-zinc-500 dark:text-zinc-400">
          {t(lang, "kpiBestAvailable")}
        </p>
        {best ? (
          <div className="mt-1 flex items-center justify-between gap-2">
            <div className="min-w-0">
              <p className="text-sm font-semibold text-zinc-900 dark:text-zinc-100 truncate">
                {best.name}
              </p>
              <p className="text-xs font-semibold tabular-nums text-emerald-600 dark:text-emerald-400">
                {Math.round(best.quota?.effective_remaining_percent ?? 0)}%
              </p>
            </div>
            {!best.is_active && (
              <button
                type="button"
                onClick={() => onSwitchBest(best)}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold transition cursor-pointer shrink-0"
              >
                <Zap className="w-3.5 h-3.5" />
                {t(lang, "switchBtn")}
              </button>
            )}
          </div>
        ) : (
          <p className="mt-1 text-sm font-medium text-zinc-400">—</p>
        )}
      </div>
    </div>
  );
}
