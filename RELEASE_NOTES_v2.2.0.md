# Antigravity Switcher v2.2.0

A major release turning **Antigravity Switcher** into a fully automatic multi-account & dual-pool quota manager for **Google Antigravity (App, IDE & `agy` CLI)** on Windows 10/11.

![Antigravity Switcher v2.2.0](docs/screenshots/dashboard-dark.png)

## ✨ Highlights in v2.2.0

- **Live Automatic Quota & Token Sync (Zero Manual Refresh):** Active account syncs silently every 60 seconds and immediately whenever you return focus to the window.
- **Automatic 5-Hour Window Warm-Up (`Warmup 5h`):** Pre-starts 5-hour sliding timers on launch and post-reset for idle `100%` accounts (like Codex Switcher) using a 1-token ping to the lightest model.
- **Smart Windows Native Notifications:** Low-quota alerts with best-alternative suggestions, Reset Alarms (`0% → 100%`), and proactive Re-auth alerts.
- **Dynamic System Tray Icon & Live Tooltip:** Real-time hover stats (`Alex Rivera · Gemini 82%/64% · Claude 94%/88%`) and color-coded status dot.
- **Always-on-Top Mini Floating HUD:** Compact draggable desktop overlay (`304×160`) with dual-pool circular rings and instant `Next Ready` rotation.
- **Combined Capacity, Burn Rate & Reset Timeline:** Dedicated **Analytics & Resets** view with combined pool totals, hourly burn rate (`%/h`), depletion ETA, SVG sparklines, and sorted reset timeline.
- **Smart Rotation Queue (`Next Ready`):** One-click circular rotation skipping active, low-quota, and expired accounts (`balanced`, `gemini`, `claude`).
- **1-Click In-Place Re-authentication:** Refresh expired accounts with Google `login_hint` without duplicating cards.
- **Scheduled Encrypted Auto-Backup (`.agysw`):** Automated 12h / Daily / Weekly ChaCha20-Poly1305 backups to OneDrive/Google Drive/local folders with DPAPI-protected passphrases and retention pruning.

## 📦 Downloads & SHA-256 Checksums

| File | Description | SHA-256 |
| :--- | :--- | :--- |
| `Antigravity Switcher_2.2.0_x64-setup.exe` | Windows x64 NSIS Installer (Recommended) | `e126d965bc388b3066de9a3bf80a818b403793ae008d616eb7f75a3b2d88d188` |
| `antigravity-switcher.exe` | Portable Windows x64 Desktop App | `f05dc5f419c950c2cbe0a8e84449ce421c7eaa13eff59ba94bed1c6e98fd486d` |
| `antigravity-web.exe` | Standalone Local Web Dashboard (`:3215`) | `21980457928ca68b1df4b215fd41d86fee19fa5fd3682fca2e57de077a09818d` |
| `agysw.exe` | Windows x64 CLI (`agysw --help`) | `cc79e9e667d31cdc571e682f1ecc1585edcbc18b66d16bca16c758bf80c8e7ac` |

## ✅ Verification
- Frontend TypeScript (`tsc --noEmit`) & Vite multi-entry bundle (`index`, `tray`, `hud`): **Pass**
- JS Core & i18n Parity Tests: **4 / 4 passing**
- Rust Unit & Integration Tests: **21 / 21 passing (0 warnings)**
