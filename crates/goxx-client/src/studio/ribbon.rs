//! Pás karet, panel objektů a příkazový řádek Studia.

use super::land::WORLDS;
use super::*;
use goxx_core::math::rgb;

pub const TABS: [&str; 4] = ["Domů", "Model", "Krajina", "Zobrazení"];
/// Názvy materiálů ve stejném pořadí jako `dm::MATERIALS`.
pub const SURFACES: [&str; 18] = ["Plast", "Hladký plast", "Dřevo", "Tráva", "Cihly", "Beton", "Kov", "Neon", "Led", "Sklo", "Písek", "Břidlice", "Láva", "Voda", "Skála", "Hlína", "Sníh", "Listí"];
/// Druhy krajiny ve stejném pořadí jako `terrain::LANDS`.
pub const KINDS: [&str; 5] = ["Louka", "Kopce", "Hory", "Ostrov", "Souostroví"];
const INK: Color32 = Color32::from_rgb(0x3B, 0x42, 0x4C);
const EDGE: Color32 = Color32::from_rgb(0xCF, 0xD4, 0xDA);
const HOT: Color32 = Color32::from_rgb(0xDC, 0xEB, 0xF9);
const ON: Color32 = Color32::from_rgb(0xBC, 0xDC, 0xF7);
const BLUE: Color32 = Color32::from_rgb(0x3A, 0x86, 0xD0);
/// Barvy rychlého výběru, stejné sytosti po sloupcích.
const SWATCHES: [u32; 32] = [
    0xFFFFFF, 0xC9CED4, 0x8A929B, 0x565D66, 0x2E333A, 0x14161A, 0x6B4429, 0xA9703C, 0xE0533D, 0xF07A22, 0xF9B233, 0xFFE05C, 0xA8D94A, 0x5BAA46, 0x1E7A46, 0x3CC6B0,
    0x54B8F0, 0x2E6FB5, 0x2F3B57, 0x6A45B8, 0xC05BD0, 0xF26FA0, 0x8C2F39, 0xF2C9A0, 0xD8C29A, 0x9AC6A0, 0xB8E0F2, 0xF6C6D6, 0xFF5A1F, 0x00E5C8, 0xFFF36B, 0xB05CFF,
];

#[derive(Clone, Copy)]
pub enum Ico {
    Glyph(&'static str, Color32),
    Clipboard,
    Arrow,
    Move,
    Scale,
    Rotate,
    Box,
    Cube(Color32),
    Ball,
    Cylinder,
    Wedge,
    Plate,
    Swatch(Color32),
    Texture(Color32),
    Play,
    Stop,
    Hill(u8),
}

pub fn draw(p: &Painter, r: Rect, ico: Ico) {
    let (c, s) = (r.center(), r.height() * 0.5);
    let v = |x: f32, y: f32| c + vec2(x, y) * s;
    let poly = |pts: &[(f32, f32)], col: Color32| p.add(Shape::convex_polygon(pts.iter().map(|q| v(q.0, q.1)).collect(), col, Stroke::NONE));
    let line = |a: (f32, f32), b: (f32, f32), w: f32, col: Color32| p.line_segment([v(a.0, a.1), v(b.0, b.1)], Stroke::new(w * s, col));
    match ico {
        Ico::Glyph(g, col) => {
            p.text(c, Align2::CENTER_CENTER, g, font(s * 1.75), col);
        }
        Ico::Clipboard => {
            p.rect_filled(Rect::from_center_size(v(0.0, 0.08), vec2(1.4, 1.7) * s), s * 0.12, Color32::from_rgb(0xB9, 0x82, 0x4A));
            p.rect_filled(Rect::from_center_size(v(0.0, 0.14), vec2(1.1, 1.35) * s), 0.0, Color32::WHITE);
            p.rect_filled(Rect::from_center_size(v(0.0, -0.78), vec2(0.7, 0.32) * s), s * 0.1, INK);
            for y in [-0.2, 0.12, 0.44] {
                line((-0.35, y), (0.35, y), 0.08, EDGE);
            }
        }
        Ico::Arrow => {
            poly(&[(-0.5, -0.9), (0.55, 0.12), (-0.5, 0.5)], BLUE);
            line((-0.1, 0.1), (0.3, 0.85), 0.26, BLUE);
        }
        Ico::Move => {
            line((-0.75, 0.0), (0.75, 0.0), 0.16, BLUE);
            line((0.0, -0.75), (0.0, 0.75), 0.16, BLUE);
            for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                poly(&[(x, y), (x * 0.6 + y * 0.3, y * 0.6 + x * 0.3), (x * 0.6 - y * 0.3, y * 0.6 - x * 0.3)], BLUE);
            }
        }
        Ico::Scale => {
            p.rect_filled(Rect::from_min_max(v(-0.9, 0.05), v(-0.05, 0.9)), 0.0, BLUE);
            p.rect_stroke(Rect::from_min_max(v(-0.9, -0.9), v(0.9, 0.9)), 0.0, Stroke::new(s * 0.1, BLUE.gamma_multiply(0.6)), StrokeKind::Inside);
            line((0.0, 0.0), (0.5, -0.5), 0.14, INK);
            poly(&[(0.75, -0.75), (0.2, -0.65), (0.65, -0.2)], INK);
        }
        Ico::Rotate => {
            let pts: Vec<Pos2> = (0..=22).map(|i| (i as f32 / 22.0 * 5.0 - 0.9).sin_cos()).map(|(y, x)| v(x * 0.72, y * 0.72)).collect();
            p.add(Shape::line(pts, Stroke::new(s * 0.17, BLUE)));
            poly(&[(0.1, -0.95), (0.92, -0.8), (0.45, -0.15)], BLUE);
        }
        Ico::Box => {
            let k = Color32::from_rgb(0xC9, 0x8F, 0x4E);
            poly(&[(-0.85, -0.15), (0.85, -0.15), (0.7, 0.9), (-0.7, 0.9)], k);
            for (x, y, col) in [(-0.4, -0.45, RED), (0.05, -0.62, BLUE), (0.48, -0.4, GREEN)] {
                p.rect_filled(Rect::from_center_size(v(x, y), vec2(0.42, 0.5) * s), 0.0, col);
            }
            poly(&[(-0.92, -0.2), (0.92, -0.2), (0.88, 0.12), (-0.88, 0.12)], shade(k, 0.8));
        }
        Ico::Cube(k) => {
            poly(&[(0.0, -0.95), (0.85, -0.5), (0.0, -0.05), (-0.85, -0.5)], shade(k, 1.25));
            poly(&[(-0.85, -0.5), (0.0, -0.05), (0.0, 0.95), (-0.85, 0.5)], k);
            poly(&[(0.0, -0.05), (0.85, -0.5), (0.85, 0.5), (0.0, 0.95)], shade(k, 0.72));
        }
        Ico::Ball => {
            p.circle_filled(c, s * 0.85, BLUE);
            p.circle_filled(v(-0.25, -0.3), s * 0.3, shade(BLUE, 1.5));
        }
        Ico::Cylinder => {
            p.rect_filled(Rect::from_min_max(v(-0.65, -0.55), v(0.65, 0.6)), 0.0, BLUE);
            p.add(epaint::EllipseShape::filled(v(0.0, 0.6), vec2(0.65, 0.28) * s, BLUE));
            p.add(epaint::EllipseShape::filled(v(0.0, -0.55), vec2(0.65, 0.28) * s, shade(BLUE, 1.35)));
        }
        Ico::Wedge => {
            poly(&[(-0.9, 0.65), (0.45, 0.75), (0.45, -0.7)], BLUE);
            poly(&[(0.45, -0.7), (0.92, -0.45), (0.92, 0.5), (0.45, 0.75)], shade(BLUE, 0.72));
        }
        Ico::Plate => {
            poly(&[(0.0, -0.45), (0.95, 0.0), (0.0, 0.45), (-0.95, 0.0)], shade(BLUE, 1.25));
            poly(&[(-0.95, 0.0), (0.0, 0.45), (0.0, 0.7), (-0.95, 0.25)], BLUE);
            poly(&[(0.0, 0.45), (0.95, 0.0), (0.95, 0.25), (0.0, 0.7)], shade(BLUE, 0.72));
        }
        Ico::Swatch(k) => {
            p.rect_filled(Rect::from_center_size(c, Vec2::splat(1.6 * s)), s * 0.1, k);
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(1.6 * s)), s * 0.1, Stroke::new(1.0, INK), StrokeKind::Inside);
        }
        Ico::Texture(k) => {
            let q = Rect::from_center_size(c, Vec2::splat(1.6 * s));
            p.rect_filled(q, s * 0.1, k);
            for (i, y) in [-0.4, 0.0, 0.4].into_iter().enumerate() {
                line((-0.8, y), (0.8, y), 0.07, shade(k, 0.7));
                let x = if i % 2 == 0 { -0.2 } else { 0.3 };
                line((x, y - 0.4), (x, y), 0.07, shade(k, 0.7));
            }
        }
        Ico::Play => {
            poly(&[(-0.6, -0.85), (0.85, 0.0), (-0.6, 0.85)], GREEN);
        }
        Ico::Stop => {
            p.rect_filled(Rect::from_center_size(c, Vec2::splat(1.3 * s)), 1.0, RED);
        }
        Ico::Hill(n) => {
            let g = Color32::from_rgb(0x5B, 0xAA, 0x46);
            match n {
                0 => {
                    poly(&[(-1.0, 0.35), (1.0, 0.35), (1.0, 0.75), (-1.0, 0.75)], g);
                }
                1 => {
                    poly(&[(-1.0, 0.75), (-0.7, 0.1), (-0.35, -0.1), (0.0, 0.1), (0.4, 0.75)], g);
                    poly(&[(-0.2, 0.75), (0.15, -0.1), (0.5, -0.4), (0.8, -0.1), (1.0, 0.75)], shade(g, 0.8));
                }
                2 => {
                    poly(&[(-1.0, 0.75), (-0.35, -0.5), (0.3, 0.75)], Color32::from_gray(140));
                    poly(&[(-0.35, 0.75), (0.35, -0.9), (1.0, 0.75)], Color32::from_gray(115));
                    poly(&[(0.12, -0.36), (0.35, -0.9), (0.57, -0.36)], Color32::WHITE);
                }
                3 => {
                    poly(&[(-1.0, 0.3), (1.0, 0.3), (1.0, 0.8), (-1.0, 0.8)], Color32::from_rgb(0x3D, 0x9A, 0xE0));
                    poly(&[(-0.7, 0.3), (-0.3, -0.2), (0.2, -0.3), (0.7, 0.3)], g);
                }
                _ => {
                    poly(&[(-1.0, 0.0), (1.0, 0.0), (1.0, 0.85), (-1.0, 0.85)], Color32::from_rgb(0x3D, 0x9A, 0xE0));
                    poly(&[(-0.95, 0.05), (-0.6, -0.45), (-0.2, 0.05)], g);
                    poly(&[(0.1, 0.0), (0.45, -0.6), (0.95, 0.0)], g);
                    poly(&[(-0.5, 0.6), (-0.1, 0.2), (0.4, 0.6)], shade(g, 0.85));
                }
            }
        }
    }
}

/// Velké tlačítko: obrázek nahoře, popisek dole.
fn big(ui: &mut Ui, ico: Ico, text: &str, on: bool) -> Response {
    let c = if ui.is_enabled() { INK } else { Color32::from_gray(170) };
    let g = ui.painter().layout_no_wrap(text.into(), font(12.5), c);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 10.0).max(48.0), 62.0), Sense::click());
    back(ui, r, &resp, on);
    let q = Rect::from_center_size(r.center_top() + vec2(0.0, 23.0), Vec2::splat(30.0));
    let mut p = ui.painter().clone();
    if !ui.is_enabled() {
        p.set_opacity(0.4);
    }
    draw(&p, q, ico);
    ui.painter().galley(pos2(r.center().x - g.size().x * 0.5, r.bottom() - 19.0), g, c);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    resp
}

/// Malé tlačítko v řádku: obrázek a popisek vedle sebe.
fn small(ui: &mut Ui, ico: Ico, text: &str, on: bool) -> Response {
    let c = if ui.is_enabled() { INK } else { Color32::from_gray(170) };
    let g = ui.painter().layout_no_wrap(text.into(), font(12.5), c);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 27.0, 20.0), Sense::click());
    back(ui, r, &resp, on);
    let mut p = ui.painter().clone();
    if !ui.is_enabled() {
        p.set_opacity(0.4);
    }
    draw(&p, Rect::from_center_size(r.left_center() + vec2(12.0, 0.0), Vec2::splat(15.0)), ico);
    ui.painter().galley(pos2(r.left() + 23.0, r.center().y - g.size().y * 0.5), g, c);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    resp
}

fn back(ui: &Ui, r: Rect, resp: &Response, on: bool) {
    if on || (resp.hovered() && ui.is_enabled()) {
        ui.painter().rect_filled(r, 2.0, if on { ON } else { HOT });
        ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_rgb(0x9C, 0xC4, 0xE8)), StrokeKind::Inside);
    }
}

fn group<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let top = ui.cursor().min;
    let out = ui
        .vertical(|ui| {
            ui.set_min_height(64.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 1.0);
                add(ui)
            })
            .inner
        })
        .inner;
    let right = ui.min_rect().right();
    let g = ui.painter().layout_no_wrap(title.into(), font(11.5), DIM);
    ui.painter().galley(pos2(((top.x + right) * 0.5 - g.size().x * 0.5).max(top.x), top.y + 65.0), g, DIM);
    ui.add_space(5.0);
    let x = right + 5.0;
    ui.painter().line_segment([pos2(x, top.y), pos2(x, top.y + 80.0)], Stroke::new(1.0, EDGE));
    ui.add_space(6.0);
    out
}

/// Titulek ukotveného panelu; vrací true po kliknutí na křížek.
pub fn dock_title(ui: &mut Ui, text: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, Color32::from_rgb(0xE3, 0xE7, 0xEB));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, font(12.5), INK);
    let x = Rect::from_center_size(r.right_center() - vec2(12.0, 0.0), Vec2::splat(17.0));
    let resp = ui.interact(x, ui.scope_id().with(("zavrit", text)), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(x, 2.0, Color32::from_rgb(0xD0, 0xD6, 0xDC));
    }
    for s in [-1.0, 1.0] {
        ui.painter().line_segment([x.center() + vec2(-3.5, -3.5 * s), x.center() + vec2(3.5, 3.5 * s)], Stroke::new(1.4, INK));
    }
    resp.clicked()
}

impl Studio {
    /// Horní řádek se záložkami. Vrací true, když se má Studio zavřít.
    pub(super) fn tab_row(&mut self, ui: &mut Ui, store: &mut Store) -> bool {
        let mut close = false;
        let testing = self.testing();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.menu_button(RichText::new(t("Soubor")).font(bold(13.5)), |ui| {
                if ui.add_enabled(!testing, Button::new(t("Uložit")).shortcut_text("Ctrl+S")).clicked() {
                    self.save(store);
                    ui.close();
                }
                if ui.add_enabled(!testing, Button::new(t("Údaje o hře"))).clicked() {
                    self.meta_open = true;
                    ui.close();
                }
                ui.separator();
                if ui.button(t("Zpět na stránky")).clicked() {
                    close = true;
                    ui.close();
                }
            });
            ui.add_enabled_ui(!testing, |ui| {
                if small(ui, Ico::Glyph("💾", BLUE), "", false).on_hover_text(format!("{} (Ctrl+S)", t("Uložit"))).clicked() {
                    self.save(store);
                }
                ui.add_enabled_ui(!self.undo.is_empty(), |ui| {
                    if small(ui, Ico::Glyph("↶", BLUE), "", false).on_hover_text(format!("{} (Ctrl+Z)", t("Zpět"))).clicked() {
                        self.step(true);
                    }
                });
                ui.add_enabled_ui(!self.redo.is_empty(), |ui| {
                    if small(ui, Ico::Glyph("↷", BLUE), "", false).on_hover_text(format!("{} (Ctrl+Y)", t("Znovu"))).clicked() {
                        self.step(false);
                    }
                });
            });
            ui.add_space(10.0);
            for (i, name) in TABS.iter().enumerate() {
                let on = self.ribbon == i;
                let g = ui.painter().layout_no_wrap(t(name).to_uppercase(), if on { bold(12.5) } else { font(12.5) }, if on { BLUE } else { INK });
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 25.0), Sense::click());
                if on || resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, if on { Color32::WHITE } else { HOT });
                }
                ui.painter().galley(r.center() - g.size() * 0.5, g, INK);
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, t(name)));
                if resp.clicked() {
                    self.ribbon = i;
                    if i != 2 {
                        self.brush = None;
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(i18n::shown(format!("{}{}", self.dm.meta.title, if self.dirty { " *" } else { "" }))).font(font(13.0)).color(DIM));
            });
        });
        close
    }

    pub(super) fn ribbon(&mut self, ui: &mut Ui, store: &mut Store) {
        ScrollArea::horizontal().id_salt("pas").show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.set_min_height(84.0);
                let edit = !self.testing();
                ui.add_enabled_ui(edit, |ui| match self.ribbon {
                    0 => self.home_tab(ui),
                    1 => self.model_tab(ui),
                    2 => self.land_tab(ui),
                    _ => self.view_tab(ui),
                });
                self.test_group(ui, store);
            });
        });
    }

    fn test_group(&mut self, ui: &mut Ui, store: &mut Store) {
        let on = self.testing();
        group(ui, t("Zkouška"), |ui| {
            ui.add_enabled_ui(!on, |ui| {
                if big(ui, Ico::Play, t("Zkusit"), false).on_hover_text("F5").clicked() {
                    self.start_test(store);
                }
            });
            ui.add_enabled_ui(on, |ui| {
                if big(ui, Ico::Stop, t("Zastavit"), false).on_hover_text("F5").clicked() {
                    let ctx = ui.ctx().clone();
                    self.stop_test(store, &ctx);
                }
            });
        });
    }

    fn home_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_top(|ui| {
            let some = !self.sel.is_empty();
            group(ui, t("Schránka"), |ui| {
                ui.add_enabled_ui(!self.clip.is_empty(), |ui| {
                    if big(ui, Ico::Clipboard, t("Vložit"), false).on_hover_text("Ctrl+V").clicked() {
                        self.paste(None);
                    }
                });
                ui.add_enabled_ui(some, |ui| {
                    ui.vertical(|ui| {
                        if small(ui, Ico::Glyph("❏", INK), t("Kopírovat"), false).on_hover_text("Ctrl+C").clicked() {
                            self.copy();
                        }
                        if small(ui, Ico::Glyph("✂", INK), t("Vyjmout"), false).on_hover_text("Ctrl+X").clicked() {
                            self.copy();
                            self.delete();
                        }
                        if small(ui, Ico::Glyph("❐", INK), t("Duplikovat"), false).on_hover_text("Ctrl+D").clicked() {
                            self.duplicate();
                        }
                    });
                });
            });
            self.tools_group(ui);
            group(ui, t("Přidat"), |ui| {
                let b = big(ui, Ico::Box, t("Stavebnice"), false);
                Popup::menu(&b).show(|ui| {
                    for (i, (n, _)) in KITS.iter().enumerate() {
                        if ui.button(t(n)).clicked() {
                            self.tab = None;
                            self.insert_kit(i);
                        }
                    }
                });
                let b = big(ui, Ico::Cube(self.paint_color()), t("Díl"), false);
                Popup::menu(&b).show(|ui| {
                    for (n, ico, class, shape, size) in shapes() {
                        if small(ui, ico, t(n), false).clicked() {
                            self.tab = None;
                            self.insert_part(class, shape, size);
                            ui.close();
                        }
                    }
                });
            });
            self.edit_group(ui);
            self.brush_group(ui, true);
        });
    }

    fn tools_group(&mut self, ui: &mut Ui) {
        group(ui, t("Nástroje"), |ui| {
            for (tool, ico, n, key) in [(Tool::Select, Ico::Arrow, "Výběr", "1"), (Tool::Move, Ico::Move, "Posun", "2"), (Tool::Scale, Ico::Scale, "Velikost", "3"), (Tool::Rotate, Ico::Rotate, "Otočení", "4")] {
                if big(ui, ico, t(n), self.tool == tool && self.brush.is_none()).on_hover_text(key).clicked() {
                    self.tool = tool;
                    self.brush = None;
                }
            }
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    draw(ui.painter(), Rect::from_center_size(ui.cursor().left_center() + vec2(9.0, 0.0), Vec2::splat(13.0)), Ico::Move);
                    ui.add_space(20.0);
                    let name = |s: f32| if s > 0.0 { ui::number(s as f64) } else { t("Volně").into() };
                    ComboBox::from_id_salt("krok").width(66.0).selected_text(name(self.snap)).show_ui(ui, |ui| {
                        for s in [0.0, 0.2, 0.5, 1.0, 2.0, 4.0] {
                            ui.selectable_value(&mut self.snap, s, name(s));
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    draw(ui.painter(), Rect::from_center_size(ui.cursor().left_center() + vec2(9.0, 0.0), Vec2::splat(13.0)), Ico::Rotate);
                    ui.add_space(20.0);
                    ComboBox::from_id_salt("uhel").width(66.0).selected_text(format!("{:.0}°", self.angle)).show_ui(ui, |ui| {
                        for s in [1.0, 5.0, 15.0, 45.0, 90.0] {
                            ui.selectable_value(&mut self.angle, s, format!("{s:.0}°"));
                        }
                    });
                });
            });
        });
    }

    fn paint_color(&self) -> Color32 {
        ui::col(self.paint.unwrap_or(rgb(0x4A90D0)))
    }

    /// Nastaví vlastnost všem vybraným dílům jako jeden krok zpět.
    fn set_parts(&mut self, p: Prop, v: Value) {
        let parts: Vec<Id> = self.sel_parts().into_iter().filter(|i| self.dm.class(*i).is_some_and(|c| c.has(p))).collect();
        if !parts.is_empty() {
            self.mark();
            for i in parts {
                self.dm.put(i, p, v.clone());
            }
        }
    }

    fn edit_group(&mut self, ui: &mut Ui) {
        group(ui, t("Úpravy"), |ui| {
            let b = big(ui, Ico::Texture(self.paint.map_or(Color32::from_rgb(0xD9, 0xA0, 0x66), ui::col)), t("Materiál"), false);
            Popup::menu(&b).show(|ui| self.material_list(ui));
            let b = big(ui, Ico::Swatch(self.paint_color()), t("Barva"), false);
            Popup::menu(&b).show(|ui| self.color_grid(ui));
            let parts = self.sel_parts();
            ui.vertical(|ui| {
                ui.add_enabled_ui(!self.sel.is_empty(), |ui| {
                    if small(ui, Ico::Glyph("▣", INK), t("Seskupit"), false).on_hover_text("Ctrl+G").clicked() {
                        self.group();
                    }
                    if small(ui, Ico::Glyph("▢", INK), t("Rozdělit"), false).on_hover_text("Ctrl+U").clicked() {
                        self.ungroup();
                    }
                });
                ui.add_enabled_ui(!parts.is_empty(), |ui| {
                    let on = !parts.is_empty() && parts.iter().all(|i| self.dm.get(*i).is_some_and(|i| i.bool(Prop::Anchored)));
                    if small(ui, Ico::Glyph("⚓", INK), t("Ukotvit"), on).on_hover_text(t("Drží na místě a nepadá.")).clicked() {
                        self.set_parts(Prop::Anchored, Value::Bool(!on));
                    }
                });
            });
        });
    }

    fn material_list(&mut self, ui: &mut Ui) {
        for (i, m) in SURFACES.iter().enumerate() {
            if ui.selectable_label(self.material == Some(i as u8), t(m)).clicked() {
                self.material = Some(i as u8);
                self.set_parts(Prop::Material, Value::Enum(i as u8));
                ui.close();
            }
        }
    }

    fn color_grid(&mut self, ui: &mut Ui) {
        let mut hit = None;
        Grid::new("vzorky").spacing([4.0, 4.0]).show(ui, |ui| {
            for (i, c) in SWATCHES.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                draw(ui.painter(), r.expand(3.0), Ico::Swatch(ui::col(rgb(*c))));
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    hit = Some(rgb(*c));
                }
                if i % 8 == 7 {
                    ui.end_row();
                }
            }
        });
        if let Some(c) = hit {
            self.paint = Some(c);
            self.set_parts(Prop::Color, Value::Color(c));
            ui.close();
        }
    }

    fn model_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_top(|ui| {
            group(ui, t("Tvary"), |ui| {
                for (n, ico, class, shape, size) in shapes() {
                    if big(ui, ico, t(n), false).clicked() {
                        self.tab = None;
                        self.insert_part(class, shape, size);
                    }
                }
            });
            group(ui, t("Stavebnice"), |ui| {
                let icons = ["🌳", "💡", "◉", "☠", "●", "⇄", "☝", "🏠", "🚗"];
                let cols = [0x3F9440, 0xE0A010, 0xE0457B, 0xD13B33, 0xE0A010, 0x4F9BD9, 0x2FA84F, 0x9E3B31, 0xD0503A];
                for c in 0..3 {
                    ui.vertical(|ui| {
                        for i in (c * 3..KITS.len()).take(3) {
                            if small(ui, Ico::Glyph(icons[i], ui::col(rgb(cols[i]))), t(KITS[i].0), false).clicked() {
                                self.tab = None;
                                self.insert_kit(i);
                            }
                        }
                    });
                }
            });
            let host = self.sel_parts().first().copied();
            group(ui, t("Efekty na vybraný díl"), |ui| {
                ui.add_enabled_ui(host.is_some(), |ui| {
                    let list = [("🔥", 0xE06A20, "Oheň", 0), ("☁", 0x7A828C, "Kouř", 1), ("✨", 0xE0A010, "Jiskry", 2), ("💡", 0xE0A010, "Světlo", 3), ("💬", 0x3E9C9C, "Popisek", 4), ("☝", 0x3E9C5C, "Klikací díl", 5)];
                    for pair in list.chunks(3) {
                        ui.vertical(|ui| {
                            for (g, c, n, k) in pair {
                                if small(ui, Ico::Glyph(g, ui::col(rgb(*c))), t(n), false).clicked() {
                                    self.add_effect(*k, host.unwrap());
                                }
                            }
                        });
                    }
                });
            });
            group(ui, t("Natočení"), |ui| {
                ui.add_enabled_ui(host.is_some(), |ui| {
                    ui.vertical(|ui| {
                        if small(ui, Ico::Glyph("↻", BLUE), t("Otočit o 90°"), false).on_hover_text("Ctrl+R").clicked() {
                            self.turn(Vec3::Y);
                        }
                        if small(ui, Ico::Glyph("⤵", BLUE), t("Překlopit o 90°"), false).on_hover_text("Ctrl+T").clicked() {
                            self.turn(Vec3::X);
                        }
                        if small(ui, Ico::Glyph("🔍", INK), t("Přiblížit výběr"), false).on_hover_text("F").clicked() {
                            self.focus();
                        }
                    });
                });
            });
        });
    }

    fn add_effect(&mut self, k: usize, host: Id) {
        self.mark();
        let class = [Class::ParticleEmitter, Class::ParticleEmitter, Class::ParticleEmitter, Class::PointLight, Class::BillboardGui, Class::ClickDetector][k];
        let id = self.dm.create_in(class, class.name(), host);
        if k < 3 {
            self.dm.put(id, Prop::Style, Value::Enum(k as u8));
        }
        if class == Class::BillboardGui {
            self.dm.put(id, Prop::Text, Value::Str(i18n::raw("Popisek").into()));
        }
        self.open.insert(host);
        self.sel = vec![id];
        self.reveal = true;
    }

    fn land_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_top(|ui| {
            group(ui, t("Vytvořit krajinu"), |ui| {
                for (i, n) in KINDS.iter().enumerate() {
                    if big(ui, Ico::Hill(i as u8), t(n), false).clicked() {
                        self.tab = None;
                        self.make_land(i);
                    }
                }
                ui.add_enabled_ui(!self.dm.terrain.is_empty(), |ui| {
                    if big(ui, Ico::Glyph("✖", RED), t("Smazat"), false).clicked() {
                        self.clear_land();
                    }
                });
            });
            self.brush_group(ui, false);
            group(ui, t("Štětec"), |ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(tr!("Velikost: {}", self.brush_size)).font(font(12.5)));
                    ui.spacing_mut().slider_width = 110.0;
                    ui.add(Slider::new(&mut self.brush_size, 6.0..=60.0).step_by(2.0).show_value(false));
                });
                let b = big(ui, Ico::Texture(self.land_color()), t(super::land::land_name(goxx_core::terrain::MATERIALS[self.land_mat as usize])), false);
                Popup::menu(&b).show(|ui| self.land_materials(ui));
            });
            group(ui, t("Moře"), |ui| self.sea_group(ui));
            group(ui, t("Gravitace"), |ui| {
                let now = self.dm.get(self.dm.workspace()).map_or(196.2, |w| w.num(Prop::Gravity) as f64);
                let name = WORLDS.iter().find(|w| (w.1 - now).abs() < 0.2).map_or(t("Vlastní"), |w| t(w.0));
                let b = big(ui, Ico::Glyph("⬇", BLUE), name, false);
                Popup::menu(&b).show(|ui| {
                    for (n, g) in WORLDS {
                        if ui.selectable_label((g - now).abs() < 0.2, t(n)).clicked() {
                            self.mark();
                            self.dm.put(self.dm.workspace(), Prop::Gravity, Value::Num(g));
                            ui.close();
                        }
                    }
                });
            });
        });
    }

    /// Zapnutí moře, výška hladiny a barva vody.
    fn sea_group(&mut self, ui: &mut Ui) {
        let (mut on, mut level) = self.sea();
        ui.vertical(|ui| {
            if ui.checkbox(&mut on, RichText::new(t("Zapnuté")).font(font(12.5))).changed() {
                self.mark();
                self.set_sea(on, None);
            }
            ui.add_enabled_ui(on, |ui| {
                ui.label(RichText::new(tr!("Hladina: {}", level.round())).font(font(12.5)));
                ui.spacing_mut().slider_width = 110.0;
                let r = ui.add(Slider::new(&mut level, -80.0..=120.0).step_by(1.0).show_value(false));
                if r.drag_started() || (r.changed() && !r.dragged()) {
                    self.mark();
                }
                if r.changed() {
                    self.set_sea(true, Some(level));
                }
            });
        });
        let id = self.dm.service(Class::Terrain);
        let mut c = self.dm.get(id).map_or([0.1, 0.4, 0.5], |i| i.color(Prop::WaterColor));
        ui.add_enabled_ui(on, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(t("Barva")).font(font(12.5)));
                ui.spacing_mut().interact_size = vec2(44.0, 24.0);
                let r = ui.color_edit_button_rgb(&mut c);
                if r.changed() {
                    self.dirty = true;
                    self.dm.put(id, Prop::WaterColor, Value::Color(c));
                }
            });
        });
    }

    fn brush_group(&mut self, ui: &mut Ui, compact: bool) {
        let list: [(Brush, &str, Color32, &str); 5] = [(Brush::Grow, "▲", GREEN, "Zvednout"), (Brush::Erode, "▼", ORANGE, "Snížit"), (Brush::Smooth, "≈", BLUE, "Vyhladit"), (Brush::Flatten, "▬", INK, "Zarovnat"), (Brush::Paint, "✎", Color32::from_rgb(0xB0, 0x4A, 0xA0), "Obarvit")];
        group(ui, t("Krajina"), |ui| {
            let pick = |s: &mut Self, r: Response, b: Brush| {
                if r.clicked() {
                    s.brush = if s.brush == Some(b) { None } else { Some(b) };
                    s.tab = None;
                    s.sel.clear();
                }
            };
            if !compact {
                for (b, g, c, n) in list {
                    let r = big(ui, Ico::Glyph(g, c), t(n), self.brush == Some(b));
                    pick(self, r, b);
                }
                return;
            }
            ui.vertical(|ui| {
                let b = small(ui, Ico::Hill(1), t("Vytvořit"), false);
                Popup::menu(&b).show(|ui| {
                    for (i, n) in KINDS.iter().enumerate() {
                        if ui.button(t(n)).clicked() {
                            self.tab = None;
                            self.make_land(i);
                        }
                    }
                });
                for (b, g, c, n) in &list[..2] {
                    let r = small(ui, Ico::Glyph(g, *c), t(n), self.brush == Some(*b));
                    pick(self, r, *b);
                }
            });
            ui.vertical(|ui| {
                for (b, g, c, n) in &list[2..] {
                    let r = small(ui, Ico::Glyph(g, *c), t(n), self.brush == Some(*b));
                    pick(self, r, *b);
                }
            });
        });
    }

    fn view_tab(&mut self, ui: &mut Ui) {
        ui.horizontal_top(|ui| {
            group(ui, t("Panely"), |ui| {
                let list: [(&str, &mut bool); 5] = [
                    ("Objekty", &mut self.panels.objects),
                    ("Průzkumník", &mut self.panels.explorer),
                    ("Vlastnosti", &mut self.panels.props),
                    ("Výstup", &mut self.show_log),
                    ("Příkazový řádek", &mut self.panels.command),
                ];
                let mut list = list.into_iter();
                for n in [3, 2] {
                    ui.vertical(|ui| {
                        for (name, on) in list.by_ref().take(n) {
                            if small(ui, Ico::Glyph(if *on { "☑" } else { "☐" }, INK), t(name), false).clicked() {
                                *on = !*on;
                            }
                        }
                    });
                }
            });
            group(ui, t("Kamera"), |ui| {
                ui.vertical(|ui| {
                    ui.add_enabled_ui(!self.sel_parts().is_empty(), |ui| {
                        if small(ui, Ico::Glyph("🔍", INK), t("Přiblížit výběr"), false).on_hover_text("F").clicked() {
                            self.focus();
                        }
                    });
                    if small(ui, Ico::Glyph("⚑", GREEN), t("Na start"), false).clicked() {
                        let at = self.dm.iter().find(|i| i.class == Class::SpawnLocation).map_or(Vec3::ZERO, |i| i.cf().p);
                        self.cam = at + vec3(14.0, 16.0, 24.0);
                        self.aim(at - self.cam);
                    }
                    if small(ui, Ico::Glyph("⬇", BLUE), t("Pohled shora"), false).clicked() {
                        let (a, b) = self.dm.bounds(self.dm.workspace()).unwrap_or((Vec3::splat(-20.0), Vec3::splat(20.0)));
                        let c = (a + b) * 0.5;
                        self.cam = c + Vec3::Y * ((b - a).length() * 0.75).clamp(30.0, 900.0);
                        (self.yaw, self.pitch) = (0.0, -1.54);
                    }
                });
            });
        });
    }

    /// Levý panel se všemi třídami, které jde vložit.
    pub(super) fn objects(&mut self, ui: &mut Ui) {
        if dock_title(ui, t("Objekty")) {
            self.panels.objects = false;
        }
        ui.add(TextEdit::singleline(&mut self.obj_filter).hint_text(t("Hledat objekt")).desired_width(f32::INFINITY));
        let q = self.obj_filter.trim().to_lowercase();
        let mut list: Vec<Class> = INSERT.iter().copied().filter(|c| c.name().to_lowercase().contains(&q)).collect();
        list.sort_by_key(|c| c.name());
        let parent = self.sel.first().copied().filter(|p| self.dm.exists(*p)).unwrap_or(self.dm.workspace());
        egui::Panel::bottom("objekty-dole").resizable(false).frame(egui::Frame::new()).show(ui, |ui| {
            ui.label(RichText::new(tr!("Do: {}", self.dm.name(parent))).font(font(12.5)).color(DIM));
            ui.checkbox(&mut self.pick_new, RichText::new(t("Vybrat vložený objekt")).font(font(12.5)));
        });
        ScrollArea::vertical().id_salt("objekty").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for c in list {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 0.0, HOT);
                }
                let (g, col) = icon(c);
                ui.painter().text(r.left_center() + vec2(13.0, 0.0), Align2::CENTER_CENTER, g, font(13.0), col);
                ui.painter().text(r.left_center() + vec2(27.0, 0.0), Align2::LEFT_CENTER, c.name(), font(13.5), TEXT);
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, c.name()));
                if resp.clicked() {
                    let old = self.sel.clone();
                    self.insert_class(c, parent);
                    if !self.pick_new {
                        self.sel = old;
                    }
                }
            }
        });
    }

    /// Příkazový řádek: spustí kousek Lua nad rozdělanou hrou.
    pub(super) fn command_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(">").font(FontId::monospace(14.0)).color(BLUE));
            let e = ui.add(TextEdit::singleline(&mut self.command).id(egui::Id::unique("prikaz")).font(FontId::monospace(13.5)).frame(egui::Frame::NONE).hint_text(RichText::new(t("Spustit příkaz")).font(font(13.5))).desired_width(f32::INFINITY));
            if e.has_focus() && !self.history.is_empty() {
                let (up, down) = ui.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown)));
                if up || down {
                    self.history_at = if up { self.history_at.saturating_sub(1) } else { (self.history_at + 1).min(self.history.len()) };
                    self.command = self.history.get(self.history_at).cloned().unwrap_or_default();
                }
            }
            if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.command.trim().is_empty() {
                let src = std::mem::take(&mut self.command);
                self.run_command(&src);
                e.request_focus();
            }
        });
    }

    pub(super) fn run_command(&mut self, src: &str) {
        self.show_log = true;
        self.log.push((Level::Info, format!("> {src}")));
        self.history.retain(|h| h != src);
        self.history.push(src.into());
        self.history_at = self.history.len();
        let (dm, log) = goxx_core::server::run_command(&self.dm, src);
        self.log.extend(log.into_iter().map(|(l, x)| (l, i18n::script_log(&x))));
        // Příkaz, který jen něco vypsal, nemá zabírat krok zpět.
        if let Some(dm) = dm.filter(|d| d.to_json() != self.dm.to_json()) {
            self.mark();
            self.dm = dm;
            self.after_swap();
        }
    }
}

type Shape3 = (&'static str, Ico, Class, u8, Vec3);
fn shapes() -> [Shape3; 7] {
    [
        ("Kostka", Ico::Cube(BLUE), Class::Part, 0, vec3(4.0, 4.0, 4.0)),
        ("Deska", Ico::Plate, Class::Part, 0, vec3(12.0, 1.0, 12.0)),
        ("Koule", Ico::Ball, Class::Part, 1, vec3(4.0, 4.0, 4.0)),
        ("Válec", Ico::Cylinder, Class::Part, 2, vec3(4.0, 4.0, 4.0)),
        ("Klín", Ico::Wedge, Class::Part, 3, vec3(4.0, 4.0, 6.0)),
        ("Žebřík", Ico::Glyph("▤", INK), Class::TrussPart, 0, vec3(2.0, 10.0, 2.0)),
        ("Start", Ico::Glyph("⚑", GREEN), Class::SpawnLocation, 0, vec3(8.0, 1.0, 8.0)),
    ]
}
