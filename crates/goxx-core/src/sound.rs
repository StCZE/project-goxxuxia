//! Zvuky vložené do hry: soubor, údaje o autorovi a licenci, ořez a meze velikosti.
//! Soubor se tu jen drží a hlídá, rozbaluje ho až klient.

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::sync::Arc;

/// Největší soubor, součet všech souborů ve hře a jejich počet.
pub const MAX_FILE: usize = 8 << 20;
pub const MAX_TOTAL: usize = 24 << 20;
pub const MAX_COUNT: usize = 64;
/// Nejdelší zvuk a součet délek všech zvuků ve hře v sekundách. Rozbalený zvuk zabere mnohem víc než soubor.
pub const MAX_SECONDS: f32 = 300.0;
pub const MAX_ALL_SECONDS: f32 = 900.0;
/// Po jak velkých kouscích se soubor posílá, ať mezi ně projdou zprávy hry.
pub const CHUNK: usize = 32 << 10;
/// Ve kterých vydáních licence Creative Commons vyšly; první je výchozí.
pub const VERSIONS: [&str; 4] = ["4.0", "3.0", "2.5", "2.0"];
/// Dosah zvuku ve studech, když ho autor nezmění.
pub const RANGE: f32 = 280.0;

/// Pod čím se zvuk smí používat. Pořadí se posílá po síti, do souboru hry se ukládá název.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum License {
    #[default]
    Unknown,
    Own,
    #[serde(rename = "CC0")]
    Cc0,
    Public,
    #[serde(rename = "CC BY")]
    By,
    #[serde(rename = "CC BY-SA")]
    BySa,
    #[serde(rename = "CC BY-NC")]
    ByNc,
    #[serde(rename = "CC BY-NC-SA")]
    ByNcSa,
    #[serde(rename = "CC BY-ND")]
    ByNd,
    #[serde(rename = "CC BY-NC-ND")]
    ByNcNd,
}
use License::*;

impl License {
    pub const ALL: [License; 10] = [Own, Cc0, Public, By, BySa, ByNc, ByNcSa, ByNd, ByNcNd, Unknown];

    /// Český název, u licencí Creative Commons jejich zkratka.
    pub fn title(self) -> &'static str {
        match self {
            Unknown => "Neznámá",
            Own => "Vlastní nahrávka",
            Cc0 => "CC0",
            Public => "Volné dílo",
            By => "CC BY",
            BySa => "CC BY-SA",
            ByNc => "CC BY-NC",
            ByNcSa => "CC BY-NC-SA",
            ByNd => "CC BY-ND",
            ByNcNd => "CC BY-NC-ND",
        }
    }
    /// Licence, u které se musí uvést autor, odkaz na ni a úpravy.
    pub fn credit(self) -> bool {
        self as u8 >= By as u8
    }
    pub fn non_commercial(self) -> bool {
        matches!(self, ByNc | ByNcSa | ByNcNd)
    }
    pub fn no_changes(self) -> bool {
        matches!(self, ByNd | ByNcNd)
    }
    pub fn share_alike(self) -> bool {
        matches!(self, BySa | ByNcSa)
    }
    /// Adresa s plným zněním licence.
    pub fn link(self, version: &str) -> Option<String> {
        match self {
            Unknown | Own | Public => None,
            Cc0 => Some("https://creativecommons.org/publicdomain/zero/1.0/".into()),
            l => Some(format!("https://creativecommons.org/licenses/{}/{version}/", l.title()[3..].to_lowercase())),
        }
    }
}

/// Údaje o zvuku, které znají všichni hráči ještě před stažením souboru.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipInfo {
    /// Název, pod kterým zvuk najde objekt Sound i skript.
    pub name: String,
    pub license: License,
    /// Vydání licence Creative Commons, třeba „4.0“.
    pub version: String,
    pub author: String,
    /// Odkaz na místo, odkud zvuk pochází.
    pub source: String,
    /// Co autor hry na zvuku změnil, vlastními slovy.
    pub changes: String,
    /// Která část zvuku hraje, v sekundách.
    pub start: f32,
    pub end: f32,
    /// Délka celého souboru.
    pub seconds: f32,
    pub volume: f32,
    pub size: u32,
}
impl Default for ClipInfo {
    fn default() -> Self {
        let s = String::new;
        ClipInfo { name: s(), license: Unknown, version: VERSIONS[0].into(), author: s(), source: s(), changes: s(), start: 0.0, end: 0.0, seconds: 0.0, volume: 1.0, size: 0 }
    }
}

impl ClipInfo {
    /// Srovná údaje do mezí. Přicházejí i z cizích her a serverů.
    pub fn clean(mut self) -> Self {
        for (s, n) in [(&mut self.name, 40), (&mut self.author, 80), (&mut self.source, 300), (&mut self.changes, 200)] {
            *s = s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().into();
        }
        if !VERSIONS.contains(&self.version.as_str()) {
            self.version = VERSIONS[0].into();
        }
        let sane = |v: f32, max: f32| if v.is_finite() { v.clamp(0.0, max) } else { 0.0 };
        self.seconds = sane(self.seconds, MAX_SECONDS);
        (self.start, self.end) = (sane(self.start, self.seconds), sane(self.end, self.seconds));
        // Licence bez úprav nedovolí ani ořez.
        if self.license.no_changes() || self.end - self.start < 0.05 {
            (self.start, self.end) = (0.0, self.seconds);
        }
        self.volume = if self.volume.is_finite() { self.volume.clamp(0.0, 2.0) } else { 1.0 };
        self
    }
    pub fn trimmed(&self) -> bool {
        self.start > 0.01 || self.end < self.seconds - 0.01
    }
    /// Jak dlouho zvuk hraje po ořezu.
    pub fn length(&self) -> f32 {
        self.end - self.start
    }
    /// Co u zvuku chybí, aby se hra směla pustit mezi ostatní.
    pub fn problem(&self) -> Option<&'static str> {
        let l = self.license;
        if l == Unknown {
            Some("neznámý původ")
        } else if self.author.is_empty() && (l == Own || l.credit()) {
            Some("chybí jméno autora")
        } else if l != Own && !is_link(&self.source) {
            Some("chybí odkaz na zdroj")
        } else {
            None
        }
    }
}

/// Vypadá text jako adresa stránky?
pub fn is_link(s: &str) -> bool {
    let rest = s.strip_prefix("https://").or(s.strip_prefix("http://")).unwrap_or("");
    let host = rest.split('/').next().unwrap_or("");
    host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !s.contains(char::is_whitespace)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub info: ClipInfo,
    /// Soubor tak, jak ho autor vložil. Prázdný = ještě nedorazil nebo je poškozený.
    pub data: Arc<Vec<u8>>,
}

/// Co má zaznít: zvuk vypočítaný programem, nebo soubor vložený do hry (pořadí v [`crate::Dm::sounds`]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Tone {
    Built(u8),
    File(u16),
}

/// Pozná druh souboru podle prvních bajtů. Příponě se věřit nedá.
pub fn format(b: &[u8]) -> Option<&'static str> {
    match b {
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => Some("wav"),
        [b'O', b'g', b'g', b'S', ..] => Some("ogg"),
        [b'I', b'D', b'3', ..] => Some("mp3"),
        [0xFF, x, ..] if x & 0xE6 == 0xE2 => Some("mp3"),
        _ => None,
    }
}

/// První zvuk, kvůli kterému se hra nesmí pustit do sítě: jeho název a co mu chybí.
pub fn blocked(list: &[Clip]) -> Option<(&str, &'static str)> {
    list.iter().find_map(|c| Some((c.info.name.as_str(), c.info.problem()?)))
}

/// Přidá zvuk, jen když se vejde do mezí a název je volný.
pub(crate) fn admit(list: &mut Vec<Clip>, c: Clip) -> bool {
    let (bytes, secs) = list.iter().fold((c.data.len(), c.info.seconds), |s, x| (s.0 + x.info.size as usize, s.1 + x.info.seconds));
    let ok = list.len() < MAX_COUNT && c.info.size as usize <= MAX_FILE && bytes <= MAX_TOTAL && secs <= MAX_ALL_SECONDS + 1.0 && !c.info.name.is_empty() && !list.iter().any(|x| x.info.name == c.info.name);
    if ok {
        list.push(c);
    }
    ok
}

pub(crate) fn to_json(list: &[Clip]) -> Json {
    list.iter()
        .map(|c| {
            let mut j = json!(c.info);
            let o = j.as_object_mut().unwrap();
            o.remove("size");
            // Čísla s menší přesností se ve zdrojovém souboru lépe čtou i porovnávají.
            for k in ["start", "end", "seconds", "volume"] {
                let v = o[k].as_f64().unwrap_or(0.0);
                o[k] = json!((v * 1000.0).round() / 1000.0);
            }
            o.insert("data".into(), crate::terrain::to_text(&c.data).into());
            j
        })
        .collect()
}

pub(crate) fn from_json(j: &Json) -> Vec<Clip> {
    let mut out = vec![];
    for x in j.as_array().into_iter().flatten().take(MAX_COUNT) {
        let mut x = x.clone();
        let text = x.as_object_mut().and_then(|o| o.remove("data"));
        // Licence, kterou tahle verze nezná, se bere jako neznámá.
        if x.get("license").is_some_and(|l| serde_json::from_value::<License>(l.clone()).is_err()) {
            x["license"] = json!("Unknown");
        }
        let Ok(info) = serde_json::from_value::<ClipInfo>(x) else { continue };
        // Text je o třetinu delší než soubor; příliš dlouhý se ani nerozbaluje.
        let data = text.as_ref().and_then(|t| t.as_str()).filter(|t| t.len() <= MAX_FILE / 3 * 4 + 4).and_then(crate::terrain::from_text).filter(|b| format(b).is_some()).unwrap_or_default();
        let info = ClipInfo { size: data.len() as u32, ..info }.clean();
        admit(&mut out, Clip { info, data: data.into() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn clip(name: &str, license: License) -> Clip {
        let data = Arc::new(b"RIFF\x04\0\0\0WAVE".to_vec());
        Clip { info: ClipInfo { name: name.into(), license, author: "Ada".into(), source: "https://example.org/a".into(), seconds: 4.0, start: 1.0, end: 3.0, size: data.len() as u32, ..ClipInfo::default() }, data }
    }

    #[test]
    fn licenses_know_their_rules_and_links() {
        assert_eq!(By.link("4.0").unwrap(), "https://creativecommons.org/licenses/by/4.0/");
        assert_eq!(ByNcNd.link("3.0").unwrap(), "https://creativecommons.org/licenses/by-nc-nd/3.0/");
        assert!(Own.link("4.0").is_none() && Cc0.link("4.0").unwrap().ends_with("zero/1.0/"));
        assert!(License::ALL.iter().all(|l| l.credit() == l.title().starts_with("CC BY")));
        assert_eq!(License::ALL.iter().filter(|l| l.no_changes()).count(), 2);
        assert_eq!(License::ALL.iter().filter(|l| l.non_commercial()).count(), 3);
    }

    #[test]
    fn publishing_needs_what_the_license_asks_for() {
        let of = |l, author: &str, source: &str| ClipInfo { license: l, author: author.into(), source: source.into(), ..clip("x", l).info }.problem();
        assert!(of(Unknown, "Ada", "https://a.cz").is_some(), "neznámý původ nikdy");
        assert!(of(Own, "Ada", "").is_none() && of(Own, "", "").is_some());
        assert!(of(Cc0, "", "https://a.cz/x").is_none() && of(Cc0, "Ada", "").is_some() && of(Public, "", "kniha").is_some());
        for l in License::ALL.into_iter().filter(|l| l.credit()) {
            assert!(of(l, "Ada", "https://a.cz").is_none() && of(l, "", "https://a.cz").is_some() && of(l, "Ada", "").is_some(), "{l:?}");
        }
        let list = [clip("a", Own), clip("b", Unknown)];
        assert_eq!(blocked(&list).unwrap().0, "b");
        assert!(blocked(&list[..1]).is_none());
        assert!(!is_link("a.cz") && !is_link("https://") && !is_link("https://a b.cz") && is_link("http://a.cz"));
    }

    #[test]
    fn no_derivatives_cannot_be_trimmed() {
        let i = clip("a", ByNd).info.clean();
        assert_eq!((i.start, i.end), (0.0, 4.0));
        let i = clip("a", BySa).info.clean();
        assert!(i.trimmed() && (i.length() - 2.0).abs() < 0.001);
    }

    #[test]
    fn sounds_survive_save_and_bad_ones_are_dropped() {
        let list = vec![clip("Hudba", By), clip("Dveře", Own)];
        let back = from_json(&to_json(&list));
        assert_eq!(back, list);
        // Poškozená data, neznámá licence, nesmyslná čísla, druhý zvuk stejného jména a úplné smetí.
        let j = json!([
            { "name": "a", "data": "***", "seconds": 3 },
            { "name": "b", "license": "MIT", "seconds": 1e30, "start": -5, "volume": 99, "version": "9", "author": "x\u{0}y" },
            { "name": "a", "license": "Own" },
            { "name": "" },
            { "name": 5 },
            7
        ]);
        let v = from_json(&j);
        assert_eq!(v.iter().map(|c| c.info.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(v[0].data.is_empty() && v[0].info.size == 0);
        let b = &v[1].info;
        assert_eq!((b.license, b.seconds, b.start, b.volume, b.version.as_str(), b.author.as_str()), (Unknown, MAX_SECONDS, 0.0, 2.0, "4.0", "xy"));
        assert!(from_json(&json!(null)).is_empty() && from_json(&json!("x")).is_empty());
    }

    #[test]
    fn too_much_sound_does_not_fit() {
        let mut v = vec![];
        let big = |n: usize| {
            let mut c = clip(&n.to_string(), Own);
            c.data = Arc::new(vec![0; MAX_FILE]);
            c.info.size = MAX_FILE as u32;
            c
        };
        assert_eq!((0..9).filter(|n| admit(&mut v, big(*n))).count(), MAX_TOTAL / MAX_FILE);
        let mut v = vec![];
        assert_eq!((0..99).filter(|n| admit(&mut v, clip(&n.to_string(), Own))).count(), MAX_COUNT);
        let mut v = vec![];
        let long = |n: usize| Clip { info: ClipInfo { seconds: MAX_SECONDS, ..clip(&n.to_string(), Own).info }, ..clip("", Own) };
        assert_eq!((0..9).filter(|n| admit(&mut v, long(*n))).count(), 3);
        let mut c = clip("x", Own);
        c.info.size = MAX_FILE as u32 + 1;
        assert!(!admit(&mut v, c));
    }

    #[test]
    fn kinds_are_told_by_content() {
        assert_eq!(format(b"RIFF\0\0\0\0WAVEfmt "), Some("wav"));
        assert_eq!(format(b"OggS\0"), Some("ogg"));
        assert_eq!(format(b"ID3\x04"), Some("mp3"));
        assert_eq!(format(&[0xFF, 0xFB, 0x90, 0]), Some("mp3"));
        assert_eq!(format(b"MZ\x90\0"), None);
        assert_eq!(format(b"RIFF\0\0\0\0AVI "), None);
        assert_eq!(format(b""), None);
    }
}
