//! Transparent Windows DPAPI encryption at rest for stored account secrets.
//! Backwards-compatible: plaintext values without `dpapi:v1:` pass through untouched on read.

use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};

pub const DPAPI_PREFIX: &str = "dpapi:v1:";

pub fn is_protected(value: &str) -> bool {
    value.starts_with(DPAPI_PREFIX)
}

pub fn protect_secret(plain: &str) -> Result<String> {
    if plain.is_empty() || is_protected(plain) {
        return Ok(plain.to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let encrypted = win_dpapi::protect(plain.as_bytes())?;
        Ok(format!("{DPAPI_PREFIX}{}", STANDARD.encode(encrypted)))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(plain.to_string())
    }
}

pub fn unprotect_secret(stored: &str) -> Result<String> {
    let Some(b64) = stored.strip_prefix(DPAPI_PREFIX) else {
        return Ok(stored.to_string());
    };
    #[cfg(target_os = "windows")]
    {
        let raw = STANDARD
            .decode(b64.trim())
            .context("Failed to decode DPAPI base64 payload")?;
        let plain = win_dpapi::unprotect(&raw)?;
        String::from_utf8(plain).context("Decrypted DPAPI secret is not valid UTF-8")
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = b64;
        anyhow::bail!("DPAPI-encrypted secrets can only be decrypted on Windows.")
    }
}

#[cfg(target_os = "windows")]
mod win_dpapi {
    use std::ffi::c_void;
    use std::ptr;

    use anyhow::{bail, Result};

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[repr(C)]
    struct DATA_BLOB {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DATA_BLOB,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DATA_BLOB,
            pv_reserved: *mut c_void,
            p_prompt_struct: *const c_void,
            dw_flags: u32,
            p_data_out: *mut DATA_BLOB,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DATA_BLOB,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DATA_BLOB,
            pv_reserved: *mut c_void,
            p_prompt_struct: *const c_void,
            dw_flags: u32,
            p_data_out: *mut DATA_BLOB,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hmem: *mut c_void) -> *mut c_void;
        fn GetLastError() -> u32;
    }

    pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
        let mut input = data.to_vec();
        let in_blob = DATA_BLOB {
            cb_data: input.len() as u32,
            pb_data: input.as_mut_ptr(),
        };
        let mut out_blob = DATA_BLOB {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            bail!("CryptProtectData failed (Win32 error {err})");
        }

        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data.cast());
            vec
        };
        Ok(result)
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
        let mut input = data.to_vec();
        let in_blob = DATA_BLOB {
            cb_data: input.len() as u32,
            pb_data: input.as_mut_ptr(),
        };
        let mut out_blob = DATA_BLOB {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            bail!("CryptUnprotectData failed (Win32 error {err})");
        }

        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data.cast());
            vec
        };
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip_and_plaintext_passthrough() {
        assert_eq!(unprotect_secret("plain-token").unwrap(), "plain-token");
        let protected = protect_secret("1//super-secret-refresh-token").unwrap();
        #[cfg(target_os = "windows")]
        {
            assert!(is_protected(&protected));
            assert_ne!(protected, "1//super-secret-refresh-token");
        }
        let recovered = unprotect_secret(&protected).unwrap();
        assert_eq!(recovered, "1//super-secret-refresh-token");
    }
}
