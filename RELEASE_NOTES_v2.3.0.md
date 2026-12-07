# Antigravity Switcher v2.3.0

Focused overhaul of the **5-Hour Window Warm-Up** engine for both **Gemini** and **Claude & GPT** pools plus an interactive Dashboard Warm-Up Center (`Warmup All` / `Warmup Specific`).

## ✨ What's New in v2.3.0

- **Fixed Warm-Up for Both Gemini & Claude/GPT Models:**
  - Uses Antigravity's native SSE endpoint (`v1internal:streamGenerateContent?alt=sse` + `request.sessionId`), closing right after the first accepted SSE chunk.
  - Thinking-safe payload construction: omits conflicting `maxOutputTokens: 1` and `temperature: 0.0` for thinking models (`Gemini 4 Neon/Carbon`, `Claude Opus/Sonnet 5.5`).
  - Filters out `isInternal: true` and non-chat models (`tab_*`, `image`, `embed`, `tts`) from model selection.
  - Automatically resolves each account's real `cloudaicompanionProject` via `loadCodeAssist` before warming up.
- **Dashboard Warm-Up Center (`Warmup All` / `Warmup Specific`):**
  - Open from the Dashboard top bar, Active Account spotlight, or directly via the Flame icon on any account card.
  - Choose **Warmup All** or **Warmup Specific** (checkbox list with `Idle 100%` filter), select **Both / Gemini / Claude & GPT**, and optionally toggle **Force Ping**.
  - View transparent per-account, per-pool results (`✓ Warmed` with exact model ID & new reset countdown, `Skipped`, or exact concise Google API error).
- **CLI Enhancement:** `agysw warmup --pool both|gemini|claude [--all | <query>] [--force]`.

## 📦 Downloads & SHA-256 Checksums

| File | Description | SHA-256 |
| :--- | :--- | :--- |
| `Antigravity Switcher_2.3.0_x64-setup.exe` | Windows x64 NSIS Installer (Recommended) | `43ff246afcc13c8610d884f862171450a7e0e8826a25b9574c6f9d8aa1f2b4ea` |
| `antigravity-switcher.exe` | Portable Windows x64 Desktop App | `4257f663e2760e40f24734ff2a7c2615207d5f5b0f642dd4e838f1bf56fecad2` |
| `antigravity-web.exe` | Standalone Local Web Dashboard (`:3215`) | `823e0196bbbdde46e0b6bb1d5b60631bcc13c17ae4907e4f0c2abf634cdb5e22` |
| `agysw.exe` | Windows x64 CLI (`agysw --help`) | `769a01fea16798725e8d2e3643cf735409d40d15107ab03bd09588cd1fa8ca75` |

## ✅ Verification
- Frontend TypeScript & Vite bundle (`index`, `tray`, `hud`): **Pass**
- JS Core & EN/AR Translation Parity Tests: **4 / 4 passing**
- Rust Unit & Integration Tests: **21 / 21 passing (0 warnings)**
