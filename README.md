<div align="center">

<img src="src-tauri/icons/128x128.png" alt="Antigravity Switcher Logo" width="84" height="84" />

# Antigravity Switcher

**Multi-Account Manager, Dual-Pool Quota Monitor & Instant Switcher for Google Antigravity (App, IDE & `agy` CLI)**

[![Release](https://img.shields.io/badge/release-v2.4.0-4f46e5?style=flat-square)](https://github.com/ahmedessammdev-hub/antigravity-switcher/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0891b2?style=flat-square)](#-installation)
[![Stack](https://img.shields.io/badge/built%20with-Tauri%20v2%20%2B%20Rust%20%2B%20React%2019-f97316?style=flat-square)](#%EF%B8%8F-architecture)
[![Security](https://img.shields.io/badge/vault-Windows%20DPAPI%20%2B%20ChaCha20--Poly1305-059669?style=flat-square)](#-security--privacy)
[![Languages](https://img.shields.io/badge/UI-English%20%2B%20العربية%20RTL-7c3aed?style=flat-square)](#-screenshots)
[![License: MIT](https://img.shields.io/badge/license-MIT-64748b?style=flat-square)](LICENSE)

*Inspired by `codex-switcher` — engineered natively for Google Antigravity's dual **Gemini** & **Claude/GPT** 5-hour/weekly quota pools, Windows Credential Manager, `agy` CLI, and Antigravity IDE.*

<br />

![Antigravity Switcher Dashboard — Dark Mode](docs/screenshots/dashboard-dark.png)

</div>

---

## ✨ Key Features

### 🔄 Unified Multi-Surface Account Switching
- **One-Click Switch** across **Antigravity App**, **Antigravity IDE**, and **`agy` CLI** (`App + IDE + CLI`, `CLI Only`, or `Credentials Only`).
- **Copyable Google OAuth2 PKCE Sign-In Link** — sign in from any Chrome profile or Incognito tab with automatic localhost callback + manual callback URL fallback.
- **1-Click Re-authenticate** — restores expired (`401` / `invalid_grant`) accounts in place with Google `login_hint` without duplicating cards or losing tags/notes/order.
- **Graceful Process Handling** — closes running Antigravity windows cleanly via Win32 `WM_CLOSE` (with timeout fallback), preserves rotated OAuth tokens before switching, automatically repairs zero-filled `antigravity_state.pbtxt`, and reopens closed apps.
- **Instant Rollback** to the previously active account in one click.

### 📊 Live Dual-Pool Quota Engine (Zero Manual Refresh)
- Tracks **both** native Antigravity quota pools simultaneously with circular progress rings and live reset countdowns:
  - **Gemini Models** (`Weekly limit` + `5h limit`)
  - **Claude & GPT Models** (`Weekly limit` + `5h limit`)
- **Live Automatic Token & Quota Sync** — polls the active account silently in the background (default every `60s`) and re-syncs automatically whenever you return focus to the window — no manual Refresh clicking required.
- **Interactive 5-Hour Window Warm-Up (`Warmup All` / `Warmup Specific`)** — launch the Warm-Up Center directly from the Dashboard (or click the Flame icon on any card) to warm up **all accounts** or **specific selected accounts**, target **Both / Gemini / Claude & GPT**, optionally force-ping, and inspect transparent per-pool results (`✓ Warmed` with exact model ID & new reset countdown, `Skipped`, or exact API error) powered by Antigravity's native SSE `v1internal:streamGenerateContent?alt=sse` protocol with thinking-model safe payloads and `isInternal` filtering.

### 📈 Analytics, Smart Rotation & Desktop HUD
- **Combined Pool Capacity** — sums ready quota across all healthy accounts (e.g. `194% Gemini 5H` · `290% Claude/GPT`).
- **Burn Rate & Depletion ETA** — records lightweight quota snapshots to estimate hourly drain (`%/h`), depletion ETA, and SVG sparklines.
- **Upcoming Reset Timeline** — sorts every account and pool by nearest reset countdown with 1-click switching.
- **Smart Rotation Queue (`Next Ready`)** — circularly rotates to the next healthy account above your threshold, skipping active, low-quota, and expired accounts (supports `balanced`, `gemini`, and `claude` pools).
- **Dynamic System Tray Icon & Live Tooltip** — live hover tooltip (`Alex Rivera · Gemini 82%/64% · Claude 94%/88%`) and dynamically rendered status dot (`Emerald` > 40%, `Amber` 16–40%, `Rose` ≤ 15% or Re-auth needed).
- **Always-on-Top Mini Floating HUD** — draggable compact desktop widget (`304×160`) showing live dual-pool rings, reset countdown, and 1-click `Next Ready` rotation.
- **Smart Windows Native Notifications & Signed One-Click Auto-Updater** — Low Quota Alert (with best alternative suggestion), Reset Alarm (`0% → 100%`), Proactive Re-auth alerts, and **automatic GitHub Release update alerts** (`Ed25519`-signed via `tauri-plugin-updater`) with one-click in-app download, progress bar, and restart.

### 🔐 Vault Security & Scheduled Encrypted Backups
- **Windows DPAPI Encryption at Rest** (`dpapi:v1:<base64>`) — OAuth access/refresh tokens and API keys in `accounts.json` are encrypted to your Windows user profile via `CryptProtectData`.
- **Scheduled Encrypted Auto-Backup (`.agysw`)** — automatically writes ChaCha20-Poly1305 + PBKDF2-HMAC-SHA256 (600,000 iterations) encrypted archives on a 12h / Daily / Weekly schedule into any folder (e.g. OneDrive or Google Drive) with automatic retention pruning.
- **Portable Slim Backups** (`agysw-slim-v1:...`) for quick clipboard migration.

### 🌐 Three Ways to Use It
1. **Native Desktop App (`Antigravity Switcher`)** — Tauri v2 + Rust + React 19 with System Tray popup, Mini HUD, `Ctrl+K` Command Palette, and global hotkey (`Ctrl+Alt+A`).
2. **Standalone Web Dashboard (`antigravity-web.exe`)** — local HTTP dashboard (`http://127.0.0.1:3215`) sharing the exact same Rust core.
3. **Full Async CLI (`agysw.exe`)** — scriptable multi-account management with `--json` output.

---

## 📸 Screenshots

> All screenshots below were captured from the live v2.2.0 UI using synthetic demo accounts.

<table>
  <tr>
    <td width="50%">
      <strong>Analytics, Burn Rate &amp; Reset Timeline</strong><br />
      <img src="docs/screenshots/analytics-dark.png" alt="Analytics & Reset Timeline" />
    </td>
    <td width="50%">
      <strong>Account Inspector (Per-Model Breakdown)</strong><br />
      <img src="docs/screenshots/inspector-drawer.png" alt="Account Inspector Drawer" />
    </td>
  </tr>
  <tr>
    <td width="50%">
      <strong>Full Arabic RTL Interface</strong><br />
      <img src="docs/screenshots/dashboard-arabic-rtl.png" alt="Arabic RTL Dashboard" />
    </td>
    <td width="50%">
      <strong>Crisp Light Mode</strong><br />
      <img src="docs/screenshots/dashboard-light.png" alt="Light Mode Dashboard" />
    </td>
  </tr>
  <tr>
    <td width="50%">
      <strong>Smart Notifications, Auto-Warmup &amp; Auto-Backup</strong><br />
      <img src="docs/screenshots/settings-autobackup.png" alt="Settings & Auto-Backup" />
    </td>
    <td width="50%" align="center">
      <strong>Always-on-Top Mini HUD &amp; Tray Popup</strong><br /><br />
      <img src="docs/screenshots/mini-hud.png" alt="Mini Floating HUD" width="280" /><br /><br />
      <img src="docs/screenshots/tray-popup.png" alt="System Tray Popup" width="260" />
    </td>
  </tr>
</table>

---

## 📦 Installation

### Option 1 — Windows Installer (Recommended, With Auto-Updates)
1. Download **`Antigravity-Switcher_2.4.0_x64-setup.exe`** from the [Latest Release](https://github.com/ahmedessammdev-hub/antigravity-switcher/releases/latest) page.
2. Run the NSIS installer — it installs cleanly for your Windows user with optional Launch on Windows Startup and built-in automatic update checks.
3. Click **Add Account → Generate Login Link & Sign In** (or **Capture Live** if you are already signed into Antigravity).

### Option 2 — Portable Binaries / CLI / Web Dashboard
Download the portable binaries from [Latest Release](https://github.com/ahmedessammdev-hub/antigravity-switcher/releases/latest):
- `antigravity-switcher.exe` — Portable desktop app
- `antigravity-web.exe` — Local web server (`http://127.0.0.1:3215`)
- `agysw.exe` — Command-line interface (add to your `PATH` to run `agysw` from anywhere)

---

## ⌨️ CLI Reference (`agysw`)

```powershell
# List saved accounts with Gemini & Claude/GPT 5h/weekly quotas
agysw list
agysw list --json

# Sign in with Google OAuth via copyable link (add --no-browser to paste in Incognito)
agysw login --name "Work Ultra" --no-browser

# Capture the currently active Windows Antigravity session
agysw capture

# Switch accounts (unified = App + IDE + CLI, cli = CLI only, shared = Credentials only)
agysw switch "Maya Chen" --target unified
agysw rollback

# Smart Rotation Queue — rotate to next ready healthy account
agysw next --pool balanced
agysw next --pool claude

# Pre-start 5-hour sliding windows (all or specific account, choose pool: both|gemini|claude)
agysw warmup --all --pool both
agysw warmup "Maya Chen" --pool gemini --force

# Live quota analytics, burn rate & upcoming reset timeline
agysw analytics
agysw analytics --json

# Run scheduled encrypted auto-backup immediately
agysw auto-backup

# Environment diagnostics & surface health check
agysw doctor
agysw status
```

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Scope | Action |
| :--- | :--- | :--- |
| `Ctrl + Alt + A` | Global (Windows) | Toggle System Tray Quick Switcher (customizable in Settings) |
| `Ctrl + K` | Main Window | Open Quick Switch Command Palette |
| `↑ / ↓` + `Enter` | Tray / Palette | Navigate and switch accounts instantly |
| `Esc` | Tray / Modals | Dismiss popup or dialog |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph Surfaces["User Surfaces"]
        UI["Main Desktop App\n(React 19 + Tailwind v4)"]
        HUD["Mini Floating HUD\n(Always-on-Top)"]
        TRAY["Dynamic System Tray\n(Live Tooltip + Status Dot)"]
        WEB["Web Dashboard\n(antigravity-web.exe)"]
        CLI["CLI Tool\n(agysw.exe)"]
    end

    subgraph Core["Shared Rust Core (antigravity_switcher_lib)"]
        CMD["Commands & Scheduler\n(Live 60s Poll + Auto-Warmup)"]
        OAUTH["OAuth2 PKCE + Local Callback\n(1-Click Re-auth)"]
        QUOTA["Cloud Code Quota Engine\n(Gemini + Claude/GPT + Warmup)"]
        ANL["Analytics, Rotation, Alerts\n& Scheduled Auto-Backup"]
        VAULT["DPAPI Atomic Vault\n(accounts.json + quota_history.json)"]
        KEY["Windows Credential Manager\n+ CLI/IDE Config Sync"]
    end

    UI & HUD & TRAY & WEB & CLI --> CMD
    CMD --> OAUTH & QUOTA & ANL & VAULT & KEY
```

---

## 🔒 Security & Privacy

- **Zero Telemetry:** All account metadata, snapshots, and tokens stay 100% local inside `%USERPROFILE%\.antigravity-switcher\`.
- **At-Rest Encryption:** OAuth tokens, API keys, and the auto-backup passphrase are encrypted with Windows **DPAPI** (`CryptProtectData` / `CryptUnprotectData`).
- **Backup Cryptography:** `.agysw` files use **PBKDF2-HMAC-SHA256** (`600,000` rounds, random 16-byte salt) + **ChaCha20-Poly1305** AEAD (random 12-byte nonce) over gzip-compressed JSON.
- **Redacted Summaries:** Frontend DTOs (`AccountSummary` and `AppSettings`) never expose raw OAuth tokens, raw API keys, or encrypted backup passphrases.

---

## 🛠️ Build from Source (Windows 10/11)

### Prerequisites
- **Node.js 20+** and **pnpm 9+**
- **Rust 1.80+** (`cargo`)
- **NSIS** (auto-installed by Tauri bundler on Windows)

### Commands

```powershell
# 1. Install frontend dependencies
pnpm install

# 2. Run unit tests (Frontend + Rust)
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# 3. Run desktop app in dev mode
pnpm exec tauri dev

# 4. Build release binaries + Windows NSIS installer
cargo build --manifest-path src-tauri/Cargo.toml --release --bins
pnpm exec tauri build --bundles nsis
```

Built artifacts appear in:
- `src-tauri/target/release/bundle/nsis/Antigravity Switcher_2.4.0_x64-setup.exe`
- `src-tauri/target/release/antigravity-switcher.exe`
- `src-tauri/target/release/antigravity-web.exe`
- `src-tauri/target/release/agysw.exe`

---

## 🇪🇬 ملخص سريع بالعربية

**Antigravity Switcher** هو مدير حسابات احترافي مفتوح المصدر لـ **Google Antigravity** (التطبيق + الـ IDE + أداة `agy` CLI) على Windows:
- **تبديل فوري بضغطة واحدة** مع إغلاق هادئ وإعادة فتح تلقائي وحفظ التوكنات المجددة.
- **مراقبة حية لرصيد المجموعتين** (`Gemini Models` و`Claude & GPT Models`) لكل من حد الـ **5 ساعات** و**الحد الأسبوعي** مع عداد التجديد التلقائي بدون الحاجة لضغط Refresh.
- **بدء نافذة الـ 5 ساعات تلقائياً (`Warmup 5h`)** مثل Codex Switcher للحسابات الخاملة عند الفتح وبعد كل تجديد.
- **إشعارات Windows الذكية** (انخفاض الرصيد + منبّه التجديد `0% → 100%` + تنبيه إعادة التوثيق)، **شباك Mini HUD عائم**، **أيقونة Tray حية**، **تحليلات معدل الاستهلاك وجدول التجديد**، و**نسخ احتياطي مشفر تلقائي مجدول** (`.agysw`).
- واجهة كاملة باللغتين **العربية (RTL)** والإنجليزية ومشفّرة محلياً بـ **Windows DPAPI**.

---

## 📄 License

Released under the [MIT License](LICENSE).
