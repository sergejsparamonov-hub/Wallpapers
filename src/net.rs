//! HTTP(S) through WinHTTP: uses the Windows proxy settings and the Windows certificate store,
//! so it also works on company networks. Redirects are followed.

use crate::ui::w;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

const MAX_BYTES: usize = 80 * 1024 * 1024;

struct H(*mut c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn last_err(what: &str) -> String {
    let e = unsafe { windows_sys::Win32::Foundation::GetLastError() };
    let hint = match e {
        12002 => " (timeout)",
        12007 => " (name not found)",
        12029 | 12030 => " (no connection)",
        12175 | 12044 | 12045 => " (certificate problem)",
        _ => "",
    };
    format!("{what} failed: {e}{hint}")
}

fn split_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(format!("bad address: {url}"));
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h, p.parse().unwrap_or(443)),
        _ => (hostport, if secure { 443 } else { 80 }),
    };
    Ok((secure, host.to_string(), port, path.to_string()))
}

/// GET (or POST when a body is given). Returns the body; HTTP errors (4xx/5xx) are errors.
pub fn request(method: &str, url: &str, headers: &[(String, String)], body: Option<&[u8]>, timeout_ms: i32) -> Result<Vec<u8>, String> {
    let (secure, host, port, path) = split_url(url)?;
    unsafe {
        let agent = w(&format!("Wallpapers/{}", env!("CARGO_PKG_VERSION")));
        // automatic proxy (Windows 8.1+), else the classic default proxy setting
        let mut session = H(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        if session.0.is_null() {
            session = H(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, null(), null(), 0));
        }
        if session.0.is_null() {
            return Err(last_err("WinHttpOpen"));
        }
        WinHttpSetTimeouts(session.0, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
        let host_w = w(&host);
        let conn = H(WinHttpConnect(session.0, host_w.as_ptr(), port, 0));
        if conn.0.is_null() {
            return Err(last_err("connect"));
        }
        let verb = w(method);
        let path_w = w(&path);
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let req = H(WinHttpOpenRequest(conn.0, verb.as_ptr(), path_w.as_ptr(), null(), null(), null(), flags));
        if req.0.is_null() {
            return Err(last_err("open request"));
        }
        let mut all = String::new();
        for (k, v) in headers {
            all.push_str(&format!("{k}: {v}\r\n"));
        }
        if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept")) {
            all.push_str("Accept: */*\r\n");
        }
        let hw: Vec<u16> = all.encode_utf16().collect();
        let (bp, bl) = match body {
            Some(b) => (b.as_ptr() as *const c_void, b.len() as u32),
            None => (null(), 0),
        };
        if WinHttpSendRequest(req.0, hw.as_ptr(), hw.len() as u32, bp, bl, bl, 0) == 0 {
            return Err(last_err("send"));
        }
        if WinHttpReceiveResponse(req.0, null_mut()) == 0 {
            return Err(last_err("receive"));
        }
        let mut status: u32 = 0;
        let mut size = 4u32;
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(),
                            &mut status as *mut u32 as *mut c_void, &mut size, null_mut());
        let mut out = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(req.0, &mut avail) == 0 {
                return Err(last_err("read"));
            }
            if avail == 0 {
                break;
            }
            let start = out.len();
            out.resize(start + avail as usize, 0);
            let mut read = 0u32;
            if WinHttpReadData(req.0, out[start..].as_mut_ptr() as *mut c_void, avail, &mut read) == 0 {
                return Err(last_err("read"));
            }
            out.truncate(start + read as usize);
            if out.len() > MAX_BYTES {
                return Err("file is too big".into());
            }
        }
        if status >= 400 {
            let txt = String::from_utf8_lossy(&out[..out.len().min(200)]).replace(['\r', '\n'], " ");
            return Err(format!("HTTP {status} {txt}"));
        }
        Ok(out)
    }
}

pub fn get(url: &str, headers: &[(String, String)]) -> Result<Vec<u8>, String> {
    request("GET", url, headers, None, 30_000)
}

pub fn get_text(url: &str, headers: &[(String, String)]) -> Result<String, String> {
    get(url, headers).map(|b| String::from_utf8_lossy(&b).into_owned())
}
