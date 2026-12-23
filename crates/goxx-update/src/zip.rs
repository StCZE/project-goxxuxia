//! Čtení balíku ZIP z paměti. Umí jen to, co má naše vydání: uložené a deflate soubory do 4 GB.

use crate::Error;

pub struct File {
    /// Cesta vůči složce s hrou, oddělená lomítky.
    pub path: String,
    pub data: Vec<u8>,
}

/// Rozbalené dohromady nejvýš tolik, aby malý balík nemohl zaplnit paměť.
const MAX_ALL: usize = 1 << 30;

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}

/// Jen obyčejné cesty dolů od složky s hrou a nikdy do dat hráče.
fn safe(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let device = |p: &str| {
        let n = p.split('.').next().unwrap_or("").to_ascii_uppercase();
        ["CON", "PRN", "AUX", "NUL"].contains(&n.as_str()) || (n.len() == 4 && (n.starts_with("COM") || n.starts_with("LPT")))
    };
    let ok = |p: &&str| !p.is_empty() && p.len() < 100 && !p.starts_with('.') && !p.ends_with(['.', ' ']) && !device(p) && p.bytes().all(|c| c.is_ascii_alphanumeric() || b"._- ".contains(&c));
    let mine = ["userdata", "server-data"].iter().any(|m| parts[0].eq_ignore_ascii_case(m));
    parts.len() <= 5 && !mine && parts.iter().all(ok) && !path.to_ascii_lowercase().ends_with(".old")
}

/// Soubory balíku bez společné vnější složky.
pub fn read(zip: &[u8]) -> Result<Vec<File>, Error> {
    let files = parse(zip).ok_or(Error::Damaged)?;
    let top = files.first().and_then(|f| f.path.split_once('/')).map(|t| format!("{}/", t.0)).ok_or(Error::Damaged)?;
    let mut out: Vec<File> = vec![];
    for mut f in files {
        f.path = f.path.strip_prefix(&top).ok_or(Error::Damaged)?.to_string();
        if !safe(&f.path) || out.iter().any(|o| o.path.eq_ignore_ascii_case(&f.path)) {
            return Err(Error::Damaged);
        }
        out.push(f);
    }
    Ok(out)
}

fn parse(z: &[u8]) -> Option<Vec<File>> {
    // Konec balíku: podpis, a za ním nejvýš 64 kB poznámky.
    let from = z.len().saturating_sub(22 + 65535);
    let end = (from..z.len().checked_sub(21)?).rev().find(|i| z[*i..].starts_with(b"PK\x05\x06"))?;
    let count = u16_at(z, end + 10)?;
    let mut at = u32_at(z, end + 16)?;
    let (mut out, mut all) = (vec![], 0usize);
    for _ in 0..count {
        if !z.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (flags, method) = (u16_at(z, at + 8)?, u16_at(z, at + 10)?);
        let (packed, size) = (u32_at(z, at + 20)?, u32_at(z, at + 24)?);
        let (name, extra, note) = (u16_at(z, at + 28)?, u16_at(z, at + 30)?, u16_at(z, at + 32)?);
        let local = u32_at(z, at + 42)?;
        let path = std::str::from_utf8(z.get(at + 46..at + 46 + name)?).ok()?.to_string();
        at += 46 + name + extra + note;
        // Šifrované soubory v balíku nemají co dělat, složky samy o sobě jsou zbytečné.
        if flags & 1 != 0 {
            return None;
        }
        if path.ends_with('/') {
            continue;
        }
        all = all.checked_add(size).filter(|a| *a <= MAX_ALL)?;
        if !z.get(local..)?.starts_with(b"PK\x03\x04") {
            return None;
        }
        let start = local + 30 + u16_at(z, local + 26)? + u16_at(z, local + 28)?;
        let body = z.get(start..start.checked_add(packed)?)?;
        let data = match method {
            0 => body.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(body, size).ok()?,
            _ => return None,
        };
        if data.len() != size {
            return None;
        }
        out.push(File { path, data });
    }
    Some(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Jednoduchý balík pro testy.
    pub fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut z, mut dir) = (vec![], vec![]);
        for (name, data) in files {
            let body = miniz_oxide::deflate::compress_to_vec(data, 6);
            let at = z.len() as u32;
            let mid = |v: &mut Vec<u8>| {
                v.extend([20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                v.extend((body.len() as u32).to_le_bytes());
                v.extend((data.len() as u32).to_le_bytes());
                v.extend((name.len() as u16).to_le_bytes());
                v.extend([0, 0]);
            };
            z.extend(b"PK\x03\x04");
            mid(&mut z);
            z.extend(name.as_bytes());
            z.extend(&body);
            dir.extend(b"PK\x01\x02\x14\x00");
            mid(&mut dir);
            dir.extend([0u8; 10]);
            dir.extend(at.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let (n, at, len) = (files.len() as u16, z.len() as u32, dir.len() as u32);
        z.extend(&dir);
        z.extend(b"PK\x05\x06\0\0\0\0");
        z.extend([n.to_le_bytes(), n.to_le_bytes()].concat());
        z.extend([len.to_le_bytes(), at.to_le_bytes()].concat());
        z.extend([0, 0]);
        z
    }

    #[test]
    fn packs_are_read_without_the_outer_folder() {
        let long = vec![7u8; 100_000];
        let f = read(&pack(&[("hra-1/goxxuxia.exe", &long), ("hra-1/sub/README.txt", b"ahoj")])).unwrap();
        assert_eq!(f.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["goxxuxia.exe", "sub/README.txt"]);
        assert!(f[0].data == long && f[1].data == b"ahoj");
    }

    #[test]
    fn paths_out_of_the_folder_are_refused() {
        for bad in ["h/../zlo.exe", "h//x", "h/C:/x", "h/a\\..\\b", "h/userdata/profil.json", "h/UserData/x", "h/server-data/x", "h/nul.txt", "h/com1", "h/x.exe.", "h/x.old", "h/.git", "/x", "x", "jina/x"] {
            assert!(read(&pack(&[("h/ok.txt", b"1"), (bad, b"2")])).is_err(), "{bad}");
        }
        assert!(read(&pack(&[("h/a.txt", b"1"), ("h/A.TXT", b"2")])).is_err(), "dvakrát stejný soubor");
    }

    #[test]
    fn broken_packs_do_not_crash() {
        let z = pack(&[("h/goxxuxia.exe", b"program program program"), ("h/b.txt", b"text")]);
        for n in 0..z.len() {
            let _ = read(&z[..n]);
            for bit in [1u8, 0x80, 0xFF] {
                let mut b = z.clone();
                b[n] ^= bit;
                let _ = read(&b);
            }
        }
        assert!(read(b"").is_err() && read(&[0; 30]).is_err());
    }
}
