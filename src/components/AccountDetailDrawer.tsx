import { Copy, Edit3, Flame, KeyRound, RefreshCw, Terminal, X, Zap } from "lucide-react";
import { formatRelativeTime, maskEmail } from "../lib/format";
import { t } from "../lib/i18n";
import { AvatarBadge } from "./AvatarBadge";
import { QuotaBar } from "./QuotaBar";
import { UsagePoolsPanel } from "./UsagePoolsPanel";
import type { AccountSummary, LanguageMode, SwitchHistoryEntry } from "../types";

interface AccountDetailDrawerProps {
  lang: LanguageMode;
  account: AccountSummary;
  masked: boolean;
  refreshing: boolean;
  history: SwitchHistoryEntry[];
  onClose: () => void;
  onSwitch: () => void;
  onRefreshQuota: () => void;
  onReauth: () => void;
  onWarmup: () => void;
  onEdit: () => void;
  onCopyEmail: () => void;
  onCopyCli: () => void;
}

export function AccountDetailDrawer({
  lang,
  account,
  masked,
  refreshing,
  history,
  onClose,
  onSwitch,
  onRefreshQuota,
  onReauth,
  onWarmup,
  onEdit,
  onCopyEmail,
  onCopyCli,
}: AccountDetailDrawerProps) {
  const accountHistory = history
    .filter((h) => h.to_account_id === account.id || h.from_account_id === account.id)
    .slice(0, 8);

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/40 backdrop-blur-[1px]"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md h-full bg-white dark:bg-[#13161F] border-s border-zinc-200 dark:border-[#232735] flex flex-col shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-4 border-b border-zinc-200 dark:border-[#232735] flex items-center justify-between">
          <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
            {t(lang, "drawerTitle")}
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-zinc-500 hover:text-zinc-900 dark:hover:text-white cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-5">
          <div className="flex items-center gap-3.5">
            <AvatarBadge
              name={account.name}
              email={account.email}
              avatarUrl={account.avatar_url}
              color={account.color}
              size="lg"
            />
            <div className="min-w-0">
              <h3 className="text-base font-bold text-zinc-900 dark:text-white truncate">
                {account.name}
              </h3>
              <p className="text-xs text-zinc-500 dark:text-zinc-400 truncate">
                {account.email
                  ? masked
                    ? maskEmail(account.email)
                    : account.email
                  : account.gcp_project_id ?? account.api_key_hint ?? "—"}
              </p>
              {account.plan_label && (
                <span className="inline-block mt-1 px-2 py-0.5 rounded-md text-xs font-medium bg-indigo-50 text-indigo-700 dark:bg-indigo-950/60 dark:text-indigo-300">
                  {account.plan_label}
                </span>
              )}
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={onSwitch}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold cursor-pointer"
            >
              <Zap className="w-3.5 h-3.5" />
              {t(lang, "switchBtn")}
            </button>
            {account.auth_mode === "google_o_auth" && (
              <>
                <button
                  type="button"
                  disabled={refreshing}
                  onClick={onRefreshQuota}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer disabled:opacity-50"
                >
                  <RefreshCw className={`w-3.5 h-3.5 ${refreshing ? "animate-spin" : ""}`} />
                  {t(lang, "refreshTokenBtn")}
                </button>
                <button
                  type="button"
                  onClick={onWarmup}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-amber-300 dark:border-amber-800/70 text-xs font-medium text-amber-800 dark:text-amber-300 hover:bg-amber-50 dark:hover:bg-amber-950/40 cursor-pointer"
                >
                  <Flame className="w-3.5 h-3.5" />
                  {t(lang, "warmupAllBtn")}
                </button>
                <button
                  type="button"
                  onClick={onReauth}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-rose-300 dark:border-rose-800/70 text-xs font-medium text-rose-700 dark:text-rose-300 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer"
                >
                  <KeyRound className="w-3.5 h-3.5" />
                  {t(lang, "reauthBtn")}
                </button>
              </>
            )}
            <button
              type="button"
              onClick={onEdit}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer"
            >
              <Edit3 className="w-3.5 h-3.5" />
              {t(lang, "editBtn")}
            </button>
            {account.email && (
              <button
                type="button"
                onClick={onCopyEmail}
                className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer"
              >
                <Copy className="w-3.5 h-3.5" />
                {t(lang, "copyEmailBtn")}
              </button>
            )}
            {account.auth_mode !== "google_o_auth" && (
              <button
                type="button"
                onClick={onCopyCli}
                className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer"
              >
                <Terminal className="w-3.5 h-3.5" />
                {t(lang, "copyCliBtn")}
              </button>
            )}
          </div>

          {account.auth_mode === "google_o_auth" && (
            <div className="space-y-3 pt-3 border-t border-zinc-200 dark:border-[#232735]">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-zinc-900 dark:text-zinc-100">
                  {t(lang, "quota5hLabel")} & {t(lang, "quotaWeeklyLabel")}
                </span>
                {account.quota?.fetched_at && (
                  <span className="text-zinc-500 dark:text-zinc-400">
                    {t(lang, "quotaUpdatedAt")}:{" "}
                    {formatRelativeTime(account.quota.fetched_at, lang)}
                  </span>
                )}
              </div>

              <UsagePoolsPanel lang={lang} quota={account.quota} />

              {account.quota?.error && (
                <div className="p-3 rounded-lg bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
                  {account.quota.error}
                </div>
              )}

              <div className="space-y-2.5">
                <h4 className="text-xs font-semibold text-zinc-700 dark:text-zinc-300">
                  {t(lang, "quotaModelsTitle")}
                </h4>
                {account.quota && account.quota.models.length > 0 ? (
                  <div className="space-y-2.5">
                    {account.quota.models.map((m) => (
                      <QuotaBar
                        key={m.model_id}
                        lang={lang}
                        label={m.display_name}
                        percent={m.remaining_percent}
                        resetAt={m.reset_time}
                        compact
                      />
                    ))}
                  </div>
                ) : (
                  <p className="text-xs text-zinc-500 dark:text-zinc-400">
                    {t(lang, "quotaNoModels")}
                  </p>
                )}
              </div>
            </div>
          )}

          <div className="space-y-2 pt-3 border-t border-zinc-200 dark:border-[#232735]">
            <h4 className="text-xs font-semibold text-zinc-700 dark:text-zinc-300">
              {t(lang, "drawerAccountHistory")}
            </h4>
            {accountHistory.length === 0 ? (
              <p className="text-xs text-zinc-500">{t(lang, "drawerNoHistory")}</p>
            ) : (
              <div className="space-y-1.5">
                {accountHistory.map((item) => (
                  <div
                    key={item.id}
                    className="px-3 py-2 rounded-lg bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-100 dark:border-[#232735] flex items-center justify-between text-xs"
                  >
                    <span className="truncate font-medium text-zinc-700 dark:text-zinc-300">
                      {item.from_name ?? "—"} → {item.to_name}
                    </span>
                    <span className="text-zinc-500 shrink-0 tabular-nums">
                      {formatRelativeTime(item.timestamp, lang)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
