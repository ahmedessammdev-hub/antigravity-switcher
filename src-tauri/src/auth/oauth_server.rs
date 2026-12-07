use std::sync::{Mutex, OnceLock};

use anyhow::{bail, Context, Result};
use chrono::Utc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Duration, timeout};
use url::Url;

use crate::auth::{oauth, quota};
use crate::auth::switcher::pick_palette_color;
use crate::types::{parse_jwt_claims, AuthData, AuthMode, OAuthLoginInfo, StoredAccount};

#[derive(Debug, Clone, Default)]
pub struct PendingAccountMeta {
    pub name: Option<String>,
    pub plan_label: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
    pub color: Option<String>,
    pub reauth_account_id: Option<String>,
    pub login_hint: Option<String>,
}

pub struct CompletedOAuth {
    pub account: StoredAccount,
    pub reauth_account_id: Option<String>,
}

struct PendingOAuthFlow {
    auth_url: String,
    redirect_uri: String,
    state: String,
    code_verifier: String,
    meta: PendingAccountMeta,
    cancel_tx: watch::Sender<bool>,
    manual_tx: mpsc::Sender<Result<String, String>>,
    result_rx: Option<oneshot::Receiver<Result<String, String>>>,
}

static PENDING_FLOW: OnceLock<Mutex<Option<PendingOAuthFlow>>> = OnceLock::new();

fn flow_slot() -> &'static Mutex<Option<PendingOAuthFlow>> {
    PENDING_FLOW.get_or_init(|| Mutex::new(None))
}

fn success_html() -> &'static str {
    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
<!doctype html><html><head><meta charset='utf-8'><title>Antigravity Switcher</title></head>\
<body style='font-family:Segoe UI,sans-serif;background:#0f172a;color:#f8fafc;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0'>\
<div style='background:#1e293b;border:1px solid #334155;border-radius:16px;padding:32px;max-width:440px;text-align:center'>\
<h2 style='color:#34d399;margin-top:0'>Sign-in Successful / تم تسجيل الدخول بنجاح</h2>\
<p style='color:#cbd5e1;font-size:14px'>Your Google account has been captured by Antigravity Switcher. You can close this tab now.</p>\
<p style='color:#94a3b8;font-size:13px'>تم حفظ الحساب بنجاح في Antigravity Switcher. يمكنك إغلاق هذه الصفحة الآن.</p>\
<script>setTimeout(function(){window.close();},1800);</script></div></body></html>"
}

fn error_html(reason: &str) -> String {
    let safe_reason = reason
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
<!doctype html><html><head><meta charset='utf-8'><title>Antigravity Switcher</title></head>\
<body style='font-family:Segoe UI,sans-serif;background:#0f172a;color:#f8fafc;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0'>\
<div style='background:#1e293b;border:1px solid #7f1d1d;border-radius:16px;padding:32px;max-width:440px;text-align:center'>\
<h2 style='color:#f87171;margin-top:0'>Sign-in Failed / فشل تسجيل الدخول</h2>\
<p style='color:#cbd5e1;font-size:14px'>{safe_reason}</p>\
</div></body></html>"
    )
}

pub fn extract_callback_code(url_str: &str, expected_state: &str) -> Option<Result<String, String>> {
    let url = Url::parse(url_str).ok()?;
    if url.path() != "/oauth-callback" {
        return None;
    }
    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;
    let mut error_desc: Option<String> = None;

    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            "error_description" => error_desc = Some(v.into_owned()),
            _ => {}
        }
    }

    if let Some(err) = error {
        let msg = error_desc
            .filter(|d| !d.trim().is_empty())
            .unwrap_or(err);
        return Some(Err(format!("Google OAuth returned error: {msg}")));
    }

    let Some(got_state) = state else {
        return Some(Err("Missing OAuth state parameter in callback.".into()));
    };
    if got_state != expected_state {
        return Some(Err("OAuth state mismatch. Please restart sign-in.".into()));
    }

    match code.filter(|c| !c.trim().is_empty()) {
        Some(c) => Some(Ok(c)),
        None => Some(Err("Missing authorization code in callback.".into())),
    }
}

async fn handle_http_connection(
    mut stream: TcpStream,
    expected_state: &str,
) -> Option<Result<String, String>> {
    let header_bytes = timeout(Duration::from_secs(3), async {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            let n = stream.read(&mut chunk).await.ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.len() > 16384 {
                return None;
            }
            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                return Some(buf);
            }
        }
    })
    .await
    .ok()
    .flatten()?;

    let req = std::str::from_utf8(&header_bytes).ok()?;
    let mut first_line = req.lines().next()?.split_whitespace();
    let method = first_line.next()?;
    let target = first_line.next()?;
    if method != "GET" {
        return None;
    }

    if !target.starts_with("/oauth-callback") {
        let _ = stream
            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .await;
        return None;
    }

    let full_url = format!("http://localhost{target}");
    let outcome = extract_callback_code(&full_url, expected_state)?;
    let response = match &outcome {
        Ok(_) => success_html().to_string(),
        Err(msg) => error_html(msg),
    };
    let _ = timeout(Duration::from_secs(2), stream.write_all(response.as_bytes())).await;
    let _ = stream.shutdown().await;
    Some(outcome)
}

pub async fn start_oauth_flow(
    meta: PendingAccountMeta,
    open_browser: bool,
) -> Result<OAuthLoginInfo> {
    cancel_oauth_flow();

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .context("Failed to bind local OAuth callback port")?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://localhost:{port}/oauth-callback");

    let (state, code_verifier, code_challenge) = oauth::generate_pkce_and_state();
    let auth_url = oauth::build_auth_url(
        &redirect_uri,
        &state,
        &code_challenge,
        meta.login_hint.as_deref(),
    )?;

    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    let (manual_tx, mut manual_rx) = mpsc::channel::<Result<String, String>>(4);
    let (result_tx, result_rx) = oneshot::channel::<Result<String, String>>();

    let expected_state = state.clone();
    tokio::spawn(async move {
        let deadline = tokio::time::sleep(Duration::from_secs(300));
        tokio::pin!(deadline);

        loop {
            tokio::select! {
                _ = &mut deadline => {
                    let _ = result_tx.send(Err("OAuth sign-in timed out after 5 minutes.".into()));
                    break;
                }
                changed = cancel_rx.changed() => {
                    if changed.is_ok() && *cancel_rx.borrow() {
                        let _ = result_tx.send(Err("OAuth sign-in was cancelled.".into()));
                        break;
                    }
                }
                manual = manual_rx.recv() => {
                    if let Some(outcome) = manual {
                        let _ = result_tx.send(outcome);
                        break;
                    }
                }
                accepted = listener.accept() => {
                    match accepted {
                        Ok((stream, _addr)) => {
                            if let Some(outcome) = handle_http_connection(stream, &expected_state).await {
                                let _ = result_tx.send(outcome);
                                break;
                            }
                        }
                        Err(err) => {
                            let _ = result_tx.send(Err(format!("Callback listener error: {err}")));
                            break;
                        }
                    }
                }
            }
        }
    });

    if open_browser {
        let _ = open::that(&auth_url);
    }

    let info = OAuthLoginInfo {
        auth_url: auth_url.clone(),
        callback_port: port,
        redirect_uri: redirect_uri.clone(),
    };

    let flow = PendingOAuthFlow {
        auth_url,
        redirect_uri,
        state,
        code_verifier,
        meta,
        cancel_tx,
        manual_tx,
        result_rx: Some(result_rx),
    };

    *flow_slot().lock().unwrap() = Some(flow);
    Ok(info)
}

pub fn submit_manual_callback_url(callback_url: &str) -> Result<()> {
    let trimmed = callback_url.trim();
    if trimmed.is_empty() {
        bail!("Paste the full callback URL from your browser address bar.");
    }
    let (expected_state, tx) = {
        let guard = flow_slot().lock().unwrap();
        let flow = guard
            .as_ref()
            .context("No OAuth sign-in flow is currently active.")?;
        (flow.state.clone(), flow.manual_tx.clone())
    };
    let outcome = extract_callback_code(trimmed, &expected_state)
        .context("URL does not look like an /oauth-callback redirect URL.")?;
    tx.try_send(outcome)
        .map_err(|_| anyhow::anyhow!("Failed to deliver callback code to active login flow."))?;
    Ok(())
}

pub fn cancel_oauth_flow() {
    let old = flow_slot().lock().unwrap().take();
    if let Some(flow) = old {
        let _ = flow.cancel_tx.send(true);
    }
}

pub fn current_auth_url() -> Option<String> {
    flow_slot()
        .lock()
        .unwrap()
        .as_ref()
        .map(|f| f.auth_url.clone())
}

pub async fn complete_oauth_flow(account_index_hint: usize) -> Result<CompletedOAuth> {
    let (rx, redirect_uri, code_verifier, meta) = {
        let mut guard = flow_slot().lock().unwrap();
        let flow = guard
            .as_mut()
            .context("No pending OAuth sign-in flow. Start sign-in first.")?;
        let rx = flow
            .result_rx
            .take()
            .context("OAuth completion is already being awaited.")?;
        (
            rx,
            flow.redirect_uri.clone(),
            flow.code_verifier.clone(),
            flow.meta.clone(),
        )
    };

    let code_res = rx.await.context("OAuth callback channel closed")?;
    // Clear flow slot once callback completes
    let _ = flow_slot().lock().unwrap().take();

    let code = code_res.map_err(|msg| anyhow::anyhow!(msg))?;
    let token_res = oauth::exchange_code(&code, &redirect_uri, &code_verifier).await?;

    let refresh_token = token_res.refresh_token.unwrap_or_default();
    if refresh_token.trim().is_empty() {
        bail!("Google did not return a refresh_token. Revoke previous app access or re-try sign-in with consent prompt.");
    }

    let claims = token_res
        .id_token
        .as_deref()
        .map(parse_jwt_claims)
        .unwrap_or_default();
    let userinfo = oauth::fetch_userinfo(&token_res.access_token).await.ok();
    let initial_quota = quota::fetch_account_quota(&token_res.access_token, None).await;
    let detected_tier = initial_quota.subscription_tier.clone();

    let email = userinfo
        .as_ref()
        .and_then(|u| u.email.clone())
        .or(claims.email);
    let display_name = userinfo
        .as_ref()
        .and_then(|u| u.best_name())
        .or(claims.name);
    let avatar_url = userinfo
        .as_ref()
        .and_then(|u| u.picture.clone())
        .or(claims.picture);

    let name = meta
        .name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| display_name.clone())
        .or_else(|| email.clone())
        .unwrap_or_else(|| format!("Antigravity {}", account_index_hint + 1));

    let now = Utc::now();
    let reauth_account_id = meta.reauth_account_id.clone();
    let account = StoredAccount {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        email,
        display_name,
        avatar_url,
        auth_mode: AuthMode::GoogleOAuth,
        plan_label: meta
            .plan_label
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or(detected_tier)
            .or_else(|| Some("Google".to_string())),
        tags: meta.tags,
        notes: meta.notes,
        color: meta
            .color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_palette_color(account_index_hint)),
        pinned: false,
        order: account_index_hint as i64,
        auth_data: AuthData::GoogleOAuth {
            access_token: token_res.access_token,
            refresh_token,
            token_type: token_res.token_type,
            expiry: oauth::expiry_iso_from_expires_in(token_res.expires_in),
            id_token: token_res.id_token,
            auth_method: "consumer".to_string(),
        },
        cached_quota: Some(initial_quota),
        created_at: now,
        last_used_at: Some(now),
        last_synced_at: Some(now),
        switch_count: 0,
    };
    Ok(CompletedOAuth {
        account,
        reauth_account_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_callback_code_validates_state_and_errors() {
        assert!(extract_callback_code("http://localhost:1234/favicon.ico", "s1").is_none());

        let ok = extract_callback_code(
            "http://localhost:1234/oauth-callback?code=abc123&state=s1",
            "s1",
        )
        .unwrap();
        assert_eq!(ok.unwrap(), "abc123");

        let bad_state = extract_callback_code(
            "http://localhost:1234/oauth-callback?code=abc123&state=wrong",
            "s1",
        )
        .unwrap();
        assert!(bad_state.is_err());

        let oauth_err = extract_callback_code(
            "http://localhost:1234/oauth-callback?error=access_denied&state=s1",
            "s1",
        )
        .unwrap();
        assert!(oauth_err.is_err());
    }
}
