# Changelog

All notable changes to **Antigravity Switcher** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.4.0] - 2026-12-07

### Added
- **Signed In-App Auto-Updater (`tauri-plugin-updater` v2 + Ed25519)**:
  - Automatically checks `https://github.com/ahmedessammdev-hub/antigravity-switcher/releases/latest/download/latest.json` 6 seconds after launch and every 6 hours in the background.
  - Dispatches a native Windows Toast notification, highlights a subtle update pill in the Sidebar, and shows an actionable top Update Banner inside the Dashboard whenever a newer signed GitHub Release is published.
  - Added **Update Modal** (`UpdateModal.tsx`) showing version diff, GitHub Release Notes, Ed25519 signature badge, live MB/`%` download progress bar, **Update & Restart Now**, **Later**, and **Skip This Version**.
  - Added **App Updates** section in Settings with toggleable automatic checks and manual **Check for Updates Now**.
- **Automated Signed GitHub Release Pipeline (`.github/workflows/release.yml`)**:
  - Builds & signs Windows NSIS installers using `TAURI_SIGNING_PRIVATE_KEY`, normalizes asset names (`Antigravity-Switcher_<ver>_x64-setup.exe` + `.sig`), generates `latest.json` and `SHA256SUMS.txt`, and publishes everything cleanly to GitHub Releases on every `v*` tag push.

## [2.3.0] - 2026-12-07

### Added
- **Interactive Dashboard Warm-Up Center (`WarmupModal`)**:
  - Choose **Warmup All** or **Warmup Specific** (multi-account checklist with live `Idle 100%` / countdown badges + `Idle 100%` quick-select filter).
  - Pick target pools (**Both Gemini & Claude/GPT**, **Gemini Models only**, or **Claude & GPT only**) and optional **Force Ping** mode.
  - Direct **Flame (Warm-Up)** button right on every Google OAuth account card and in the top bar.
  - Transparent live **Per-Pool Results** displaying exact `model_used` + new `Resets in ...` countdown on success, skip reason, or exact concise Google API error message on failure (zero silent error swallowing).
- **CLI `--pool` option** for `agysw warmup [--pool both|gemini|claude] [--all | <query>] [--force]`.

### Fixed
- **Warm-Up Protocol Overhaul (`quota.rs`)**:
  - Switched primary warm-up inference to Antigravity's native SSE endpoint (`v1internal:streamGenerateContent?alt=sse` with `Accept: text/event-stream` and `request.sessionId`), aborting immediately after the first accepted SSE chunk to keep token cost minimal.
  - Fixed `HTTP 400 INVALID_ARGUMENT` on thinking-capable models (`Gemini 4 Neon/Carbon`, `Claude Opus/Sonnet 5.5`) by omitting conflicting `maxOutputTokens: 1` and `temperature: 0.0` when `supportsThinking: true`.
  - Filtered out `isInternal: true` and non-chat utility models (`tab_*`, `image`, `embed`, `tts`, `veo`) from `fetchAvailableModels` and `select_warmup_models`.
  - Automatically resolves the account's real `cloudaicompanionProject` via `loadCodeAssist` before sending warm-up requests instead of falling back to `"aicode-consumers"`.
  - Fixed `useSwitcher.ts` swallowing warm-up failures as *"All 5h windows are already active"*.

## [2.2.0] - 2026-12-07

### Added
- **Smart Windows Native Notifications**:
  - Low-quota alert for the active account with configurable threshold (`10%–30%`) and best ready alternative suggestion.
  - Reset Alarm notifying immediately when any exhausted (`≤ 5%`) pool recovers to `≥ 80%`.
  - Proactive Re-authentication alert when any saved account's OAuth session expires or is revoked.
  - "Test Notification" button in Settings.
- **Automatic 5-Hour Window Warm-Up (`Warmup 5h`)**:
  - Pre-starts 5-hour sliding timers on launch and post-reset for idle `100%` accounts via a minimal 1-token ping to the lightest available model in the pool (`Gemini`, `Claude/GPT`, or `Both`).
  - Manual one-click `Warmup 5h` button on the active banner, per-card menu, inspector drawer, and `agysw warmup --all`.
- **Live Automatic Active-Account Sync**:
  - Background active-account polling (`30s / 60s / 120s`, default `60s`) plus silent window-focus re-sync so remaining quota and rotated tokens stay live without clicking Refresh.
- **Dynamic System Tray Icon & Live Tooltip**:
  - Procedurally rendered 32×32 RGBA icon with live colored status dot (`Emerald` / `Amber` / `Rose` / `Slate`) and live hover tooltip showing active account & both quota pools.
- **Always-on-Top Mini Floating HUD (`hud.html`)**:
  - Draggable `304×160` frameless widget displaying active account, Gemini & Claude/GPT rings, reset countdown, and instant `Next Ready` rotation.
- **Analytics, Burn Rate & Reset Timeline**:
  - Combined capacity cards across all healthy accounts (`Gemini 5h/W` and `Claude/GPT 5h/W`).
  - Hourly burn rate (`%/h`), depletion ETA, and SVG usage sparklines powered by local `quota_history.json` snapshots.
  - Upcoming Reset Timeline sorted by nearest reset across every account and pool.
- **Smart Rotation Queue (`Next Ready`)**:
  - Circularly rotates to the next ready Google account above your threshold (`balanced` / `gemini` / `claude`), available in the main banner, Mini HUD, System Tray, and `agysw next`.
- **1-Click In-Place Re-authentication**:
  - Dedicated `Re-authenticate` action on expired/errored cards passing Google `login_hint` and updating the existing account record in place without duplicating it.
- **Scheduled Encrypted Auto-Backup**:
  - Automatic `.agysw` ChaCha20-Poly1305 backups on a 12h / Daily / Weekly schedule to any user-chosen folder (e.g. OneDrive / Google Drive) with DPAPI-encrypted passphrase storage and automatic retention pruning.
- **GitHub Actions CI & Windows Release Workflows** + **Demo Screenshots Gallery**.

## [2.1.0] - 2026-12-07

### Added
- Native **Dual Quota Pools** (`Gemini Models` + `Claude & GPT Models`) with circular progress rings and reset countdowns matching Antigravity App's native Usage panel.
- Automatic startup quota check so saved accounts never remain `Unchecked`.
- Modern Cloud Code API hardening (`antigravity/hub/2.38.0 windows/amd64` User-Agent fallback, resilient `cloudaicompanionProject` string/object parsing, protobuf omitted `0.0` fraction handling).
- Dedicated `Quota Error` health badge with inline error details.

### Fixed
- Fixed sticky sidebar layout (`h-screen sticky top-0 overflow-y-auto`) so footer surface indicators and language/theme controls never clip on smaller viewports.

## [2.0.0] - 2026-12-06

### Added
- Full v2 Desktop Shell redesign (left sidebar navigation, KPI summary strip, Active Account Spotlight, Cards/Table view toggle, Account Inspector slide-over drawer, `Ctrl+K` Command Palette, Switch Progress Pipeline modal).
- Windows DPAPI encryption at rest (`CryptProtectData` / `CryptUnprotectData`) for stored OAuth tokens and API keys.
- Live Cloud Code 5-hour & weekly quota tracking and automatic tier detection (`Google AI Pro` / `Google AI Ultra`).
- Single-instance guard, Windows Autostart, configurable global hotkey (`Ctrl+Alt+A`), Win32 graceful `WM_CLOSE` process handling, and zero-filled `antigravity_state.pbtxt` auto-recovery.
- Full bilingual **English + Arabic (RTL)** interface with automated translation key parity testing.

## [1.1.0] - 2026-12-06

### Added
- Built-in Google OAuth2 PKCE (`S256`) login flow with copyable login link, ephemeral localhost callback server, and manual callback URL fallback.

## [1.0.0] - 2026-12-06

### Added
- Initial Windows Tauri v2 desktop app, local Web Dashboard (`antigravity-web.exe`), and `agysw` CLI with Windows Credential Manager (`gemini:antigravity`) + `~/.gemini/` multi-surface switching and ChaCha20-Poly1305 encrypted `.agysw` backups.
