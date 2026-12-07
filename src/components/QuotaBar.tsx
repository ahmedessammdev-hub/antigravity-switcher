import { formatResetCountdown, quotaTone } from "../lib/format";
import { t } from "../lib/i18n";
import type { LanguageMode } from "../types";

interface QuotaBarProps {
  lang: LanguageMode;
  label: string;
  percent: number | null | undefined;
  resetAt?: string | null;
  compact?: boolean;
}

export function QuotaBar({
  lang,
  label,
  percent,
  resetAt,
  compact = false,
}: QuotaBarProps) {
  const tone = quotaTone(percent);
  const resetText = formatResetCountdown(resetAt, lang);
  const clamped = percent !== null && percent !== undefined ? Math.max(0, Math.min(100, percent)) : 0;

  return (
    <div className={compact ? "space-y-1" : "space-y-1.5"}>
      <div className="flex items-center justify-between gap-2 text-xs">
        <span className="font-medium text-zinc-600 dark:text-zinc-300 truncate">{label}</span>
        <div className="flex items-center gap-2 shrink-0 tabular-nums">
          {resetText && (
            <span className="text-[12px] text-zinc-500 dark:text-zinc-400">
              {resetText === "now" || resetText === "الآن"
                ? t(lang, "quotaReady")
                : `${t(lang, "quotaResetsIn")} ${resetText}`}
            </span>
          )}
          <span className={`font-semibold ${tone.text}`}>
            {percent !== null && percent !== undefined ? `${Math.round(percent)}%` : "—"}
          </span>
        </div>
      </div>

      <div className="h-1.5 w-full rounded-full bg-zinc-200/80 dark:bg-zinc-800 overflow-hidden">
        <div
          className={`h-full rounded-full transition-all duration-300 ${tone.bar}`}
          style={{ width: percent !== null && percent !== undefined ? `${clamped}%` : "0%" }}
        />
      </div>
    </div>
  );
}
