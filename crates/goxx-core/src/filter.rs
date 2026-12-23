//! Filtr chatu: schová vulgární slova ve všech jazycích hry. Běží na serveru, takže ho klient nevypne.
//! Pozná i běžné finty (vu1g, v u l g, vuuulg, vu.lg, v*lg), ale stoprocentní být nemůže.

use std::collections::HashSet;
use std::time::{Duration, Instant};

const LIST: &str = include_str!("filter.txt");
/// Zástupný znak pro vyhvězdičkované písmeno.
const ANY: char = '\u{1}';

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Whole,
    Prefix,
    Inside,
}
/// Vzor jako posloupnost (znak, nejmenší počet opakování).
struct Pat {
    kind: Kind,
    raw: bool,
    runs: Vec<(char, usize)>,
}

pub struct Filter {
    words: Vec<Pat>,
    phrases: Vec<Vec<Pat>>,
    allow: Vec<Pat>,
}

/// Kus textu: znaky, původní pozice.
struct Token {
    from: usize,
    to: usize,
    /// Písmena bez diakritiky s pozicí v textu; víc variant kvůli nejednoznačné jedničce.
    folded: Vec<Vec<(char, usize)>>,
    raw: Vec<(char, usize)>,
    cjk: bool,
    /// Složeno z částí oddělených tečkou nebo mezerou; hledá se opatrněji.
    glued: bool,
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}
fn invisible(c: char) -> bool {
    matches!(c as u32, 0xAD | 0x200B..=0x200F | 0x2060 | 0xFEFF | 0x300..=0x36F | 0x64B..=0x652 | 0x640)
}
fn lower(c: char) -> char {
    let c = match c as u32 {
        // Znaky na celou šířku (ＡＢＣ).
        n @ 0xFF01..=0xFF5E => char::from_u32(n - 0xFEE0).unwrap_or(c),
        _ => c,
    };
    c.to_lowercase().next().unwrap_or(c)
}
/// Písmeno bez diakritiky; podobně vypadající azbuka splyne s latinkou.
fn plain(c: char, out: &mut impl FnMut(char)) {
    let r = match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'а' => 'a',
        'ç' | 'ć' | 'č' | 'с' => 'c',
        'ď' | 'đ' | 'ð' => 'd',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' | 'е' | 'ё' => 'e',
        'ğ' => 'g',
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' | 'і' => 'i',
        'к' => 'k',
        'ł' | 'ľ' | 'ĺ' => 'l',
        'ń' | 'ň' => 'n',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ő' | 'ø' | 'о' => 'o',
        'р' => 'p',
        'ŕ' | 'ř' => 'r',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ť' | 'ț' | 'ţ' => 't',
        'ú' | 'ù' | 'û' | 'ü' | 'ű' | 'ů' | 'ū' => 'u',
        'х' => 'x',
        'ý' | 'ÿ' | 'у' => 'y',
        'ź' | 'ž' | 'ż' => 'z',
        'ß' => {
            out('s');
            's'
        }
        'æ' => {
            out('a');
            'e'
        }
        'œ' => {
            out('o');
            'e'
        }
        'þ' => {
            out('t');
            'h'
        }
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ة' => 'ه',
        'ى' | 'ی' => 'ي',
        'ک' => 'ك',
        c => c,
    };
    out(r);
}
/// Číslice a znaky používané místo písmen.
fn leet(c: char, one: char) -> Option<char> {
    Some(match c {
        '0' => 'o',
        '1' | '!' | '|' => one,
        '3' | '€' => 'e',
        '4' | '@' => 'a',
        '5' | '$' => 's',
        '7' => 't',
        _ => return None,
    })
}

fn runs(s: &[(char, usize)]) -> Vec<(char, usize, usize, usize)> {
    let mut v: Vec<(char, usize, usize, usize)> = vec![];
    for (c, at) in s {
        match v.last_mut() {
            Some(l) if l.0 == *c && *c != ANY => {
                l.1 += 1;
                l.3 = *at;
            }
            _ => v.push((*c, 1, *at, *at)),
        }
    }
    v
}

impl Pat {
    fn parse(s: &str) -> Option<Pat> {
        let (s, raw) = s.strip_prefix('=').map_or((s, false), |s| (s, true));
        let kind = if s.len() > 2 && s.starts_with('*') && s.ends_with('*') {
            Kind::Inside
        } else if s.ends_with('*') {
            Kind::Prefix
        } else {
            Kind::Whole
        };
        let mut v: Vec<(char, usize)> = vec![];
        for c in s.trim_matches('*').chars().map(lower).filter(|c| !invisible(*c) && c.is_alphanumeric()) {
            if raw { v.push((c, 0)) } else { plain(c, &mut |c| v.push((c, 0))) }
        }
        (!v.is_empty()).then(|| Pat { kind, raw, runs: runs(&v).into_iter().map(|r| (r.0, r.1)).collect() })
    }
    /// Najde vzor v textu a vrátí rozsah pozic, který zabírá.
    fn find(&self, t: &[(char, usize, usize, usize)], glued: bool) -> Vec<(usize, usize)> {
        let n = self.runs.len();
        if t.len() < n || (self.kind == Kind::Whole && t.len() != n) {
            return vec![];
        }
        let last = if self.kind == Kind::Inside && !glued { t.len() - n } else { 0 };
        (0..=last)
            .filter(|i| self.runs.iter().zip(&t[*i..]).all(|(p, r)| (r.0 == p.0 && r.1 >= p.1) || (r.0 == ANY && p.1 == 1)))
            .map(|i| (t[i].2, t[i + n - 1].3))
            .collect()
    }
}

fn token(chars: &[char], from: usize, to: usize, glued: bool) -> Token {
    let mut raw = vec![];
    let (mut letters, mut subst, mut one) = (0, 0, false);
    for (i, c) in chars.iter().enumerate().take(to).skip(from) {
        let c = lower(*c);
        if invisible(c) {
            continue;
        }
        if c.is_alphanumeric() || leet(c, 'i').is_some() {
            letters += c.is_alphabetic() as usize;
            subst += leet(c, 'i').is_some() as usize;
            one |= matches!(c, '1' | '!' | '|');
            raw.push((c, i));
        } else if glued && matches!(c, '*' | '#' | '%') {
            raw.push((ANY, i));
        }
    }
    let swap = letters >= subst && letters > 0;
    let folded = if one && swap { &['i', 'l'][..] } else { &['i'][..] }
        .iter()
        .map(|o| {
            let mut v = vec![];
            for (c, i) in &raw {
                match leet(*c, *o).filter(|_| swap) {
                    Some(l) => v.push((l, *i)),
                    None => plain(*c, &mut |c| v.push((c, *i))),
                }
            }
            v
        })
        .collect();
    Token { from, to, folded, raw, cjk: chars[from..to].iter().any(|c| is_cjk(*c)), glued }
}

fn split(chars: &[char]) -> Vec<Token> {
    let inside = |i: usize| {
        let c = chars[i];
        c.is_alphanumeric() || invisible(c) || (leet(c, 'i').is_some() && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric() || leet(*n, 'i').is_some() && *n != '!'))
    };
    let mut spans: Vec<(usize, usize)> = vec![];
    let mut i = 0;
    while i < chars.len() {
        if !inside(i) {
            i += 1;
            continue;
        }
        let (from, cjk) = (i, is_cjk(chars[i]));
        while i < chars.len() && inside(i) && (is_cjk(chars[i]) == cjk || invisible(chars[i])) {
            i += 1;
        }
        spans.push((from, i));
    }
    let mut out: Vec<Token> = spans.iter().map(|s| token(chars, s.0, s.1, false)).collect();
    let single = |s: &(usize, usize)| chars[s.0..s.1].iter().filter(|c| !invisible(**c)).count() == 1;
    // Rozhozená písmena: v u l g, v.u.l.g
    let mut a = 0;
    while a < spans.len() {
        let mut b = a;
        while single(&spans[b]) && b + 1 < spans.len() && single(&spans[b + 1]) && spans[b + 1].0 - spans[b].1 <= 3 {
            b += 1;
        }
        if b > a {
            out.push(token(chars, spans[a].0, spans[b].1, false));
            // Mezera mezi písmeny není písmeno, zástupné znaky by tu jen pletly.
        }
        a = b + 1;
    }
    // Slovo rozdělené jedním znakem uvnitř: vu.lg, v*lg
    let mut a = 0;
    while a < spans.len() {
        let mut b = a;
        while b + 1 < spans.len() && spans[b + 1].0 - spans[b].1 == 1 && !chars[spans[b].1].is_whitespace() {
            b += 1;
        }
        if b > a {
            out.push(token(chars, spans[a].0, spans[b].1, true));
        }
        a = b + 1;
    }
    out
}

impl Default for Filter {
    fn default() -> Self {
        Self::new("")
    }
}

impl Filter {
    /// `extra` jsou další řádky ve stejném tvaru jako `filter.txt` (vlastní slova hostitele).
    pub fn new(extra: &str) -> Self {
        let mut f = Filter { words: vec![], phrases: vec![], allow: vec![] };
        let mut seen = HashSet::new();
        for l in LIST.lines().chain(extra.lines()).map(|l| l.trim().trim_start_matches('\u{feff}')) {
            if l.is_empty() || l.starts_with('#') || !seen.insert(l) {
                continue;
            }
            if let Some(w) = l.strip_prefix('~') {
                f.allow.extend(Pat::parse(&format!("*{w}*")));
            } else if l.contains(char::is_whitespace) {
                let v: Vec<Pat> = l.split_whitespace().filter_map(Pat::parse).collect();
                if v.len() > 1 {
                    f.phrases.push(v);
                }
            } else {
                f.words.extend(Pat::parse(l));
            }
        }
        f
    }

    /// Text se schovanými slovy a počet zásahů.
    pub fn clean(&self, text: &str) -> (String, usize) {
        let mut chars: Vec<char> = text.chars().collect();
        let tokens = split(&chars);
        let mut hide: Vec<(usize, usize)> = vec![];
        for t in &tokens {
            let folded: Vec<_> = t.folded.iter().map(|f| runs(f)).collect();
            let raw = runs(&t.raw);
            let safe: Vec<(usize, usize)> = self.allow.iter().flat_map(|p| folded.iter().flat_map(|f| p.find(f, false))).collect();
            for p in &self.words {
                let hits: Vec<_> = if p.raw { p.find(&raw, t.glued) } else { folded.iter().flat_map(|f| p.find(f, t.glued)).collect() };
                for h in hits {
                    if safe.iter().any(|s| s.0 <= h.0 && h.1 <= s.1) {
                        continue;
                    }
                    // V písmech bez mezer je „slovo“ celá věta, proto jen nalezená část.
                    hide.push(if t.cjk { (h.0, h.1 + 1) } else { (t.from, t.to) });
                }
            }
        }
        let plain: Vec<_> = tokens.iter().filter(|t| !t.glued).collect();
        for ph in &self.phrases {
            for w in plain.windows(ph.len()) {
                if w.windows(2).all(|p| p[1].from >= p[0].to)
                    && ph.iter().zip(w).all(|(p, t)| if p.raw { !p.find(&runs(&t.raw), false).is_empty() } else { t.folded.iter().any(|f| !p.find(&runs(f), false).is_empty()) })
                {
                    hide.push((w[0].from, w[w.len() - 1].to));
                }
            }
        }
        hide.sort();
        let (mut n, mut end) = (0, 0);
        for (a, b) in hide {
            n += (a >= end) as usize;
            end = end.max(b);
            chars[a..b].fill('#');
        }
        (chars.into_iter().collect(), n)
    }

    pub fn is_clean(&self, text: &str) -> bool {
        self.clean(text).1 == 0
    }

    /// Jména nemají mezery, proto se zkouší i rozdělená podle velkých písmen (PepaNovak).
    pub fn name_ok(&self, name: &str) -> bool {
        let mut s = String::new();
        let mut prev = ' ';
        for c in name.chars() {
            if c.is_uppercase() && prev.is_lowercase() || c.is_ascii_digit() && prev.is_alphabetic() {
                s.push(' ');
            }
            s.push(c);
            prev = c;
        }
        self.is_clean(name) && self.is_clean(&s)
    }
}

/// Co má chat udělat se zprávou od hráče, který sprostě mluví opakovaně.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Ok,
    /// Kolik varování ještě zbývá.
    Warn(usize),
    /// Chat se právě vypnul na tolik minut.
    Muted(u64),
}

const STRIKES: usize = 3;
const WINDOW: Duration = Duration::from_secs(120);
const PENALTY: [u64; 4] = [1, 5, 15, 60];

/// Záznam prohřešků jednoho hráče.
#[derive(Default)]
pub struct Record {
    hits: Vec<Instant>,
    until: Option<Instant>,
    times: usize,
}
impl Record {
    /// Zbývající sekundy vypnutého chatu.
    pub fn muted(&self, now: Instant) -> Option<u64> {
        self.until.filter(|u| *u > now).map(|u| (u - now).as_secs() + 1)
    }
    pub fn note(&mut self, dirty: bool, now: Instant) -> Verdict {
        if !dirty {
            return Verdict::Ok;
        }
        self.hits.retain(|h| now.duration_since(*h) < WINDOW);
        self.hits.push(now);
        if self.hits.len() < STRIKES {
            return Verdict::Warn(STRIKES - self.hits.len());
        }
        let min = PENALTY[self.times.min(PENALTY.len() - 1)];
        self.times += 1;
        self.hits.clear();
        self.until = Some(now + Duration::from_secs(min * 60));
        Verdict::Muted(min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_bad_words_in_every_language() {
        let f = Filter::default();
        for s in [
            "ty kurvo", "KURVA!", "to je píča", "do prdele", "jebat to", "zkurvená hra", "spierdalaj", "kurwa mać", "fuck you", "what the FUCKING", "bullshit",
            "eres un cabrón", "hijo de puta", "caralho", "merde alors", "enculé", "Scheiße", "Hurensohn", "vaffanculo", "stronzo", "fokking", "иди нахуй", "пиздец",
            "сука", "блядь", "йобаний", "يا شرموطة", "كس امك", "你这个傻逼", "操你媽", "死ね", "씨발놈아", "병신", "kill yourself",
        ] {
            assert!(f.clean(s).1 > 0, "prošlo: {s}");
        }
    }

    #[test]
    fn sees_through_common_tricks() {
        let f = Filter::default();
        for s in [
            "k u r v a", "k.u.r.v.a", "k - u - r - v - a", "kuuuurva", "kurv4", "ku.rva", "k*rva", "kur\u{200b}va", "fvck", "sh1t", "$hit", "b!tch", "a55hole", "s l u t", "FUUUUCK",
            "ｆｕｃｋ", "сyка", "傻 逼", "n1gg3r", "cočkfuckyou", "s1ut",
        ] {
            assert!(f.clean(s).1 > 0, "prošlo: {s}");
        }
    }

    #[test]
    fn leaves_ordinary_talk_alone() {
        let f = Filter::default();
        for s in [
            "Dobrý den, jednu pizzu prosím!", "Mám pět podkov a koukám na hory", "Jdeme na piknik, máš picnic koš?", "Es gibt eine scharfe Kurve, der Kunde wartet", "Ich aß Pizza",
            "Scunthorpe classic assassin password", "shiitake pizza", "Shiitake a sýr", "I need the box, push-it to the oven", "cucumber, document, circumstance", "Přijel s hitem",
            "sukně a kalhoty", "Mandarinka a kurkuma", "pedal to the metal", "He is a fickle cook", "la vuelta en la curva, el pico de la montaña", "je suis en retard avec la bite d'amarrage",
            "Con las papas y la computadora", "Il negozio è qui, la reputazione conta", "Tenho uma computadora e a reputação", "Ég er með sex bækur", "Pikachu píka", "проверка корабля и сабля", "Небо голубое, хлеб свежий",
            "требую учебник", "妈妈的披萨很好吃", "我在体育馆", "パチンコとロマンコメディ", "死ねない戦い", "보지 마세요", "새끼 고양이", "출시 발표", "قطار نيكول", "1455 7001", "A55 a 4.5", "Analýza peněz",
            "Zmrzlina a smrdí to", "Jebel Ali", "10:15 v 7", "Kokos a kakao", "Mistr Hitchcock", "titanic, sussex, essex", "Kundenservice", "grape drapes", "Pusselbit", "therapist", "skunk", "Můj děda pracuje", "La spada nel fodero",
        ] {
            assert_eq!(f.clean(s), (s.to_string(), 0));
        }
    }

    #[test]
    fn hides_only_the_word_and_counts() {
        let f = Filter::default();
        assert_eq!(f.clean("ty kurvo jedna, fuck!"), ("ty ##### jedna, ####!".into(), 2));
        assert_eq!(f.clean("你这个傻逼吧"), ("你这个##吧".into(), 1));
        assert_eq!(f.clean("no k u r v a"), ("no #########".into(), 1));
        assert_eq!(f.clean(""), (String::new(), 0));
    }

    #[test]
    fn host_words_and_names() {
        let f = Filter::new("# moje\nbramb*\n~bramborák\nzlá věta\n");
        assert!(!f.is_clean("brambora") && f.is_clean("bramborák") && !f.is_clean("to je zlá věta"));
        assert!(f.name_ok("PepaNovak") && f.name_ok("Assassin7") && f.name_ok("Host"));
        assert!(!f.name_ok("PepaKurva") && !f.name_ok("fuck_you") && !f.name_ok("Kurva123") && !f.name_ok("xXFuckXx"));
    }

    #[test]
    fn repeated_swearing_mutes_for_longer_and_longer() {
        let mut r = Record::default();
        let t = Instant::now();
        assert_eq!(r.note(false, t), Verdict::Ok);
        assert_eq!((r.note(true, t), r.note(true, t), r.note(true, t)), (Verdict::Warn(2), Verdict::Warn(1), Verdict::Muted(1)));
        assert_eq!(r.muted(t), Some(61));
        let t = t + Duration::from_secs(61);
        assert_eq!(r.muted(t), None);
        r.note(true, t);
        // Staré prohřešky se zapomenou.
        let t = t + Duration::from_secs(300);
        assert_eq!((r.note(true, t), r.note(true, t), r.note(true, t)), (Verdict::Warn(2), Verdict::Warn(1), Verdict::Muted(5)));
    }
}
