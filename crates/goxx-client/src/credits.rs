//! Autoři a licence souborů, které jsou v hře vložené. Stránka se vyplní sama podle údajů ze Studia.

use crate::i18n::{self, t};
use crate::tr;
use crate::ui::{self, *};
use eframe::egui::{self, *};
use goxx_core::sound::{ClipInfo, License, is_link};
use goxx_core::{Class, Dm, Prop};

/// Jeden soubor a co se o něm má vědět.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub glyph: &'static str,
    pub name: String,
    pub rows: Vec<Row>,
}
#[derive(Debug, PartialEq)]
pub struct Row {
    pub label: &'static str,
    pub text: String,
    pub link: Option<String>,
}

fn row(label: &'static str, text: impl Into<String>) -> Row {
    Row { label, text: text.into(), link: None }
}

fn sound(i: &ClipInfo) -> Entry {
    let l = i.license;
    let mut rows = vec![];
    if !i.author.is_empty() {
        rows.push(row(t("Autor"), &i.author));
    }
    let name = if l.credit() { format!("{} {}", l.title(), i.version) } else { i18n::raw(l.title()).to_string() };
    rows.push(Row { label: t("Licence"), text: name, link: l.link(&i.version) });
    if l != License::Own && is_link(&i.source) {
        rows.push(Row { label: t("Zdroj"), text: String::new(), link: Some(i.source.clone()) });
    }
    // Co na zvuku změnilo Studio, ví program sám; zbytek dopsal autor hry.
    let mut changed = vec![];
    if i.trimmed() && l != License::Own {
        changed.push(i18n::raw("zkráceno").to_string());
    }
    if !i.changes.is_empty() {
        changed.push(i.changes.clone());
    }
    if !changed.is_empty() {
        rows.push(row(t("Změny"), changed.join("; ")));
    }
    Entry { glyph: "♪", name: i.name.clone(), rows }
}

/// Všechny soubory hry, které nepochází z programu.
pub fn of(dm: &Dm) -> Vec<Entry> {
    let mut v = vec![];
    if let Some(l) = dm.get(dm.service(Class::Lighting)).filter(|l| !l.text(Prop::SkyImage).is_empty()) {
        let who: String = l.text(Prop::SkyAuthor).chars().take(60).collect();
        let right = crate::studio::world_tab::RIGHTS.get(l.enumv(Prop::SkyLicense) as usize).copied().unwrap_or("Neznámá");
        let who = if who.trim().is_empty() { "?".into() } else { who };
        v.push(Entry { glyph: "🖼", name: i18n::raw("Obrázek oblohy").into(), rows: vec![row(t("Autor"), who), row(t("Licence"), i18n::raw(right))] });
    }
    v.extend(dm.sounds.iter().map(|c| sound(&c.info)));
    v
}

/// Vypíše soubory; vrací odkaz, který si hráč chce zkopírovat. `dark` = světlé písmo do herní nabídky.
pub fn show(ui: &mut Ui, list: &[Entry], dark: bool) -> Option<String> {
    let (text, dim, fill, line) = if dark { (Color32::WHITE, Color32::from_rgb(0xC4, 0xC9, 0xD0), Color32::from_white_alpha(38), Color32::TRANSPARENT) } else { (TEXT, DIM, CARD, LINE) };
    let mut copy = None;
    if list.is_empty() {
        ui::para(ui, i18n::raw("Autor do téhle hry nevložil žádné cizí soubory. Zvuky a hudbu, které v ní hrají, počítá program sám."), font(15.0), dim);
    }
    for e in list {
        ui::need(ui.ctx(), &format!("{}{}", e.name, e.rows.iter().map(|r| r.text.as_str()).collect::<String>()));
        egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, line)).corner_radius(3.0).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(e.glyph).font(font(18.0)).color(dim));
                ui.add(Label::new(RichText::new(i18n::shown(e.name.clone())).font(bold(17.0)).color(text)).truncate());
            });
            for r in &e.rows {
                ui.horizontal(|ui| {
                    let (q, _) = ui.allocate_exact_size(vec2(92.0, 20.0), Sense::hover());
                    ui::clipped(ui.painter(), q.min, r.label, font(14.0), dim, 90.0, 1);
                    if !r.text.is_empty() {
                        let w = if r.link.is_some() { 190.0 } else { ui.available_width() };
                        ui.scope(|ui| {
                            ui.set_max_width(w);
                            ui.add(Label::new(RichText::new(i18n::shown(r.text.clone())).font(font(14.5)).color(text)).wrap());
                        });
                    }
                    if let Some(l) = &r.link {
                        let s = ui.add(Button::new(RichText::new(t("Kopírovat")).font(font(12.5)).color(TEXT)).fill(Color32::from_gray(if dark { 215 } else { 236 })));
                        ui.add(Label::new(RichText::new(l).font(font(13.5)).color(dim)).truncate()).on_hover_text(l);
                        if s.on_hover_text(tr!("Zkopíruje odkaz {}", l)).clicked() {
                            copy = Some(l.clone());
                        }
                    }
                });
            }
        });
        ui.add_space(if dark { 0.0 } else { 6.0 });
    }
    if !list.is_empty() {
        ui.add_space(4.0);
        ui::para(ui, i18n::raw("Údaje vyplnil ten, kdo soubory do hry vložil, a odpovídá za ně. Ostatní zvuky a hudbu počítá program sám."), font(13.5), dim);
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::*;
    use goxx_core::Value;
    use goxx_core::sound::Clip;

    #[test]
    fn page_says_what_the_author_filled_in() {
        let _g = i18n::test_lock("cs");
        let mut dm = Dm::new();
        assert!(of(&dm).is_empty());
        let base = ClipInfo { name: "Hudba".into(), author: "Ada".into(), source: "https://example.org/a".into(), seconds: 9.0, end: 9.0, ..Default::default() };
        let mut put = |i: ClipInfo| assert!(dm.add_sound(Clip { info: i.clean(), data: Default::default() }));
        put(ClipInfo { license: License::By, version: "3.0".into(), end: 5.0, changes: "přidaná ozvěna".into(), ..base.clone() });
        put(ClipInfo { name: "Dveře".into(), license: License::Own, end: 5.0, ..base.clone() });
        put(ClipInfo { name: "Hrom".into(), license: License::ByNcNd, end: 5.0, ..base.clone() });
        put(ClipInfo { name: "Vítr".into(), license: License::Cc0, author: String::new(), ..base });
        let l = dm.service(Class::Lighting);
        dm.put(l, Prop::SkyImage, Value::Str("x".into()));
        dm.put(l, Prop::SkyAuthor, Value::Str("Eva".into()));
        dm.put(l, Prop::SkyLicense, Value::Enum(2));
        let v = of(&dm);
        let show = |e: &Entry| e.rows.iter().map(|r| format!("{}={}{}", r.label, r.text, r.link.as_deref().map_or(String::new(), |l| format!("<{l}>")))).collect::<Vec<_>>().join("|");
        assert_eq!(show(&v[0]), "Autor=Eva|Licence=CC BY");
        assert_eq!(show(&v[1]), "Autor=Ada|Licence=CC BY 3.0<https://creativecommons.org/licenses/by/3.0/>|Zdroj=<https://example.org/a>|Změny=zkráceno; přidaná ozvěna");
        assert_eq!(show(&v[2]), "Autor=Ada|Licence=Vlastní nahrávka");
        assert_eq!(show(&v[3]), "Autor=Ada|Licence=CC BY-NC-ND 4.0<https://creativecommons.org/licenses/by-nc-nd/4.0/>|Zdroj=<https://example.org/a>");
        assert_eq!(show(&v[4]), "Licence=CC0<https://creativecommons.org/publicdomain/zero/1.0/>|Zdroj=<https://example.org/a>");
    }
}
