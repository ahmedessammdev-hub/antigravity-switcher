import {
  Activity,
  BarChart3,
  Globe,
  History,
  Monitor,
  Moon,
  PictureInPicture2,
  Play,
  Settings,
  Sun,
  Users,
} from "lucide-react";
import { t } from "../lib/i18n";
import { isTauriRuntime } from "../lib/platform";
import { BrandMark } from "./AvatarBadge";
import type { LanguageMode, SurfaceDiagnostics, ThemeMode } from "../types";

export type NavSection = "accounts" | "analytics" | "history" | "diagnostics" | "settings";

interface SidebarProps {
  lang: LanguageMode;
  theme: ThemeMode;
  section: NavSection;
  accountCount: number;
  hudEnabled: boolean;
  updateVersion?: string | null;
  diagnostics: SurfaceDiagnostics | null;
  onSelectSection: (s: NavSection) => void;
  onToggleLanguage: () => void;
  onCycleTheme: () => void;
  onToggleHud: () => void;
  onOpenUpdate?: () => void;
  onLaunchApp: (kind: "app" | "ide") => void;
}

export function Sidebar({
  lang,
  theme,
  section,
  accountCount,
  hudEnabled,
  updateVersion = null,
  diagnostics,
  onSelectSection,
  onToggleLanguage,
  onCycleTheme,
  onToggleHud,
  onOpenUpdate,
  onLaunchApp,
}: SidebarProps) {
  const navItems: { id: NavSection; label: string; icon: typeof Users; badge?: number }[] = [
    { id: "accounts", label: t(lang, "navAccounts"), icon: Users, badge: accountCount },
    { id: "analytics", label: t(lang, "navAnalytics"), icon: BarChart3 },
    { id: "history", label: t(lang, "navHistory"), icon: History },
    { id: "diagnostics", label: t(lang, "navDiagnostics"), icon: Activity },
    { id: "settings", label: t(lang, "navSettings"), icon: Settings },
  ];

  return (
    <aside className="w-56 shrink-0 h-screen sticky top-0 overflow-y-auto border-e border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] flex flex-col justify-between">
      <div className="p-4 space-y-6">
        <div className="flex items-center gap-2.5">
          <BrandMark size={30} />
          <div className="min-w-0">
            <h1 className="text-sm font-bold tracking-tight text-zinc-900 dark:text-zinc-100 truncate">
              {t(lang, "appTitle")}
            </h1>
            <div className="flex items-center gap-1.5">
              <p className="text-xs text-zinc-500 dark:text-zinc-400 tabular-nums">v2.4.0</p>
              {updateVersion && onOpenUpdate && (
                <button
                  type="button"
                  onClick={onOpenUpdate}
                  className="px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 text-[10px] font-semibold hover:bg-emerald-500/25 cursor-pointer tabular-nums"
                  title={t(lang, "updateBannerCta")}
                >
                  ↑ v{updateVersion}
                </button>
              )}
            </div>
          </div>
        </div>

        <nav className="space-y-1">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = section === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onSelectSection(item.id)}
                className={`w-full flex items-center justify-between gap-2 px-3 py-2 rounded-lg text-[13px] font-medium transition cursor-pointer ${
                  active
                    ? "bg-zinc-100 dark:bg-[#1E2333] text-zinc-900 dark:text-white font-semibold"
                    : "text-zinc-600 dark:text-zinc-400 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] hover:text-zinc-900 dark:hover:text-zinc-200"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <Icon className="w-4 h-4 shrink-0" />
                  <span>{item.label}</span>
                </span>
                {item.badge !== undefined && (
                  <span className="px-1.5 py-0.5 rounded-md text-xs tabular-nums bg-zinc-200/70 dark:bg-zinc-800 text-zinc-700 dark:text-zinc-300">
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      <div className="p-4 border-t border-zinc-200 dark:border-[#232735] space-y-3">
        {diagnostics && (
          <div className="space-y-1.5">
            <SurfaceMiniRow
              label="App"
              installed={diagnostics.app_installed}
              running={diagnostics.app_running}
              onLaunch={diagnostics.app_installed ? () => onLaunchApp("app") : undefined}
            />
            <SurfaceMiniRow
              label="IDE"
              installed={diagnostics.ide_installed}
              running={diagnostics.ide_running}
              onLaunch={diagnostics.ide_installed ? () => onLaunchApp("ide") : undefined}
            />
            <SurfaceMiniRow
              label="CLI"
              installed={diagnostics.cli_installed}
              running={diagnostics.cli_session_initialized}
            />
          </div>
        )}

        {isTauriRuntime() && (
          <button
            type="button"
            onClick={onToggleHud}
            className={`w-full inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg border text-xs font-medium transition cursor-pointer ${
              hudEnabled
                ? "border-indigo-500 bg-indigo-50 dark:bg-indigo-950/50 text-indigo-700 dark:text-indigo-300"
                : "border-zinc-200 dark:border-[#232735] text-zinc-700 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A]"
            }`}
          >
            <PictureInPicture2 className="w-3.5 h-3.5" />
            <span>{t(lang, "hudToggleBtn")}</span>
          </button>
        )}

        <div className="pt-2 border-t border-zinc-200/80 dark:border-[#232735] flex items-center gap-1.5">
          <button
            type="button"
            onClick={onToggleLanguage}
            className="flex-1 inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium text-zinc-700 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer"
          >
            <Globe className="w-3.5 h-3.5" />
            {lang === "en" ? "العربية" : "English"}
          </button>
          <button
            type="button"
            onClick={onCycleTheme}
            className="p-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-zinc-700 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer"
            title={t(lang, "themeLabel")}
          >
            {theme === "dark" ? (
              <Moon className="w-3.5 h-3.5" />
            ) : theme === "light" ? (
              <Sun className="w-3.5 h-3.5" />
            ) : (
              <Monitor className="w-3.5 h-3.5" />
            )}
          </button>
        </div>
      </div>
    </aside>
  );
}

function SurfaceMiniRow({
  label,
  installed,
  running,
  onLaunch,
}: {
  label: string;
  installed: boolean;
  running: boolean;
  onLaunch?: () => void;
}) {
  const dot = running
    ? "bg-emerald-500"
    : installed
      ? "bg-sky-500"
      : "bg-zinc-400 dark:bg-zinc-600";
  return (
    <div className="flex items-center justify-between text-xs px-2 py-1 rounded-md bg-zinc-50 dark:bg-[#0B0D12]/60">
      <span className="flex items-center gap-2 font-medium text-zinc-700 dark:text-zinc-300">
        <span className={`w-2 h-2 rounded-full ${dot}`} />
        {label}
      </span>
      {onLaunch && (
        <button
          type="button"
          onClick={onLaunch}
          className="text-zinc-500 hover:text-indigo-600 dark:hover:text-indigo-400 p-0.5 cursor-pointer"
          title={`Launch ${label}`}
        >
          <Play className="w-3 h-3" />
        </button>
      )}
    </div>
  );
}
