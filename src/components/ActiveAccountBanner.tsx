import { AlertTriangle, FastForward, Flame, RefreshCw, ShieldCheck } from "lucide-react";
import { t } from "../lib/i18n";
import { maskEmail } from "../lib/format";
import { AvatarBadge } from "./AvatarBadge";
import { UsagePoolsPanel } from "./UsagePoolsPanel";
import type { AccountSummary, LanguageMode, LiveSessionInfo, SwitchTarget } from "../types";

interface ActiveAccountBannerProps {
  lang: LanguageMode;
  activeAccount: AccountSummary | null;
  liveSession: LiveSessionInfo | null;
  switchTarget: SwitchTarget;
  masked: boolean;
  warmingUp?: boolean;
  onChangeTarget: (target: SwitchTarget) => void;
  onSyncTokens: () => void;
  onRotateNext: () => void;
  onWarmupAll: () => void;
  onCaptureLive: () => void;
  onInspectActive?: () => void;
}

export function ActiveAccountBanner({
  lang,
  activeAccount,
  liveSession,
  switchTarget,
  masked,
  warmingUp = false,
  onChangeTarget,
  onSyncTokens,
  onRotateNext,
  onWarmupAll,
  onCaptureLive,
  onInspectActive,
}: ActiveAccountBannerProps) {
  const hasMismatch =
    liveSession?.present &&
    liveSession.email &&
    (!activeAccount ||
      activeAccount.email?.toLowerCase() !== liveSession.email.toLowerCase());

  return (
    <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-4 space-y-4">
      <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
        <div
          className={`flex items-center gap-3.5 min-w-0 ${activeAccount && onInspectActive ? "cursor-pointer" : ""}`}
          onClick={() => activeAccount && onInspectActive?.()}
        >
          <AvatarBadge
            name={activeAccount?.name ?? "Antigravity"}
            email={activeAccount?.email}
            avatarUrl={activeAccount?.avatar_url}
            color={activeAccount?.color ?? "#4F46E5"}
            size="lg"
          />
          <div className="min-w-0">
            <div className="flex items-center gap-2 flex-wrap">
              <span className="text-xs font-semibold uppercase tracking-wide text-zinc-500 dark:text-zinc-400">
                {t(lang, "activeSpotlight")}
              </span>
              {activeAccount && (
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-xs font-medium bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300">
                  <ShieldCheck className="w-3.5 h-3.5" />
                  {t(lang, "activeBadge")}
                </span>
              )}
              {activeAccount?.plan_label && (
                <span className="px-2 py-0.5 rounded-md text-xs font-medium bg-indigo-50 text-indigo-700 dark:bg-indigo-950/60 dark:text-indigo-300">
                  {activeAccount.plan_label}
                </span>
              )}
            </div>
            {activeAccount ? (
              <div className="mt-0.5 flex items-baseline gap-2 flex-wrap">
                <span className="text-base font-bold text-zinc-900 dark:text-white truncate">
                  {activeAccount.name}
                </span>
                <span className="text-[13px] text-zinc-500 dark:text-zinc-400 truncate">
                  {masked
                    ? maskEmail(activeAccount.email)
                    : activeAccount.email ??
                      activeAccount.gcp_project_id ??
                      activeAccount.api_key_hint ??
                      "—"}
                </span>
              </div>
            ) : (
              <p className="mt-0.5 text-[13px] text-zinc-500 dark:text-zinc-400">
                {t(lang, "noActiveAccount")}
              </p>
            )}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex items-center rounded-lg border border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12] p-0.5 text-xs font-medium">
            {(
              [
                ["unified", t(lang, "targetUnified")],
                ["cli_only", t(lang, "targetCli")],
                ["shared_only", t(lang, "targetShared")],
              ] as const
            ).map(([val, label]) => (
              <button
                key={val}
                type="button"
                onClick={() => onChangeTarget(val)}
                className={`px-2.5 py-1.5 rounded-md transition cursor-pointer ${
                  switchTarget === val
                    ? "bg-white dark:bg-[#1E2333] text-zinc-900 dark:text-white font-semibold"
                    : "text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-white"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          {activeAccount && (
            <>
              <button
                type="button"
                onClick={onRotateNext}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold transition cursor-pointer"
                title={t(lang, "nextReadyBtn")}
              >
                <FastForward className="w-3.5 h-3.5" />
                <span>{t(lang, "nextReadyBtn")}</span>
              </button>
              <button
                type="button"
                disabled={warmingUp}
                onClick={onWarmupAll}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-amber-300 dark:border-amber-800/70 bg-amber-50/70 dark:bg-amber-950/30 text-xs font-medium text-amber-800 dark:text-amber-300 hover:bg-amber-100 dark:hover:bg-amber-950/50 transition cursor-pointer disabled:opacity-50"
                title={t(lang, "warmupAllBtn")}
              >
                <Flame className={`w-3.5 h-3.5 ${warmingUp ? "animate-pulse" : ""}`} />
                <span>{t(lang, "warmupAllBtn")}</span>
              </button>
              <button
                type="button"
                onClick={onSyncTokens}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-xs font-medium text-zinc-700 dark:text-zinc-200 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] transition cursor-pointer"
              >
                <RefreshCw className="w-3.5 h-3.5" />
                <span>{t(lang, "syncNow")}</span>
              </button>
            </>
          )}
        </div>
      </div>

      {activeAccount?.auth_mode === "google_o_auth" && (
        <div className="pt-3 border-t border-zinc-100 dark:border-[#1F2433]">
          <UsagePoolsPanel lang={lang} quota={activeAccount.quota} wide />
        </div>
      )}

      {hasMismatch && (
        <div className="pt-3 border-t border-amber-200/80 dark:border-amber-900/50 flex flex-wrap items-center justify-between gap-2 text-xs">
          <div className="flex items-center gap-2 text-amber-800 dark:text-amber-300">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            <span>
              {t(lang, "liveMismatchTitle")}:{" "}
              <strong className="font-semibold">{liveSession?.email}</strong>
            </span>
          </div>
          <button
            type="button"
            onClick={onCaptureLive}
            className="px-3 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-700 text-white font-semibold transition cursor-pointer"
          >
            {t(lang, "liveMismatchCta")}
          </button>
        </div>
      )}
    </section>
  );
}
