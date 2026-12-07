import { useEffect, useMemo, useState } from "react";
import {
  ArrowDownToLine,
  Command,
  Flame,
  LayoutGrid,
  List,
  MonitorDown,
  Pin,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Users,
} from "lucide-react";
import {
  AccountCard,
  AccountDetailDrawer,
  AccountTable,
  ActiveAccountBanner,
  AddAccountModal,
  AnalyticsPanel,
  BlockedSwitchModal,
  CommandPalette,
  ConfirmDialog,
  EditAccountModal,
  InsightsPanel,
  QuotaSummaryStrip,
  SettingsPanel,
  Sidebar,
  SwitchProgressModal,
  UpdateModal,
  WarmupModal,
  type NavSection,
} from "./components";
import { useSwitcher } from "./hooks/useSwitcher";
import { collectAllTags, filterAndSortAccounts } from "./lib/format";
import { t } from "./lib/i18n";
import { invokeBackend } from "./lib/platform";
import type { AccountSummary, SortMode, SwitchTarget, ThemeMode, ViewMode } from "./types";
import "./App.css";

export function App() {
  const {
    accounts,
    settings,
    diagnostics,
    history,
    analytics,
    loading,
    busyId,
    refreshingId,
    refreshingAll,
    warmingUp,
    switchStage,
    switchTargetName,
    error,
    setError,
    toast,
    showToast,
    blockedSwitch,
    setBlockedSwitch,
    availableUpdate,
    checkingUpdate,
    refreshAll,
    updateSettings,
    requestSwitch,
    resolveBlockedSwitch,
    captureActive,
    refreshAccountQuota,
    refreshAllQuotas,
    rollback,
    toggleMask,
    rotateNextReady,
    warmupAccounts,
    toggleHud,
    checkForUpdates,
    skipUpdateVersion,
  } = useSwitcher();

  const [section, setSection] = useState<NavSection>("accounts");
  const [search, setSearch] = useState("");
  const [selectedTag, setSelectedTag] = useState<string | null>(null);
  const [pinnedOnly, setPinnedOnly] = useState(false);

  const [showAdd, setShowAdd] = useState(false);
  const [reauthAccount, setReauthAccount] = useState<AccountSummary | null>(null);
  const [showUpdateModal, setShowUpdateModal] = useState(false);
  const [dismissedUpdateBanner, setDismissedUpdateBanner] = useState(false);
  const [warmupModalState, setWarmupModalState] = useState<{
    open: boolean;
    initialAccountId: string | null;
  }>({ open: false, initialAccountId: null });
  const [editingAccount, setEditingAccount] = useState<AccountSummary | null>(null);
  const [inspectingId, setInspectingId] = useState<string | null>(null);
  const [deletingAccount, setDeletingAccount] = useState<AccountSummary | null>(null);
  const [showPalette, setShowPalette] = useState(false);
  const [draggedId, setDraggedId] = useState<string | null>(null);

  const lang = settings.language;
  const viewMode: ViewMode = settings.view_mode === "list" ? "list" : "cards";
  const sortMode: SortMode =
    settings.sort_mode === "quota_desc" || settings.sort_mode === "last_used"
      ? settings.sort_mode
      : "manual";

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setShowPalette((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const activeAccount = useMemo(
    () => accounts.find((a) => a.is_active) ?? null,
    [accounts],
  );
  const inspectingAccount = useMemo(
    () => (inspectingId ? accounts.find((a) => a.id === inspectingId) ?? null : null),
    [accounts, inspectingId],
  );
  const hasPrevious = useMemo(
    () => accounts.some((a) => a.is_previous),
    [accounts],
  );
  const allTags = useMemo(() => collectAllTags(accounts), [accounts]);
  const visibleAccounts = useMemo(
    () => filterAndSortAccounts(accounts, search, selectedTag, pinnedOnly, sortMode),
    [accounts, search, selectedTag, pinnedOnly, sortMode],
  );

  const handleCycleTheme = () => {
    const order: ThemeMode[] = ["system", "light", "dark"];
    const next = order[(order.indexOf(settings.theme) + 1) % order.length];
    void updateSettings({ ...settings, theme: next });
  };

  const handleToggleLanguage = () => {
    const next = settings.language === "en" ? "ar" : "en";
    void updateSettings({ ...settings, language: next });
  };

  const handleChangeTarget = (target: SwitchTarget) => {
    void updateSettings({ ...settings, default_switch_target: target });
  };

  const handleChangeViewMode = (mode: ViewMode) => {
    void updateSettings({ ...settings, view_mode: mode });
  };

  const handleChangeSortMode = (mode: SortMode) => {
    void updateSettings({ ...settings, sort_mode: mode });
  };

  const handleSyncTokens = async () => {
    try {
      const synced = await invokeBackend<AccountSummary | null>("sync_active_account");
      showToast(
        synced
          ? `${t(lang, "toastUpdated")}: ${synced.name}`
          : t(lang, "quotaUnknown"),
      );
      await refreshAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCopyEmail = async (acc: AccountSummary) => {
    if (!acc.email) return;
    await navigator.clipboard.writeText(acc.email);
    showToast(t(lang, "toastCopied"));
  };

  const handleCopyCli = async (acc: AccountSummary) => {
    try {
      const snippet = await invokeBackend<string>("get_account_cli_snippet", {
        accountId: acc.id,
      });
      await navigator.clipboard.writeText(snippet);
      showToast(t(lang, "toastCopied"));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDropReorder = async (targetId: string) => {
    if (!draggedId || draggedId === targetId) return;
    const fromIdx = visibleAccounts.findIndex((a) => a.id === draggedId);
    const toIdx = visibleAccounts.findIndex((a) => a.id === targetId);
    if (fromIdx < 0 || toIdx < 0) return;
    const reordered = [...visibleAccounts];
    const [moved] = reordered.splice(fromIdx, 1);
    reordered.splice(toIdx, 0, moved);
    setDraggedId(null);
    await invokeBackend("reorder_accounts", {
      orderedIds: reordered.map((a) => a.id),
    });
    await refreshAll();
  };

  const handleConfirmDelete = async () => {
    if (!deletingAccount) return;
    const acc = deletingAccount;
    setDeletingAccount(null);
    await invokeBackend("delete_account", { accountId: acc.id });
    if (inspectingId === acc.id) setInspectingId(null);
    showToast(`${t(lang, "toastDeleted")}: ${acc.name}`);
    await refreshAll();
  };

  const handleTogglePin = async (acc: AccountSummary) => {
    await invokeBackend("toggle_pin_account", { accountId: acc.id });
    await refreshAll();
  };

  const handleLaunchApp = async (kind: "app" | "ide") => {
    try {
      await invokeBackend("launch_antigravity_app", { kind });
      showToast(`Antigravity ${kind.toUpperCase()}`);
      setTimeout(() => void refreshAll(), 1000);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const canDrag = sortMode === "manual" && !search && !selectedTag && !pinnedOnly;

  return (
    <div className="min-h-screen flex bg-[#F7F7F5] dark:bg-[#0B0D12] text-[#111827] dark:text-[#F4F4F5]">
      <Sidebar
        lang={lang}
        theme={settings.theme}
        section={section}
        accountCount={accounts.length}
        hudEnabled={settings.hud_enabled}
        updateVersion={availableUpdate?.available ? availableUpdate.latest_version : null}
        diagnostics={diagnostics}
        onSelectSection={setSection}
        onToggleLanguage={handleToggleLanguage}
        onCycleTheme={handleCycleTheme}
        onToggleHud={() => void toggleHud()}
        onOpenUpdate={() => setShowUpdateModal(true)}
        onLaunchApp={(kind) => void handleLaunchApp(kind)}
      />

      <div className="flex-1 flex flex-col min-w-0">
        {/* Clean Workspace Top Bar */}
        <header className="sticky top-0 z-20 border-b border-zinc-200 dark:border-[#232735] bg-[#F7F7F5]/90 dark:bg-[#0B0D12]/90 backdrop-blur-md px-6 py-3.5 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-lg font-bold tracking-tight text-zinc-900 dark:text-white">
              {section === "accounts"
                ? t(lang, "navAccounts")
                : section === "analytics"
                  ? t(lang, "navAnalytics")
                  : section === "history"
                    ? t(lang, "navHistory")
                    : section === "diagnostics"
                      ? t(lang, "navDiagnostics")
                      : t(lang, "navSettings")}
            </h2>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => setShowPalette(true)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-zinc-600 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] transition cursor-pointer"
              title="Ctrl+K"
            >
              <Command className="w-3.5 h-3.5" />
              <span>{t(lang, "commandPalette")}</span>
              <kbd className="px-1.5 py-0.5 text-[11px] rounded bg-zinc-100 dark:bg-[#1E2333] text-zinc-500">
                Ctrl+K
              </kbd>
            </button>

            {section === "accounts" && accounts.length > 0 && (
              <>
                <button
                  type="button"
                  onClick={() => setWarmupModalState({ open: true, initialAccountId: null })}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-amber-300 dark:border-amber-800/70 bg-amber-50/70 dark:bg-amber-950/30 text-amber-800 dark:text-amber-300 hover:bg-amber-100 dark:hover:bg-amber-950/50 transition cursor-pointer"
                >
                  <Flame className={`w-3.5 h-3.5 ${warmingUp ? "animate-pulse" : ""}`} />
                  <span>{t(lang, "warmupAllBtn")}</span>
                </button>
                <button
                  type="button"
                  disabled={refreshingAll}
                  onClick={() => void refreshAllQuotas()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-zinc-700 dark:text-zinc-200 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] transition cursor-pointer disabled:opacity-50"
                >
                  <RefreshCw className={`w-3.5 h-3.5 ${refreshingAll ? "animate-spin" : ""}`} />
                  <span>{refreshingAll ? t(lang, "refreshing") : t(lang, "refreshAllQuotas")}</span>
                </button>
              </>
            )}

            {hasPrevious && (
              <button
                type="button"
                onClick={() => void rollback()}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-amber-300 dark:border-amber-800 bg-amber-50 dark:bg-amber-950/40 text-amber-800 dark:text-amber-200 hover:bg-amber-100 dark:hover:bg-amber-900/50 transition cursor-pointer"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                <span>{t(lang, "rollback")}</span>
              </button>
            )}

            <button
              type="button"
              onClick={() => void captureActive().catch((e) => setError(String(e)))}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-zinc-700 dark:text-zinc-200 hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] transition cursor-pointer"
            >
              <MonitorDown className="w-3.5 h-3.5" />
              <span>{t(lang, "captureActive")}</span>
            </button>

            <button
              type="button"
              onClick={() => setShowAdd(true)}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold bg-indigo-600 hover:bg-indigo-700 text-white transition cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>{t(lang, "addAccount")}</span>
            </button>
          </div>
        </header>

        <main className="flex-1 p-6 space-y-5 max-w-6xl w-full mx-auto">
          {availableUpdate?.available && !availableUpdate.skipped && !dismissedUpdateBanner && (
            <div className="p-3.5 rounded-xl bg-indigo-50/90 dark:bg-indigo-950/50 border border-indigo-200 dark:border-indigo-800/80 flex flex-wrap items-center justify-between gap-3 text-xs">
              <div className="flex items-center gap-2.5 text-indigo-900 dark:text-indigo-100">
                <ArrowDownToLine className="w-4 h-4 text-indigo-600 dark:text-indigo-400 shrink-0" />
                <span>
                  <strong>
                    {t(lang, "updateBannerTitle")} v{availableUpdate.latest_version}
                  </strong>{" "}
                  — {t(lang, "updateBannerSubtitle")} (v{availableUpdate.current_version})
                </span>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  onClick={() => setDismissedUpdateBanner(true)}
                  className="px-2.5 py-1.5 rounded-lg text-indigo-700 dark:text-indigo-300 hover:bg-indigo-100 dark:hover:bg-indigo-900/50 font-medium cursor-pointer"
                >
                  {t(lang, "updateLaterBtn")}
                </button>
                <button
                  type="button"
                  onClick={() => setShowUpdateModal(true)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white font-semibold cursor-pointer"
                >
                  <ArrowDownToLine className="w-3.5 h-3.5" />
                  {t(lang, "updateBannerCta")}
                </button>
              </div>
            </div>
          )}

          {error && (
            <div className="p-3.5 rounded-xl bg-rose-50 dark:bg-rose-950/60 border border-rose-200 dark:border-rose-900 flex items-center justify-between gap-3 text-xs text-rose-800 dark:text-rose-200">
              <span>{error}</span>
              <button
                type="button"
                onClick={() => setError(null)}
                className="font-semibold underline cursor-pointer shrink-0"
              >
                {t(lang, "dismiss")}
              </button>
            </div>
          )}

          {section === "accounts" && (
            <>
              <QuotaSummaryStrip
                lang={lang}
                accounts={accounts}
                analytics={analytics}
                onSwitchBest={(best) => void requestSwitch(best)}
              />

              <ActiveAccountBanner
                lang={lang}
                activeAccount={activeAccount}
                liveSession={diagnostics?.live_session ?? null}
                switchTarget={settings.default_switch_target}
                masked={
                  activeAccount ? settings.masked_account_ids.includes(activeAccount.id) : false
                }
                warmingUp={warmingUp}
                onChangeTarget={handleChangeTarget}
                onSyncTokens={() => void handleSyncTokens()}
                onRotateNext={() => void rotateNextReady("balanced")}
                onWarmupAll={() =>
                  setWarmupModalState({ open: true, initialAccountId: null })
                }
                onCaptureLive={() => void captureActive().catch((e) => setError(String(e)))}
                onInspectActive={
                  activeAccount ? () => setInspectingId(activeAccount.id) : undefined
                }
              />

              {accounts.length > 0 && (
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex flex-wrap items-center gap-2 flex-1 min-w-[220px]">
                    <div className="relative flex-1 max-w-xs">
                      <Search className="w-4 h-4 text-zinc-400 absolute top-1/2 -translate-y-1/2 start-3" />
                      <input
                        type="text"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder={t(lang, "searchPlaceholder")}
                        className="w-full ps-9 pe-3 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-xs outline-none focus:border-indigo-500"
                      />
                    </div>

                    <button
                      type="button"
                      onClick={() => setPinnedOnly((p) => !p)}
                      className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                        pinnedOnly
                          ? "border-amber-400 bg-amber-50 text-amber-800 dark:bg-amber-950/50 dark:text-amber-200"
                          : "border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-zinc-600 dark:text-zinc-300"
                      }`}
                    >
                      <Pin className="w-3.5 h-3.5" />
                      {t(lang, "pinnedOnly")}
                    </button>

                    {allTags.map((tag) => (
                      <button
                        key={tag}
                        type="button"
                        onClick={() => setSelectedTag(selectedTag === tag ? null : tag)}
                        className={`px-2.5 py-1.5 rounded-lg text-xs font-medium cursor-pointer ${
                          selectedTag === tag
                            ? "bg-indigo-600 text-white"
                            : "bg-white dark:bg-[#13161F] border border-zinc-200 dark:border-[#232735] text-zinc-600 dark:text-zinc-300"
                        }`}
                      >
                        #{tag}
                      </button>
                    ))}
                  </div>

                  <div className="flex items-center gap-2">
                    <select
                      value={sortMode}
                      onChange={(e) => handleChangeSortMode(e.target.value as SortMode)}
                      className="px-2.5 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-xs font-medium text-zinc-700 dark:text-zinc-300"
                    >
                      <option value="manual">{t(lang, "sortManual")}</option>
                      <option value="quota_desc">{t(lang, "sortQuota")}</option>
                      <option value="last_used">{t(lang, "sortLastUsed")}</option>
                    </select>

                    <div className="inline-flex items-center rounded-lg border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] p-0.5">
                      <button
                        type="button"
                        onClick={() => handleChangeViewMode("cards")}
                        className={`p-1.5 rounded-md cursor-pointer ${
                          viewMode === "cards"
                            ? "bg-zinc-100 dark:bg-[#1E2333] text-zinc-900 dark:text-white"
                            : "text-zinc-500"
                        }`}
                        title={t(lang, "viewCards")}
                      >
                        <LayoutGrid className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => handleChangeViewMode("list")}
                        className={`p-1.5 rounded-md cursor-pointer ${
                          viewMode === "list"
                            ? "bg-zinc-100 dark:bg-[#1E2333] text-zinc-900 dark:text-white"
                            : "text-zinc-500"
                        }`}
                        title={t(lang, "viewList")}
                      >
                        <List className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                </div>
              )}

              {loading ? (
                <div className="py-16 text-center text-[13px] text-zinc-500">
                  {t(lang, "loadingText")}
                </div>
              ) : accounts.length === 0 ? (
                <div className="rounded-xl border border-dashed border-zinc-300 dark:border-[#232735] bg-white dark:bg-[#13161F] p-10 text-center space-y-3">
                  <div className="w-11 h-11 mx-auto rounded-xl bg-zinc-100 dark:bg-[#1E2333] text-indigo-600 dark:text-indigo-400 flex items-center justify-center">
                    <Users className="w-5 h-5" />
                  </div>
                  <h3 className="text-base font-bold text-zinc-900 dark:text-white">
                    {t(lang, "noAccountsTitle")}
                  </h3>
                  <p className="text-[13px] text-zinc-500 dark:text-zinc-400 max-w-md mx-auto">
                    {t(lang, "noAccountsDesc")}
                  </p>
                  <div className="pt-2 flex items-center justify-center gap-2.5">
                    <button
                      type="button"
                      onClick={() => setShowAdd(true)}
                      className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold cursor-pointer"
                    >
                      <Plus className="w-4 h-4" />
                      {t(lang, "addAccount")}
                    </button>
                    <button
                      type="button"
                      onClick={() => void captureActive().catch((e) => setError(String(e)))}
                      className="px-4 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-xs font-semibold hover:bg-zinc-50 dark:hover:bg-[#1A1E2A] cursor-pointer"
                    >
                      {t(lang, "captureActive")}
                    </button>
                  </div>
                </div>
              ) : viewMode === "list" ? (
                <AccountTable
                  lang={lang}
                  accounts={visibleAccounts}
                  maskedIds={settings.masked_account_ids}
                  busyId={busyId}
                  refreshingId={refreshingId}
                  onSwitch={(acc) => void requestSwitch(acc)}
                  onInspect={(acc) => setInspectingId(acc.id)}
                  onRefreshQuota={(acc) => void refreshAccountQuota(acc)}
                />
              ) : (
                <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
                  {visibleAccounts.map((acc) => (
                    <AccountCard
                      key={acc.id}
                      lang={lang}
                      account={acc}
                      masked={settings.masked_account_ids.includes(acc.id)}
                      switching={busyId === acc.id}
                      refreshing={refreshingId === acc.id}
                      draggableEnabled={canDrag}
                      onDragStart={() => setDraggedId(acc.id)}
                      onDragOver={(e) => {
                        if (canDrag) e.preventDefault();
                      }}
                      onDrop={() => void handleDropReorder(acc.id)}
                      onSwitch={() => void requestSwitch(acc)}
                      onInspect={() => setInspectingId(acc.id)}
                      onRefreshQuota={() => void refreshAccountQuota(acc)}
                      onReauth={() => setReauthAccount(acc)}
                      onWarmup={() =>
                        setWarmupModalState({ open: true, initialAccountId: acc.id })
                      }
                      onEdit={() => setEditingAccount(acc)}
                      onDelete={() => setDeletingAccount(acc)}
                      onTogglePin={() => void handleTogglePin(acc)}
                      onToggleMask={() => void toggleMask(acc.id)}
                      onCopyEmail={() => void handleCopyEmail(acc)}
                      onCopyCli={() => void handleCopyCli(acc)}
                    />
                  ))}
                </div>
              )}
            </>
          )}

          {section === "analytics" && (
            <AnalyticsPanel
              lang={lang}
              analytics={analytics}
              accounts={accounts}
              onRefresh={() => void refreshAllQuotas()}
              onSwitchAccount={(acc) => void requestSwitch(acc)}
            />
          )}

          {section === "history" && (
            <InsightsPanel
              lang={lang}
              mode="history"
              diagnostics={diagnostics}
              history={history}
              onRefresh={() => void refreshAll()}
              onNotify={showToast}
            />
          )}

          {section === "diagnostics" && (
            <InsightsPanel
              lang={lang}
              mode="diagnostics"
              diagnostics={diagnostics}
              history={history}
              onRefresh={() => void refreshAll()}
              onNotify={showToast}
            />
          )}

          {section === "settings" && (
            <SettingsPanel
              lang={lang}
              settings={settings}
              checkingUpdate={checkingUpdate}
              onSave={updateSettings}
              onCheckUpdate={async () => {
                const info = await checkForUpdates(true);
                if (info?.available) {
                  setDismissedUpdateBanner(false);
                  setShowUpdateModal(true);
                }
              }}
              onNotify={showToast}
              onRefreshAccounts={() => void refreshAll()}
            />
          )}
        </main>
      </div>

      {toast && (
        <div className="fixed bottom-5 end-5 z-50 px-4 py-2.5 rounded-lg bg-zinc-900 dark:bg-zinc-100 text-white dark:text-zinc-900 text-xs font-semibold shadow-lg">
          {toast}
        </div>
      )}

      {(showAdd || reauthAccount) && (
        <AddAccountModal
          lang={lang}
          reauthAccount={reauthAccount}
          onClose={() => {
            setShowAdd(false);
            setReauthAccount(null);
          }}
          onSuccess={(msg) => {
            setShowAdd(false);
            setReauthAccount(null);
            showToast(msg);
            void refreshAll();
          }}
        />
      )}

      {editingAccount && (
        <EditAccountModal
          lang={lang}
          account={editingAccount}
          onClose={() => setEditingAccount(null)}
          onSaved={() => {
            setEditingAccount(null);
            showToast(t(lang, "toastUpdated"));
            void refreshAll();
          }}
        />
      )}

      {inspectingAccount && (
        <AccountDetailDrawer
          lang={lang}
          account={inspectingAccount}
          masked={settings.masked_account_ids.includes(inspectingAccount.id)}
          refreshing={refreshingId === inspectingAccount.id}
          history={history}
          onClose={() => setInspectingId(null)}
          onSwitch={() => void requestSwitch(inspectingAccount)}
          onRefreshQuota={() => void refreshAccountQuota(inspectingAccount)}
          onReauth={() => {
            setReauthAccount(inspectingAccount);
            setInspectingId(null);
          }}
          onWarmup={() => {
            setWarmupModalState({ open: true, initialAccountId: inspectingAccount.id });
            setInspectingId(null);
          }}
          onEdit={() => {
            setEditingAccount(inspectingAccount);
            setInspectingId(null);
          }}
          onCopyEmail={() => void handleCopyEmail(inspectingAccount)}
          onCopyCli={() => void handleCopyCli(inspectingAccount)}
        />
      )}

      {warmupModalState.open && (
        <WarmupModal
          lang={lang}
          accounts={accounts}
          defaultPools={settings.auto_warmup_pools}
          initialAccountId={warmupModalState.initialAccountId}
          onClose={() => setWarmupModalState({ open: false, initialAccountId: null })}
          onRunWarmup={(opts) => warmupAccounts(opts)}
        />
      )}

      {deletingAccount && (
        <ConfirmDialog
          lang={lang}
          title={t(lang, "confirmDeleteTitle")}
          description={t(lang, "confirmDelete")}
          confirmLabel={t(lang, "confirmDeleteBtn")}
          onConfirm={() => void handleConfirmDelete()}
          onCancel={() => setDeletingAccount(null)}
        />
      )}

      {blockedSwitch && (
        <BlockedSwitchModal
          lang={lang}
          state={blockedSwitch}
          onResolve={(mode) => void resolveBlockedSwitch(mode)}
          onCancel={() => setBlockedSwitch(null)}
        />
      )}

      {switchStage && (
        <SwitchProgressModal
          lang={lang}
          stage={switchStage}
          accountName={switchTargetName}
        />
      )}

      {showUpdateModal && availableUpdate?.available && (
        <UpdateModal
          lang={lang}
          update={availableUpdate}
          onClose={() => setShowUpdateModal(false)}
          onSkip={(ver) => skipUpdateVersion(ver)}
        />
      )}

      {showPalette && (
        <CommandPalette
          lang={lang}
          accounts={accounts}
          hasPrevious={hasPrevious}
          onClose={() => setShowPalette(false)}
          onSelectAccount={(acc) => void requestSwitch(acc)}
          onCapture={() => void captureActive().catch((e) => setError(String(e)))}
          onOpenAdd={() => setShowAdd(true)}
          onRefreshAll={() => void refreshAllQuotas()}
          onRollback={() => void rollback()}
          onToggleLanguage={handleToggleLanguage}
          onCycleTheme={handleCycleTheme}
          onOpenSettings={() => setSection("settings")}
        />
      )}
    </div>
  );
}

export default App;
