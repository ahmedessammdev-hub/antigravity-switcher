# Antigravity Switcher v2.4.0

This release introduces **Signed One-Click Auto-Updates via GitHub Releases** so every installed copy automatically detects new releases, notifies you natively on Windows, and installs updates in one click.

## ✨ What's New in v2.4.0

- **Signed GitHub Auto-Updater (`Ed25519` / Minisign):**
  - Background check at startup and every 6 hours against `releases/latest/download/latest.json` (zero GitHub API rate-limit issues).
  - Native Windows Toast notification + Sidebar badge + in-app Update Banner whenever a new version ships.
  - Dedicated **Update Modal** with Release Notes, live download progress bar (`MB` & `%`), **Update & Restart Now**, and **Skip This Version**.
  - Manual **Check for Updates Now** control and auto-check toggle in Settings.
- **Automated Signed Release Workflow:** Every `v*` tag pushed to GitHub automatically builds, signs (`TAURI_SIGNING_PRIVATE_KEY`), generates `latest.json` + `SHA256SUMS.txt`, and publishes the Release.
