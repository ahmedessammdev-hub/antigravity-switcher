use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::types::AuthData;

const DEFAULT_CLIENT_ID: &str = match option_env!("ANTIGRAVITY_OAUTH_CLIENT_ID") {
    Some(v) => v,
    None => "",
};
const DEFAULT_CLIENT_SECRET: &str = match option_env!("ANTIGRAVITY_OAUTH_CLIENT_SECRET") {
    Some(v) => v,
    None => "",
};
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v2/userinfo";
const REFRESH_SKEW_SECS: i64 = 600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    #[serde(default = "default_expires_in")]
    pub expires_in: i64,
    #[serde(default = "default_bearer")]
    pub token_type: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub id_token: Option<String>,
}

fn default_expires_in() -> i64 {
    3600
}

fn default_bearer() -> String {
    "Bearer".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoogleUserInfo {
    pub email: Option<String>,
    pub name: Option<String>,
    pub given_name: Option<String>,
    pub family_name: Option<String>,
    pub picture: Option<String>,
}

impl GoogleUserInfo {
    pub fn best_name(&self) -> Option<String> {
        if let Some(ref name) = self.name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        match (&self.given_name, &self.family_name) {
            (Some(g), Some(f)) => Some(format!("{} {}", g.trim(), f.trim()).trim().to_string()),
            (Some(g), None) => Some(g.trim().to_string()),
            (None, Some(f)) => Some(f.trim().to_string()),
            (None, None) => None,
        }
        .filter(|s| !s.is_empty())
    }
}

fn oauth_client_credentials() -> Result<(String, String)> {
    let id = std::env::var("ANTIGRAVITY_OAUTH_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_CLIENT_ID.trim().to_string());
    let secret = std::env::var("ANTIGRAVITY_OAUTH_CLIENT_SECRET")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_CLIENT_SECRET.trim().to_string());
    if id.is_empty() || secret.is_empty() {
        bail!(
            "Google OAuth client credentials are not configured. Set ANTIGRAVITY_OAUTH_CLIENT_ID and ANTIGRAVITY_OAUTH_CLIENT_SECRET, or install an official signed release build."
        );
    }
    Ok((id, secret))
}

pub fn generate_pkce_and_state() -> (String, String, String) {
    let mut state_bytes = [0u8; 16];
    let mut verifier_bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut state_bytes);
    rand::rng().fill_bytes(&mut verifier_bytes);

    let state = URL_SAFE_NO_PAD.encode(state_bytes);
    let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let challenge_hash = Sha256::digest(code_verifier.as_bytes());
    let code_challenge = URL_SAFE_NO_PAD.encode(challenge_hash);

    (state, code_verifier, code_challenge)
}

pub fn build_auth_url_for_client(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
    login_hint: Option<&str>,
) -> Result<String> {
    let scopes = [
        "openid",
        "https://www.googleapis.com/auth/cloud-platform",
        "https://www.googleapis.com/auth/userinfo.email",
        "https://www.googleapis.com/auth/userinfo.profile",
        "https://www.googleapis.com/auth/cclog",
        "https://www.googleapis.com/auth/experimentsandconfigs",
    ]
    .join(" ");

    let mut params: Vec<(&str, &str)> = vec![
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", scopes.as_str()),
        ("access_type", "offline"),
        ("prompt", "consent"),
        ("include_granted_scopes", "true"),
        ("state", state),
        ("code_challenge", code_challenge),
        ("code_challenge_method", "S256"),
    ];
    if let Some(hint) = login_hint.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("login_hint", hint));
    }

    let url = Url::parse_with_params(AUTH_URL, &params)
        .context("Failed to construct Google OAuth URL")?;

    Ok(url.to_string())
}

pub fn build_auth_url(
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
    login_hint: Option<&str>,
) -> Result<String> {
    let (client_id, _) = oauth_client_credentials()?;
    build_auth_url_for_client(&client_id, redirect_uri, state, code_challenge, login_hint)
}

fn http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .context("Failed to build HTTP client")
}

pub async fn exchange_code(
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<TokenResponse> {
    let (client_id, client_secret) = oauth_client_credentials()?;
    let client = http_client()?;
    let resp = client
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await
        .context("Failed to contact Google OAuth token endpoint")?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("Google OAuth token exchange failed ({status}): {body}");
    }
    serde_json::from_str::<TokenResponse>(&body)
        .context("Failed to parse Google OAuth token response")
}

pub async fn refresh_access_token(refresh_token: &str) -> Result<TokenResponse> {
    let trimmed = refresh_token.trim();
    if trimmed.is_empty() {
        bail!("Account has no refresh token.");
    }
    let (client_id, client_secret) = oauth_client_credentials()?;
    let client = http_client()?;
    let resp = client
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("refresh_token", trimmed),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .context("Failed to contact Google OAuth refresh endpoint")?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("Token refresh failed ({status}): {body}");
    }
    serde_json::from_str::<TokenResponse>(&body)
        .context("Failed to parse Google OAuth refresh response")
}

pub async fn fetch_userinfo(access_token: &str) -> Result<GoogleUserInfo> {
    let client = http_client()?;
    let resp = client
        .get(USERINFO_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .context("Failed to contact Google userinfo endpoint")?;

    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("Google userinfo request failed ({status}): {body}");
    }
    serde_json::from_str::<GoogleUserInfo>(&body)
        .context("Failed to parse Google userinfo JSON")
}

pub fn expiry_iso_from_expires_in(expires_in: i64) -> String {
    let secs = expires_in.max(60);
    (Utc::now() + Duration::seconds(secs))
        .to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

pub fn is_expiry_due(expiry: &str) -> bool {
    let Ok(parsed) = DateTime::parse_from_rfc3339(expiry.trim()) else {
        return true;
    };
    parsed.with_timezone(&Utc) <= Utc::now() + Duration::seconds(REFRESH_SKEW_SECS)
}

pub async fn ensure_fresh_oauth_data(auth: &mut AuthData, force: bool) -> Result<bool> {
    let AuthData::GoogleOAuth {
        access_token,
        refresh_token,
        token_type,
        expiry,
        id_token,
        ..
    } = auth
    else {
        return Ok(false);
    };

    if !force && !is_expiry_due(expiry) {
        return Ok(false);
    }
    if refresh_token.trim().is_empty() {
        return Ok(false);
    }

    let refreshed = refresh_access_token(refresh_token).await?;
    *access_token = refreshed.access_token;
    if !refreshed.token_type.trim().is_empty() {
        *token_type = refreshed.token_type;
    }
    if let Some(new_rt) = refreshed.refresh_token {
        if !new_rt.trim().is_empty() {
            *refresh_token = new_rt;
        }
    }
    if let Some(new_id) = refreshed.id_token {
        if !new_id.trim().is_empty() {
            *id_token = Some(new_id);
        }
    }
    *expiry = expiry_iso_from_expires_in(refreshed.expires_in);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_and_auth_url_include_expected_params() {
        let (state, verifier, challenge) = generate_pkce_and_state();
        assert!(!state.is_empty());
        assert!(!verifier.is_empty());
        assert_ne!(verifier, challenge);

        let url_str = build_auth_url_for_client(
            "test-client-id.apps.googleusercontent.com",
            "http://localhost:54321/oauth-callback",
            &state,
            &challenge,
            Some("dev@example.com"),
        )
        .unwrap();
        let parsed = Url::parse(&url_str).unwrap();
        let pairs: std::collections::HashMap<_, _> = parsed.query_pairs().into_owned().collect();
        assert_eq!(
            pairs.get("client_id").map(String::as_str),
            Some("test-client-id.apps.googleusercontent.com")
        );
        assert_eq!(pairs.get("response_type").map(String::as_str), Some("code"));
        assert_eq!(pairs.get("access_type").map(String::as_str), Some("offline"));
        assert_eq!(pairs.get("prompt").map(String::as_str), Some("consent"));
        assert_eq!(pairs.get("code_challenge_method").map(String::as_str), Some("S256"));
        assert_eq!(pairs.get("state").map(String::as_str), Some(state.as_str()));
        assert_eq!(
            pairs.get("code_challenge").map(String::as_str),
            Some(challenge.as_str())
        );
        assert_eq!(
            pairs.get("login_hint").map(String::as_str),
            Some("dev@example.com")
        );
    }

    #[test]
    fn missing_credentials_returns_actionable_error() {
        let env_missing = std::env::var("ANTIGRAVITY_OAUTH_CLIENT_ID")
            .unwrap_or_default()
            .trim()
            .is_empty()
            || std::env::var("ANTIGRAVITY_OAUTH_CLIENT_SECRET")
                .unwrap_or_default()
                .trim()
                .is_empty();
        if env_missing && (DEFAULT_CLIENT_ID.trim().is_empty() || DEFAULT_CLIENT_SECRET.trim().is_empty()) {
            let err = oauth_client_credentials().unwrap_err();
            assert!(err.to_string().contains("ANTIGRAVITY_OAUTH_CLIENT_ID"));
        }
    }

    #[test]
    fn expiry_due_detects_past_and_future_timestamps() {
        let past = (Utc::now() - Duration::minutes(5)).to_rfc3339();
        let future = (Utc::now() + Duration::hours(2)).to_rfc3339();
        assert!(is_expiry_due(&past));
        assert!(!is_expiry_due(&future));
    }
}
