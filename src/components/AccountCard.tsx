import { useEffect, useRef, useState } from "react";
import {
  Check,
  Copy,
  Edit3,
  Eye,
  EyeOff,
  Flame,
  GripVertical,
  Info,
  KeyRound,
  MoreHorizontal,
  Pin,
  RefreshCw,
  Terminal,
  Trash2,
  Zap,
} from "lucide-react";
import { formatRelativeTime, maskEmail } from "../lib/format";
import { t } from "../lib/i18n";
import { AvatarBadge } from "./AvatarBadge";
import { UsagePoolsPanel } from "./UsagePoolsPanel";
import type { AccountSummary, LanguageMode } from "../types";

interface AccountCardProps {
  lang: LanguageMode;
  account: AccountSummary;
  masked: boolean;
  switching: boolean;
  refreshing: boolean;
  draggableEnabled: boolean;
  onDragStart?: () => void;
  onDragOver?: (e: React.DragEvent) => void;
  onDrop?: () => void;
  onSwitch: () => void;
  onInspect: () => void;
  onRefreshQuota: () => void;
  onReauth: () => void;
  onWarmup: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onTogglePin: () => void;
  onToggleMask: () => void;
  onCopyEmail: () => void;
  onCopyCli: () => void;
}

export function AccountCard({
  lang,
  account,
  masked,
  switching,
  refreshing,
  draggableEnabled,
  onDragStart,
  onDragOver,
  onDrop,
  onSwitch,
  onInspect,
  onRefreshQuota,
  onReauth,
  onWarmup,
  onEdit,
  onDelete,
  onTogglePin,
  onToggleMask,
  onCopyEmail,
  onCopyCli,
}: AccountCardProps) {
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const onDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [menuOpen]);

  const identityLine =
    account.auth_mode === "google_o_auth"
      ? masked
        ? maskEmail(account.email)
        : account.email ?? account.display_name ?? "—"
      : account.auth_mode === "gemini_api_key"
        ? account.api_key_hint ?? "••••"
        : account.gcp_project_id ?? "ADC";

  const healthMeta = (() => {
    switch (account.health_status) {
      case "healthy":
        return {
          label: t(lang, "healthHealthy"),
          cls: "bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300",
        };
      case "low_quota":
        return {
          label: t(lang, "healthLowQuota"),
          cls: "bg-amber-50 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300",
        };
      case "needs_reauth":
        return {
          label: t(lang, "healthNeedsReauth"),
          cls: "bg-rose-50 text-rose-700 dark:bg-rose-950/60 dark:text-rose-300",
        };
      case "error":
        return {
          label: t(lang, "healthError"),
          cls: "bg-rose-50 text-rose-700 dark:bg-rose-950/60 dark:text-rose-300",
        };
      default:
        return {
          label: t(lang, "healthUnknown"),
          cls: "bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400",
        };
    }
  })();

  return (
    <article
      draggable={draggableEnabled}
      onDragStart={onDragStart}
      onDragOver={onDragOver}
      onDrop={onDrop}
      className={`group relative rounded-xl border bg-white dark:bg-[#13161F] transition-colors ${
        account.is_active
          ? "border-indigo-500 ring-1 ring-indigo-500/30"
          : "border-zinc-200 dark:border-[#232735] hover:border-zinc-300 dark:hover:border-[#32384D]"
      }`}
    >
      <div className="p-4 flex flex-col gap-3.5">
        <div className="flex items-start justify-between gap-2.5">
          <div className="flex items-center gap-3 min-w-0">
            {draggableEnabled && (
              <span
                className="text-zinc-300 dark:text-zinc-700 group-hover:text-zinc-500 cursor-grab shrink-0 -ms-1"
                aria-hidden="true"
              >
                <GripVertical className="w-4 h-4" />
              </span>
            )}
            <button
              type="button"
              onClick={onInspect}
              className="flex items-center gap-3 min-w-0 text-start cursor-pointer"
            >
              <AvatarBadge
                name={account.name}
                email={account.email}
                avatarUrl={account.avatar_url}
                color={account.color}
              />
              <div className="min-w-0">
                <div className="flex items-center gap-1.5 flex-wrap">
                  <h3 className="text-[14px] font-semibold text-zinc-900 dark:text-zinc-100 truncate">
                    {account.name}
                  </h3>
                  {account.pinned && (
                    <Pin className="w-3.5 h-3.5 text-amber-500 shrink-0" />
                  )}
                  {account.is_active && (
                    <span className="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded-md text-xs font-medium bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300">
                      <Check className="w-3 h-3" />
                      {t(lang, "activeBadge")}
                    </span>
                  )}
                  {!account.is_active && account.is_previous && (
                    <span className="px-1.5 py-0.5 rounded-md text-xs font-medium bg-amber-50 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300">
                      {t(lang, "previousBadge")}
                    </span>
                  )}
                </div>
                <p className="text-xs text-zinc-500 dark:text-zinc-400 truncate mt-0.5">
                  {identityLine}
                </p>
              </div>
            </button>
          </div>

          <div className="flex items-center gap-1 shrink-0" ref={menuRef}>
            {account.auth_mode === "google_o_auth" && (
              <>
                <button
                  type="button"
                  onClick={onWarmup}
                  className="p-1.5 rounded-lg text-amber-600 dark:text-amber-400 hover:bg-amber-50 dark:hover:bg-amber-950/40 transition cursor-pointer"
                  title={t(lang, "warmupOneBtn")}
                >
                  <Flame className="w-4 h-4" />
                </button>
                <button
                  type="button"
                  disabled={refreshing}
                  onClick={onRefreshQuota}
                  className="p-1.5 rounded-lg text-zinc-500 hover:text-zinc-900 dark:hover:text-white hover:bg-zinc-100 dark:hover:bg-[#1E2333] transition cursor-pointer disabled:opacity-50"
                  title={t(lang, "refreshTokenBtn")}
                >
                  <RefreshCw className={`w-4 h-4 ${refreshing ? "animate-spin" : ""}`} />
                </button>
              </>
            )}

            <div className="relative">
              <button
                type="button"
                onClick={() => setMenuOpen((o) => !o)}
                className="p-1.5 rounded-lg text-zinc-500 hover:text-zinc-900 dark:hover:text-white hover:bg-zinc-100 dark:hover:bg-[#1E2333] transition cursor-pointer"
                aria-label="More actions"
              >
                <MoreHorizontal className="w-4 h-4" />
              </button>

              {menuOpen && (
                <div className="absolute end-0 mt-1 w-48 rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#181C28] shadow-lg py-1 z-30 text-xs">
                  <MenuRow
                    icon={Info}
                    label={t(lang, "inspectBtn")}
                    onClick={() => {
                      setMenuOpen(false);
                      onInspect();
                    }}
                  />
                  {account.auth_mode === "google_o_auth" && (
                    <>
                      <MenuRow
                        icon={Flame}
                        label={t(lang, "warmupOneBtn")}
                        onClick={() => {
                          setMenuOpen(false);
                          onWarmup();
                        }}
                      />
                      <MenuRow
                        icon={KeyRound}
                        label={t(lang, "reauthBtn")}
                        onClick={() => {
                          setMenuOpen(false);
                          onReauth();
                        }}
                      />
                    </>
                  )}
                  <MenuRow
                    icon={Pin}
                    label={account.pinned ? t(lang, "unpinAccount") : t(lang, "pinAccount")}
                    onClick={() => {
                      setMenuOpen(false);
                      onTogglePin();
                    }}
                  />
                  {account.email && (
                    <MenuRow
                      icon={Copy}
                      label={t(lang, "copyEmailBtn")}
                      onClick={() => {
                        setMenuOpen(false);
                        onCopyEmail();
                      }}
                    />
                  )}
                  {account.auth_mode !== "google_o_auth" && (
                    <MenuRow
                      icon={Terminal}
                      label={t(lang, "copyCliBtn")}
                      onClick={() => {
                        setMenuOpen(false);
                        onCopyCli();
                      }}
                    />
                  )}
                  {account.email && (
                    <MenuRow
                      icon={masked ? Eye : EyeOff}
                      label={masked ? t(lang, "unmaskEmail") : t(lang, "maskEmail")}
                      onClick={() => {
                        setMenuOpen(false);
                        onToggleMask();
                      }}
                    />
                  )}
                  <MenuRow
                    icon={Edit3}
                    label={t(lang, "editBtn")}
                    onClick={() => {
                      setMenuOpen(false);
                      onEdit();
                    }}
                  />
                  <div className="my-1 border-t border-zinc-100 dark:border-[#232735]" />
                  <MenuRow
                    icon={Trash2}
                    label={t(lang, "deleteBtn")}
                    danger
                    onClick={() => {
                      setMenuOpen(false);
                      onDelete();
                    }}
                  />
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Plan, Health & Tags */}
        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          {account.plan_label && (
            <span className="px-2 py-0.5 rounded-md font-medium bg-indigo-50 text-indigo-700 dark:bg-indigo-950/60 dark:text-indigo-300">
              {account.plan_label}
            </span>
          )}
          <span className={`px-2 py-0.5 rounded-md font-medium ${healthMeta.cls}`}>
            {healthMeta.label}
          </span>
          {account.tags.map((tag) => (
            <span
              key={tag}
              className="px-2 py-0.5 rounded-md bg-zinc-100 dark:bg-[#1A1E2A] text-zinc-600 dark:text-zinc-400"
            >
              #{tag}
            </span>
          ))}
        </div>

        {/* Live Gemini + Claude/GPT 5-Hour & Weekly Usage Quotas */}
        {account.auth_mode === "google_o_auth" && (
          <UsagePoolsPanel lang={lang} quota={account.quota} />
        )}

        {account.notes.trim() && (
          <p className="text-xs text-zinc-600 dark:text-zinc-400 line-clamp-2">
            {account.notes}
          </p>
        )}

        <div className="pt-2.5 border-t border-zinc-100 dark:border-[#1F2433] flex items-center justify-between gap-2">
          <div className="text-xs text-zinc-500 dark:text-zinc-400 tabular-nums truncate">
            <span>{formatRelativeTime(account.last_used_at, lang)}</span>
            <span className="mx-1.5">·</span>
            <span>
              {account.switch_count} {t(lang, "switchesLabel")}
            </span>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            {account.auth_mode === "google_o_auth" &&
              (account.health_status === "needs_reauth" ||
                account.health_status === "error" ||
                !account.has_refresh_token) && (
                <button
                  type="button"
                  onClick={onReauth}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-700 text-white text-xs font-semibold transition cursor-pointer"
                >
                  <KeyRound className="w-3.5 h-3.5" />
                  <span>{t(lang, "reauthBtn")}</span>
                </button>
              )}

            <button
              type="button"
              disabled={switching}
              onClick={onSwitch}
              className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer shrink-0 ${
                account.is_active
                  ? "bg-zinc-100 dark:bg-[#1E2333] text-zinc-800 dark:text-zinc-200 hover:bg-zinc-200 dark:hover:bg-[#272D40]"
                  : "bg-indigo-600 hover:bg-indigo-700 text-white"
              } disabled:opacity-50`}
            >
              <Zap className="w-3.5 h-3.5" />
              <span>{switching ? "..." : t(lang, "switchBtn")}</span>
            </button>
          </div>
        </div>
      </div>
    </article>
  );
}

function MenuRow({
  icon: Icon,
  label,
  onClick,
  danger = false,
}: {
  icon: typeof Info;
  label: string;
  onClick: () => void;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`w-full flex items-center gap-2 px-3 py-1.5 text-start transition cursor-pointer ${
        danger
          ? "text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-950/50"
          : "text-zinc-700 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-[#232838]"
      }`}
    >
      <Icon className="w-3.5 h-3.5 shrink-0" />
      <span>{label}</span>
    </button>
  );
}
