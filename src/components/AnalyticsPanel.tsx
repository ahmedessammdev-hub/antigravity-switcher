import { Clock, Flame, Layers, RefreshCw, Zap } from "lucide-react";
import { formatResetCountdown, quotaTone } from "../lib/format";
import { t } from "../lib/i18n";
import type {
  AccountSummary,
  BurnRateEstimate,
  LanguageMode,
  QuotaAnalytics,
  QuotaSnapshot,
} from "../types";

interface AnalyticsPanelProps {
  lang: LanguageMode;
  analytics: QuotaAnalytics | null;
  accounts: AccountSummary[];
  onRefresh: () => void;
  onSwitchAccount: (acc: AccountSummary) => void;
}

function formatEta(minutes: number | null, lang: LanguageMode): string {
  if (minutes === null) {
    return t(lang, "burnRateStable");
  }
  if (minutes <= 0) {
    return t(lang, "burnRateDepleted");
  }
  if (minutes < 60) {
    return lang === "ar" ? `~${minutes} دقيقة` : `~${minutes}m`;
  }
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return lang === "ar" ? `~${h}س ${m}د` : `~${h}h ${m}m`;
}

function Sparkline({
  snapshots,
  field,
  strokeClass,
}: {
  snapshots: QuotaSnapshot[];
  field: "gemini_5h" | "claude_5h";
  strokeClass: string;
}) {
  const pts = snapshots
    .map((s) => s[field])
    .filter((v): v is number => v !== null && v !== undefined);
  if (pts.length < 2) return null;

  const w = 180;
  const h = 36;
  const coords = pts.map((v, i) => {
    const x = (i / (pts.length - 1)) * (w - 4) + 2;
    const y = h - 3 - (Math.max(0, Math.min(100, v)) / 100) * (h - 6);
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });

  return (
    <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} className="overflow-visible">
      <polyline
        fill="none"
        strokeWidth={2}
        strokeLinecap="round"
        strokeLinejoin="round"
        className={strokeClass}
        points={coords.join(" ")}
      />
    </svg>
  );
}

function BurnCard({
  lang,
  title,
  burn,
  snapshots,
  field,
  strokeClass,
}: {
  lang: LanguageMode;
  title: string;
  burn: BurnRateEstimate | null;
  snapshots: QuotaSnapshot[];
  field: "gemini_5h" | "claude_5h";
  strokeClass: string;
}) {
  return (
    <div className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-4 space-y-2.5">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-700 dark:text-zinc-200">
          <Flame className="w-3.5 h-3.5 text-amber-500" />
          <span>{title}</span>
        </div>
        {burn && (
          <span className={`text-xs font-bold tabular-nums ${quotaTone(burn.current_percent).text}`}>
            {Math.round(burn.current_percent)}% {t(lang, "leftLabel")}
          </span>
        )}
      </div>

      {burn ? (
        <div className="flex items-end justify-between gap-3">
          <div className="space-y-0.5">
            <p className="text-lg font-bold tabular-nums text-zinc-900 dark:text-white">
              {burn.percent_per_hour > 0 ? `${burn.percent_per_hour}% / h` : "0% / h"}
            </p>
            <p className="text-xs text-zinc-500 dark:text-zinc-400">
              {burn.eta_minutes !== null
                ? `${t(lang, "burnRateEtaPrefix")} ${formatEta(burn.eta_minutes, lang)}`
                : t(lang, "burnRateStable")}
            </p>
          </div>
          <Sparkline snapshots={snapshots} field={field} strokeClass={strokeClass} />
        </div>
      ) : (
        <p className="text-xs text-zinc-500 dark:text-zinc-400">{t(lang, "burnRateCollecting")}</p>
      )}
    </div>
  );
}

export function AnalyticsPanel({
  lang,
  analytics,
  accounts,
  onRefresh,
  onSwitchAccount,
}: AnalyticsPanelProps) {
  return (
    <div className="space-y-5 max-w-5xl">
      {/* Combined Capacity across all healthy accounts */}
      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-4">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Layers className="w-4 h-4 text-indigo-500" />
            <div>
              <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
                {t(lang, "combinedCapacityTitle")}
              </h2>
              <p className="text-xs text-zinc-500 dark:text-zinc-400">
                {t(lang, "combinedCapacityDesc")} ({analytics?.healthy_account_count ?? 0})
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onRefresh}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            {t(lang, "refreshAllQuotas")}
          </button>
        </div>

        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 tabular-nums">
          <div className="rounded-lg bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#1E2230] p-3.5">
            <p className="text-xs text-zinc-500 dark:text-zinc-400">Gemini · {t(lang, "limit5h")}</p>
            <p className="mt-1 text-2xl font-bold text-indigo-600 dark:text-indigo-400">
              {analytics ? `${Math.round(analytics.combined_gemini_5h)}%` : "—"}
            </p>
          </div>
          <div className="rounded-lg bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#1E2230] p-3.5">
            <p className="text-xs text-zinc-500 dark:text-zinc-400">Gemini · {t(lang, "limitWeekly")}</p>
            <p className="mt-1 text-2xl font-bold text-emerald-600 dark:text-emerald-400">
              {analytics ? `${Math.round(analytics.combined_gemini_weekly)}%` : "—"}
            </p>
          </div>
          <div className="rounded-lg bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#1E2230] p-3.5">
            <p className="text-xs text-zinc-500 dark:text-zinc-400">Claude/GPT · {t(lang, "limit5h")}</p>
            <p className="mt-1 text-2xl font-bold text-cyan-600 dark:text-cyan-400">
              {analytics ? `${Math.round(analytics.combined_claude_5h)}%` : "—"}
            </p>
          </div>
          <div className="rounded-lg bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#1E2230] p-3.5">
            <p className="text-xs text-zinc-500 dark:text-zinc-400">Claude/GPT · {t(lang, "limitWeekly")}</p>
            <p className="mt-1 text-2xl font-bold text-violet-600 dark:text-violet-400">
              {analytics ? `${Math.round(analytics.combined_claude_weekly)}%` : "—"}
            </p>
          </div>
        </div>
      </section>

      {/* Active Account Burn Rate & ETA */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <BurnCard
          lang={lang}
          title={`${t(lang, "burnRateTitle")} — ${t(lang, "poolGemini")} (5h)`}
          burn={analytics?.active_gemini_burn ?? null}
          snapshots={analytics?.recent_snapshots ?? []}
          field="gemini_5h"
          strokeClass="stroke-indigo-500"
        />
        <BurnCard
          lang={lang}
          title={`${t(lang, "burnRateTitle")} — ${t(lang, "poolClaudeGpt")} (5h)`}
          burn={analytics?.active_claude_burn ?? null}
          snapshots={analytics?.recent_snapshots ?? []}
          field="claude_5h"
          strokeClass="stroke-cyan-500"
        />
      </div>

      {/* Upcoming Reset Timeline */}
      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-3.5">
        <div className="flex items-center gap-2">
          <Clock className="w-4 h-4 text-indigo-500" />
          <div>
            <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
              {t(lang, "resetTimelineTitle")}
            </h2>
            <p className="text-xs text-zinc-500 dark:text-zinc-400">
              {t(lang, "resetTimelineDesc")}
            </p>
          </div>
        </div>

        {!analytics || analytics.reset_timeline.length === 0 ? (
          <p className="text-[13px] text-zinc-500 py-8 text-center">
            {t(lang, "resetTimelineEmpty")}
          </p>
        ) : (
          <div className="divide-y divide-zinc-100 dark:divide-[#1F2433]">
            {analytics.reset_timeline.map((item, idx) => {
              const tone = quotaTone(item.remaining_percent);
              const countdown = formatResetCountdown(item.reset_at, lang);
              const accObj = accounts.find((a) => a.id === item.account_id);
              const poolLabel =
                item.pool === "claude_gpt" ? t(lang, "poolClaudeGpt") : t(lang, "poolGemini");
              const winLabel =
                item.window === "weekly" ? t(lang, "limitWeekly") : t(lang, "limit5h");

              return (
                <div
                  key={`${item.account_id}-${item.pool}-${item.window}-${idx}`}
                  className="py-2.5 flex flex-wrap items-center justify-between gap-3 text-[13px]"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <span className={`w-2 h-2 rounded-full shrink-0 ${tone.bar}`} />
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <span className="font-semibold text-zinc-900 dark:text-zinc-100 truncate">
                          {item.account_name}
                        </span>
                        {item.is_active && (
                          <span className="px-1.5 py-0.5 rounded text-[11px] font-medium bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300">
                            {t(lang, "activeBadge")}
                          </span>
                        )}
                      </div>
                      <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        {poolLabel} · {winLabel}
                      </p>
                    </div>
                  </div>

                  <div className="flex items-center gap-3 tabular-nums">
                    <span className={`text-xs font-semibold ${tone.text}`}>
                      {Math.round(item.remaining_percent)}% {t(lang, "leftLabel")}
                    </span>
                    <span className="px-2 py-0.5 rounded-md bg-zinc-100 dark:bg-[#1E2333] text-xs font-medium text-zinc-700 dark:text-zinc-200">
                      {countdown === "now" || countdown === "الآن"
                        ? t(lang, "quotaReady")
                        : `${t(lang, "quotaResetsIn")} ${countdown ?? ""}`}
                    </span>
                    {accObj && !accObj.is_active && (
                      <button
                        type="button"
                        onClick={() => onSwitchAccount(accObj)}
                        className="inline-flex items-center gap-1 px-2 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold cursor-pointer"
                      >
                        <Zap className="w-3 h-3" />
                        {t(lang, "switchBtn")}
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
