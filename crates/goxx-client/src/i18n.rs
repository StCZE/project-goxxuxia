//! Překlady. Zdrojovým jazykem je čeština: český text v kódu je zároveň klíč do `lang/*.json`.
//! Chybějící překlad se ukáže anglicky, a když není ani ten, česky.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Lang {
    pub code: &'static str,
    /// Název v daném jazyce.
    pub name: &'static str,
    data: &'static str,
}

macro_rules! langs {
    ($($code:literal $name:literal),* $(,)?) => {
        pub const LANGS: &[Lang] = &[$(Lang { code: $code, name: $name, data: include_str!(concat!("../lang/", $code, ".json")) }),*];
    };
}
langs! {
    "cs" "Čeština", "en" "English", "es" "Español", "pt" "Português", "fr" "Français", "de" "Deutsch", "it" "Italiano", "pl" "Polski",
    "is" "Íslenska", "uk" "Українська", "ru" "Русский", "ar" "العربية", "zh-Hans" "简体中文", "zh-Hant" "繁體中文", "ja" "日本語", "ko" "한국어",
}

const CS: usize = 0;
const EN: usize = 1;
static NOW: AtomicUsize = AtomicUsize::new(CS);

pub fn index(code: &str) -> Option<usize> {
    LANGS.iter().position(|l| l.code == code)
}
pub fn set(code: &str) {
    NOW.store(index(code).unwrap_or(EN), Ordering::Relaxed);
}
pub fn lang() -> &'static Lang {
    &LANGS[NOW.load(Ordering::Relaxed)]
}
pub fn rtl() -> bool {
    lang().code == "ar"
}

/// Najde nejbližší podporovaný jazyk pro označení ze systému, např. „pt-BR“ nebo „zh-TW“.
pub fn pick(tag: &str) -> &'static str {
    let t = tag.to_lowercase().replace('_', "-");
    if t.starts_with("zh") {
        let trad = ["hant", "tw", "hk", "mo"].iter().any(|x| t.split('-').any(|p| p == *x));
        return if trad { "zh-Hant" } else { "zh-Hans" };
    }
    let base = t.split('-').next().unwrap_or("");
    let base = if base == "sk" { "cs" } else { base };
    index(base).map_or("en", |i| LANGS[i].code)
}

#[cfg(windows)]
pub fn system() -> &'static str {
    let mut b = [0u16; 85];
    // SAFETY: funkce zapíše nejvýš `b.len()` znaků a vrátí jejich počet.
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut b) };
    pick(&String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]))
}
#[cfg(not(windows))]
pub fn system() -> &'static str {
    pick(&std::env::var("LANG").unwrap_or_default())
}

struct Entry {
    /// Text v pořadí, v jakém se čte.
    raw: &'static str,
    /// Text v pořadí, v jakém se kreslí (liší se jen u arabštiny).
    shown: &'static str,
}
struct Table {
    map: HashMap<&'static str, Entry>,
    /// Klíče se zástupným `{}` rozdělené na pevné části, od nejdelších.
    patterns: Vec<(Vec<&'static str>, &'static str)>,
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn table(i: usize) -> &'static Table {
    static T: [OnceLock<Table>; LANGS.len()] = [const { OnceLock::new() }; LANGS.len()];
    T[i].get_or_init(|| {
        let raw: HashMap<String, String> = serde_json::from_str(LANGS[i].data).unwrap_or_default();
        let mut map = HashMap::new();
        let mut patterns = vec![];
        for (k, v) in raw {
            let (k, raw) = (leak(k), leak(v));
            let shown = if LANGS[i].code == "ar" { leak(order(raw)) } else { raw };
            if k.contains("{}") {
                patterns.push((k.split("{}").collect(), k));
            }
            map.insert(k, Entry { raw, shown });
        }
        patterns.sort_by_key(|(p, k): &(Vec<&str>, &str)| (std::cmp::Reverse(p.iter().map(|x| x.len()).sum::<usize>()), *k));
        Table { map, patterns }
    })
}

fn find(key: &str) -> Option<&'static Entry> {
    let i = NOW.load(Ordering::Relaxed);
    if i == CS {
        return None;
    }
    table(i).map.get(key).or_else(|| table(EN).map.get(key))
}

/// Přeloží text pro zobrazení. Neznámý text vrátí beze změny.
pub fn t<'a>(key: &'a str) -> &'a str {
    find(key).map_or(key, |e| e.shown)
}
/// Překlad v pořadí čtení: pro odstavce, které se ještě budou lámat na řádky.
pub fn raw<'a>(key: &'a str) -> &'a str {
    find(key).map_or(key, |e| e.raw)
}

/// Doplní hodnoty za `{}` (nebo `{0}`, `{1}` tam, kde má jazyk jiný slovosled).
pub fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    let mut n = 0;
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}').map(|b| a + b) else { break };
        out.push_str(&rest[..a]);
        let i = rest[a + 1..b].parse::<usize>().unwrap_or(n);
        n += 1;
        if let Some(x) = args.get(i) {
            out.push_str(&x.to_string());
        }
        rest = &rest[b + 1..];
    }
    out.push_str(rest);
    out
}
pub fn format(key: &str, args: &[&dyn Display]) -> String {
    shown(fill(raw(key), args))
}
#[macro_export]
macro_rules! tr {
    ($k:expr $(, $a:expr)* $(,)?) => { $crate::i18n::format($k, &[$(&$a as &dyn std::fmt::Display),*]) };
}

/// Připraví složený text k vykreslení.
pub fn shown(s: String) -> String {
    if rtl() { order(&s) } else { s }
}

/// Přeloží text, který poslala hra nebo server. Zná i texty s doplněnými hodnotami („Stupeň 3 z 12“).
pub fn game(s: &str) -> String {
    shown(game_raw(s, 0))
}
pub fn game_raw(s: &str, depth: u32) -> String {
    let i = NOW.load(Ordering::Relaxed);
    if i == CS || s.is_empty() || depth > 2 {
        return s.into();
    }
    if let Some(e) = find(s) {
        return e.raw.into();
    }
    for (parts, key) in &table(EN).patterns {
        if let Some(args) = matches(s, parts) {
            let args: Vec<String> = args.iter().map(|a| game_raw(a, depth + 1)).collect();
            return fill(raw(key), &args.iter().map(|a| a as &dyn Display).collect::<Vec<_>>());
        }
    }
    // Řádky tabulí: známé slovo a za ním počet („Kuchyně: 3“).
    if let Some((k, n)) = s.rsplit_once(": ").filter(|(_, n)| n.bytes().all(|c| c.is_ascii_digit())) {
        if let Some(e) = find(k) {
            return format!("{}: {n}", e.raw);
        }
    }
    // Cedule mívají víc řádků, třeba název a pod ním cenu.
    if s.contains('\n') { s.split('\n').map(|l| game_raw(l, depth + 1)).collect::<Vec<_>>().join("\n") } else { s.into() }
}

/// Hlášky skriptů pro výstup Studia: mimo češtinu vždy anglicky, stejně jako chyby samotné Lua.
pub fn script_log(s: &str) -> String {
    if NOW.load(Ordering::Relaxed) == CS {
        return s.into();
    }
    // Před hláškou bývá jméno skriptu a číslo řádku.
    for at in std::iter::once(0).chain(s.match_indices(": ").map(|(i, _)| i + 2)) {
        let key = format!("skript:{}", &s[at..]);
        let out = game_raw(&key, 0);
        if out != key {
            return format!("{}{out}", &s[..at]);
        }
    }
    game_raw(s, 0)
}

fn matches<'a>(s: &'a str, parts: &[&str]) -> Option<Vec<&'a str>> {
    // Vzory složené skoro jen z hodnot by chytaly i cizí texty.
    if parts.iter().map(|p| p.chars().filter(|c| c.is_alphabetic()).count()).sum::<usize>() < 3 {
        return None;
    }
    let mut rest = s.strip_prefix(parts[0])?;
    let last = parts.len() - 1;
    let mut out = vec![];
    for (n, p) in parts.iter().enumerate().skip(1) {
        let at = if n == last { rest.len().checked_sub(p.len()).filter(|_| rest.ends_with(p))? } else { rest.find(p)? };
        out.push(&rest[..at]);
        rest = &rest[at + p.len()..];
    }
    Some(out)
}

pub fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x600..=0x6FF | 0x750..=0x77F | 0x8A0..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// Přerovná řádek zprava doleva do pořadí kreslení. Arabská slova zůstávají v pořadí čtení,
/// protože je při kreslení obrátí a pospojuje až tvarování písma.
pub fn order(s: &str) -> String {
    if !s.chars().any(is_arabic) {
        return s.into();
    }
    s.split('\n').map(order_line).collect::<Vec<_>>().join("\n")
}

fn order_line(s: &str) -> String {
    let info = unicode_bidi::BidiInfo::new(s, Some(unicode_bidi::Level::rtl()));
    let Some(p) = info.paragraphs.first() else { return s.into() };
    let (levels, runs) = info.visual_runs(p, p.range.clone());
    let mut out = String::with_capacity(s.len());
    for r in runs {
        if !levels[r.start].is_rtl() {
            out.push_str(&s[r]);
            continue;
        }
        let mut chunks: Vec<String> = vec![];
        let mut word = false;
        for c in s[r].chars() {
            match chunks.last_mut().filter(|_| word && is_arabic(c)) {
                Some(w) => w.push(c),
                None => chunks.push(mirror(c).to_string()),
            }
            word = is_arabic(c);
        }
        out.extend(chunks.into_iter().rev());
    }
    out
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        c => c,
    }
}

/// Rozdělí text čtený zprava doleva na řádky; `width` změří šířku už seřazeného kousku.
pub fn wrap_rtl(s: &str, max: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out = vec![];
    for para in s.split('\n') {
        let mut line = String::new();
        for w in para.split(' ') {
            let next = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if !line.is_empty() && width(&order(&next)) > max {
                out.push(order(&line));
                line = w.into();
            } else {
                line = next;
            }
        }
        out.push(order(&line));
    }
    out
}

/// Zástupce desetinné tečky a zkratky tisíců, milionů a miliard.
pub fn number_style() -> (char, [&'static str; 3]) {
    match lang().code {
        "cs" => (',', [" tis.", " mil.", " mld."]),
        "en" | "zh-Hans" | "zh-Hant" | "ja" | "ko" | "ar" => ('.', ["K", "M", "B"]),
        _ => (',', ["K", "M", "B"]),
    }
}

/// Přepínač jazyka je globální, testy se proto musí střídat.
#[cfg(test)]
pub fn test_lock(code: &str) -> std::sync::MutexGuard<'static, ()> {
    static L: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let g = L.lock().unwrap_or_else(|e| e.into_inner());
    set(code);
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_tags_map_to_languages() {
        for (a, b) in [("cs-CZ", "cs"), ("sk-SK", "cs"), ("pt-BR", "pt"), ("zh-TW", "zh-Hant"), ("zh-Hant-HK", "zh-Hant"), ("zh-CN", "zh-Hans"), ("zh", "zh-Hans"), ("is-IS", "is"), ("fi-FI", "en"), ("", "en")] {
            assert_eq!(pick(a), b, "{a}");
        }
    }

    #[test]
    fn values_fill_in_any_order() {
        assert_eq!(fill("{} z {}", &[&3, &"x"]), "3 z x");
        assert_eq!(fill("{1}/{0}!", &[&3, &"x"]), "x/3!");
        assert_eq!(fill("nic {", &[&1]), "nic {");
    }

    #[test]
    fn arabic_is_reordered_by_words() {
        // Slova jdou v opačném pořadí, čísla a latinka zůstanou čitelné, závorky se zrcadlí.
        assert_eq!(order("مرحبا يا Ada!"), "!Ada يا مرحبا");
        assert_eq!(order("نقاط (25)"), "(25) نقاط");
        assert_eq!(order("abc"), "abc");
        let lines = wrap_rtl("واحد اثنان ثلاثة", 11.0, |s| s.chars().count() as f32);
        assert_eq!(lines, ["اثنان واحد", "ثلاثة"]);
    }

    #[test]
    fn patterns_match_whole_text() {
        assert_eq!(matches("Stupeň 3 z 12", &["Stupeň ", " z ", ""]), Some(vec!["3", "12"]));
        assert_eq!(matches("Stupeň 3", &["Stupeň ", " z ", ""]), None);
        assert_eq!(matches("Ada: ahoj", &["", ": ", ""]), None);
    }

    /// Každý jazyk má přesně stejné klíče a stejné zástupné hodnoty.
    #[test]
    fn every_language_is_complete() {
        let load = |l: &Lang| -> HashMap<String, String> { serde_json::from_str(l.data).unwrap_or_else(|e| panic!("{}: {e}", l.code)) };
        let en = load(&LANGS[EN]);
        let mut bad = vec![];
        for l in LANGS.iter().skip(2) {
            let m = load(l);
            for k in m.keys().filter(|k| !en.contains_key(*k)) {
                bad.push(format!("{}: navíc {k}", l.code));
            }
            // Vývojářské chyby skriptů jsou jen anglicky, stejně jako hlášky samotné Lua.
            for (k, v) in en.iter().filter(|(k, _)| !DEV.iter().any(|d| k.contains(d))) {
                match m.get(k) {
                    None => bad.push(format!("{}: chybí {k}", l.code)),
                    Some(x) if x.trim().is_empty() => bad.push(format!("{}: prázdné {k}", l.code)),
                    Some(x) if holes(x) != holes(k) => bad.push(format!("{}: hodnoty {k} → {x} ({v})", l.code)),
                    _ => {}
                }
            }
        }
        for (k, v) in &en {
            if holes(k) != holes(v) {
                bad.push(format!("en: hodnoty {k}"));
            }
        }
        assert!(bad.is_empty(), "{}\n{}", bad.len(), bad[..bad.len().min(40)].join("\n"));
    }
    const DEV: &[&str] = &["skript:"];
    fn holes(s: &str) -> usize {
        s.matches('{').count()
    }

    /// Texty v tabulkách, které test zdrojového kódu nevidí, protože se překládají až při použití.
    #[test]
    fn tables_and_games_are_translated() {
        let en: HashMap<String, String> = serde_json::from_str(LANGS[EN].data).unwrap();
        let mut keys: Vec<String> = vec![];
        let mut add = |v: &str| keys.push(v.into());
        crate::ui::THEMES.iter().for_each(|x| add(x.0));
        crate::site::TEMPLATES.iter().for_each(|x| [x.0, x.1].into_iter().for_each(&mut add));
        crate::store::WARE_TABS.iter().for_each(|x| add(x));
        crate::figure::ITEMS.iter().for_each(|x| add(x.name));
        crate::figure::FACES.iter().chain(crate::figure::SHIRTS).chain(crate::figure::PANTS).for_each(|x| add(x.0));
        goxx_core::net::REASONS.iter().for_each(|x| add(x));
        goxx_core::emote::EMOTES.iter().for_each(|x| add(x.name));
        add(crate::gfx::LIST[0].1);
        add("Dedikovaný server");
        crate::studio::KITS.iter().for_each(|x| add(x.0));
        crate::studio::ribbon::SURFACES.iter().chain(&crate::studio::ribbon::TABS).chain(&crate::studio::ribbon::KINDS).for_each(|x| add(x));
        crate::studio::WORLDS.iter().for_each(|x| add(x.0));
        crate::studio::prop_helps().into_iter().for_each(&mut add);
        crate::studio::world_tab::WEATHER.iter().chain(&crate::studio::world_tab::RIGHTS).for_each(|x| add(x));
        crate::studio::world_tab::LOOKS.iter().for_each(|x| add(x.name));
        crate::site::SORTS.iter().chain(&crate::game::DROPS).for_each(|x| add(x));
        goxx_update::Error::ALL.iter().for_each(|x| add(x.text()));
        crate::decode::Bad::ALL.iter().for_each(|x| add(x.text()));
        for l in goxx_core::sound::License::ALL {
            add(l.title());
            add(crate::studio::sounds::about(l));
            crate::studio::sounds::limits(l).into_iter().for_each(&mut add);
        }
        // Důvody, proč hra nesmí do sítě, a hláška serveru, která je obsahuje.
        ["neznámý původ", "chybí jméno autora", "chybí odkaz na zdroj", "Hru nejde pustit do sítě kvůli zvuku „{}“: {}"].into_iter().for_each(&mut add);
        crate::update::TITLES.iter().for_each(|x| add(x));
        for b in goxx_core::places::builtin() {
            let dm = b.dm();
            [&dm.meta.title, &dm.meta.genre, &dm.meta.description].into_iter().for_each(|x| add(x));
            for i in dm.iter() {
                match i.class {
                    goxx_core::Class::BillboardGui | goxx_core::Class::SurfaceGui => i.text(goxx_core::Prop::Text).lines().for_each(&mut add),
                    goxx_core::Class::Tool => [i.name.as_str(), i.text(goxx_core::Prop::ToolTip)].into_iter().for_each(&mut add),
                    _ => {}
                }
            }
        }
        let _g = test_lock("en");
        let missing: Vec<&String> = keys.iter().filter(|k| k.chars().any(char::is_alphabetic) && *k != "Goxx" && !k.starts_with("CC") && !en.contains_key(*k) && game_raw(k, 0) == **k).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn game_and_script_texts_are_translated() {
        let _g = test_lock("en");
        assert_eq!(game("Další mapa: Hrad  ·  začátek za 7"), "Next map: Castle  ·  starts in 7");
        assert_eq!(game("Stroj 2\n40 $"), "Machine 2\n40 $");
        assert_eq!(game("Hlášení od Ada na celá hra: Podvádění"), "Report from Ada about the whole game: Cheating");
        assert_eq!(game("Ada: ahoj"), "Ada: ahoj");
        assert_eq!(game("Hru nejde pustit do sítě kvůli zvuku „Vítr“: neznámý původ"), "The game cannot go on the network because of the sound “Vítr”: unknown origin");
        assert_eq!(script_log("Main:12: Size čeká číslo"), "Main:12: Size expects a number");
        assert_eq!(script_log("Main:3: attempt to index nil"), "Main:3: attempt to index nil");
        set("ar");
        assert!(script_log("x:1: neznámá chyba").ends_with("unknown error"));
        assert_eq!(game("Stupeň 3 z 12").matches(|c: char| c.is_ascii_digit()).collect::<String>(), "123");
    }

    /// Hlášky a odznaky, které posílají skripty vestavěných her celým textem.
    #[test]
    fn messages_from_game_scripts_are_translated() {
        let _g = test_lock("en");
        let (mut missing, mut seen) = (vec![], 0);
        for b in goxx_core::places::builtin() {
            for s in b.dm().iter().filter(|i| i.class == goxx_core::Class::Script) {
                let src = s.text(goxx_core::Prop::Source);
                for start in ["Notify(\"", "Popup(\"", "vsem(\"", "AwardBadge(\"", "ShowPanel(\""] {
                    for (i, _) in src.match_indices(start) {
                        let line = src[i + start.len()..].split('\n').next().unwrap();
                        let badge = !matches!(start.as_bytes()[0], b'N' | b'P' | b'v');
                        // U odznaku a panelu je první text jen označení.
                        for part in line.split('"').step_by(2).skip(badge as usize) {
                            let whole = line.find(&format!("\"{part}\"")).is_none_or(|p| line[p + part.len() + 2..].starts_with([',', ')']));
                            if part.chars().any(char::is_alphabetic) && whole && !line.contains("..") {
                                seen += 1;
                                missing.extend(part.split("\\n").filter(|l| game(l) == **l).map(|l| format!("{}: {l}", b.id)));
                            }
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty() && seen > 60, "{seen} {missing:#?}");
        assert_eq!(game("Gravitace: Měsíc 39 s"), "Gravity: Moon 39 s");
        assert_eq!(game("Gravitace: Země"), "Gravity: Earth");
        assert_eq!(game("Kolik práce čeká\nKuchyně: 3\nSklad: 0"), "Work waiting\nKitchen: 3\nWarehouse: 0");
        assert_eq!(game("Směna 2: doručeno 3 z 8"), "Shift 2: 3 of 8 delivered");
        assert_eq!(game("Nová úroveň 3 v profesi Kuchyně! Za každou práci dostaneš o peníz víc."), "New level 3 as Kitchen! You get one more coin for every job.");
        assert_eq!(game("To není ono!\nSýrová + malinovka"), format!("{}\n{}", game("To není ono!"), game("Sýrová + malinovka")));
        assert_eq!(game("Našel jsi perlu! Máš 3 z 30."), "You found a pearl! You have 3 of 30.");
        assert_eq!(game("Ploutve\nrychlejší plavání\n100 mincí"), "Flippers\nfaster swimming\n100 coins");
        assert_eq!(game("Cíl! Tvůj čas je 1:02.4."), "Finish! Your time is 1:02.4.");
    }

    /// Filtr chatu nesmí začerňovat běžnou řeč; překlady jsou k tomu dobrý vzorek všech jazyků.
    #[test]
    fn chat_filter_leaves_ordinary_text_alone() {
        let f = goxx_core::filter::Filter::new("");
        let mut bad = vec![];
        for l in LANGS {
            let m: HashMap<String, String> = serde_json::from_str(l.data).unwrap_or_default();
            for s in m.iter().flat_map(|(k, v)| [k, v]) {
                let (out, hits) = f.clean(s);
                if hits > 0 {
                    bad.push(format!("{}: {s} → {out}", l.code));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Všechny texty označené v kódu k překladu mají záznam v anglickém souboru.
    #[test]
    fn all_texts_in_code_are_translated() {
        let en: HashMap<String, String> = serde_json::from_str(LANGS[EN].data).unwrap();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = vec![];
        let files = [src.clone(), src.join("game"), src.join("studio")].into_iter().flat_map(|d| std::fs::read_dir(d).unwrap().flatten());
        for f in files.filter(|f| f.path().is_file() && f.file_name() != "i18n.rs") {
            let s = std::fs::read_to_string(f.path()).unwrap();
            // Testovací část začíná modulem; samotné `#[cfg(test)]` bývá i nahoře u jednotlivých položek.
            let s = s.replace("\r\n", "\n");
            let s = s.split("#[cfg(test)]\nmod ").next().unwrap();
            for start in ["t(\"", "tr!(\"", "raw(\""] {
                for (i, _) in s.match_indices(start) {
                    let before = s[..i].chars().last().unwrap_or(' ');
                    if before.is_alphanumeric() || before == '_' {
                        continue;
                    }
                    let lit = &s[i + start.len()..];
                    let mut end = 0;
                    let b = lit.as_bytes();
                    while b[end] != b'"' {
                        end += 1 + (b[end] == b'\\') as usize;
                    }
                    let key = lit[..end].replace("\\\"", "\"").replace("\\n", "\n");
                    if !en.contains_key(&key) {
                        missing.push(format!("{}: {key}", f.file_name().to_string_lossy()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{} chybí:\n{}", missing.len(), missing.join("\n"));
    }
}
