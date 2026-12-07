import { useEffect, useMemo, useState } from "react";
import {
  Check,
  Globe,
  MonitorDown,
  Moon,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Settings,
  Sparkles,
  Zap,
} from "lucide-react";
import { findBestAvailableAccount, quotaTone } from "../lib/format";
import { t } from "../lib/i18n";
import { AvatarBadge } from "./AvatarBadge";
import type { AccountSummary, LanguageMode } from "../types";

interface CommandPaletteProps {
  lang: LanguageMode;
  accounts: AccountSummary[];
  hasPrevious: boolean;
  onClose: () => void;
  onSelectAccount: (acc: AccountSummary) => void;
  onCapture: () => void;
  onOpenAdd: () => void;
  onRefreshAll: () => void;
  onRollback: () => void;
  onToggleLanguage: () => void;
  onCycleTheme: () => void;
  onOpenSettings: () => void;
}

type PaletteEntry =
  | { kind: "account"; id: string; account: AccountSummary }
  | { kind: "action"; id: string; label: string; icon: typeof Zap; run: () => void };

export function CommandPalette({
  lang,
  accounts,
  hasPrevious,
  onClose,
  onSelectAccount,
  onCapture,
  onOpenAdd,
  onRefreshAll,
  onRollback,
  onToggleLanguage,
  onCycleTheme,
  onOpenSettings,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);

  const best = useMemo(() => findBestAvailableAccount(accounts), [accounts]);

  const entries = useMemo<PaletteEntry[]>(() => {
    const q = query.trim().toLowerCase();
    const accItems: PaletteEntry[] = accounts
      .filter(
        (a) =>
          !q ||
          a.name.toLowerCase().includes(q) ||
          (a.email?.toLowerCase().includes(q) ?? false) ||
          (a.plan_label?.toLowerCase().includes(q) ?? false) ||
          a.tags.some((tag) => tag.toLowerCase().includes(q)),
      )
      .map((account) => ({ kind: "account", id: `acc:${account.id}`, account }));

    const allActions: PaletteEntry[] = [
      ...(best && !best.is_active
        ? [
            {
              kind: "action" as const,
              id: "act:best",
              label: `${t(lang, "switchBestBtn")} — ${best.name} (${Math.round(best.quota?.effective_remaining_percent ?? 0)}%)`,
              icon: Sparkles,
              run: () => onSelectAccount(best),
            },
          ]
        : []),
      {
        kind: "action",
        id: "act:refresh",
        label: t(lang, "refreshAllQuotas"),
        icon: RefreshCw,
        run: onRefreshAll,
      },
      {
        kind: "action",
        id: "act:add",
        label: t(lang, "addAccount"),
        icon: Plus,
        run: onOpenAdd,
      },
      {
        kind: "action",
        id: "act:capture",
        label: t(lang, "captureActive"),
        icon: MonitorDown,
        run: onCapture,
      },
      ...(hasPrevious
        ? [
            {
              kind: "action" as const,
              id: "act:rollback",
              label: t(lang, "rollback"),
              icon: RotateCcw,
              run: onRollback,
            },
          ]
        : []),
      {
        kind: "action",
        id: "act:lang",
        label: `${t(lang, "languageLabel")}: ${lang === "en" ? "العربية" : "English"}`,
        icon: Globe,
        run: onToggleLanguage,
      },
      {
        kind: "action",
        id: "act:theme",
        label: t(lang, "themeLabel"),
        icon: Moon,
        run: onCycleTheme,
      },
      {
        kind: "action",
        id: "act:settings",
        label: t(lang, "navSettings"),
        icon: Settings,
        run: onOpenSettings,
      },
    ];

    const filteredActions = q
      ? allActions.filter((a) => a.kind === "action" && a.label.toLowerCase().includes(q))
      : allActions;

    return [...accItems, ...filteredActions];
  }, [
    accounts,
    best,
    hasPrevious,
    lang,
    onCapture,
    onCycleTheme,
    onOpenAdd,
    onOpenSettings,
    onRefreshAll,
    onRollback,
    onSelectAccount,
    onToggleLanguage,
    query,
  ]);

  useEffect(() => {
    setSelectedIdx(0);
  }, [query]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIdx((i) => (entries.length ? (i + 1) % entries.length : 0));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIdx((i) =>
          entries.length ? (i - 1 + entries.length) % entries.length : 0,
        );
      } else if (e.key === "Enter" && entries[selectedIdx]) {
        e.preventDefault();
        const item = entries[selectedIdx];
        if (item.kind === "account") {
          onSelectAccount(item.account);
        } else {
          item.run();
        }
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [entries, onClose, onSelectAccount, selectedIdx]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-16 bg-black/50 backdrop-blur-[1px] p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 px-4 py-3 border-b border-zinc-200 dark:border-[#232735]">
          <Search className="w-4 h-4 text-zinc-400 shrink-0" />
          <input
            autoFocus
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t(lang, "palettePlaceholder")}
            className="flex-1 bg-transparent text-[13px] outline-none text-zinc-900 dark:text-white"
          />
          <kbd className="px-1.5 py-0.5 text-xs rounded bg-zinc-100 dark:bg-[#1E2333] text-zinc-500">
            ESC
          </kbd>
        </div>

        <div className="max-h-96 overflow-y-auto p-1.5 space-y-0.5">
          {entries.map((entry, idx) => {
            const active = idx === selectedIdx;
            if (entry.kind === "account") {
              const acc = entry.account;
              const h5 = acc.quota?.five_hour_remaining_percent;
              const wk = acc.quota?.weekly_remaining_percent;
              return (
                <button
                  key={entry.id}
                  type="button"
                  onMouseEnter={() => setSelectedIdx(idx)}
                  onClick={() => {
                    onSelectAccount(acc);
                    onClose();
                  }}
                  className={`w-full flex items-center justify-between gap-2 px-3 py-2 rounded-lg text-start transition cursor-pointer ${
                    active
                      ? "bg-indigo-50 dark:bg-[#1E2333]"
                      : "hover:bg-zinc-50 dark:hover:bg-[#1A1E2A]"
                  }`}
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <AvatarBadge
                      name={acc.name}
                      email={acc.email}
                      avatarUrl={acc.avatar_url}
                      color={acc.color}
                      size="sm"
                    />
                    <div className="min-w-0">
                      <div className="text-[13px] font-semibold text-zinc-900 dark:text-white flex items-center gap-1.5">
                        <span className="truncate">{acc.name}</span>
                        {acc.is_active && <Check className="w-3.5 h-3.5 text-emerald-500" />}
                      </div>
                      <p className="text-xs text-zinc-500 dark:text-zinc-400 truncate">
                        {acc.email ?? acc.gcp_project_id ?? acc.api_key_hint ?? "—"}
                      </p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0 text-xs tabular-nums">
                    {h5 !== null && h5 !== undefined && (
                      <span className={`font-semibold ${quotaTone(h5).text}`}>
                        5H {Math.round(h5)}%
                      </span>
                    )}
                    {wk !== null && wk !== undefined && (
                      <span className={`font-semibold ${quotaTone(wk).text}`}>
                        W {Math.round(wk)}%
                      </span>
                    )}
                    <Zap className="w-3.5 h-3.5 text-indigo-500" />
                  </div>
                </button>
              );
            }

            const Icon = entry.icon;
            return (
              <button
                key={entry.id}
                type="button"
                onMouseEnter={() => setSelectedIdx(idx)}
                onClick={() => {
                  entry.run();
                  onClose();
                }}
                className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-start text-[13px] transition cursor-pointer ${
                  active
                    ? "bg-indigo-50 dark:bg-[#1E2333] text-indigo-700 dark:text-indigo-300 font-medium"
                    : "text-zinc-700 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A]"
                }`}
              >
                <Icon className="w-4 h-4 shrink-0" />
                <span>{entry.label}</span>
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
