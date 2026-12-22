//! Vzhled a drobné prvky uživatelského rozhraní.

use crate::i18n::{self, t};
use crate::tr;
use eframe::egui::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub const BG: Color32 = Color32::from_rgb(0xE6, 0xE8, 0xEB);
pub const CARD: Color32 = Color32::WHITE;
pub const LINE: Color32 = Color32::from_rgb(0xC9, 0xCD, 0xD2);
pub const TEXT: Color32 = Color32::from_rgb(0x21, 0x25, 0x2B);
pub const DIM: Color32 = Color32::from_rgb(0x74, 0x7B, 0x84);
pub const GREEN: Color32 = Color32::from_rgb(0x12, 0xA8, 0x50);
pub const ORANGE: Color32 = Color32::from_rgb(0xF0, 0x7A, 0x22);
pub const RED: Color32 = Color32::from_rgb(0xD1, 0x3B, 0x33);

pub const THEMES: &[(&str, Color32)] = &[
    ("Modrá", Color32::from_rgb(0x14, 0x6F, 0xC4)),
    ("Oranžová", Color32::from_rgb(0xD9, 0x5F, 0x14)),
    ("Fialová", Color32::from_rgb(0x6A, 0x45, 0xB8)),
    ("Zelená", Color32::from_rgb(0x1D, 0x85, 0x4A)),
    ("Grafitová", Color32::from_rgb(0x33, 0x39, 0x42)),
];
pub fn theme(i: usize) -> Color32 {
    THEMES[i.min(THEMES.len() - 1)].1
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Jsou načtená i písma ostatních jazyků (jména a chat hráčů odjinud, výběr jazyka)?
static ALL_SCRIPTS: AtomicBool = AtomicBool::new(false);

/// Poskládá písma pro zvolený jazyk ze systémových písem Windows; jinde poslouží vestavěné.
pub fn set_fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let mut add = |list: &mut Vec<String>, files: &[&str], weight: Option<f32>| {
        // Ze seznamu platí první písmo, které v systému je.
        for file in files {
            let key = format!("{file}{}", weight.unwrap_or(0.0));
            if !f.font_data.contains_key(&key) {
                let Ok(b) = std::fs::read(format!("{dir}\\Fonts\\{file}")) else { continue };
                let mut d = FontData::from_owned(b);
                if let Some(w) = weight.filter(|_| file.starts_with("SegUIVar")) {
                    d.tweak.coords = epaint::text::VariationCoords::new([(b"wght", w)]);
                }
                f.font_data.insert(key.clone(), d.into());
            }
            list.push(key);
            return;
        }
    };
    let (mut n, mut b) = (vec![], vec![]);
    if i18n::rtl() {
        // První písmo nesmí arabštinu umět: mezery a čísla pak oddělí slova a každé se tvaruje zvlášť.
        add(&mut n, &["SegUIVar.ttf", "trebuc.ttf"], Some(400.0));
        add(&mut b, &["SegUIVar.ttf", "trebucbd.ttf"], Some(700.0));
    }
    add(&mut n, &["segoeui.ttf"], None);
    add(&mut b, &["segoeuib.ttf"], None);
    // Ikony (domeček, košík…) bere ze symbolového písma, hned za běžným.
    add(&mut n, &["seguisym.ttf"], None);
    add(&mut b, &["seguisym.ttf"], None);
    // Stejný znak se v čínštině a japonštině píše jinak, písmo proto určuje jazyk.
    let (r, d): (&[&str], &[&str]) = match i18n::lang().code {
        "zh-Hans" => (&["msyh.ttc"], &["msyhbd.ttc", "msyh.ttc"]),
        "zh-Hant" => (&["msjh.ttc", "msyh.ttc"], &["msjhbd.ttc", "msjh.ttc", "msyhbd.ttc"]),
        "ja" => (&["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc", "msyh.ttc"], &["YuGothB.ttc", "meiryob.ttc", "msgothic.ttc", "msyhbd.ttc"]),
        "ko" => (&["malgun.ttf"], &["malgunbd.ttf", "malgun.ttf"]),
        _ => (&[], &[]),
    };
    add(&mut n, r, None);
    add(&mut b, d, None);
    if ALL_SCRIPTS.load(Ordering::Relaxed) {
        for l in [&mut n, &mut b] {
            add(l, &["msyh.ttc", "msjh.ttc"], None);
            add(l, &["malgun.ttf"], None);
        }
    }
    let mono: Vec<String> = f.families.get(&FontFamily::Monospace).cloned().unwrap_or_default().into_iter().chain(n.iter().cloned()).collect();
    for l in [&mut n, &mut b] {
        l.extend(base.iter().cloned());
    }
    f.families.insert(FontFamily::Monospace, mono);
    f.families.insert(FontFamily::Name("bold".into()), b);
    f.families.insert(FontFamily::Proportional, n);
    ctx.set_fonts(f);
}

/// Načte písma ostatních jazyků, jakmile je text potřebuje. Mají přes 30 MB, proto ne hned při startu.
pub fn need(ctx: &Context, s: &str) {
    if !ALL_SCRIPTS.load(Ordering::Relaxed) && s.chars().any(|c| matches!(c as u32, 0x1100..=0x11FF | 0x2E80..=0xD7FF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)) {
        ALL_SCRIPTS.store(true, Ordering::Relaxed);
        set_fonts(ctx);
        ctx.request_repaint();
    }
}

/// Výběr jazyka; vrací true po změně.
pub fn language(ui: &mut Ui, code: &mut String, width: f32) -> bool {
    need(ui.ctx(), "日本語");
    let before = code.clone();
    ComboBox::from_id_salt("jazyk").width(width).height(420.0).selected_text(i18n::lang().name).show_ui(ui, |ui| {
        for l in i18n::LANGS {
            ui.selectable_value(code, l.code.to_string(), l.name);
        }
    });
    if *code == before {
        return false;
    }
    i18n::set(code);
    set_fonts(ui.ctx());
    ui.ctx().request_repaint();
    true
}

/// Odstavec přes celou šířku. Text přichází v pořadí čtení (`i18n::raw`), arabština se láme zvlášť a zarovná vpravo.
pub fn para(ui: &mut Ui, text: &str, f: FontId, c: Color32) -> Response {
    if !i18n::rtl() || !text.chars().any(i18n::is_arabic) {
        return ui.add(Label::new(RichText::new(text).font(f).color(c)).wrap());
    }
    let w = ui.available_width().min(ui.max_rect().width());
    let p = ui.painter().clone();
    let lines: Vec<_> = i18n::wrap_rtl(text, w, |s| p.layout_no_wrap(s.into(), f.clone(), c).size().x).into_iter().map(|l| p.layout_no_wrap(l, f.clone(), c)).collect();
    let (r, resp) = ui.allocate_exact_size(vec2(w, lines.iter().map(|g| g.size().y).sum()), Sense::hover());
    let mut y = r.top();
    for g in lines {
        let h = g.size().y;
        p.galley(pos2(r.right() - g.size().x, y), g, c);
        y += h;
    }
    resp
}

pub fn setup(ctx: &Context) {
    set_fonts(ctx);
    ctx.set_theme(Theme::Light);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Body, font(15.0));
        s.text_styles.insert(TextStyle::Button, font(15.0));
        s.text_styles.insert(TextStyle::Small, font(12.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.5));
        s.text_styles.insert(TextStyle::Heading, font(26.0));
        s.interaction.selectable_labels = false;
        for w in [&mut s.visuals.widgets.inactive, &mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active] {
            w.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0xA9, 0xB0, 0xB8));
        }
        s.visuals.panel_fill = BG;
        s.visuals.window_corner_radius = CornerRadius::same(4);
        s.spacing.scroll = style::ScrollStyle::solid();
    });
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    Blue,
    Green,
    Orange,
    Red,
}

pub fn button(ui: &mut Ui, text: &str, kind: Kind) -> Response {
    button_sized(ui, text, kind, vec2(0.0, 32.0), 15.0)
}

/// Text na jeden řádek; když se do šířky nevejde, písmo se zmenší.
pub fn fit(p: &Painter, s: &str, f: FontId, w: f32, c: Color32) -> std::sync::Arc<Galley> {
    let g = p.layout_no_wrap(s.into(), f.clone(), c);
    if g.size().x <= w { g } else { p.layout_no_wrap(s.into(), FontId::new((f.size * w / g.size().x).max(9.0), f.family), c) }
}

pub fn button_sized(ui: &mut Ui, text: &str, kind: Kind, min: Vec2, size: f32) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), bold(size), Color32::PLACEHOLDER);
    button_galley(ui, text, g, kind, min)
}
/// Tlačítko s pevnou šířkou; delší text se do něj zmenší.
pub fn button_fit(ui: &mut Ui, text: &str, kind: Kind, dim: Vec2, size: f32) -> Response {
    let g = fit(ui.painter(), text, bold(size), dim.x - 26.0, Color32::PLACEHOLDER);
    button_galley(ui, text, g, kind, dim)
}
fn button_galley(ui: &mut Ui, text: &str, g: std::sync::Arc<Galley>, kind: Kind, min: Vec2) -> Response {
    let want = vec2((g.size().x + 26.0).max(min.x), min.y);
    let (r, resp) = ui.allocate_exact_size(want, Sense::click());
    let on = ui.is_enabled();
    let fill = match kind {
        Kind::Plain => Color32::WHITE,
        Kind::Blue => Color32::from_rgb(0x1E, 0x88, 0xE0),
        Kind::Green => GREEN,
        Kind::Orange => ORANGE,
        Kind::Red => RED,
    };
    let hov = resp.hovered() && on;
    let down = resp.is_pointer_button_down_on();
    let fill = if down { shade(fill, 0.88) } else if hov { if kind == Kind::Plain { Color32::from_rgb(0xF0, 0xF4, 0xF8) } else { shade(fill, 1.12) } } else { fill };
    let fill = if on { fill } else { fill.gamma_multiply(0.45) };
    ui.painter().rect_filled(r, 3.0, fill);
    if kind == Kind::Plain {
        ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    }
    let c = if kind == Kind::Plain { if on { TEXT } else { DIM } } else { Color32::WHITE };
    ui.painter().galley_with_override_text_color(r.center() - g.size() * 0.5, g, c);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, text));
    if hov { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

pub fn shade(c: Color32, k: f32) -> Color32 {
    let f = |v: u8| (v as f32 * k).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}
pub fn col(c: [f32; 3]) -> Color32 {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(f(c[0]), f(c[1]), f(c[2]))
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new().fill(CARD).stroke(Stroke::new(1.0, LINE)).corner_radius(3.0).inner_margin(14.0).show(ui, add).inner
}

/// Nadpis sekce; vrací true po kliknutí na „Zobrazit vše".
pub fn section(ui: &mut Ui, title: &str, more: bool) -> bool {
    ui.add_space(10.0);
    let mut hit = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(font(24.0)).color(TEXT));
        if more {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| hit = button(ui, t("Zobrazit vše"), Kind::Plain).clicked());
        }
    });
    ui.add_space(4.0);
    hit
}

/// Zkrátí text na danou šířku a vykreslí ho; vrátí výšku.
pub fn clipped(p: &Painter, at: Pos2, text: &str, f: FontId, c: Color32, w: f32, rows: usize) -> f32 {
    let mut job = text::LayoutJob::simple(text.into(), f, c, w);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(at, g, c);
    h
}

pub struct Tile<'a> {
    pub tex: Option<TextureId>,
    pub title: &'a str,
    pub line: String,
    pub line_color: Color32,
    pub tag: Option<(String, Color32)>,
    pub size: Vec2,
}

pub fn tile(ui: &mut Ui, t: Tile) -> Response {
    let (r, resp) = ui.allocate_exact_size(t.size + vec2(0.0, 66.0), Sense::click());
    if !ui.is_rect_visible(r) {
        return resp;
    }
    let p = ui.painter();
    let hov = resp.hovered();
    p.add(epaint::Shadow { offset: [0, if hov { 4 } else { 1 }], blur: if hov { 12 } else { 3 }, spread: 0, color: Color32::from_black_alpha(if hov { 70 } else { 40 }) }.as_shape(r, 3.0));
    p.rect_filled(r, 3.0, CARD);
    let img = Rect::from_min_size(r.min, t.size);
    picture(p, img, t.tex, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 });
    if let Some((s, c)) = t.tag {
        let g = p.layout_no_wrap(s, bold(12.0), Color32::WHITE);
        let b = Rect::from_min_size(img.left_top() + vec2(6.0, 6.0), g.size() + vec2(12.0, 4.0));
        p.rect_filled(b, 3.0, c);
        p.galley(b.min + vec2(6.0, 2.0), g, Color32::WHITE);
    }
    let h = clipped(p, img.left_bottom() + vec2(8.0, 6.0), t.title, bold(14.0), TEXT, t.size.x - 16.0, 2);
    let y = (6.0 + h + 1.0).min(44.0);
    clipped(p, img.left_bottom() + vec2(8.0, y), &t.line, font(13.0), t.line_color, t.size.x - 16.0, 1);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, t.title));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn picture(p: &Painter, r: Rect, tex: Option<TextureId>, round: impl Into<CornerRadius>) {
    match tex {
        Some(t) => {
            let mut s = epaint::RectShape::filled(r, round, Color32::WHITE);
            s.brush = Some(epaint::Brush { fill_texture_id: t, uv: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)) }.into());
            p.add(s);
        }
        None => {
            p.rect_filled(r, round, Color32::from_rgb(0xD5, 0xD9, 0xDE));
        }
    }
}

/// Vlastní znak: kostka otočená rohem k divákovi s písmenem G.
pub fn logo(p: &Painter, c: Pos2, r: f32, light: bool) {
    let v = |x: f32, y: f32| c + vec2(x, y) * r;
    let (a, b, d) = (vec2(0.87, 0.5), vec2(0.0, 1.0), vec2(-0.87, 0.5));
    let o = v(0.0, 0.0);
    let q = |x: Vec2| c + x * r;
    let top = [q(-b), q(vec2(0.87, -0.5)), o, q(vec2(-0.87, -0.5))];
    let left = [q(vec2(-0.87, -0.5)), o, q(b), q(d)];
    let right = [o, q(vec2(0.87, -0.5)), q(a), q(b)];
    let base = if light { [Color32::WHITE, Color32::from_rgb(0xDD, 0xE8, 0xF4), Color32::from_rgb(0xBB, 0xCF, 0xE4)] } else { [Color32::from_rgb(0xFF, 0xA9, 0x4D), ORANGE, Color32::from_rgb(0xC2, 0x55, 0x10)] };
    for (pts, col) in [(top, base[0]), (left, base[1]), (right, base[2])] {
        p.add(Shape::convex_polygon(pts.to_vec(), col, Stroke::NONE));
    }
    // G na levé stěně, zkosené s ní.
    let ink = if light { ORANGE } else { Color32::WHITE };
    let f = |x: f32, y: f32| c + vec2(-0.87 + 0.87 * x, -0.5 + 0.5 * x + y) * r;
    let pts = [(0.76, 0.24), (0.26, 0.24), (0.26, 0.78), (0.76, 0.78), (0.76, 0.52), (0.52, 0.52)].map(|(x, y)| f(x, y));
    p.add(Shape::line(pts.to_vec(), Stroke::new(r * 0.17, ink)));
}

/// Mince vlastní měny.
pub fn coin(p: &Painter, c: Pos2, r: f32) {
    p.circle_filled(c, r, Color32::from_rgb(0xC9, 0x8A, 0x12));
    p.circle_filled(c, r * 0.84, Color32::from_rgb(0xFF, 0xCB, 0x3D));
    p.text(c, Align2::CENTER_CENTER, "G", bold(r * 1.35), Color32::from_rgb(0x8A, 0x59, 0x05));
}


/// Krátký zápis čísla: 18400 → „18,4 tis.“ nebo „18.4K“ podle jazyka.
pub fn number(n: f64) -> String {
    let a = n.abs();
    let (dot, units) = i18n::number_style();
    let trim = |t: String| if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').replace('.', &dot.to_string()) } else { t };
    let short = |v: f64, s: &str| {
        let t = if v.abs() < 10.0 { format!("{v:.2}") } else if v.abs() < 100.0 { format!("{v:.1}") } else { format!("{v:.0}") };
        trim(t) + s
    };
    if a >= 1e9 {
        short(n / 1e9, units[2])
    } else if a >= 1e6 {
        short(n / 1e6, units[1])
    } else if a >= 1e4 {
        short(n / 1e3, units[0])
    } else if n.fract() == 0.0 {
        format!("{n:.0}")
    } else {
        trim(format!("{n:.1}"))
    }
}

pub fn duration(s: u64) -> String {
    if s < 60 { t("méně než minuta").into() } else if s < 3600 { tr!("{} min", s / 60) } else { tr!("{} h {} min", s / 3600, s % 3600 / 60) }
}

pub fn ago(when: u64) -> String {
    i18n::shown(ago_raw(when))
}
/// Totéž v pořadí čtení, pro vložení do dalšího textu.
pub fn ago_raw(when: u64) -> String {
    let d = crate::profile::now().saturating_sub(when);
    let (key, n) = match d {
        0..60 => ("před chvílí", 0),
        60..3600 => ("před {} min", d / 60),
        3600..86400 => ("před {} h", d / 3600),
        86400..172800 => ("včera", 0),
        _ => ("před {} dny", d / 86400),
    };
    i18n::fill(i18n::raw(key), &[&n])
}

/// Číslo pro identifikaci prvku z libovolného klíče.
pub fn hash(v: &impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// Text s tmavým obrysem, čitelný nad 3D scénou.
pub fn outlined(p: &Painter, at: Pos2, anchor: Align2, text: &str, f: FontId, c: Color32) -> Rect {
    let g = p.layout_no_wrap(text.into(), f, Color32::PLACEHOLDER);
    let r = anchor.anchor_size(at, g.size());
    let dark = Color32::from_black_alpha((c.a() as f32 * 0.65) as u8);
    for o in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0), vec2(1.0, 1.0)] {
        p.galley_with_override_text_color(r.min + o, g.clone(), dark);
    }
    p.galley_with_override_text_color(r.min, g, c);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        let g = i18n::test_lock("cs");
        assert_eq!(number(950.0), "950");
        assert_eq!(number(12.5), "12,5");
        assert_eq!(number(18400.0), "18,4 tis.");
        assert_eq!(number(100000.0), "100 tis.");
        assert_eq!(number(2_500_000.0), "2,5 mil.");
        drop(g);
        let _g = i18n::test_lock("en");
        assert_eq!(number(18400.0), "18.4K");
        assert_eq!(number(12.5), "12.5");
        i18n::set("cs");
        assert_eq!(Color32::WHITE, shade(Color32::WHITE, 1.5));
    }
}
