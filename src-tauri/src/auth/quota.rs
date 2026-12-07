//! Real-time Antigravity quota & usage fetcher (Gemini 5h/Weekly + Claude & GPT 5h/Weekly,
//! subscription tier, and per-model quota breakdown) via Google Cloud Code endpoints.

use std::collections::HashMap;

use chrono::Utc;
use serde::Deserialize;
use serde_json::json;

use crate::types::{AccountQuota, ModelQuotaInfo, QuotaBucket};

const USER_AGENTS: [&str; 3] = [
    "antigravity/hub/2.38.0 windows/amd64",
    "antigravity/4.3.0 windows/amd64",
    "antigravity",
];

const LOAD_CODE_ASSIST_ENDPOINTS: [&str; 3] = [
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:loadCodeAssist",
    "https://daily-cloudcode-pa.googleapis.com/v1internal:loadCodeAssist",
    "https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist",
];

const QUOTA_SUMMARY_ENDPOINTS: [&str; 3] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary",
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:retrieveUserQuotaSummary",
    "https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary",
];

const FETCH_MODELS_ENDPOINTS: [&str; 3] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal:fetchAvailableModels",
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:fetchAvailableModels",
    "https://cloudcode-pa.googleapis.com/v1internal:fetchAvailableModels",
];

const STREAM_GENERATE_ENDPOINTS: [&str; 3] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal:streamGenerateContent?alt=sse",
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:streamGenerateContent?alt=sse",
    "https://cloudcode-pa.googleapis.com/v1internal:streamGenerateContent?alt=sse",
];

const GENERATE_CONTENT_ENDPOINTS: [&str; 3] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal:generateContent",
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:generateContent",
    "https://cloudcode-pa.googleapis.com/v1internal:generateContent",
];

#[derive(Debug, Deserialize)]
struct TierInfo {
    id: Option<String>,
    name: Option<String>,
    #[serde(rename = "isDefault")]
    is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct LoadProjectResponse {
    #[serde(rename = "cloudaicompanionProject", default)]
    project_raw: Option<serde_json::Value>,
    #[serde(rename = "currentTier")]
    current_tier: Option<TierInfo>,
    #[serde(rename = "paidTier")]
    paid_tier: Option<TierInfo>,
    #[serde(rename = "allowedTiers")]
    allowed_tiers: Option<Vec<TierInfo>>,
    #[serde(rename = "ineligibleTiers")]
    ineligible_tiers: Option<Vec<serde_json::Value>>,
}

impl LoadProjectResponse {
    fn extracted_project_id(&self) -> Option<String> {
        let raw = self.project_raw.as_ref()?;
        if let Some(s) = raw.as_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        if let Some(id) = raw.get("id").and_then(|v| v.as_str()) {
            let trimmed = id.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        None
    }
}

#[derive(Debug, Deserialize)]
struct QuotaSummaryResponse {
    #[serde(default)]
    groups: Vec<QuotaSummaryGroup>,
}

#[derive(Debug, Deserialize)]
struct QuotaSummaryGroup {
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(default)]
    buckets: Vec<QuotaSummaryBucket>,
}

#[derive(Debug, Deserialize)]
struct QuotaSummaryBucket {
    #[serde(rename = "bucketId")]
    bucket_id: Option<String>,
    window: Option<String>,
    #[serde(rename = "remainingFraction")]
    remaining_fraction: Option<f64>,
    #[serde(rename = "resetTime")]
    reset_time: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    #[serde(default)]
    models: HashMap<String, RawModelInfo>,
    #[serde(rename = "deprecatedModelIds", default)]
    deprecated_model_ids: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct RawModelInfo {
    #[serde(rename = "quotaInfo")]
    quota_info: Option<RawQuotaInfo>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "supportsThinking")]
    supports_thinking: Option<bool>,
    recommended: Option<bool>,
    #[serde(rename = "isInternal")]
    is_internal: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct RawQuotaInfo {
    #[serde(rename = "remainingFraction")]
    remaining_fraction: Option<f64>,
    #[serde(rename = "resetTime")]
    reset_time: Option<String>,
}

fn tier_label(t: &TierInfo) -> Option<String> {
    t.name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| t.id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .map(str::to_string)
}

fn extract_subscription_tier(data: &LoadProjectResponse) -> Option<String> {
    if let Some(paid) = data.paid_tier.as_ref().and_then(tier_label) {
        return Some(paid);
    }
    let default_allowed = data
        .allowed_tiers
        .as_ref()
        .and_then(|tiers| tiers.iter().find(|t| t.is_default.unwrap_or(false)))
        .and_then(tier_label);
    let is_ineligible = data
        .ineligible_tiers
        .as_ref()
        .is_some_and(|list| !list.is_empty());

    if !is_ineligible {
        data.current_tier
            .as_ref()
            .and_then(tier_label)
            .or(default_allowed)
    } else {
        default_allowed
            .or_else(|| data.current_tier.as_ref().and_then(tier_label))
            .map(|label| format!("{label} (Restricted)"))
    }
}

/// Canonical pool matching Antigravity's `retrieveUserQuotaSummary` groups & bucket IDs.
fn classify_pool(bucket_id: &str, group_name: &str) -> &'static str {
    let id = bucket_id.trim().to_ascii_lowercase();
    match id.as_str() {
        "gemini-5h" | "gemini-weekly" => return "gemini",
        "3p-5h" | "3p-weekly" => return "claude_gpt",
        "gemini-argon-wtu-weekly" => return "argon",
        "gemini-carbon-wtu-weekly" | "gemini-carbon-5h" => return "carbon",
        _ => {}
    }
    if id.starts_with("gemini-argon-") {
        return "argon";
    }
    if id.starts_with("gemini-carbon-") {
        return "carbon";
    }
    if id.starts_with("3p-") {
        return "claude_gpt";
    }
    if id.starts_with("gemini-") {
        return "gemini";
    }
    let g = group_name.trim().to_ascii_lowercase();
    if g.contains("claude") || g.contains("gpt") || g.contains("3p") {
        "claude_gpt"
    } else if g.contains("argon") {
        "argon"
    } else if g.contains("carbon") {
        "carbon"
    } else if g.contains("gemini") {
        "gemini"
    } else {
        "other"
    }
}

fn classify_window(window: Option<&str>, bucket_id: Option<&str>, display_name: Option<&str>) -> String {
    let combined = format!(
        "{} {} {}",
        window.unwrap_or_default(),
        bucket_id.unwrap_or_default(),
        display_name.unwrap_or_default()
    )
    .to_ascii_lowercase();

    if combined.contains("week") || combined.contains("7d") || combined.contains("wtu") {
        "weekly".to_string()
    } else if combined.contains("5h")
        || combined.contains("5_h")
        || combined.contains("five")
        || combined.contains("short")
        || combined.contains("hour")
    {
        "5h".to_string()
    } else {
        "other".to_string()
    }
}

fn fraction_to_percent(frac: f64) -> f64 {
    let clamped = frac.clamp(0.0, 1.0);
    (clamped * 1000.0).round() / 10.0
}

fn parse_summary_groups(groups: Vec<QuotaSummaryGroup>) -> Vec<QuotaBucket> {
    let mut out = Vec::new();
    for group in groups {
        let group_name = group.display_name.unwrap_or_default();
        for bucket in group.buckets {
            // Protobuf JSON omits 0.0 float values when exhausted (remainingFraction is None while resetTime exists).
            let frac = match (bucket.remaining_fraction, bucket.reset_time.as_deref()) {
                (Some(f), _) if f.is_finite() => f,
                (None, Some(rt)) if !rt.trim().is_empty() => 0.0,
                _ => continue,
            };
            let bucket_id = bucket
                .bucket_id
                .clone()
                .unwrap_or_else(|| format!("bucket-{}", out.len() + 1));
            let pool = classify_pool(&bucket_id, &group_name).to_string();
            let win = classify_window(
                bucket.window.as_deref(),
                bucket.bucket_id.as_deref(),
                bucket.display_name.as_deref(),
            );
            let label = bucket
                .display_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if group_name.is_empty() {
                        bucket_id.clone()
                    } else {
                        format!("{group_name} ({win})")
                    }
                });

            out.push(QuotaBucket {
                bucket_id,
                pool,
                display_name: label,
                window: win,
                remaining_percent: fraction_to_percent(frac),
                reset_time: bucket.reset_time.filter(|s| !s.trim().is_empty()),
            });
        }
    }
    out
}

struct WindowRollups {
    gemini_5h: Option<f64>,
    gemini_5h_reset: Option<String>,
    gemini_weekly: Option<f64>,
    gemini_weekly_reset: Option<String>,
    claude_gpt_5h: Option<f64>,
    claude_gpt_5h_reset: Option<String>,
    claude_gpt_weekly: Option<f64>,
    claude_gpt_weekly_reset: Option<String>,
    effective: Option<f64>,
}

fn pick_min_bucket(
    buckets: &[QuotaBucket],
    pool: &str,
    window: &str,
) -> (Option<f64>, Option<String>) {
    let mut best: Option<(f64, Option<String>)> = None;
    for b in buckets.iter().filter(|b| b.pool == pool && b.window == window) {
        match &best {
            Some((cur, _)) if *cur <= b.remaining_percent => {}
            _ => best = Some((b.remaining_percent, b.reset_time.clone())),
        }
    }
    match best {
        Some((p, r)) => (Some(p), r),
        None => (None, None),
    }
}

fn compute_window_rollups(buckets: &[QuotaBucket], models: &[ModelQuotaInfo]) -> WindowRollups {
    let (mut g5, mut g5_r) = pick_min_bucket(buckets, "gemini", "5h");
    let (mut gw, mut gw_r) = pick_min_bucket(buckets, "gemini", "weekly");
    let (mut c5, mut c5_r) = pick_min_bucket(buckets, "claude_gpt", "5h");
    let (cw, cw_r) = pick_min_bucket(buckets, "claude_gpt", "weekly");

    // Fallback to model-level quotaInfo if summary didn't return 5h buckets
    if g5.is_none() {
        let mut best: Option<(f64, Option<String>)> = None;
        for m in models.iter().filter(|m| {
            let l = m.model_id.to_ascii_lowercase();
            l.contains("gemini") && !l.contains("argon") && !l.contains("carbon")
        }) {
            match &best {
                Some((cur, _)) if *cur <= m.remaining_percent => {}
                _ => best = Some((m.remaining_percent, m.reset_time.clone())),
            }
        }
        if let Some((p, r)) = best {
            g5 = Some(p);
            g5_r = r;
        }
    }

    if c5.is_none() {
        let mut best: Option<(f64, Option<String>)> = None;
        for m in models.iter().filter(|m| {
            let l = m.model_id.to_ascii_lowercase();
            l.contains("claude") || l.contains("gpt")
        }) {
            match &best {
                Some((cur, _)) if *cur <= m.remaining_percent => {}
                _ => best = Some((m.remaining_percent, m.reset_time.clone())),
            }
        }
        if let Some((p, r)) = best {
            c5 = Some(p);
            c5_r = r;
        }
    }

    // If only non-shared Gemini pools (argon/carbon) exist, fallback for weekly display
    if gw.is_none() {
        let (a_w, a_r) = pick_min_bucket(buckets, "carbon", "weekly");
        if a_w.is_some() {
            gw = a_w;
            gw_r = a_r;
        }
    }

    let primary_5h = g5.or(c5);
    let primary_wk = gw.or(cw);
    let effective = match (primary_5h, primary_wk) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    WindowRollups {
        gemini_5h: g5,
        gemini_5h_reset: g5_r,
        gemini_weekly: gw,
        gemini_weekly_reset: gw_r,
        claude_gpt_5h: c5,
        claude_gpt_5h_reset: c5_r,
        claude_gpt_weekly: cw,
        claude_gpt_weekly_reset: cw_r,
        effective,
    }
}

fn build_http_client() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(18))
        .build()
        .ok()
}

async fn fetch_project_and_tier(
    client: &reqwest::Client,
    access_token: &str,
) -> (Option<String>, Option<String>) {
    let bodies = [
        json!({ "metadata": { "ideType": "ANTIGRAVITY", "platform": "WINDOWS", "pluginType": "GEMINI" } }),
        json!({ "metadata": { "ideType": "ANTIGRAVITY" } }),
    ];
    for ep in LOAD_CODE_ASSIST_ENDPOINTS {
        for ua in USER_AGENTS {
            for body in &bodies {
                let Ok(resp) = client
                    .post(ep)
                    .bearer_auth(access_token)
                    .header(reqwest::header::USER_AGENT, ua)
                    .json(body)
                    .send()
                    .await
                else {
                    continue;
                };
                if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
                    return (None, None);
                }
                if !resp.status().is_success() {
                    continue;
                }
                if let Ok(parsed) = resp.json::<LoadProjectResponse>().await {
                    let project_id = parsed.extracted_project_id();
                    let tier = extract_subscription_tier(&parsed);
                    if project_id.is_some() || tier.is_some() {
                        return (project_id, tier);
                    }
                }
            }
        }
    }
    (None, None)
}

async fn fetch_quota_summary(
    client: &reqwest::Client,
    access_token: &str,
    project_id: Option<&str>,
) -> (Vec<QuotaBucket>, Option<String>) {
    let mut payloads = Vec::new();
    if let Some(pid) = project_id.map(str::trim).filter(|s| !s.is_empty()) {
        payloads.push(json!({ "project": pid }));
    }
    if project_id.map(str::trim) != Some("aicode-consumers") {
        payloads.push(json!({ "project": "aicode-consumers" }));
    }
    payloads.push(json!({}));

    let mut best_buckets: Vec<QuotaBucket> = Vec::new();
    let mut last_err: Option<String> = None;

    for ep in QUOTA_SUMMARY_ENDPOINTS {
        for ua in USER_AGENTS {
            for payload in &payloads {
                let resp = match client
                    .post(ep)
                    .bearer_auth(access_token)
                    .header(reqwest::header::USER_AGENT, ua)
                    .json(payload)
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        last_err = Some(e.to_string());
                        continue;
                    }
                };
                let status = resp.status();
                if status == reqwest::StatusCode::UNAUTHORIZED {
                    return (
                        best_buckets,
                        Some("Unauthorized (401) — token expired or revoked.".into()),
                    );
                }
                if !status.is_success() {
                    last_err = Some(format!("Quota summary HTTP {status}"));
                    continue;
                }
                let parsed = match resp.json::<QuotaSummaryResponse>().await {
                    Ok(p) => p,
                    Err(e) => {
                        last_err = Some(format!("Failed to parse quota summary: {e}"));
                        continue;
                    }
                };
                let buckets = parse_summary_groups(parsed.groups);
                if buckets.is_empty() {
                    continue;
                }
                let has_gemini = buckets.iter().any(|b| b.pool == "gemini");
                let has_claude = buckets.iter().any(|b| b.pool == "claude_gpt");
                if has_gemini && has_claude {
                    return (buckets, None);
                }
                if buckets.len() > best_buckets.len()
                    || (has_gemini && !best_buckets.iter().any(|b| b.pool == "gemini"))
                {
                    best_buckets = buckets;
                }
            }
        }
        if best_buckets.iter().any(|b| b.pool == "gemini") {
            return (best_buckets, None);
        }
    }

    (best_buckets, last_err)
}

async fn fetch_models(
    client: &reqwest::Client,
    access_token: &str,
    project_id: Option<&str>,
) -> Result<Vec<ModelQuotaInfo>, (bool, String)> {
    let mut payloads = Vec::new();
    if let Some(pid) = project_id.map(str::trim).filter(|s| !s.is_empty()) {
        payloads.push(json!({ "project": pid }));
    }
    payloads.push(json!({}));

    let mut last_err = String::from("Unable to reach Antigravity quota API.");
    let mut saw_forbidden = false;

    for ep in FETCH_MODELS_ENDPOINTS {
        for ua in USER_AGENTS {
            for payload in &payloads {
                let resp = match client
                    .post(ep)
                    .bearer_auth(access_token)
                    .header(reqwest::header::USER_AGENT, ua)
                    .json(payload)
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        last_err = e.to_string();
                        continue;
                    }
                };

                let status = resp.status();
                if status == reqwest::StatusCode::FORBIDDEN {
                    saw_forbidden = true;
                    last_err = "Access forbidden (403) for this account.".to_string();
                    continue;
                }
                if status == reqwest::StatusCode::UNAUTHORIZED {
                    return Err((false, "Unauthorized (401) — token expired or revoked.".into()));
                }
                if !status.is_success() {
                    last_err = format!("HTTP {status}");
                    continue;
                }

                let parsed = match resp.json::<ModelsResponse>().await {
                    Ok(p) => p,
                    Err(e) => {
                        last_err = format!("Failed to parse models response: {e}");
                        continue;
                    }
                };

                let mut list = Vec::new();
                for (model_id, info) in parsed.models {
                    if parsed.deprecated_model_ids.contains_key(&model_id) {
                        continue;
                    }
                    if info.is_internal.unwrap_or(false) || is_non_chat_model_id(&model_id) {
                        continue;
                    }
                    let Some(qi) = info.quota_info else {
                        continue;
                    };
                    let frac = match (qi.remaining_fraction, qi.reset_time.as_deref()) {
                        (Some(f), _) if f.is_finite() => f,
                        (None, Some(rt)) if !rt.trim().is_empty() => 0.0,
                        _ => continue,
                    };
                    let display = info
                        .display_name
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| model_id.clone());
                    list.push(ModelQuotaInfo {
                        model_id,
                        display_name: display,
                        remaining_percent: fraction_to_percent(frac),
                        reset_time: qi.reset_time.filter(|s| !s.trim().is_empty()),
                        supports_thinking: info.supports_thinking.unwrap_or(false),
                        recommended: info.recommended.unwrap_or(false),
                    });
                }

                list.sort_by(|a, b| {
                    b.recommended
                        .cmp(&a.recommended)
                        .then(
                            a.display_name
                                .to_ascii_lowercase()
                                .cmp(&b.display_name.to_ascii_lowercase()),
                        )
                });
                return Ok(list);
            }
        }
    }

    Err((saw_forbidden, last_err))
}

/// Returns true if the requested pool ("gemini" or "claude") is idle at ~100% with
/// no active 5-hour countdown timer ticking yet, meaning a 1-token warmup ping will
/// pre-start the 5-hour sliding window while keeping quota at ~100%.
pub fn pool_needs_5h_warmup(
    quota: &AccountQuota,
    pool: &str,
    now: chrono::DateTime<Utc>,
) -> bool {
    if quota.needs_reauth || quota.is_forbidden {
        return false;
    }
    let (pct_opt, reset_opt) = match pool {
        "claude" | "claude_gpt" => (
            quota.claude_gpt_5h_remaining_percent,
            quota.claude_gpt_5h_reset_at.as_deref(),
        ),
        _ => (
            quota.five_hour_remaining_percent,
            quota.five_hour_reset_at.as_deref(),
        ),
    };
    let Some(pct) = pct_opt else {
        return false;
    };
    if pct < 99.0 {
        return false;
    }
    match reset_opt.map(str::trim).filter(|s| !s.is_empty()) {
        None => true,
        Some(ts) => chrono::DateTime::parse_from_rfc3339(ts)
            .map(|dt| dt.with_timezone(&Utc) <= now)
            .unwrap_or(true),
    }
}

fn is_non_chat_model_id(model_id: &str) -> bool {
    let l = model_id.trim().to_ascii_lowercase();
    l.starts_with("tab_")
        || l.starts_with("chat_")
        || l.contains("embed")
        || l.contains("imagen")
        || l.contains("image-gen")
        || l.contains("image_gen")
        || l.contains("-image")
        || l.contains("tts")
        || l.contains("whisper")
        || l.contains("lyria")
        || l.contains("veo")
        || l.contains("audio-only")
}

/// Ensures we have a real `cloudaicompanionProject` ID from `loadCodeAssist` before calling
/// inference endpoints (`streamGenerateContent` / `generateContent`).
pub async fn ensure_project_id(
    access_token: &str,
    cached_project_id: Option<&str>,
) -> Option<String> {
    if let Some(pid) = cached_project_id
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "aicode-consumers")
    {
        return Some(pid.to_string());
    }
    let client = build_http_client()?;
    let (fetched, _) = fetch_project_and_tier(&client, access_token).await;
    fetched.filter(|s| !s.trim().is_empty())
}

/// Picks the best chat-capable model candidates `(model_id, supports_thinking)` for the target pool.
/// Filters out internal/non-chat models, prioritizes recommended chat models, and prefers lighter tiers first.
pub fn select_warmup_models(models: &[ModelQuotaInfo], pool: &str) -> Vec<(String, bool)> {
    let mut matched: Vec<&ModelQuotaInfo> = models
        .iter()
        .filter(|m| !is_non_chat_model_id(&m.model_id))
        .filter(|m| {
            let id = m.model_id.to_ascii_lowercase();
            let name = m.display_name.to_ascii_lowercase();
            match pool {
                "claude" | "claude_gpt" => {
                    id.contains("claude")
                        || name.contains("claude")
                        || id.contains("gpt")
                        || name.contains("gpt")
                }
                _ => id.contains("gemini") || name.contains("gemini"),
            }
        })
        .collect();

    // Prefer recommended chat models and lighter/faster tiers first
    let rank = |m: &ModelQuotaInfo| -> (u8, u8) {
        let s = format!(
            "{} {}",
            m.model_id.to_ascii_lowercase(),
            m.display_name.to_ascii_lowercase()
        );
        let rec_rank = if m.recommended { 0 } else { 1 };
        let tier_rank = if s.contains("flash")
            || s.contains("hydrogen")
            || s.contains("-mini")
            || s.contains(" mini")
            || s.contains("haiku")
        {
            0
        } else if s.contains("sonnet") || s.contains("carbon") || s.contains("medium") {
            1
        } else {
            2
        };
        (tier_rank, rec_rank)
    };
    matched.sort_by_key(|m| rank(m));

    let mut out: Vec<(String, bool)> = matched
        .into_iter()
        .take(5)
        .map(|m| (m.model_id.clone(), m.supports_thinking))
        .collect();

    if out.is_empty() {
        if pool == "claude" || pool == "claude_gpt" {
            out.push(("claude-sonnet-4-5-thinking".to_string(), true));
            out.push(("claude-sonnet-4-5".to_string(), false));
        } else {
            out.push(("gemini-3-flash".to_string(), false));
            out.push(("gemini-2.5-flash".to_string(), false));
        }
    }
    out
}

/// Builds a Cloud Code Antigravity inference payload that is safe for BOTH thinking
/// models (omits conflicting `maxOutputTokens: 1` & `temperature: 0.0`) and non-thinking models.
pub fn build_warmup_payload(
    project: &str,
    model: &str,
    supports_thinking: bool,
) -> serde_json::Value {
    let mut inner_req = json!({
        "sessionId": format!("-{}", uuid::Uuid::new_v4()),
        "contents": [
            {
                "role": "user",
                "parts": [{ "text": "Reply with OK." }]
            }
        ]
    });

    if !supports_thinking {
        inner_req["generationConfig"] = json!({
            "maxOutputTokens": 16
        });
    }

    json!({
        "project": project,
        "requestId": format!("agent-{}", uuid::Uuid::new_v4()),
        "model": model,
        "userAgent": "antigravity",
        "requestType": "agent",
        "request": inner_req
    })
}

fn extract_concise_api_error(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(msg) = val
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
        {
            return msg.chars().take(180).collect();
        }
        if let Some(arr) = val.as_array() {
            if let Some(msg) = arr
                .first()
                .and_then(|item| item.get("error"))
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
            {
                return msg.chars().take(180).collect();
            }
        }
    }
    trimmed.replace(['\r', '\n'], " ").chars().take(180).collect()
}

/// Sends a minimal streaming SSE (`v1internal:streamGenerateContent?alt=sse`, fallback `generateContent`)
/// ping to initialize an account's 5-hour quota countdown window and closes after the first SSE chunk.
pub async fn send_warmup_ping(
    access_token: &str,
    project_id: Option<&str>,
    model_candidates: &[(String, bool)],
) -> Result<String, String> {
    let client = build_http_client().ok_or_else(|| "Failed to initialize HTTP client.".to_string())?;
    let project = project_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("aicode-consumers");
    let mut last_err = String::from("Warmup request failed.");

    for (model, supports_thinking) in model_candidates {
        let payload = build_warmup_payload(project, model, *supports_thinking);

        // 1. Primary: SSE streaming endpoint (required by Antigravity Claude/GPT & Gemini 4 models)
        for ep in STREAM_GENERATE_ENDPOINTS {
            for ua in [USER_AGENTS[0], USER_AGENTS[1]] {
                let mut resp = match client
                    .post(ep)
                    .bearer_auth(access_token)
                    .header(reqwest::header::USER_AGENT, ua)
                    .header(reqwest::header::ACCEPT, "text/event-stream")
                    .json(&payload)
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        last_err = format!("{model}: {e}");
                        continue;
                    }
                };

                let status = resp.status();
                if status == reqwest::StatusCode::UNAUTHORIZED {
                    return Err("Unauthorized (401) — token expired or revoked.".to_string());
                }
                if status.is_success() {
                    // Read only the first SSE chunk to verify stream accepted (no embedded error) then abort stream
                    match resp.chunk().await {
                        Ok(Some(bytes)) => {
                            let snippet = String::from_utf8_lossy(&bytes);
                            if snippet.contains("\"error\"") && !snippet.contains("\"candidates\"") {
                                let reason = extract_concise_api_error(&snippet);
                                last_err = format!("SSE error on {model}: {reason}");
                                continue;
                            }
                            return Ok(model.clone());
                        }
                        Ok(None) => return Ok(model.clone()),
                        Err(e) => {
                            last_err = format!("Stream error on {model}: {e}");
                            continue;
                        }
                    }
                }
                let body = resp.text().await.unwrap_or_default();
                let reason = extract_concise_api_error(&body);
                last_err = if reason.is_empty() {
                    format!("HTTP {status} on {model}")
                } else {
                    format!("HTTP {status} on {model}: {reason}")
                };
            }
        }

        // 2. Fallback: Non-streaming generateContent
        for ep in GENERATE_CONTENT_ENDPOINTS {
            let resp = match client
                .post(ep)
                .bearer_auth(access_token)
                .header(reqwest::header::USER_AGENT, USER_AGENTS[0])
                .json(&payload)
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    last_err = format!("{model}: {e}");
                    continue;
                }
            };
            let status = resp.status();
            if status == reqwest::StatusCode::UNAUTHORIZED {
                return Err("Unauthorized (401) — token expired or revoked.".to_string());
            }
            if status.is_success() {
                return Ok(model.clone());
            }
            let body = resp.text().await.unwrap_or_default();
            let reason = extract_concise_api_error(&body);
            last_err = if reason.is_empty() {
                format!("HTTP {status} on {model}")
            } else {
                format!("HTTP {status} on {model}: {reason}")
            };
        }
    }

    Err(last_err)
}

pub async fn fetch_account_quota(
    access_token: &str,
    cached_project_id: Option<&str>,
) -> AccountQuota {
    let now = Utc::now();
    let Some(client) = build_http_client() else {
        return AccountQuota {
            fetched_at: now,
            subscription_tier: None,
            project_id: cached_project_id.map(str::to_string),
            five_hour_remaining_percent: None,
            five_hour_reset_at: None,
            weekly_remaining_percent: None,
            weekly_reset_at: None,
            claude_gpt_5h_remaining_percent: None,
            claude_gpt_5h_reset_at: None,
            claude_gpt_weekly_remaining_percent: None,
            claude_gpt_weekly_reset_at: None,
            effective_remaining_percent: None,
            buckets: Vec::new(),
            models: Vec::new(),
            is_forbidden: false,
            needs_reauth: false,
            error: Some("Failed to initialize HTTP client.".into()),
        };
    };

    let (fetched_project, tier) = fetch_project_and_tier(&client, access_token).await;
    let project_id = fetched_project.or_else(|| cached_project_id.map(str::to_string));

    let ((summary_buckets, summary_err), models_res) = tokio::join!(
        fetch_quota_summary(&client, access_token, project_id.as_deref()),
        fetch_models(&client, access_token, project_id.as_deref())
    );

    match models_res {
        Ok(models) => {
            let r = compute_window_rollups(&summary_buckets, &models);
            let error_opt = if r.effective.is_none() && models.is_empty() {
                summary_err.or_else(|| {
                    Some("No quota buckets returned for this account.".to_string())
                })
            } else {
                None
            };
            AccountQuota {
                fetched_at: now,
                subscription_tier: tier,
                project_id,
                five_hour_remaining_percent: r.gemini_5h,
                five_hour_reset_at: r.gemini_5h_reset,
                weekly_remaining_percent: r.gemini_weekly,
                weekly_reset_at: r.gemini_weekly_reset,
                claude_gpt_5h_remaining_percent: r.claude_gpt_5h,
                claude_gpt_5h_reset_at: r.claude_gpt_5h_reset,
                claude_gpt_weekly_remaining_percent: r.claude_gpt_weekly,
                claude_gpt_weekly_reset_at: r.claude_gpt_weekly_reset,
                effective_remaining_percent: r.effective,
                buckets: summary_buckets,
                models,
                is_forbidden: false,
                needs_reauth: false,
                error: error_opt,
            }
        }
        Err((is_forbidden, err_msg)) => {
            let r = compute_window_rollups(&summary_buckets, &[]);
            let needs_reauth = err_msg.contains("401")
                || err_msg.contains("Unauthorized")
                || summary_err
                    .as_deref()
                    .is_some_and(|e| e.contains("401") || e.contains("Unauthorized"));
            let error_opt = if r.effective.is_some() {
                None
            } else {
                Some(summary_err.unwrap_or(err_msg))
            };
            AccountQuota {
                fetched_at: now,
                subscription_tier: tier,
                project_id,
                five_hour_remaining_percent: r.gemini_5h,
                five_hour_reset_at: r.gemini_5h_reset,
                weekly_remaining_percent: r.gemini_weekly,
                weekly_reset_at: r.gemini_weekly_reset,
                claude_gpt_5h_remaining_percent: r.claude_gpt_5h,
                claude_gpt_5h_reset_at: r.claude_gpt_5h_reset,
                claude_gpt_weekly_remaining_percent: r.claude_gpt_weekly,
                claude_gpt_weekly_reset_at: r.claude_gpt_weekly_reset,
                effective_remaining_percent: r.effective,
                buckets: summary_buckets,
                models: Vec::new(),
                is_forbidden: is_forbidden && r.effective.is_none(),
                needs_reauth,
                error: error_opt,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscription_tier_prioritizes_paid_tier_and_flags_restricted() {
        let ultra: LoadProjectResponse = serde_json::from_value(json!({
            "paidTier": { "id": "g1-ultra", "name": "Google AI Ultra" },
            "currentTier": { "id": "free", "name": "Free" }
        }))
        .unwrap();
        assert_eq!(
            extract_subscription_tier(&ultra).as_deref(),
            Some("Google AI Ultra")
        );

        let restricted: LoadProjectResponse = serde_json::from_value(json!({
            "cloudaicompanionProject": { "id": "proj-obj-123" },
            "allowedTiers": [{ "id": "standard", "name": "Antigravity", "isDefault": true }],
            "ineligibleTiers": [{ "reason": "region" }]
        }))
        .unwrap();
        assert_eq!(restricted.extracted_project_id().as_deref(), Some("proj-obj-123"));
        assert_eq!(
            extract_subscription_tier(&restricted).as_deref(),
            Some("Antigravity (Restricted)")
        );
    }

    #[test]
    fn parses_gemini_and_claude_gpt_pools_and_omitted_zero_fraction() {
        let groups: Vec<QuotaSummaryGroup> = serde_json::from_value(json!([
            {
                "displayName": "Gemini Models",
                "buckets": [
                    {
                        "bucketId": "gemini-5h",
                        "window": "5h",
                        "remainingFraction": 0.82,
                        "resetTime": "2026-12-07T06:52:00Z"
                    },
                    {
                        "bucketId": "gemini-weekly",
                        "window": "weekly",
                        "remainingFraction": 0.58,
                        "resetTime": "2026-12-13T09:00:00Z"
                    }
                ]
            },
            {
                "displayName": "Claude and GPT models",
                "buckets": [
                    {
                        "bucketId": "3p-5h",
                        "window": "5h",
                        "remainingFraction": 1.0,
                        "resetTime": ""
                    },
                    {
                        "bucketId": "3p-weekly",
                        "window": "weekly",
                        "resetTime": "2026-12-13T09:00:00Z"
                    }
                ]
            }
        ]))
        .unwrap();

        let buckets = parse_summary_groups(groups);
        let r = compute_window_rollups(&buckets, &[]);
        assert_eq!(r.gemini_5h, Some(82.0));
        assert_eq!(r.gemini_weekly, Some(58.0));
        assert_eq!(r.claude_gpt_5h, Some(100.0));
        // Omitted remainingFraction with resetTime means 0% remaining
        assert_eq!(r.claude_gpt_weekly, Some(0.0));
        assert_eq!(r.effective, Some(58.0));
    }

    #[test]
    fn warmup_detects_idle_100_percent_pools_and_selects_lightest_models() {
        let now = Utc::now();
        let q = AccountQuota {
            fetched_at: now,
            subscription_tier: Some("Google AI Pro".into()),
            project_id: Some("p1".into()),
            five_hour_remaining_percent: Some(82.0),
            five_hour_reset_at: Some((now + chrono::Duration::hours(4)).to_rfc3339()),
            weekly_remaining_percent: Some(58.0),
            weekly_reset_at: Some((now + chrono::Duration::days(6)).to_rfc3339()),
            claude_gpt_5h_remaining_percent: Some(100.0),
            claude_gpt_5h_reset_at: None,
            claude_gpt_weekly_remaining_percent: Some(100.0),
            claude_gpt_weekly_reset_at: None,
            effective_remaining_percent: Some(58.0),
            buckets: Vec::new(),
            models: vec![
                ModelQuotaInfo {
                    model_id: "gemini-4-neon".into(),
                    display_name: "Gemini 4 Neon".into(),
                    remaining_percent: 82.0,
                    reset_time: None,
                    supports_thinking: true,
                    recommended: true,
                },
                ModelQuotaInfo {
                    model_id: "gemini-4-hydrogen".into(),
                    display_name: "Gemini 4 Hydrogen".into(),
                    remaining_percent: 82.0,
                    reset_time: None,
                    supports_thinking: false,
                    recommended: false,
                },
                ModelQuotaInfo {
                    model_id: "claude-opus-5-5".into(),
                    display_name: "Claude Opus 5.5".into(),
                    remaining_percent: 100.0,
                    reset_time: None,
                    supports_thinking: true,
                    recommended: false,
                },
                ModelQuotaInfo {
                    model_id: "claude-sonnet-5-5".into(),
                    display_name: "Claude Sonnet 5.5".into(),
                    remaining_percent: 100.0,
                    reset_time: None,
                    supports_thinking: true,
                    recommended: true,
                },
            ],
            is_forbidden: false,
            needs_reauth: false,
            error: None,
        };

        assert!(!pool_needs_5h_warmup(&q, "gemini", now));
        assert!(pool_needs_5h_warmup(&q, "claude", now));

        let g_models = select_warmup_models(&q.models, "gemini");
        assert_eq!(g_models[0].0, "gemini-4-hydrogen");
        assert!(!g_models[0].1);
        let c_models = select_warmup_models(&q.models, "claude");
        assert_eq!(c_models[0].0, "claude-sonnet-5-5");
        assert!(c_models[0].1);

        // Non-chat internal models are filtered out
        assert!(is_non_chat_model_id("tab_flash_lite_preview"));
        assert!(is_non_chat_model_id("gemini-2.5-flash-image"));
        assert!(!is_non_chat_model_id("gemini-4-hydrogen"));

        // Thinking-safe payload omits conflicting temperature/maxOutputTokens:1
        let thinking_payload = build_warmup_payload("proj-1", "claude-sonnet-5-5", true);
        assert!(thinking_payload["request"].get("generationConfig").is_none());
        assert!(thinking_payload["request"]["sessionId"].as_str().is_some());

        let non_thinking_payload = build_warmup_payload("proj-1", "gemini-4-hydrogen", false);
        assert_eq!(
            non_thinking_payload["request"]["generationConfig"]["maxOutputTokens"],
            16
        );
    }
}
