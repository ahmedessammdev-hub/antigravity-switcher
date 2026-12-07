import type { AccountSummary, LanguageMode, SortMode } from "../types";

export function maskEmail(email: string | null | undefined): string {
  if (!email) return "—";
  const parts = email.split("@");
  if (parts.length !== 2) return "••••••";
  const [local, domain] = parts;
  if (local.length <= 2) {
    return `${local[0] ?? "*"}***@${domain}`;
  }
  return `${local[0]}***${local[local.length - 1]}@${domain}`;
}

export function getInitials(name: string, email?: string | null): string {
  const source = name.trim() || email?.trim() || "AG";
  const words = source.split(/[\s@._-]+/).filter(Boolean);
  if (words.length >= 2) {
    return (words[0][0] + words[1][0]).toUpperCase();
  }
  return source.slice(0, 2).toUpperCase();
}

export function formatRelativeTime(
  iso: string | null | undefined,
  lang: LanguageMode = "en",
): string {
  if (!iso) return lang === "ar" ? "لم يُستخدم" : "Never";
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return lang === "ar" ? "لم يُستخدم" : "Never";
  const diffSec = Math.floor((Date.now() - ms) / 1000);
  if (diffSec < 15) return lang === "ar" ? "الآن" : "Just now";
  if (diffSec < 60) return lang === "ar" ? `منذ ${diffSec}ث` : `${diffSec}s ago`;
  if (diffSec < 3600) {
    const m = Math.floor(diffSec / 60);
    return lang === "ar" ? `منذ ${m}د` : `${m}m ago`;
  }
  if (diffSec < 86400) {
    const h = Math.floor(diffSec / 3600);
    return lang === "ar" ? `منذ ${h}س` : `${h}h ago`;
  }
  const d = Math.floor(diffSec / 86400);
  return lang === "ar" ? `منذ ${d}ي` : `${d}d ago`;
}

export function formatResetCountdown(
  iso: string | null | undefined,
  lang: LanguageMode = "en",
): string | null {
  if (!iso) return null;
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return null;
  const diffSec = Math.floor((ms - Date.now()) / 1000);
  if (diffSec <= 0) {
    return lang === "ar" ? "الآن" : "now";
  }
  if (diffSec < 3600) {
    const m = Math.max(1, Math.floor(diffSec / 60));
    return lang === "ar" ? `خلال ${m}د` : `in ${m}m`;
  }
  if (diffSec < 86400) {
    const h = Math.floor(diffSec / 3600);
    const m = Math.floor((diffSec % 3600) / 60);
    return lang === "ar" ? `خلال ${h}س ${m}د` : `in ${h}h ${m}m`;
  }
  const d = Math.floor(diffSec / 86400);
  const h = Math.floor((diffSec % 86400) / 3600);
  return lang === "ar" ? `خلال ${d}ي ${h}س` : `in ${d}d ${h}h`;
}

export function quotaTone(percent: number | null | undefined): {
  bar: string;
  text: string;
  badge: string;
} {
  if (percent === null || percent === undefined) {
    return {
      bar: "bg-zinc-300 dark:bg-zinc-700",
      text: "text-zinc-500 dark:text-zinc-400",
      badge: "bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400",
    };
  }
  if (percent <= 15) {
    return {
      bar: "bg-rose-500",
      text: "text-rose-600 dark:text-rose-400",
      badge: "bg-rose-50 text-rose-700 dark:bg-rose-950/60 dark:text-rose-300",
    };
  }
  if (percent <= 40) {
    return {
      bar: "bg-amber-500",
      text: "text-amber-600 dark:text-amber-400",
      badge: "bg-amber-50 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300",
    };
  }
  return {
    bar: "bg-emerald-500",
    text: "text-emerald-600 dark:text-emerald-400",
    badge: "bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300",
  };
}

export function findBestAvailableAccount(accounts: AccountSummary[]): AccountSummary | null {
  const candidates = accounts.filter(
    (a) =>
      a.auth_mode === "google_o_auth" &&
      a.quota &&
      !a.quota.is_forbidden &&
      !a.quota.needs_reauth &&
      a.quota.effective_remaining_percent !== null,
  );
  if (candidates.length === 0) return null;
  return candidates.reduce((best, cur) => {
    const bVal = best.quota?.effective_remaining_percent ?? -1;
    const cVal = cur.quota?.effective_remaining_percent ?? -1;
    return cVal > bVal ? cur : best;
  });
}

export function computeAggregateQuota(accounts: AccountSummary[]): {
  avg5h: number | null;
  avgWeekly: number | null;
  nearestResetIso: string | null;
} {
  const h5Values: number[] = [];
  const wkValues: number[] = [];
  const resetTimestamps: number[] = [];
  const now = Date.now();

  for (const acc of accounts) {
    const q = acc.quota;
    if (!q || q.is_forbidden || q.needs_reauth) continue;
    if (q.five_hour_remaining_percent !== null) h5Values.push(q.five_hour_remaining_percent);
    if (q.weekly_remaining_percent !== null) wkValues.push(q.weekly_remaining_percent);
    for (const iso of [
      q.five_hour_reset_at,
      q.weekly_reset_at,
      q.claude_gpt_5h_reset_at,
      q.claude_gpt_weekly_reset_at,
    ]) {
      if (iso) {
        const ms = Date.parse(iso);
        if (!Number.isNaN(ms) && ms > now) resetTimestamps.push(ms);
      }
    }
  }

  const avg = (arr: number[]) =>
    arr.length ? Math.round((arr.reduce((a, b) => a + b, 0) / arr.length) * 10) / 10 : null;

  resetTimestamps.sort((a, b) => a - b);
  return {
    avg5h: avg(h5Values),
    avgWeekly: avg(wkValues),
    nearestResetIso: resetTimestamps.length ? new Date(resetTimestamps[0]).toISOString() : null,
  };
}

export function filterAndSortAccounts(
  accounts: AccountSummary[],
  query: string,
  selectedTag: string | null,
  pinnedOnly: boolean,
  sortMode: SortMode = "manual",
): AccountSummary[] {
  const q = query.trim().toLowerCase();
  const filtered = accounts.filter((acc) => {
    if (pinnedOnly && !acc.pinned) return false;
    if (selectedTag && !acc.tags.includes(selectedTag)) return false;
    if (!q) return true;
    return (
      acc.name.toLowerCase().includes(q) ||
      (acc.email?.toLowerCase().includes(q) ?? false) ||
      (acc.display_name?.toLowerCase().includes(q) ?? false) ||
      (acc.plan_label?.toLowerCase().includes(q) ?? false) ||
      acc.tags.some((tag) => tag.toLowerCase().includes(q)) ||
      acc.notes.toLowerCase().includes(q)
    );
  });

  return filtered.sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
    if (sortMode === "quota_desc") {
      const aq = a.quota?.effective_remaining_percent ?? -1;
      const bq = b.quota?.effective_remaining_percent ?? -1;
      if (aq !== bq) return bq - aq;
    } else if (sortMode === "last_used") {
      const at = a.last_used_at ? Date.parse(a.last_used_at) : 0;
      const bt = b.last_used_at ? Date.parse(b.last_used_at) : 0;
      if (at !== bt) return bt - at;
    }
    return a.order - b.order;
  });
}

export function collectAllTags(accounts: AccountSummary[]): string[] {
  const set = new Set<string>();
  for (const acc of accounts) {
    for (const tag of acc.tags) {
      if (tag.trim()) set.add(tag.trim());
    }
  }
  return Array.from(set).sort((a, b) => a.localeCompare(b));
}
