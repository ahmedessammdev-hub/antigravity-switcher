import { formatResetCountdown, quotaTone } from "../lib/format";
import { t } from "../lib/i18n";
import type { AccountQuota, LanguageMode } from "../types";

interface UsagePoolsPanelProps {
  lang: LanguageMode;
  quota: AccountQuota | null;
  wide?: boolean;
}

function QuotaRing({ percent }: { percent: number | null | undefined }) {
  const size = 18;
  const stroke = 2.5;
  const radius = (size - stroke) / 2;
  const circ = 2 * Math.PI * radius;
  const known = percent !== null && percent !== undefined;
  const clamped = known ? Math.max(0, Math.min(100, percent)) : 0;
  const offset = circ - (clamped / 100) * circ;

  const strokeColor = !known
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
        r={radius}
        fill="none"
        strokeWidth={stroke}
        className="stroke-zinc-200 dark:stroke-zinc-800"
      />
      {known && (
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          strokeWidth={stroke}
          strokeDasharray={circ}
          strokeDashoffset={offset}
          strokeLinecap="round"
          className={strokeColor}
        />
      )}
    </svg>
  );
}

function LimitRow({
  lang,
  label,
  percent,
  resetAt,
}: {
  lang: LanguageMode;
  label: string;
  percent: number | null | undefined;
  resetAt: string | null | undefined;
}) {
  const tone = quotaTone(percent);
  const resetText = formatResetCountdown(resetAt, lang);
  const known = percent !== null && percent !== undefined;

  return (
    <div className="flex items-center justify-between gap-2 py-1">
      <div className="min-w-0">
        <p className="text-xs font-medium text-zinc-700 dark:text-zinc-200">{label}</p>
        {resetText && (
          <p className="text-[11px] text-zinc-500 dark:text-zinc-400 tabular-nums">
            {resetText === "now" || resetText === "الآن"
              ? t(lang, "quotaReady")
              : `${t(lang, "quotaResetsIn")} ${resetText}`}
          </p>
        )}
      </div>

      <div className="flex items-center gap-2 shrink-0 tabular-nums">
        <span className={`text-xs font-semibold ${tone.text}`}>
          {known ? `${Math.round(percent)}% ${t(lang, "leftLabel")}` : "—"}
        </span>
        <QuotaRing percent={percent} />
      </div>
    </div>
  );
}

export function UsagePoolsPanel({ lang, quota, wide = false }: UsagePoolsPanelProps) {
  return (
    <div className="space-y-2">
      <div
        className={`grid gap-3 rounded-lg bg-zinc-50 dark:bg-[#0B0D12]/70 border border-zinc-200/70 dark:border-[#1E2230] p-3 ${
          wide ? "grid-cols-1 md:grid-cols-2" : "grid-cols-1 sm:grid-cols-2"
        }`}
      >
        <div className="space-y-1">
          <p className="text-xs font-semibold text-zinc-900 dark:text-zinc-100 pb-1 border-b border-zinc-200/70 dark:border-[#1E2230]">
            {t(lang, "poolGemini")}
          </p>
          <LimitRow
            lang={lang}
            label={t(lang, "limitWeekly")}
            percent={quota?.weekly_remaining_percent}
            resetAt={quota?.weekly_reset_at}
          />
          <LimitRow
            lang={lang}
            label={t(lang, "limit5h")}
            percent={quota?.five_hour_remaining_percent}
            resetAt={quota?.five_hour_reset_at}
          />
        </div>

        <div className="space-y-1">
          <p className="text-xs font-semibold text-zinc-900 dark:text-zinc-100 pb-1 border-b border-zinc-200/70 dark:border-[#1E2230]">
            {t(lang, "poolClaudeGpt")}
          </p>
          <LimitRow
            lang={lang}
            label={t(lang, "limitWeekly")}
            percent={quota?.claude_gpt_weekly_remaining_percent}
            resetAt={quota?.claude_gpt_weekly_reset_at}
          />
          <LimitRow
            lang={lang}
            label={t(lang, "limit5h")}
            percent={quota?.claude_gpt_5h_remaining_percent}
            resetAt={quota?.claude_gpt_5h_reset_at}
          />
        </div>
      </div>

      {quota?.error && (
        <p className="text-xs text-rose-600 dark:text-rose-400 px-1 truncate" title={quota.error}>
          {quota.error}
        </p>
      )}
    </div>
  );
}
