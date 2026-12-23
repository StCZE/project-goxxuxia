//! Aktualizace hry: podepsaný popis nové verze, stažení, ověření a výměna souborů.
//!
//! Soubor `update.txt` u vydání má na prvním řádku podpis (ECDSA P-256) a za ním popis verze v JSON.
//! Podpis se počítá přesně z bajtů za prvním řádkem. Soukromý klíč má jen autor hry, ve hře je veřejný.

pub mod crypto;
pub mod http;
pub mod swap;
pub mod zip;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Offline,
    /// U vydání není `update.txt`, tedy není co nabídnout.
    Missing,
    Signature,
    Damaged,
    Folder,
    Canceled,
}
impl Error {
    /// Text pro hráče, zároveň klíč překladu.
    pub fn text(self) -> &'static str {
        match self {
            Error::Offline => "Nejde se spojit s GitHubem. Zkus to později.",
            Error::Missing => "Žádná novější verze není.",
            Error::Signature => "Aktualizace nemá platný podpis, proto se nenainstalovala.",
            Error::Damaged => "Stažený soubor je poškozený, proto se nenainstaloval.",
            Error::Folder => "Do složky se hrou nejde zapisovat, nic se nezměnilo.",
            Error::Canceled => "Aktualizace je zrušená.",
        }
    }
    pub const ALL: [Error; 6] = [Error::Offline, Error::Missing, Error::Signature, Error::Damaged, Error::Folder, Error::Canceled];
}

/// Největší přijatelný balík. Skutečný má desítky megabajtů.
pub const MAX_ZIP: u64 = 400 << 20;
const MAX_TEXT: usize = 64 << 10;

/// Popis nové verze.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
    /// Co je nového, podle kódu jazyka.
    #[serde(default)]
    pub notes: BTreeMap<String, String>,
}

impl Manifest {
    /// Přečte `update.txt` a pustí dál jen obsah s platným podpisem.
    pub fn read(bytes: &[u8], public: &str) -> Result<Manifest, Error> {
        if bytes.len() > MAX_TEXT {
            return Err(Error::Signature);
        }
        let cut = bytes.iter().position(|b| *b == b'\n').ok_or(Error::Signature)?;
        let (first, body) = (&bytes[..cut], &bytes[cut + 1..]);
        let sig = std::str::from_utf8(first).ok().and_then(|s| crypto::from_hex(s.trim())).ok_or(Error::Signature)?;
        if !crypto::verify(public, body, &sig) {
            return Err(Error::Signature);
        }
        let m: Manifest = serde_json::from_slice(body).map_err(|_| Error::Damaged)?;
        let name_ok = m.file.ends_with(".zip") && m.file.len() < 100 && !m.file.starts_with('.') && m.file.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
        let ok = name_ok && parts(&m.version).is_some() && m.sha256.len() == 64 && m.size > 0 && m.size <= MAX_ZIP;
        if ok { Ok(m) } else { Err(Error::Damaged) }
    }
    pub fn write(&self, key: &crypto::Key) -> Vec<u8> {
        let body = serde_json::to_vec_pretty(self).unwrap();
        let mut out = crypto::to_hex(&key.sign(&body)).into_bytes();
        out.push(b'\n');
        out.extend(body);
        out
    }
    /// Sedí stažený balík s podepsaným popisem?
    pub fn matches(&self, zip: &[u8]) -> bool {
        zip.len() as u64 == self.size && crypto::to_hex(&crypto::sha256(zip)).eq_ignore_ascii_case(&self.sha256)
    }
    pub fn note(&self, lang: &str) -> &str {
        self.notes.get(lang).or_else(|| self.notes.get("en")).map_or("", |s| s.as_str())
    }
}

fn parts(v: &str) -> Option<[u32; 3]> {
    let mut it = v.split('.').map(|p| if p.len() < 7 && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) { p.parse().ok() } else { None });
    let r = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(r)
}
/// Je `a` novější než `b`? Starší ani stejnou verzi nikdo podstrčit nesmí.
pub fn newer(a: &str, b: &str) -> bool {
    matches!((parts(a), parts(b)), (Some(a), Some(b)) if a > b)
}

/// Zjistí, jestli je na adrese vydání novější verze, než je `now`.
pub fn check(base: &str, public: &str, now: &str) -> Result<Option<Manifest>, Error> {
    let text = match http::get(&format!("{base}/latest/download/update.txt"), MAX_TEXT as u64, &mut |_| true) {
        Err(Error::Missing) => return Ok(None),
        r => r?,
    };
    let m = Manifest::read(&text, public)?;
    Ok(newer(&m.version, now).then_some(m))
}

/// Stáhne balík a vrátí jeho soubory, ale jen když přesně odpovídá podepsanému popisu.
/// Všechno zůstává v paměti, takže se mezi ověřením a rozbalením nedá nic zaměnit.
pub fn fetch(base: &str, m: &Manifest, step: &mut dyn FnMut(u64) -> bool) -> Result<Vec<zip::File>, Error> {
    let bytes = http::get(&format!("{base}/download/{}/{}", m.version, m.file), m.size, step)?;
    if !m.matches(&bytes) {
        return Err(Error::Damaged);
    }
    let files = zip::read(&bytes)?;
    if files.iter().any(|f| f.path == EXE) { Ok(files) } else { Err(Error::Damaged) }
}
/// Hlavní program; bez něj není balík úplný.
pub const EXE: &str = "goxxuxia.exe";

#[cfg(test)]
mod tests {
    use super::*;

    pub fn sample(zip: &[u8]) -> Manifest {
        Manifest {
            version: "0.3.1".into(),
            file: "goxxuxia-0.3.1-windows-x64.zip".into(),
            size: zip.len() as u64,
            sha256: crypto::to_hex(&crypto::sha256(zip)),
            notes: [("en".to_string(), "News".to_string()), ("cs".to_string(), "Novinky".to_string())].into(),
        }
    }

    #[test]
    fn versions_compare_as_numbers() {
        for (a, b) in [("0.3.0", "0.2.9"), ("0.10.0", "0.9.9"), ("1.0.0", "0.99.99")] {
            assert!(newer(a, b) && !newer(b, a), "{a} {b}");
        }
        for bad in ["0.3.0", "0.3", "0.3.0.1", "v0.4.0", "0.4.x", "", "0.-4.0", "0.4.0 "] {
            assert!(!newer(bad, "0.3.0"), "{bad}");
        }
    }

    #[test]
    fn only_the_right_signature_passes() {
        let (key, other) = (crypto::Key::generate(), crypto::Key::generate());
        let m = sample(b"obsah");
        let text = m.write(&key);
        assert_eq!(Manifest::read(&text, &key.public()).unwrap(), m);
        assert_eq!(Manifest::read(&text, &other.public()), Err(Error::Signature));
        assert_eq!(Manifest::read(&text, ""), Err(Error::Signature));
        // Změna kteréhokoli bajtu popisu i podpisu se pozná.
        for i in (0..text.len()).step_by(3) {
            let mut t = text.clone();
            t[i] ^= 1;
            assert!(Manifest::read(&t, &key.public()).is_err(), "bajt {i}");
        }
        for t in [&b""[..], b"\n", b"zz\n{}", &text[..text.len() - 1]] {
            assert!(Manifest::read(t, &key.public()).is_err());
        }
        assert_eq!((m.note("cs"), m.note("de")), ("Novinky", "News"));
    }

    #[test]
    fn signed_nonsense_is_still_refused() {
        let key = crypto::Key::generate();
        let good = sample(b"x");
        for bad in [
            Manifest { file: "../evil.zip".into(), ..good.clone() },
            Manifest { file: "a/b.zip".into(), ..good.clone() },
            Manifest { file: "hra.exe".into(), ..good.clone() },
            Manifest { version: "nová".into(), ..good.clone() },
            Manifest { size: MAX_ZIP + 1, ..good.clone() },
        ] {
            assert_eq!(Manifest::read(&bad.write(&key), &key.public()), Err(Error::Damaged), "{bad:?}");
        }
        assert!(good.matches(b"x") && !good.matches(b"y") && !good.matches(b"xx"));
    }
}
