//! Stažení souboru přes HTTPS. Spojení i kontrolu certifikátu dělají Windows (WinHTTP).

use crate::Error;

/// Stáhne soubor do paměti. `step` dostává počet stažených bajtů a vrácením `false` stahování zruší.
#[cfg(windows)]
pub fn get(url: &str, max: u64, step: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, Error> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{HSTRING, PCWSTR, w};

    struct H(*mut c_void);
    impl Drop for H {
        fn drop(&mut self) {
            // SAFETY: ukazatel vrátila knihovna a zavírá se jednou.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let open = |p: *mut c_void| if p.is_null() { Err(Error::Offline) } else { Ok(H(p)) };
    let (host, port, path, secure) = split(url).ok_or(Error::Offline)?;
    let off = |_| Error::Offline;
    // SAFETY: všechny texty žijí déle než volání a ukazatele hlídá `H`. Pole se zavírají v opačném pořadí.
    unsafe {
        let session = open(WinHttpOpen(w!("Goxxuxia"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 8000, 8000, 15000, 20000).map_err(off)?;
        let connect = open(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let req = open(WinHttpOpenRequest(connect.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).map_err(off)?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(off)?;
        let (mut code, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as *mut c_void), &mut len, std::ptr::null_mut()).map_err(off)?;
        match code {
            200 => {}
            404 => return Err(Error::Missing),
            _ => return Err(Error::Offline),
        }
        let mut out: Vec<u8> = vec![];
        let mut buf = vec![0u8; 64 << 10];
        loop {
            let mut n = 0u32;
            WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n).map_err(off)?;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() as u64 > max {
                return Err(Error::Damaged);
            }
            if !step(out.len() as u64) {
                return Err(Error::Canceled);
            }
        }
    }
}
#[cfg(not(windows))]
pub fn get(_: &str, _: u64, _: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, Error> {
    Err(Error::Missing)
}

/// Rozdělí adresu. Nešifrované spojení jde jen ve vývojovém sestavení a jen na vlastní počítač.
#[cfg_attr(not(windows), allow(dead_code))]
fn split(url: &str) -> Option<(&str, u16, &str, bool)> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None if cfg!(debug_assertions) => (false, url.strip_prefix("http://").filter(|r| r.starts_with("127.0.0.1:"))?),
        None => return None,
    };
    let (host, path) = rest.split_at(rest.find('/')?);
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (host, 443),
    };
    (!host.is_empty()).then_some((host, port, path, secure))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_addresses() {
        assert_eq!(split("https://github.com/a/b"), Some(("github.com", 443, "/a/b", true)));
        assert_eq!(split("http://127.0.0.1:8123/x"), Some(("127.0.0.1", 8123, "/x", false)));
        for bad in ["http://github.com/a", "http://127.0.0.1.evil.com:80/x", "ftp://x/y", "https://github.com", "https:///x"] {
            assert!(split(bad).is_none(), "{bad}");
        }
    }

    /// Skutečné spojení s GitHubem včetně přesměrování na jeho úložiště.
    #[cfg(windows)]
    #[test]
    #[ignore = "potřebuje internet; spusť ho přes --ignored"]
    fn github_serves_releases() {
        let base = "https://github.com/StCZE/project-goxxuxia/releases";
        let text = get(&format!("{base}/download/0.2.0/goxxuxia-0.2.0-windows-x64.zip.sha256"), 1000, &mut |_| true).unwrap();
        assert!(String::from_utf8_lossy(&text).contains("goxxuxia-0.2.0-windows-x64.zip"));
        assert_eq!(get(&format!("{base}/download/0.2.0/neexistuje.txt"), 1000, &mut |_| true), Err(Error::Missing));
        assert_eq!(get(&format!("{base}/download/0.2.0/goxxuxia-0.2.0-windows-x64.zip"), 1000, &mut |_| true), Err(Error::Damaged), "větší soubor, než je slíbeno");
    }
}
