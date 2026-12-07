import { AlertTriangle, X } from "lucide-react";
import { t } from "../lib/i18n";
import type { BlockedSwitchState } from "../hooks/useSwitcher";
import type { LanguageMode } from "../types";

interface BlockedSwitchModalProps {
  lang: LanguageMode;
  state: BlockedSwitchState;
  onResolve: (mode: "close" | "close_reopen" | "creds_only") => void;
  onCancel: () => void;
}

export function BlockedSwitchModal({
  lang,
  state,
  onResolve,
  onCancel,
}: BlockedSwitchModalProps) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 backdrop-blur-xs p-4">
      <div className="w-full max-w-md rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 shadow-2xl p-5">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5 text-amber-600 dark:text-amber-400">
            <AlertTriangle className="w-5 h-5 shrink-0" />
            <h2 className="text-base font-bold text-slate-900 dark:text-white">
              {t(lang, "blockedTitle")}
            </h2>
          </div>
          <button
            type="button"
            onClick={onCancel}
            className="p-1 rounded-lg text-slate-400 hover:text-slate-600 dark:hover:text-slate-200 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <p className="mt-2.5 text-xs text-slate-600 dark:text-slate-300 leading-relaxed">
          {t(lang, "blockedDesc")}
        </p>

        <div className="mt-3 max-h-36 overflow-y-auto rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-950 p-2.5 space-y-1.5">
          {state.processes.processes.map((proc) => (
            <div
              key={proc.pid}
              className="flex items-center justify-between text-xs text-slate-700 dark:text-slate-300"
            >
              <span className="font-mono font-medium">{proc.name}</span>
              <span className="text-[11px] text-slate-400">
                PID {proc.pid} ({proc.kind})
              </span>
            </div>
          ))}
        </div>

        <div className="mt-4 flex flex-col gap-2">
          <button
            type="button"
            onClick={() => onResolve("close_reopen")}
            className="w-full py-2 px-3 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold transition cursor-pointer"
          >
            {t(lang, "closeSwitchReopen")}
          </button>
          <button
            type="button"
            onClick={() => onResolve("close")}
            className="w-full py-2 px-3 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-800 hover:bg-slate-50 dark:hover:bg-slate-700 text-slate-800 dark:text-slate-100 text-xs font-semibold transition cursor-pointer"
          >
            {t(lang, "closeAndSwitch")}
          </button>
          <button
            type="button"
            onClick={() => onResolve("creds_only")}
            className="w-full py-2 px-3 rounded-xl text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200 text-xs font-medium transition cursor-pointer"
          >
            {t(lang, "switchCredsOnly")}
          </button>
        </div>
      </div>
    </div>
  );
}
