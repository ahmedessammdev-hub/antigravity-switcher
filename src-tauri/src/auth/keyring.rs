use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};

use crate::auth::storage::{ensure_regular_or_missing, get_home_dir, write_atomic};
use crate::types::{OAuthPayload, OAuthTokenDetails};

pub const KEYRING_PREFIX: &str = "go-keyring-base64:";
pub const WINDOWS_CRED_TARGET: &str = "gemini:antigravity";
pub const WINDOWS_CRED_USER: &str = "antigravity";

pub trait CredentialBackend: Send + Sync {
    fn read_antigravity_oauth(&self) -> Result<Option<OAuthPayload>>;
    fn write_antigravity_oauth(&self, payload: &OAuthPayload) -> Result<()>;
    fn delete_antigravity_oauth(&self) -> Result<()>;

    fn cli_session_exists(&self) -> bool;
    fn read_cli_session(&self) -> Result<Option<OAuthPayload>>;
    fn write_cli_session(&self, payload: &OAuthPayload) -> Result<bool>;
    fn delete_cli_session(&self) -> Result<()>;

    fn update_cli_provider_setting(&self, provider: Option<&str>) -> Result<()>;
    fn update_adc_setting(&self, enabled: bool) -> Result<()>;
}

pub fn parse_oauth_payload_str(raw: &str) -> Result<OAuthPayload> {
    let trimmed = raw.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    let json_text = if let Some(b64) = trimmed.strip_prefix(KEYRING_PREFIX) {
        let decoded = STANDARD
            .decode(b64.trim())
            .context("Failed to decode go-keyring-base64 payload")?;
        String::from_utf8_lossy(&decoded)
            .trim_matches(|c: char| c.is_whitespace() || c == '\0')
            .to_string()
    } else {
        trimmed.to_string()
    };

    if let Ok(parsed) = serde_json::from_str::<OAuthPayload>(&json_text) {
        return Ok(parsed);
    }

    // Fallback for flat token objects ({ access_token, refresh_token, expiry, id_token })
    let val: serde_json::Value = serde_json::from_str(&json_text)
        .context("Failed to parse Antigravity OAuth JSON payload")?;
    let token_obj = val.get("token").unwrap_or(&val);
    let access_token = token_obj
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let refresh_token = token_obj
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .context("OAuth payload missing refresh_token")?
        .to_string();
    let token_type = token_obj
        .get("token_type")
        .and_then(|v| v.as_str())
        .unwrap_or("Bearer")
        .to_string();
    let expiry = token_obj
        .get("expiry")
        .and_then(|v| v.as_str())
        .unwrap_or("1970-01-01T00:00:00Z")
        .to_string();
    let id_token = val
        .get("id_token")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let auth_method = val
        .get("auth_method")
        .and_then(|v| v.as_str())
        .unwrap_or("consumer")
        .to_string();

    Ok(OAuthPayload {
        token: OAuthTokenDetails {
            access_token,
            token_type,
            refresh_token,
            expiry,
        },
        auth_method,
        id_token,
    })
}

pub fn serialize_oauth_payload_json(payload: &OAuthPayload) -> Result<String> {
    serde_json::to_string(payload).context("Failed to serialize Antigravity OAuth payload")
}

pub struct WindowsCredentialBackend {
    home_dir: PathBuf,
}

impl WindowsCredentialBackend {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            home_dir: get_home_dir()?,
        })
    }

    pub fn with_home(home_dir: PathBuf) -> Self {
        Self { home_dir }
    }

    fn cli_dir(&self) -> PathBuf {
        self.home_dir.join(".gemini").join("antigravity-cli")
    }

    fn cli_session_path(&self) -> PathBuf {
        self.cli_dir().join("antigravity-oauth-token")
    }

    fn cli_settings_path(&self) -> PathBuf {
        self.cli_dir().join("settings.json")
    }

    fn config_json_path(&self) -> PathBuf {
        self.home_dir.join(".gemini").join("config").join("config.json")
    }
}

impl CredentialBackend for WindowsCredentialBackend {
    fn read_antigravity_oauth(&self) -> Result<Option<OAuthPayload>> {
        #[cfg(target_os = "windows")]
        {
            match win_cred_read(WINDOWS_CRED_TARGET)? {
                Some(bytes) => {
                    let s = String::from_utf8_lossy(&bytes);
                    Ok(Some(parse_oauth_payload_str(&s)?))
                }
                None => Ok(None),
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.read_cli_session()
        }
    }

    fn write_antigravity_oauth(&self, payload: &OAuthPayload) -> Result<()> {
        let json = serialize_oauth_payload_json(payload)?;
        let gemini_dir = self.home_dir.join(".gemini");
        if gemini_dir.is_dir() {
            let standalone = gemini_dir.join("jetski-standalone-oauth-token");
            let _ = write_atomic(&standalone, json.as_bytes());
        }
        #[cfg(target_os = "windows")]
        {
            win_cred_write(WINDOWS_CRED_TARGET, WINDOWS_CRED_USER, json.as_bytes())?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Ok(())
        }
    }

    fn delete_antigravity_oauth(&self) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            win_cred_delete(WINDOWS_CRED_TARGET)?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Ok(())
        }
    }

    fn cli_session_exists(&self) -> bool {
        self.cli_dir().is_dir()
    }

    fn read_cli_session(&self) -> Result<Option<OAuthPayload>> {
        let path = self.cli_session_path();
        if !path.exists() {
            return Ok(None);
        }
        ensure_regular_or_missing(&path)?;
        let content = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        if content.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some(parse_oauth_payload_str(&content)?))
    }

    fn write_cli_session(&self, payload: &OAuthPayload) -> Result<bool> {
        if !self.cli_dir().is_dir() {
            return Ok(false);
        }
        let json = serialize_oauth_payload_json(payload)?;
        write_atomic(&self.cli_session_path(), json.as_bytes())?;
        Ok(true)
    }

    fn delete_cli_session(&self) -> Result<()> {
        let path = self.cli_session_path();
        if path.exists() {
            ensure_regular_or_missing(&path)?;
            fs::remove_file(&path)
                .with_context(|| format!("Failed to remove {}", path.display()))?;
        }
        Ok(())
    }

    fn update_cli_provider_setting(&self, provider: Option<&str>) -> Result<()> {
        let path = self.cli_settings_path();
        let mut root = read_json_object_or_empty(&path)?;
        match provider {
            Some(p) => {
                root.insert(
                    "modelProvider".to_string(),
                    serde_json::Value::String(p.to_string()),
                );
            }
            None => {
                root.remove("modelProvider");
            }
        }
        let serialized = serde_json::to_string_pretty(&serde_json::Value::Object(root))?;
        write_atomic(&path, serialized.as_bytes())
    }

    fn update_adc_setting(&self, enabled: bool) -> Result<()> {
        let path = self.config_json_path();
        let mut root = read_json_object_or_empty(&path)?;
        let mut user_settings = root
            .get("userSettings")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        if enabled {
            user_settings.insert("enableAdc".to_string(), serde_json::Value::Bool(true));
        } else {
            user_settings.remove("enableAdc");
        }
        root.insert(
            "userSettings".to_string(),
            serde_json::Value::Object(user_settings),
        );
        let serialized = serde_json::to_string_pretty(&serde_json::Value::Object(root))?;
        write_atomic(&path, serialized.as_bytes())
    }
}

fn read_json_object_or_empty(path: &Path) -> Result<serde_json::Map<String, serde_json::Value>> {
    if !path.exists() {
        return Ok(serde_json::Map::new());
    }
    ensure_regular_or_missing(path)?;
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    if content.trim().is_empty() {
        return Ok(serde_json::Map::new());
    }
    let val: serde_json::Value = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse JSON in {}", path.display()))?;
    match val {
        serde_json::Value::Object(map) => Ok(map),
        _ => bail!("Expected JSON object in {}", path.display()),
    }
}

#[cfg(target_os = "windows")]
mod win_cred {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use anyhow::{bail, Result};

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;
    const ERROR_NOT_FOUND: u32 = 1168;

    #[repr(C)]
    struct FILETIME {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    #[repr(C)]
    struct CREDENTIALW {
        flags: u32,
        cred_type: u32,
        target_name: *const u16,
        comment: *const u16,
        last_written: FILETIME,
        credential_blob_size: u32,
        credential_blob: *const u8,
        persist: u32,
        attribute_count: u32,
        attributes: *const c_void,
        target_alias: *const u16,
        user_name: *const u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredReadW(target_name: *const u16, type_: u32, flags: u32, credential: *mut *mut CREDENTIALW) -> i32;
        fn CredWriteW(credential: *const CREDENTIALW, flags: u32) -> i32;
        fn CredDeleteW(target_name: *const u16, type_: u32, flags: u32) -> i32;
        fn CredFree(buffer: *mut c_void);
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLastError() -> u32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn win_cred_read(target: &str) -> Result<Option<Vec<u8>>> {
        let target_wide = to_wide(target);
        let mut cred_ptr: *mut CREDENTIALW = ptr::null_mut();
        let ok = unsafe { CredReadW(target_wide.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_NOT_FOUND {
                return Ok(None);
            }
            bail!("CredReadW failed for '{target}' (Win32 error {err})");
        }
        if cred_ptr.is_null() {
            return Ok(None);
        }
        let bytes = unsafe {
            let cred = &*cred_ptr;
            if cred.credential_blob.is_null() || cred.credential_blob_size == 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(
                    cred.credential_blob,
                    cred.credential_blob_size as usize,
                )
                .to_vec()
            }
        };
        unsafe { CredFree(cred_ptr.cast()) };
        if bytes.is_empty() {
            Ok(None)
        } else {
            Ok(Some(bytes))
        }
    }

    pub fn win_cred_write(target: &str, user: &str, secret: &[u8]) -> Result<()> {
        let target_wide = to_wide(target);
        let user_wide = to_wide(user);
        let cred = CREDENTIALW {
            flags: 0,
            cred_type: CRED_TYPE_GENERIC,
            target_name: target_wide.as_ptr(),
            comment: ptr::null(),
            last_written: FILETIME {
                dw_low_date_time: 0,
                dw_high_date_time: 0,
            },
            credential_blob_size: secret.len() as u32,
            credential_blob: secret.as_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: ptr::null(),
            target_alias: ptr::null(),
            user_name: user_wide.as_ptr(),
        };
        let ok = unsafe {
            let _ = CredDeleteW(target_wide.as_ptr(), CRED_TYPE_GENERIC, 0);
            CredWriteW(&cred, 0)
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            bail!("CredWriteW failed for '{target}' (Win32 error {err})");
        }
        Ok(())
    }

    pub fn win_cred_delete(target: &str) -> Result<()> {
        let target_wide = to_wide(target);
        let ok = unsafe { CredDeleteW(target_wide.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_NOT_FOUND {
                bail!("CredDeleteW failed for '{target}' (Win32 error {err})");
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
use win_cred::{win_cred_delete, win_cred_read, win_cred_write};

/// In-memory CredentialBackend for completely isolated unit and integration tests.
#[derive(Default)]
pub struct MemoryCredentialBackend {
    pub app_oauth: Mutex<Option<OAuthPayload>>,
    pub cli_oauth: Mutex<Option<OAuthPayload>>,
    pub cli_initialized: Mutex<bool>,
    pub cli_provider: Mutex<Option<String>>,
    pub adc_enabled: Mutex<bool>,
}

impl CredentialBackend for MemoryCredentialBackend {
    fn read_antigravity_oauth(&self) -> Result<Option<OAuthPayload>> {
        Ok(self.app_oauth.lock().unwrap().clone())
    }

    fn write_antigravity_oauth(&self, payload: &OAuthPayload) -> Result<()> {
        *self.app_oauth.lock().unwrap() = Some(payload.clone());
        Ok(())
    }

    fn delete_antigravity_oauth(&self) -> Result<()> {
        *self.app_oauth.lock().unwrap() = None;
        Ok(())
    }

    fn cli_session_exists(&self) -> bool {
        *self.cli_initialized.lock().unwrap()
    }

    fn read_cli_session(&self) -> Result<Option<OAuthPayload>> {
        Ok(self.cli_oauth.lock().unwrap().clone())
    }

    fn write_cli_session(&self, payload: &OAuthPayload) -> Result<bool> {
        if !*self.cli_initialized.lock().unwrap() {
            return Ok(false);
        }
        *self.cli_oauth.lock().unwrap() = Some(payload.clone());
        Ok(true)
    }

    fn delete_cli_session(&self) -> Result<()> {
        *self.cli_oauth.lock().unwrap() = None;
        Ok(())
    }

    fn update_cli_provider_setting(&self, provider: Option<&str>) -> Result<()> {
        *self.cli_provider.lock().unwrap() = provider.map(str::to_string);
        Ok(())
    }

    fn update_adc_setting(&self, enabled: bool) -> Result<()> {
        *self.adc_enabled.lock().unwrap() = enabled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::OAuthTokenDetails;

    #[test]
    fn parses_plain_and_go_keyring_base64_payloads() {
        let payload = OAuthPayload {
            token: OAuthTokenDetails {
                access_token: "ya29.test".into(),
                token_type: "Bearer".into(),
                refresh_token: "1//test".into(),
                expiry: "2026-12-31T00:00:00Z".into(),
            },
            auth_method: "consumer".into(),
            id_token: None,
        };
        let json = serialize_oauth_payload_json(&payload).unwrap();
        let parsed_plain = parse_oauth_payload_str(&json).unwrap();
        assert_eq!(parsed_plain.token.access_token, "ya29.test");

        let prefixed = format!("{KEYRING_PREFIX}{}", STANDARD.encode(json.as_bytes()));
        let parsed_b64 = parse_oauth_payload_str(&prefixed).unwrap();
        assert_eq!(parsed_b64.token.refresh_token, "1//test");

        let flat_with_nul = "{\"access_token\":\"flat-a\",\"refresh_token\":\"flat-r\",\"id_token\":\"flat-id\"}\0\0";
        let parsed_flat = parse_oauth_payload_str(flat_with_nul).unwrap();
        assert_eq!(parsed_flat.token.access_token, "flat-a");
        assert_eq!(parsed_flat.token.refresh_token, "flat-r");
        assert_eq!(parsed_flat.id_token.as_deref(), Some("flat-id"));
    }

    #[test]
    fn windows_backend_file_ops_preserve_unrelated_settings_keys() {
        let dir = std::env::temp_dir().join(format!("agysw_cred_{}", uuid::Uuid::new_v4()));
        let cli_dir = dir.join(".gemini").join("antigravity-cli");
        fs::create_dir_all(&cli_dir).unwrap();
        fs::write(
            cli_dir.join("settings.json"),
            r#"{"colorScheme":"tokyo night","verbosity":"high"}"#,
        )
        .unwrap();

        let backend = WindowsCredentialBackend::with_home(dir.clone());
        backend.update_cli_provider_setting(Some("gemini")).unwrap();
        let updated: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(cli_dir.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(updated["colorScheme"], "tokyo night");
        assert_eq!(updated["modelProvider"], "gemini");

        backend.update_cli_provider_setting(None).unwrap();
        let cleared: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(cli_dir.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(cleared["colorScheme"], "tokyo night");
        assert!(cleared.get("modelProvider").is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
