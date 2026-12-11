//! API keys in the INI file are encrypted with Windows DPAPI (only the same Windows user can read them).
//! Stored as "dpapi:<base64>". On other systems (unit tests) the text is stored as "plain:<text>".

use base64::{engine::general_purpose::STANDARD as B64, Engine};

pub fn protect(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    {
        if let Some(enc) = dpapi(s.as_bytes(), true) {
            return format!("dpapi:{}", B64.encode(enc));
        }
    }
    format!("plain:{}", B64.encode(s.as_bytes()))
}

pub fn unprotect(s: &str) -> String {
    let s = s.trim();
    if let Some(b) = s.strip_prefix("plain:") {
        return B64.decode(b).ok().and_then(|v| String::from_utf8(v).ok()).unwrap_or_default();
    }
    #[cfg(windows)]
    if let Some(b) = s.strip_prefix("dpapi:") {
        return B64
            .decode(b)
            .ok()
            .and_then(|v| dpapi(&v, false))
            .and_then(|v| String::from_utf8(v).ok())
            .unwrap_or_default();
    }
    // a key typed into the INI by hand
    if s.starts_with("dpapi:") { String::new() } else { s.to_string() }
}

#[cfg(windows)]
fn dpapi(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::*;
    unsafe {
        let inp = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = if encrypt {
            CryptProtectData(&inp, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(),
                             CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&inp, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(),
                               CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 || out.pbData.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn round_trip() {
        let p = super::protect("abc-123");
        assert!(p.starts_with("plain:"));
        assert_eq!(super::unprotect(&p), "abc-123");
        assert_eq!(super::unprotect("typed-by-hand"), "typed-by-hand");
        assert_eq!(super::protect(""), "");
    }
}
