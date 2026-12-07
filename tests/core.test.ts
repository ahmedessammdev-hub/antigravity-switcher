import assert from "node:assert/strict";
import test from "node:test";
import {
  collectAllTags,
  computeAggregateQuota,
  filterAndSortAccounts,
  findBestAvailableAccount,
  formatResetCountdown,
  maskEmail,
} from "../src/lib/format.ts";
import { TRANSLATIONS } from "../src/lib/i18n.ts";
import type { AccountSummary } from "../src/types/index.ts";

function makeAccount(overrides: Partial<AccountSummary>): AccountSummary {
  return {
    id: "id-1",
    name: "Account",
    email: "dev@example.com",
    display_name: "Dev",
    avatar_url: null,
    auth_mode: "google_o_auth",
    plan_label: "Pro",
    tags: [],
    notes: "",
    color: "#4f46e5",
    pinned: false,
    order: 0,
    is_active: false,
    is_previous: false,
    has_refresh_token: true,
    token_expiry: null,
    api_key_hint: null,
    gcp_project_id: null,
    quota: null,
    health_status: "healthy",
    created_at: "2026-01-01T00:00:00Z",
    last_used_at: null,
    last_synced_at: null,
    switch_count: 0,
    ...overrides,
  };
}

test("maskEmail redacts local part safely", () => {
  assert.equal(maskEmail("ahmed.essam@gmail.com"), "a***m@gmail.com");
  assert.equal(maskEmail("ab@gmail.com"), "a***@gmail.com");
  assert.equal(maskEmail(null), "—");
});

test("filterAndSortAccounts supports pinned priority, quota_desc sort, and tag/query filters", () => {
  const accounts = [
    makeAccount({
      id: "1",
      name: "Low",
      order: 0,
      tags: ["home"],
      quota: {
        fetched_at: "2026-12-07T00:00:00Z",
        subscription_tier: "Free",
        project_id: null,
        five_hour_remaining_percent: 20,
        five_hour_reset_at: null,
        weekly_remaining_percent: 50,
        weekly_reset_at: null,
        claude_gpt_5h_remaining_percent: 100,
        claude_gpt_5h_reset_at: null,
        claude_gpt_weekly_remaining_percent: 100,
        claude_gpt_weekly_reset_at: null,
        effective_remaining_percent: 20,
        buckets: [],
        models: [],
        is_forbidden: false,
        needs_reauth: false,
        error: null,
      },
    }),
    makeAccount({
      id: "2",
      name: "Work Ultra",
      order: 1,
      pinned: true,
      tags: ["work"],
      quota: {
        fetched_at: "2026-12-07T00:00:00Z",
        subscription_tier: "Google AI Ultra",
        project_id: null,
        five_hour_remaining_percent: 90,
        five_hour_reset_at: null,
        weekly_remaining_percent: 80,
        weekly_reset_at: null,
        claude_gpt_5h_remaining_percent: 100,
        claude_gpt_5h_reset_at: null,
        claude_gpt_weekly_remaining_percent: 100,
        claude_gpt_weekly_reset_at: null,
        effective_remaining_percent: 80,
        buckets: [],
        models: [],
        is_forbidden: false,
        needs_reauth: false,
        error: null,
      },
    }),
    makeAccount({
      id: "3",
      name: "Fresh Pro",
      order: 2,
      tags: ["work"],
      quota: {
        fetched_at: "2026-12-07T00:00:00Z",
        subscription_tier: "Google AI Pro",
        project_id: null,
        five_hour_remaining_percent: 100,
        five_hour_reset_at: null,
        weekly_remaining_percent: 95,
        weekly_reset_at: null,
        claude_gpt_5h_remaining_percent: 100,
        claude_gpt_5h_reset_at: null,
        claude_gpt_weekly_remaining_percent: 100,
        claude_gpt_weekly_reset_at: null,
        effective_remaining_percent: 95,
        buckets: [],
        models: [],
        is_forbidden: false,
        needs_reauth: false,
        error: null,
      },
    }),
  ];

  const byManual = filterAndSortAccounts(accounts, "", null, false, "manual");
  assert.deepEqual(
    byManual.map((a) => a.id),
    ["2", "1", "3"],
  );

  const byQuota = filterAndSortAccounts(accounts, "", null, false, "quota_desc");
  assert.deepEqual(
    byQuota.map((a) => a.id),
    ["2", "3", "1"],
  );

  const best = findBestAvailableAccount(accounts);
  assert.equal(best?.id, "3");

  const agg = computeAggregateQuota(accounts);
  assert.equal(agg.avg5h, 70);
  assert.equal(agg.avgWeekly, 75);

  assert.deepEqual(collectAllTags(accounts), ["home", "work"]);
});

test("formatResetCountdown supports English and Arabic", () => {
  const future = new Date(Date.now() + 2 * 3600 * 1000 + 15 * 60 * 1000).toISOString();
  assert.ok(formatResetCountdown(future, "en")?.includes("h"));
  assert.ok(formatResetCountdown(future, "ar")?.includes("س"));
});

test("English and Arabic translation tables have identical keys", () => {
  const enKeys = Object.keys(TRANSLATIONS.en).sort();
  const arKeys = Object.keys(TRANSLATIONS.ar).sort();
  assert.deepEqual(enKeys, arKeys);
});
