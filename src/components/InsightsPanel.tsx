import { Activity, FolderGit2, History, Play, ShieldCheck, Trash2 } from "lucide-react";
import { t } from "../lib/i18n";
import { formatRelativeTime } from "../lib/format";
import { invokeBackend } from "../lib/platform";
import type { LanguageMode, SurfaceDiagnostics, SwitchHistoryEntry } from "../types";

interface InsightsPanelProps {
  lang: LanguageMode;
  mode: "history" | "diagnostics";
  diagnostics: SurfaceDiagnostics | null;
  history: SwitchHistoryEntry[];
  onRefresh: () => void;
  onNotify: (msg: string) => void;
}

export function InsightsPanel({
  lang,
  mode,
  diagnostics,
  history,
  onRefresh,
  onNotify,
}: InsightsPanelProps) {
  const handleLaunch = async (kind: "app" | "ide") => {
    try {
      await invokeBackend("launch_antigravity_app", { kind });
      onNotify(`Antigravity ${kind.toUpperCase()}`);
      setTimeout(onRefresh, 1000);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : String(err));
    }
  };

  const handleClearHistory = async () => {
    await invokeBackend("clear_switch_history");
    onRefresh();
  };

  if (mode === "history") {
    return (
      <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <History className="w-4 h-4 text-indigo-500" />
            <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
              {t(lang, "historyTitle")}
            </h2>
          </div>
          {history.length > 0 && (
            <button
              type="button"
              onClick={() => void handleClearHistory()}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium text-zinc-600 dark:text-zinc-300 hover:text-rose-600 cursor-pointer"
            >
              <Trash2 className="w-3.5 h-3.5" />
              {t(lang, "clearHistory")}
            </button>
          )}
        </div>

        {history.length === 0 ? (
          <p className="text-[13px] text-zinc-500 py-10 text-center">{t(lang, "noHistory")}</p>
        ) : (
          <div className="divide-y divide-zinc-100 dark:divide-[#1F2433]">
            {history.map((item) => (
              <div
                key={item.id}
                className="py-3 flex flex-wrap items-center justify-between gap-3 text-[13px]"
              >
                <div className="min-w-0">
                  <p className="font-semibold text-zinc-900 dark:text-zinc-100">
                    {item.from_name ?? "—"} → {item.to_name}
                  </p>
                  <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-0.5">
                    {item.message}
                  </p>
                  {item.reopened_apps.length > 0 && (
                    <p className="text-xs text-emerald-600 dark:text-emerald-400 mt-0.5">
                      {t(lang, "reopenedLabel")}: {item.reopened_apps.length}
                    </p>
                  )}
                </div>
                <span className="text-xs text-zinc-500 dark:text-zinc-400 tabular-nums shrink-0">
                  {formatRelativeTime(item.timestamp, lang)}
                </span>
              </div>
            ))}
          </div>
        )}
      </section>
    );
  }

  return (
    <section className="rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-5 space-y-4 max-w-3xl">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Activity className="w-4 h-4 text-indigo-500" />
          <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
            {t(lang, "diagnosticsTitle")}
          </h2>
        </div>
        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-xs font-medium bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300">
          <ShieldCheck className="w-3.5 h-3.5" />
          {t(lang, "dpapiProtected")}
        </span>
      </div>

      {diagnostics && (
        <div className="space-y-2.5 text-[13px]">
          <SurfaceRow
            lang={lang}
            title={t(lang, "surfaceApp")}
            installed={diagnostics.app_installed}
            running={diagnostics.app_running}
            path={diagnostics.app_path}
            onLaunch={diagnostics.app_installed ? () => void handleLaunch("app") : undefined}
          />
          <SurfaceRow
            lang={lang}
            title={t(lang, "surfaceIde")}
            installed={diagnostics.ide_installed}
            running={diagnostics.ide_running}
            path={diagnostics.ide_path}
            onLaunch={diagnostics.ide_installed ? () => void handleLaunch("ide") : undefined}
          />
          <SurfaceRow
            lang={lang}
            title={t(lang, "surfaceCli")}
            installed={diagnostics.cli_installed}
            running={diagnostics.cli_session_initialized}
            path={diagnostics.cli_path}
          />

          <div className="grid grid-cols-2 gap-3 pt-2">
            <div className="p-3.5 rounded-xl bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#232735]">
              <p className="text-xs text-zinc-500 dark:text-zinc-400">
                {t(lang, "brainConversations")}
              </p>
              <p className="mt-1 text-xl font-bold tabular-nums text-zinc-900 dark:text-white">
                {diagnostics.brain_conversation_count}
              </p>
            </div>
            <div className="p-3.5 rounded-xl bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#232735]">
              <p className="text-xs text-zinc-500 dark:text-zinc-400">
                {t(lang, "totalSwitches")}
              </p>
              <p className="mt-1 text-xl font-bold tabular-nums text-zinc-900 dark:text-white">
                {diagnostics.total_switches}
              </p>
            </div>
          </div>

          <div className="p-3 rounded-xl bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#232735] flex items-center gap-2 text-xs text-zinc-600 dark:text-zinc-400">
            <FolderGit2 className="w-4 h-4 shrink-0" />
            <span className="font-mono-tabular truncate">{diagnostics.data_dir}</span>
          </div>
        </div>
      )}
    </section>
  );
}

function SurfaceRow({
  lang,
  title,
  installed,
  running,
  path,
  onLaunch,
}: {
  lang: LanguageMode;
  title: string;
  installed: boolean;
  running: boolean;
  path: string | null;
  onLaunch?: () => void;
}) {
  return (
    <div className="p-3.5 rounded-xl bg-zinc-50 dark:bg-[#0B0D12] border border-zinc-200/70 dark:border-[#232735] flex items-center justify-between gap-3">
      <div className="min-w-0">
        <div className="flex items-center gap-2 flex-wrap">
          <span className="font-semibold text-zinc-900 dark:text-zinc-100">{title}</span>
          <span
            className={`px-2 py-0.5 rounded-md text-xs font-medium ${
              installed
                ? "bg-sky-50 text-sky-700 dark:bg-sky-950/60 dark:text-sky-300"
                : "bg-zinc-200 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400"
            }`}
          >
            {installed ? t(lang, "installed") : t(lang, "notFound")}
          </span>
          {installed && (
            <span
              className={`px-2 py-0.5 rounded-md text-xs font-medium ${
                running
                  ? "bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300"
                  : "bg-zinc-200 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400"
              }`}
            >
              {running ? t(lang, "running") : t(lang, "idle")}
            </span>
          )}
        </div>
        {path && (
          <p className="text-xs text-zinc-500 font-mono-tabular truncate mt-1">{path}</p>
        )}
      </div>
      {onLaunch && (
        <button
          type="button"
          onClick={onLaunch}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white dark:bg-[#13161F] border border-zinc-200 dark:border-[#232735] text-xs font-medium hover:bg-zinc-100 dark:hover:bg-[#1A1E2A] shrink-0 cursor-pointer"
        >
          <Play className="w-3.5 h-3.5" />
          {t(lang, "launch")}
        </button>
      )}
    </div>
  );
}
