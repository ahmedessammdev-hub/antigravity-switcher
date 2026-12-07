import { useEffect, useState } from "react";
import { ArrowDownToLine, CheckCircle2, Loader2, RefreshCw, Sparkles, X } from "lucide-react";
import { t } from "../lib/i18n";
import { invokeBackend, listenEvent } from "../lib/platform";
import type { LanguageMode, UpdateDownloadProgress, UpdateInfo } from "../types";

interface UpdateModalProps {
  lang: LanguageMode;
  update: UpdateInfo;
  onClose: () => void;
  onSkip: (version: string) => Promise<void> | void;
}

function formatBytesMb(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(1);
}

export function UpdateModal({ lang, update, onClose, onSkip }: UpdateModalProps) {
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<UpdateDownloadProgress | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void listenEvent("update-download-progress", (raw) => {
      setProgress(raw as UpdateDownloadProgress);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  const handleInstall = async () => {
    setInstalling(true);
    setError(null);
    setProgress({ event: "started", downloaded: 0, total: null, percent: 0 });
    try {
      await invokeBackend("download_and_install_update");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setInstalling(false);
    }
  };

  const handleSkip = async () => {
    if (update.latest_version) {
      await onSkip(update.latest_version);
    }
    onClose();
  };

  const pct =
    progress?.percent !== null && progress?.percent !== undefined
      ? Math.max(0, Math.min(100, progress.percent))
      : null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-[1px] p-4"
      onClick={() => !installing && onClose()}
    >
      <div
        className="w-full max-w-lg rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] shadow-2xl overflow-hidden flex flex-col max-h-[85vh]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-4 border-b border-zinc-200 dark:border-[#232735] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-indigo-500" />
            <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
              {t(lang, "updateModalTitle")}
            </h2>
          </div>
          {!installing && (
            <button
              type="button"
              onClick={onClose}
              className="p-1 rounded-lg text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-200 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          )}
        </div>

        <div className="p-5 space-y-4 overflow-y-auto text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2 p-3 rounded-lg bg-indigo-50/70 dark:bg-indigo-950/35 border border-indigo-200/80 dark:border-indigo-900/60">
            <div>
              <p className="text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                {t(lang, "updateVersionLabel")}
              </p>
              <p className="text-sm font-bold text-zinc-900 dark:text-white tabular-nums mt-0.5">
                v{update.current_version} → v{update.latest_version ?? "latest"}
              </p>
            </div>
            <span className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300 font-semibold">
              <CheckCircle2 className="w-3.5 h-3.5" />
              {t(lang, "updateSignedBadge")}
            </span>
          </div>

          {update.notes && update.notes.trim() && (
            <div className="space-y-1.5">
              <p className="font-semibold text-zinc-700 dark:text-zinc-200">
                {t(lang, "updateReleaseNotes")}
              </p>
              <div className="max-h-48 overflow-y-auto rounded-lg border border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12] p-3 whitespace-pre-wrap leading-relaxed text-zinc-700 dark:text-zinc-300">
                {update.notes}
              </div>
            </div>
          )}

          {installing && progress && (
            <div className="space-y-2 p-3 rounded-lg border border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12]">
              <div className="flex items-center justify-between text-xs font-medium text-zinc-700 dark:text-zinc-200 tabular-nums">
                <span>
                  {progress.event === "installing" || progress.event === "finished"
                    ? t(lang, "updateInstallingStatus")
                    : t(lang, "updateDownloadingStatus")}
                </span>
                <span>
                  {pct !== null ? `${Math.round(pct)}%` : "..."}
                  {progress.total
                    ? ` · ${formatBytesMb(progress.downloaded)} / ${formatBytesMb(progress.total)} MB`
                    : ""}
                </span>
              </div>
              <div className="h-2 rounded-full bg-zinc-200 dark:bg-zinc-800 overflow-hidden">
                <div
                  className="h-full bg-indigo-600 transition-all duration-200"
                  style={{ width: `${pct ?? 30}%` }}
                />
              </div>
            </div>
          )}

          {error && (
            <div className="p-3 rounded-lg bg-rose-50 dark:bg-rose-950/50 border border-rose-200 dark:border-rose-900 text-rose-700 dark:text-rose-300">
              {error}
            </div>
          )}
        </div>

        <div className="px-5 py-3.5 border-t border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12] flex flex-wrap items-center justify-between gap-2">
          <div>
            {!installing && update.latest_version && (
              <button
                type="button"
                onClick={() => void handleSkip()}
                className="px-2.5 py-1.5 rounded-lg text-xs font-medium text-zinc-500 hover:text-zinc-800 dark:hover:text-zinc-200 cursor-pointer"
              >
                {t(lang, "updateSkipBtn")}
              </button>
            )}
          </div>

          <div className="flex items-center gap-2">
            {!installing && (
              <button
                type="button"
                onClick={onClose}
                className="px-3.5 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-[#1A1E2A] cursor-pointer"
              >
                {t(lang, "updateLaterBtn")}
              </button>
            )}
            <button
              type="button"
              disabled={installing}
              onClick={() => void handleInstall()}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold transition cursor-pointer disabled:opacity-60"
            >
              {installing ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : error ? (
                <RefreshCw className="w-3.5 h-3.5" />
              ) : (
                <ArrowDownToLine className="w-3.5 h-3.5" />
              )}
              <span>
                {installing ? t(lang, "updateInstallingBtn") : t(lang, "updateInstallNowBtn")}
              </span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
