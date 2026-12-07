import { Check, Info, RefreshCw, Zap } from "lucide-react";
import {
  formatRelativeTime,
  formatResetCountdown,
  maskEmail,
  quotaTone,
} from "../lib/format";
import { t } from "../lib/i18n";
import { AvatarBadge } from "./AvatarBadge";
import type { AccountSummary, LanguageMode } from "../types";

interface AccountTableProps {
  lang: LanguageMode;
  accounts: AccountSummary[];
  maskedIds: string[];
  busyId: string | null;
  refreshingId: string | null;
  onSwitch: (acc: AccountSummary) => void;
  onInspect: (acc: AccountSummary) => void;
  onRefreshQuota: (acc: AccountSummary) => void;
}

export function AccountTable({
  lang,
  accounts,
  maskedIds,
  busyId,
  refreshingId,
  onSwitch,
  onInspect,
  onRefreshQuota,
}: AccountTableProps) {
  return (
    <div className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] overflow-x-auto">
      <table className="w-full text-start border-collapse text-[13px]">
        <thead>
          <tr className="border-b border-zinc-200 dark:border-[#232735] text-xs font-medium text-zinc-500 dark:text-zinc-400">
            <th className="py-2.5 px-4 text-start font-medium">{t(lang, "navAccounts")}</th>
            <th className="py-2.5 px-3 text-start font-medium">{t(lang, "planLabel").split("(")[0]}</th>
            <th className="py-2.5 px-3 text-end font-medium">{t(lang, "poolGemini")} (5H / W)</th>
            <th className="py-2.5 px-3 text-end font-medium">{t(lang, "poolClaudeGpt")} (5H / W)</th>
            <th className="py-2.5 px-3 text-end font-medium">{t(lang, "lastUsedLabel")}</th>
            <th className="py-2.5 px-4 text-end font-medium"></th>
          </tr>
        </thead>
        <tbody className="divide-y divide-zinc-100 dark:divide-[#1F2433]">
          {accounts.map((acc) => {
            const masked = maskedIds.includes(acc.id);
            const h5 = acc.quota?.five_hour_remaining_percent;
            const wk = acc.quota?.weekly_remaining_percent;
            const c5 = acc.quota?.claude_gpt_5h_remaining_percent;
            const cwk = acc.quota?.claude_gpt_weekly_remaining_percent;
            const h5Tone = quotaTone(h5);
            const wkTone = quotaTone(wk);
            const c5Tone = quotaTone(c5);
            const cwkTone = quotaTone(cwk);
            const h5Reset = formatResetCountdown(acc.quota?.five_hour_reset_at, lang);
            const c5Reset = formatResetCountdown(acc.quota?.claude_gpt_5h_reset_at, lang);
            return (
              <tr
                key={acc.id}
                className={`transition-colors ${
                  acc.is_active
                    ? "bg-indigo-50/40 dark:bg-indigo-950/20"
                    : "hover:bg-zinc-50 dark:hover:bg-[#171B26]"
                }`}
              >
                <td className="py-2.5 px-4">
                  <button
                    type="button"
                    onClick={() => onInspect(acc)}
                    className="flex items-center gap-2.5 text-start cursor-pointer"
                  >
                    <AvatarBadge
                      name={acc.name}
                      email={acc.email}
                      avatarUrl={acc.avatar_url}
                      color={acc.color}
                      size="sm"
                    />
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <span className="font-semibold text-zinc-900 dark:text-zinc-100 truncate">
                          {acc.name}
                        </span>
                        {acc.is_active && <Check className="w-3.5 h-3.5 text-emerald-500" />}
                      </div>
                      <p className="text-xs text-zinc-500 dark:text-zinc-400 truncate max-w-[240px]">
                        {acc.email
                          ? masked
                            ? maskEmail(acc.email)
                            : acc.email
                          : acc.gcp_project_id ?? acc.api_key_hint ?? "—"}
                      </p>
                    </div>
                  </button>
                </td>
                <td className="py-2.5 px-3 text-xs text-zinc-600 dark:text-zinc-300">
                  {acc.plan_label ?? "—"}
                </td>
                <td className="py-2.5 px-3 text-end tabular-nums">
                  <div className="font-semibold">
                    <span className={h5Tone.text}>
                      {h5 !== null && h5 !== undefined ? `${Math.round(h5)}%` : "—"}
                    </span>
                    <span className="text-zinc-400 mx-1">/</span>
                    <span className={wkTone.text}>
                      {wk !== null && wk !== undefined ? `${Math.round(wk)}%` : "—"}
                    </span>
                  </div>
                  {h5Reset && (
                    <div className="text-xs text-zinc-400">{h5Reset}</div>
                  )}
                </td>
                <td className="py-2.5 px-3 text-end tabular-nums">
                  <div className="font-semibold">
                    <span className={c5Tone.text}>
                      {c5 !== null && c5 !== undefined ? `${Math.round(c5)}%` : "—"}
                    </span>
                    <span className="text-zinc-400 mx-1">/</span>
                    <span className={cwkTone.text}>
                      {cwk !== null && cwk !== undefined ? `${Math.round(cwk)}%` : "—"}
                    </span>
                  </div>
                  {c5Reset && (
                    <div className="text-xs text-zinc-400">{c5Reset}</div>
                  )}
                </td>
                <td className="py-2.5 px-3 text-end text-xs text-zinc-500 dark:text-zinc-400 tabular-nums">
                  {formatRelativeTime(acc.last_used_at, lang)}
                </td>
                <td className="py-2.5 px-4 text-end">
                  <div className="inline-flex items-center gap-1">
                    {acc.auth_mode === "google_o_auth" && (
                      <button
                        type="button"
                        disabled={refreshingId === acc.id}
                        onClick={() => onRefreshQuota(acc)}
                        className="p-1.5 rounded-lg text-zinc-500 hover:bg-zinc-100 dark:hover:bg-[#1E2333] cursor-pointer"
                        title={t(lang, "refreshTokenBtn")}
                      >
                        <RefreshCw
                          className={`w-3.5 h-3.5 ${refreshingId === acc.id ? "animate-spin" : ""}`}
                        />
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => onInspect(acc)}
                      className="p-1.5 rounded-lg text-zinc-500 hover:bg-zinc-100 dark:hover:bg-[#1E2333] cursor-pointer"
                      title={t(lang, "inspectBtn")}
                    >
                      <Info className="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      disabled={busyId === acc.id}
                      onClick={() => onSwitch(acc)}
                      className={`inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
                        acc.is_active
                          ? "bg-zinc-100 dark:bg-[#1E2333] text-zinc-700 dark:text-zinc-200"
                          : "bg-indigo-600 hover:bg-indigo-700 text-white"
                      }`}
                    >
                      <Zap className="w-3 h-3" />
                      {t(lang, "switchBtn")}
                    </button>
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
