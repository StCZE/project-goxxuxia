//! Editor skriptů: čísla řádků a zvýraznění Lua.

use crate::ui::*;
use eframe::egui::text::LayoutJob;
use eframe::egui::*;

const KEYWORDS: &[&str] = &[
    "and", "break", "continue", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];
const GLOBALS: &[&str] = &[
    "game", "workspace", "script", "Instance", "Vector3", "CFrame", "Color3", "Enum", "wait", "spawn", "delay", "task", "print", "warn", "math", "string", "table", "tick", "time", "pairs",
    "ipairs", "tostring", "tonumber", "type", "pcall", "error",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tok {
    Text,
    Key,
    Global,
    Str,
    Num,
    Comment,
}

/// Rozdělí zdroj na úseky (konec úseku v bajtech, druh).
pub fn scan(s: &str) -> Vec<(usize, Tok)> {
    let b = s.as_bytes();
    let mut out: Vec<(usize, Tok)> = vec![];
    let mut i = 0;
    let long = |i: usize| -> Option<usize> {
        // [[ … ]] nebo [=[ … ]=]
        let eq = b[i + 1..].iter().take_while(|c| **c == b'=').count();
        if b.get(i + 1 + eq) != Some(&b'[') {
            return None;
        }
        let close = format!("]{}]", "=".repeat(eq));
        Some(s[i..].find(&close).map_or(b.len(), |k| i + k + close.len()))
    };
    while i < b.len() {
        let c = b[i];
        let (end, t) = if c == b'-' && b.get(i + 1) == Some(&b'-') {
            let block = (b.get(i + 2) == Some(&b'[')).then(|| long(i + 2)).flatten();
            (block.unwrap_or_else(|| s[i..].find('\n').map_or(b.len(), |k| i + k)), Tok::Comment)
        } else if c == b'[' && long(i).is_some() {
            (long(i).unwrap(), Tok::Str)
        } else if c == b'"' || c == b'\'' {
            let mut k = i + 1;
            while k < b.len() && b[k] != c && b[k] != b'\n' {
                k += 1 + (b[k] == b'\\') as usize;
            }
            let mut k = (k + 1).min(b.len());
            while !s.is_char_boundary(k) {
                k += 1;
            }
            (k, Tok::Str)
        } else if c.is_ascii_digit() {
            (i + b[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'.').count(), Tok::Num)
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let e = i + b[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
            let w = &s[i..e];
            (e, if KEYWORDS.contains(&w) { Tok::Key } else if GLOBALS.contains(&w) { Tok::Global } else { Tok::Text })
        } else {
            (i + s[i..].chars().next().map_or(1, |c| c.len_utf8()), Tok::Text)
        };
        match out.last_mut() {
            Some(l) if l.1 == t && t == Tok::Text => l.0 = end,
            _ => out.push((end, t)),
        }
        i = end;
    }
    out
}

fn color(t: Tok) -> Color32 {
    match t {
        Tok::Text => TEXT,
        Tok::Key => Color32::from_rgb(0x1A, 0x3F, 0xB0),
        Tok::Global => Color32::from_rgb(0x8A, 0x3C, 0xA8),
        Tok::Str => Color32::from_rgb(0xA8, 0x45, 0x12),
        Tok::Num => Color32::from_rgb(0x0B, 0x7A, 0x75),
        Tok::Comment => Color32::from_rgb(0x4C, 0x8A, 0x4C),
    }
}

/// Vrací true, pokud se text změnil.
pub fn editor(ui: &mut Ui, id: u32, text: &mut String) -> bool {
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
    let f = FontId::monospace(14.0);
    let mut layout = |ui: &Ui, s: &dyn TextBuffer, _w: f32| {
        let s = s.as_str();
        let mut job = LayoutJob::default();
        job.wrap.max_width = f32::INFINITY;
        let mut at = 0;
        for (end, t) in scan(s) {
            job.append(&s[at..end], 0.0, TextFormat::simple(f.clone(), color(t)));
            at = end;
        }
        ui.painter().layout_job(job)
    };
    let mut hit = false;
    ScrollArea::both().id_salt(("kod", id)).auto_shrink(false).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let n = text.split('\n').count();
            let nums = (1..=n).map(|i| format!("{i:>4}")).collect::<Vec<_>>().join("\n");
            ui.add_space(4.0);
            ui.add_sized([38.0, 0.0], Label::new(RichText::new(nums).font(FontId::monospace(14.0)).color(Color32::from_gray(160))).wrap_mode(TextWrapMode::Extend));
            let out = TextEdit::multiline(text)
                .id(Id::unique(("skript", id)))
                .code_editor()
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .desired_width(f32::INFINITY)
                .desired_rows(((rect.height() / 17.0) as usize).max(10))
                .layouter(&mut layout)
                .show(ui);
            hit = out.response.changed();
        });
    });
    hit
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scanner_covers_everything() {
        for s in ["", "local x = 5 -- čau", "print(\"žluťoučký \\\" kůň\")", "--[[ blok\n]] y", "a[[text]] [b] 'nedokončeno", "[==[ ]] ]==] 1.5e3", "\"\\"] {
            let v = scan(s);
            assert_eq!(v.last().map_or(0, |x| x.0), s.len(), "{s}");
            assert!(v.iter().all(|x| s.is_char_boundary(x.0)));
        }
        let v = scan("local a = 1");
        assert_eq!((v[0].1, v.last().unwrap().1), (Tok::Key, Tok::Num));
    }
}
