import { Check, Loader2 } from "lucide-react";
import { t, type TranslationKey } from "../lib/i18n";
import type { SwitchPipelineStage } from "../hooks/useSwitcher";
import type { LanguageMode } from "../types";

const STAGES: { id: Exclude<SwitchPipelineStage, null>; key: TranslationKey }[] = [
  { id: "sync", key: "stageSync" },
  { id: "refresh", key: "stageRefresh" },
  { id: "close", key: "stageClose" },
  { id: "write", key: "stageWrite" },
  { id: "reopen", key: "stageReopen" },
];

interface SwitchProgressModalProps {
  lang: LanguageMode;
  stage: Exclude<SwitchPipelineStage, null>;
  accountName: string | null;
}

export function SwitchProgressModal({
  lang,
  stage,
  accountName,
}: SwitchProgressModalProps) {
  const activeIdx = STAGES.findIndex((s) => s.id === stage);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-[1px] p-4">
      <div className="w-full max-w-sm rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] shadow-2xl p-5 space-y-4">
        <div>
          <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
            {t(lang, "pipelineTitle")}
          </h2>
          {accountName && (
            <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-0.5">{accountName}</p>
          )}
        </div>

        <div className="space-y-2.5">
          {STAGES.map((s, idx) => {
            const done = idx < activeIdx;
            const current = idx === activeIdx;
            return (
              <div key={s.id} className="flex items-center gap-2.5 text-xs">
                <div
                  className={`w-5 h-5 rounded-full flex items-center justify-center shrink-0 ${
                    done
                      ? "bg-emerald-500 text-white"
                      : current
                        ? "bg-indigo-600 text-white"
                        : "bg-zinc-100 dark:bg-[#1E2333] text-zinc-400"
                  }`}
                >
                  {done ? (
                    <Check className="w-3 h-3" />
                  ) : current ? (
                    <Loader2 className="w-3 h-3 animate-spin" />
                  ) : (
                    <span className="tabular-nums">{idx + 1}</span>
                  )}
                </div>
                <span
                  className={
                    current
                      ? "font-semibold text-zinc-900 dark:text-white"
                      : done
                        ? "text-zinc-500 dark:text-zinc-400"
                        : "text-zinc-400 dark:text-zinc-500"
                  }
                >
                  {t(lang, s.key)}
                </span>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
