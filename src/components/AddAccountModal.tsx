import { useEffect, useRef, useState } from "react";
import {
  Check,
  Copy,
  ExternalLink,
  KeyRound,
  Link2,
  Loader2,
  MonitorDown,
  Upload,
  X,
} from "lucide-react";
import { t } from "../lib/i18n";
import { invokeBackend, isTauriRuntime, openExternalUrl } from "../lib/platform";
import type { AccountSummary, LanguageMode, OAuthLoginInfo } from "../types";

const COLORS = ["#4f46e5", "#0891b2", "#059669", "#d97706", "#db2777", "#7c3aed"];

interface AddAccountModalProps {
  lang: LanguageMode;
  reauthAccount?: AccountSummary | null;
  onClose: () => void;
  onSuccess: (message: string) => void;
}

type ModalTab = "oauth" | "capture" | "api" | "import";

export function AddAccountModal({
  lang,
  reauthAccount = null,
  onClose,
  onSuccess,
}: AddAccountModalProps) {
  const [tab, setTab] = useState<ModalTab>("oauth");
  const [name, setName] = useState(reauthAccount?.name ?? "");
  const [plan, setPlan] = useState(reauthAccount?.plan_label ?? "");
  const [tagsRaw, setTagsRaw] = useState(reauthAccount?.tags.join(", ") ?? "");
  const [notes, setNotes] = useState(reauthAccount?.notes ?? "");
  const [color, setColor] = useState(reauthAccount?.color ?? COLORS[0]);
  const autoStartedReauth = useRef(false);
  const [apiMode, setApiMode] = useState<"gemini_api_key" | "gcp_adc">("gemini_api_key");
  const [apiKey, setApiKey] = useState("");
  const [gcpProject, setGcpProject] = useState("");
  const [tokenPath, setTokenPath] = useState("");
  const [slimText, setSlimText] = useState("");

  const [oauthInfo, setOauthInfo] = useState<OAuthLoginInfo | null>(null);
  const [oauthPending, setOauthPending] = useState(false);
  const [secondsLeft, setSecondsLeft] = useState(300);
  const [copied, setCopied] = useState(false);
  const [manualCallbackUrl, setManualCallbackUrl] = useState("");

  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!oauthPending) return;
    setSecondsLeft(300);
    const id = setInterval(() => {
      setSecondsLeft((s) => (s > 0 ? s - 1 : 0));
    }, 1000);
    return () => clearInterval(id);
  }, [oauthPending]);

  useEffect(() => {
    return () => {
      if (oauthPending) {
        void invokeBackend("cancel_oauth_login").catch(() => {});
      }
    };
  }, [oauthPending]);

  const parsedTags = () =>
    tagsRaw
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);

  const handleClose = () => {
    if (oauthPending) {
      void invokeBackend("cancel_oauth_login").catch(() => {});
    }
    onClose();
  };

  const handleStartOAuth = async () => {
    setSubmitting(true);
    setError(null);
    try {
      const info = await invokeBackend<OAuthLoginInfo>("start_oauth_login", {
        name: name.trim() || null,
        planLabel: plan.trim() || null,
        tags: parsedTags(),
        notes,
        color,
        openBrowser: true,
        reauthAccountId: reauthAccount?.id ?? null,
        loginHint: reauthAccount?.email ?? null,
      });
      setOauthInfo(info);
      setOauthPending(true);
      setSubmitting(false);

      const saved = await invokeBackend<{ name: string; email?: string | null }>(
        "complete_oauth_login",
      );
      setOauthPending(false);
      setOauthInfo(null);
      onSuccess(`${saved.name}${saved.email ? ` (${saved.email})` : ""}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setSubmitting(false);
      setOauthPending(false);
    }
  };

  useEffect(() => {
    if (reauthAccount && !autoStartedReauth.current) {
      autoStartedReauth.current = true;
      void handleStartOAuth();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [reauthAccount]);

  const handleCopyLink = async () => {
    if (!oauthInfo) return;
    await navigator.clipboard.writeText(oauthInfo.auth_url);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  const handleSubmitManualCallback = async () => {
    if (!manualCallbackUrl.trim()) return;
    setError(null);
    try {
      await invokeBackend("submit_oauth_callback", {
        callbackUrl: manualCallbackUrl.trim(),
      });
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCancelOAuth = async () => {
    await invokeBackend("cancel_oauth_login").catch(() => {});
    setOauthPending(false);
    setOauthInfo(null);
  };

  const handleCapture = async () => {
    setSubmitting(true);
    setError(null);
    try {
      await invokeBackend("capture_active_account", {
        name: name.trim() || null,
        planLabel: plan.trim() || null,
        tags: parsedTags(),
        notes,
        color,
      });
      onSuccess(t(lang, "toastCaptured"));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handleSaveApiOrAdc = async () => {
    setSubmitting(true);
    setError(null);
    try {
      if (apiMode === "gemini_api_key") {
        await invokeBackend("add_api_key_account", {
          name: name.trim(),
          apiKey: apiKey.trim(),
          planLabel: plan.trim() || null,
          tags: parsedTags(),
          notes,
          color,
        });
      } else {
        await invokeBackend("add_gcp_adc_account", {
          name: name.trim(),
          projectId: gcpProject.trim(),
          planLabel: plan.trim() || null,
          tags: parsedTags(),
          notes,
          color,
        });
      }
      onSuccess(t(lang, "toastUpdated"));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handleBrowseTokenFile = async () => {
    if (!isTauriRuntime()) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ multiple: false });
    if (typeof picked === "string") setTokenPath(picked);
  };

  const handleImport = async () => {
    setSubmitting(true);
    setError(null);
    try {
      if (slimText.trim()) {
        const [added, updated] = await invokeBackend<[number, number]>("import_slim_text", {
          text: slimText.trim(),
        });
        onSuccess(`+${added} / ~${updated}`);
      } else if (tokenPath.trim()) {
        await invokeBackend("import_oauth_token_file", {
          filePath: tokenPath.trim(),
          name: name.trim() || null,
          planLabel: plan.trim() || null,
        });
        onSuccess(t(lang, "toastUpdated"));
      } else {
        throw new Error("Provide a token file path or slim backup string.");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const mins = Math.floor(secondsLeft / 60);
  const secs = String(secondsLeft % 60).padStart(2, "0");
  const inputCls =
    "w-full px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] bg-zinc-50 dark:bg-[#0B0D12] text-[13px] text-zinc-900 dark:text-zinc-100";

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-[1px] p-4"
      onClick={handleClose}
    >
      <div
        className="w-full max-w-lg rounded-xl border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-4 border-b border-zinc-200 dark:border-[#232735] flex items-center justify-between">
          <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
            {reauthAccount
              ? `${t(lang, "reauthModalTitle")}: ${reauthAccount.name}`
              : t(lang, "addModalTitle")}
          </h2>
          <button
            type="button"
            onClick={handleClose}
            className="p-1 rounded-lg text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-200 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {reauthAccount ? (
          <div className="px-5 pt-3 text-xs text-zinc-600 dark:text-zinc-400">
            {t(lang, "reauthDesc")}
          </div>
        ) : (
        <div className="px-5 pt-2 flex gap-1 border-b border-zinc-200 dark:border-[#232735] overflow-x-auto">
          {(
            [
              ["oauth", t(lang, "tabGoogleOAuth"), Link2],
              ["capture", t(lang, "tabCapture"), MonitorDown],
              ["api", t(lang, "tabApiKey"), KeyRound],
              ["import", t(lang, "tabImport"), Upload],
            ] as const
          ).map(([id, label, Icon]) => (
            <button
              key={id}
              type="button"
              disabled={oauthPending}
              onClick={() => {
                setTab(id);
                setError(null);
              }}
              className={`inline-flex items-center gap-1.5 px-3 py-2.5 text-xs font-semibold border-b-2 transition whitespace-nowrap cursor-pointer disabled:opacity-50 ${
                tab === id
                  ? "border-indigo-600 text-indigo-600 dark:text-indigo-400"
                  : "border-transparent text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-200"
              }`}
            >
              <Icon className="w-3.5 h-3.5" />
              {label}
            </button>
          ))}
        </div>
        )}

        <div className="p-5 space-y-4 max-h-[75vh] overflow-y-auto">
          {error && (
            <div className="p-3 rounded-lg bg-rose-50 dark:bg-rose-950/50 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
              {error}
            </div>
          )}

          {tab === "oauth" && (
            <div className="space-y-3.5">
              <div className="grid grid-cols-3 gap-2 text-xs">
                {[
                  [1, t(lang, "oauthStep1"), true],
                  [2, t(lang, "oauthStep2"), oauthPending],
                  [3, t(lang, "oauthStep3"), false],
                ].map(([num, label, active]) => (
                  <div
                    key={String(num)}
                    className={`px-2.5 py-2 rounded-lg border text-center font-medium ${
                      active
                        ? "border-indigo-500/50 bg-indigo-50/70 dark:bg-indigo-950/30 text-indigo-700 dark:text-indigo-300"
                        : "border-zinc-200 dark:border-[#232735] text-zinc-500 dark:text-zinc-400"
                    }`}
                  >
                    <span className="font-bold me-1 tabular-nums">{String(num)}.</span>
                    {String(label)}
                  </div>
                ))}
              </div>

              <p className="text-[13px] text-zinc-600 dark:text-zinc-300 leading-relaxed">
                {t(lang, "oauthDesc")}
              </p>

              {oauthPending && oauthInfo && (
                <div className="p-4 rounded-xl bg-zinc-50 dark:bg-[#0B0D12] border border-indigo-200 dark:border-indigo-900/70 space-y-3">
                  <div className="flex items-center justify-between gap-2 text-xs font-semibold text-indigo-700 dark:text-indigo-300">
                    <span className="flex items-center gap-2">
                      <Loader2 className="w-4 h-4 animate-spin shrink-0" />
                      {t(lang, "oauthWaiting")}
                    </span>
                    <span className="font-mono-tabular text-zinc-500">
                      {mins}:{secs}
                    </span>
                  </div>

                  <div className="space-y-1.5">
                    <label className="block text-xs font-medium text-zinc-600 dark:text-zinc-300">
                      {t(lang, "oauthLinkLabel")}
                    </label>
                    <div className="flex items-center gap-1.5">
                      <input
                        type="text"
                        readOnly
                        value={oauthInfo.auth_url}
                        onFocus={(e) => e.currentTarget.select()}
                        className="flex-1 px-2.5 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-xs font-mono-tabular text-zinc-700 dark:text-zinc-200"
                      />
                      <button
                        type="button"
                        onClick={() => void handleCopyLink()}
                        className="inline-flex items-center gap-1 px-3 py-2 rounded-lg bg-white dark:bg-[#13161F] border border-zinc-200 dark:border-[#232735] text-xs font-semibold text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-[#1A1E2A] cursor-pointer shrink-0"
                      >
                        {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
                        {copied ? t(lang, "linkCopied") : t(lang, "copyLink")}
                      </button>
                      <button
                        type="button"
                        onClick={() => void openExternalUrl(oauthInfo.auth_url)}
                        className="inline-flex items-center gap-1 px-3 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold cursor-pointer shrink-0"
                      >
                        <ExternalLink className="w-3.5 h-3.5" />
                        {t(lang, "openBrowser")}
                      </button>
                    </div>
                  </div>

                  <div className="pt-2.5 border-t border-zinc-200 dark:border-[#232735] space-y-1.5">
                    <label className="block text-xs text-zinc-500 dark:text-zinc-400">
                      {t(lang, "manualPasteLabel")}
                    </label>
                    <div className="flex gap-1.5">
                      <input
                        type="text"
                        value={manualCallbackUrl}
                        onChange={(e) => setManualCallbackUrl(e.target.value)}
                        placeholder={t(lang, "manualPastePlaceholder")}
                        className="flex-1 px-2.5 py-1.5 rounded-lg border border-zinc-200 dark:border-[#232735] bg-white dark:bg-[#13161F] text-xs font-mono-tabular"
                      />
                      <button
                        type="button"
                        onClick={() => void handleSubmitManualCallback()}
                        className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-semibold cursor-pointer"
                      >
                        {t(lang, "manualPasteSubmit")}
                      </button>
                    </div>
                  </div>
                </div>
              )}
            </div>
          )}

          {tab === "capture" && (
            <p className="text-[13px] text-zinc-600 dark:text-zinc-300 leading-relaxed">
              {t(lang, "captureDesc")}
            </p>
          )}

          {tab === "api" && (
            <div className="space-y-3">
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => setApiMode("gemini_api_key")}
                  className={`flex-1 py-2 rounded-lg text-xs font-semibold border cursor-pointer ${
                    apiMode === "gemini_api_key"
                      ? "border-indigo-600 bg-indigo-50 text-indigo-700 dark:bg-indigo-950/50 dark:text-indigo-300"
                      : "border-zinc-200 dark:border-[#232735] text-zinc-600 dark:text-zinc-300"
                  }`}
                >
                  {t(lang, "apiKeyTabLabel")}
                </button>
                <button
                  type="button"
                  onClick={() => setApiMode("gcp_adc")}
                  className={`flex-1 py-2 rounded-lg text-xs font-semibold border cursor-pointer ${
                    apiMode === "gcp_adc"
                      ? "border-indigo-600 bg-indigo-50 text-indigo-700 dark:bg-indigo-950/50 dark:text-indigo-300"
                      : "border-zinc-200 dark:border-[#232735] text-zinc-600 dark:text-zinc-300"
                  }`}
                >
                  {t(lang, "adcTabLabel")}
                </button>
              </div>

              {apiMode === "gemini_api_key" ? (
                <div>
                  <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                    {t(lang, "apiKeyInput")}
                  </label>
                  <input
                    type="password"
                    value={apiKey}
                    onChange={(e) => setApiKey(e.target.value)}
                    placeholder="AIza..."
                    className={inputCls}
                  />
                </div>
              ) : (
                <div>
                  <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                    {t(lang, "gcpProjectInput")}
                  </label>
                  <input
                    type="text"
                    value={gcpProject}
                    onChange={(e) => setGcpProject(e.target.value)}
                    placeholder="my-gcp-project-id"
                    className={inputCls}
                  />
                </div>
              )}
            </div>
          )}

          {tab === "import" && (
            <div className="space-y-3">
              <div>
                <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                  {t(lang, "importFileLabel")}
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={tokenPath}
                    onChange={(e) => setTokenPath(e.target.value)}
                    placeholder="C:\Users\...\antigravity-oauth-token"
                    className={inputCls}
                  />
                  {isTauriRuntime() && (
                    <button
                      type="button"
                      onClick={() => void handleBrowseTokenFile()}
                      className="px-3 py-2 rounded-lg border border-zinc-200 dark:border-[#232735] text-xs font-medium hover:bg-zinc-100 dark:hover:bg-[#1A1E2A] cursor-pointer"
                    >
                      ...
                    </button>
                  )}
                </div>
              </div>
              <div>
                <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                  {t(lang, "importSlimLabel")}
                </label>
                <textarea
                  rows={3}
                  value={slimText}
                  onChange={(e) => setSlimText(e.target.value)}
                  placeholder="agysw-slim-v1:..."
                  className={`${inputCls} font-mono-tabular`}
                />
              </div>
            </div>
          )}

          {tab !== "import" && !oauthPending && (
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
              <div>
                <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                  {t(lang, "accountNameLabel")}
                </label>
                <input
                  type="text"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="Work / Personal"
                  className={inputCls}
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                  {t(lang, "planLabel")}
                </label>
                <input
                  type="text"
                  value={plan}
                  onChange={(e) => setPlan(e.target.value)}
                  placeholder="Pro / Ultra / Free"
                  className={inputCls}
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                  {t(lang, "tagsLabel")}
                </label>
                <input
                  type="text"
                  value={tagsRaw}
                  onChange={(e) => setTagsRaw(e.target.value)}
                  placeholder="work, backup"
                  className={inputCls}
                />
              </div>
              <div>
                <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                  {t(lang, "colorLabel")}
                </label>
                <div className="flex items-center gap-2 py-1.5">
                  {COLORS.map((c) => (
                    <button
                      key={c}
                      type="button"
                      onClick={() => setColor(c)}
                      className={`w-6 h-6 rounded-full transition cursor-pointer ${
                        color === c ? "ring-2 ring-offset-2 ring-indigo-500 scale-110" : ""
                      }`}
                      style={{ backgroundColor: c }}
                    />
                  ))}
                </div>
              </div>
              <div className="sm:col-span-2">
                <label className="block text-xs font-medium text-zinc-700 dark:text-zinc-300 mb-1">
                  {t(lang, "notesLabel")}
                </label>
                <input
                  type="text"
                  value={notes}
                  onChange={(e) => setNotes(e.target.value)}
                  className={inputCls}
                />
              </div>
            </div>
          )}
        </div>

        <div className="px-5 py-3.5 border-t border-zinc-200 dark:border-[#232735] flex items-center justify-end gap-2 bg-zinc-50 dark:bg-[#0B0D12]">
          {oauthPending ? (
            <button
              type="button"
              onClick={() => void handleCancelOAuth()}
              className="px-4 py-2 rounded-lg bg-rose-600 hover:bg-rose-700 text-white text-xs font-semibold cursor-pointer"
            >
              {t(lang, "cancelOAuth")}
            </button>
          ) : (
            <button
              type="button"
              onClick={handleClose}
              className="px-3.5 py-2 rounded-lg text-xs font-medium text-zinc-600 dark:text-zinc-300 hover:bg-zinc-200/60 dark:hover:bg-[#1A1E2A] cursor-pointer"
            >
              {t(lang, "cancel")}
            </button>
          )}

          {tab === "oauth" && !oauthPending && (
            <button
              type="button"
              disabled={submitting}
              onClick={() => void handleStartOAuth()}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
            >
              <Link2 className="w-3.5 h-3.5" />
              {t(lang, "startOAuthBtn")}
            </button>
          )}
          {tab === "capture" && (
            <button
              type="button"
              disabled={submitting}
              onClick={() => void handleCapture()}
              className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
            >
              {t(lang, "captureSubmit")}
            </button>
          )}
          {tab === "api" && (
            <button
              type="button"
              disabled={submitting}
              onClick={() => void handleSaveApiOrAdc()}
              className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
            >
              {t(lang, "addProfileBtn")}
            </button>
          )}
          {tab === "import" && (
            <button
              type="button"
              disabled={submitting}
              onClick={() => void handleImport()}
              className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-semibold disabled:opacity-50 cursor-pointer"
            >
              {t(lang, "importBtn")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
