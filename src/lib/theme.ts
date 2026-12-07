import type { ThemeMode } from "../types";

const THEME_STORAGE_KEY = "antigravity-switcher-theme";
let currentMode: ThemeMode = "system";
let listenerAttached = false;

function resolveAndApply(): void {
  if (typeof document === "undefined") return;
  const prefersDark =
    typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-color-scheme: dark)").matches;
  const isDark = currentMode === "dark" || (currentMode === "system" && prefersDark);
  document.documentElement.classList.toggle("dark", isDark);
}

export function readStoredTheme(): ThemeMode {
  if (typeof localStorage === "undefined") return "system";
  const raw = localStorage.getItem(THEME_STORAGE_KEY);
  if (raw === "light" || raw === "dark" || raw === "system") return raw;
  return "system";
}

export function applyTheme(mode: ThemeMode): void {
  currentMode = mode;
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(THEME_STORAGE_KEY, mode);
  }
  resolveAndApply();

  if (!listenerAttached && typeof window !== "undefined" && window.matchMedia) {
    listenerAttached = true;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", () => {
      if (currentMode === "system") {
        resolveAndApply();
      }
    });
  }
}
