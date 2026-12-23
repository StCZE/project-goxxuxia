//! Herní nabídka (Esc): hráči, nastavení, hlášení, nápověda a nahrávání.

use super::*;
use crate::gfx;
use crate::i18n::LANGS;
use goxx_core::avatar::Avatar;
use goxx_core::net::REASONS;

const SLATE: Color32 = Color32::from_rgb(0x4B, 0x51, 0x5E);
const BLUE: Color32 = Color32::from_rgb(0x2B, 0xA6, 0xF2);
const SOFT: Color32 = Color32::from_rgb(0xB9, 0xBE, 0xC6);
const ROW: f32 = 56.0;

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Reset,
    Leave,
}

#[derive(Default)]
pub struct Menu {
    pub tab: usize,
    ask: Option<Ask>,
    view: Option<Id>,
    /// Otevřený výpis Autoři a licence.
    pub credits: bool,
    /// Koho nahlásit; `None` je hra samotná.
    whom: Option<Id>,
    reason: usize,
    text: String,
    pub muted: std::collections::HashSet<String>,
    /// Žádosti o přátelství, které čekají na odpověď.
    pub asks_in: Vec<Id>,
    pub asks_out: Vec<Id>,
}

/// Text, který se vejde do šířky: raději menší písmo než přetékající překlad.
fn fit(p: &Painter, s: &str, size: f32, w: f32, c: Color32) -> std::sync::Arc<Galley> {
    ui::fit(p, s, bold(size), w, c)
}

fn put(ui: &Ui, r: Rect, s: &str, size: f32, c: Color32) {
    let g = fit(ui.painter(), s, size, r.width() - 10.0, c);
    ui.painter().galley(r.center() - g.size() * 0.5, g, c);
}

fn btn(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, s: &str, fill: Color32) -> bool {
    let resp = ui.interact(r, Id2::unique(("nabidka", ui::hash(&id))), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let k = if resp.is_pointer_button_down_on() { 0.85 } else if resp.hovered() { 1.25 } else { 1.0 };
    ui.painter().rect_filled(r, 3.0, shade(fill, k));
    if !s.is_empty() {
        put(ui, r, s, 15.5, Color32::WHITE);
    }
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, s));
    resp.clicked()
}

fn row(ui: &mut Ui, h: f32) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    ui.painter().rect_filled(r, 3.0, Color32::from_white_alpha(38));
    r
}

fn label(ui: &Ui, r: Rect, x: f32, w: f32, s: &str) {
    let g = fit(ui.painter(), s, 16.0, w, Color32::WHITE);
    ui.painter().galley(pos2(r.left() + x, r.center().y - g.size().y * 0.5), g, Color32::WHITE);
}

fn flag(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let st = Stroke::new(s * 0.13, col);
    p.line_segment([c + vec2(-0.7, -0.85) * s, c + vec2(-0.7, 0.9) * s], st);
    p.add(Shape::closed_line([(-0.7, -0.8), (0.85, -0.8), (0.5, -0.3), (0.85, 0.2), (-0.7, 0.2)].map(|(x, y)| c + vec2(x, y) * s).to_vec(), st));
}

fn tab_icon(p: &Painter, n: usize, c: Pos2, col: Color32) {
    let st = Stroke::new(2.0, col);
    match n {
        0 => {
            for (o, s) in [(vec2(6.0, -1.0), 0.85), (vec2(-3.0, 0.0), 1.0)] {
                let q = c + o;
                p.circle_filled(q + vec2(0.0, -6.0) * s, 6.0 * s, col);
                p.circle_filled(q + vec2(0.0, -6.0) * s, 3.6 * s, SLATE);
                let r = Rect::from_center_size(q + vec2(0.0, 7.0) * s, vec2(20.0, 11.0) * s);
                p.rect_filled(r, CornerRadius { nw: 6, ne: 6, sw: 2, se: 2 }, col);
                p.rect_filled(r.shrink(2.2), CornerRadius { nw: 4, ne: 4, sw: 1, se: 1 }, SLATE);
            }
        }
        1 => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 8.5, c + d * 12.5], Stroke::new(4.0, col));
            }
            p.circle_stroke(c, 8.5, st);
            p.circle_stroke(c, 3.5, st);
        }
        2 => flag(p, c, 12.0, col),
        3 => {
            p.circle_stroke(c, 11.5, st);
            p.text(c, Align2::CENTER_CENTER, "?", bold(16.0), col);
        }
        _ => {
            p.circle_filled(c, 5.0, col);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let q = c + vec2(x, y) * 11.5;
                p.line_segment([q, q - vec2(x * 6.0, 0.0)], st);
                p.line_segment([q, q - vec2(0.0, y * 6.0)], st);
            }
        }
    }
}

/// Deset dílků jako u starých rádií; vrací novou hodnotu 0 až 1.
fn steps(ui: &mut Ui, r: Rect, id: &str, v: f32) -> Option<f32> {
    let bar = r.shrink2(vec2(34.0, 0.0));
    let resp = ui.interact(bar, Id2::unique(("dilky", ui::hash(&id))), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let mut out = None;
    let n = (v * 10.0).round();
    for (q, s, d) in [(r.left_center() + vec2(14.0, 0.0), "◀", -1.0), (r.right_center() - vec2(14.0, 0.0), "▶", 1.0)] {
        let b = Rect::from_center_size(q, vec2(28.0, r.height()));
        let e = ui.interact(b, Id2::unique(("krok", ui::hash(&id), d as i32)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().text(q, Align2::CENTER_CENTER, s, font(16.0), if e.hovered() { Color32::WHITE } else { SOFT });
        if e.clicked() {
            out = Some(((n + d) / 10.0).clamp(0.0, 1.0));
        }
    }
    let w = bar.width() / 10.0;
    for i in 0..10 {
        let q = Rect::from_min_size(bar.min + vec2(i as f32 * w + 1.5, 0.0), vec2(w - 3.0, bar.height()));
        ui.painter().rect_filled(q, 2.0, if (i as f32) < n { BLUE } else { Color32::from_black_alpha(90) });
    }
    if let Some(p) = resp.interact_pointer_pos() {
        let k = ((p.x - bar.left()) / bar.width() * 10.0).ceil().clamp(0.0, 10.0) / 10.0;
        if (resp.clicked() || resp.dragged()) && (k - n / 10.0).abs() > 0.01 {
            out = Some(k);
        }
    }
    out
}

fn switch(ui: &mut Ui, r: Rect, id: &str, on: bool) -> bool {
    btn(ui, r, ("vypinac", id), if on { t("Zapnuto") } else { t("Vypnuto") }, if on { shade(BLUE, 0.8) } else { SLATE })
}

fn combo(ui: &mut Ui, r: Rect, id: &str, now: &str, list: &[String]) -> Option<usize> {
    let mut hit = None;
    let mut c = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)));
    c.visuals_mut().override_text_color = None;
    ComboBox::from_id_salt(("nabidka", id)).width(r.width() - 8.0).height(360.0).selected_text(RichText::new(now).color(TEXT)).show_ui(&mut c, |ui| {
        for (i, s) in list.iter().enumerate() {
            if ui.selectable_label(s == now, s).clicked() {
                hit = Some(i);
            }
        }
    });
    hit
}

/// Adresa tohoto počítače v místní síti. Žádná data se při tom neposílají.
fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("10.255.255.255:1").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

impl Session {
    pub(super) fn pause_menu(&mut self, ui: &mut Ui, rect: Rect, store: &mut Store) -> Out {
        let mut out = Out::Stay;
        let ctx = ui.ctx().clone();
        let typing = ctx.egui_wants_keyboard_input();
        let key = |k: Key| !typing && ctx.input(|i| i.key_pressed(k));
        Area::new(Id2::unique("pauza")).order(Order::Middle).fixed_pos(rect.min).show(&ctx, |ui| {
            // Průhledná plocha přes celou hru zachytí kliknutí mimo nabídku.
            let (_, _) = ui.allocate_exact_size(rect.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(48, 54, 58, 175));
            let w = 820.0f32.min(rect.width() - 40.0);
            let h = 740.0f32.min(rect.height() - 40.0);
            let r = Rect::from_center_size(rect.center(), vec2(w, h));
            self.menu_tabs(ui, Rect::from_min_size(r.min, vec2(w, 58.0)), &key);
            let body = Rect::from_min_max(r.min + vec2(0.0, 68.0), r.max - vec2(0.0, 78.0));
            let mut c = ui.new_child(UiBuilder::new().max_rect(body));
            c.visuals_mut().override_text_color = Some(Color32::WHITE);
            ScrollArea::vertical().id_salt(("nabidka-obsah", self.m.tab, self.m.view)).auto_shrink(false).show(&mut c, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                ui.set_width(w - 14.0);
                match (self.m.ask, self.m.tab) {
                    (Some(a), _) => self.confirm(ui, a, store, &mut out),
                    (None, 0) => match self.m.view.filter(|p| self.client.dm.exists(*p)) {
                        Some(p) => self.player_card(ui, p, store),
                        None => self.players_tab(ui, store),
                    },
                    (None, 1) => self.settings_tab(ui, store),
                    (None, 2) => self.report_tab(ui, store),
                    (None, 3) if self.m.credits => self.credits_view(ui, store),
                    (None, 3) => self.help_tab(ui),
                    _ => self.record_tab(ui, store),
                }
            });
            let bw = (w - 32.0) / 3.0;
            let bottom = [("R", t("Obnovit postavu"), Key::R), ("L", t("Odejít ze hry"), Key::L), ("ESC", t("Zpátky do hry"), Key::Escape)];
            for (i, (k, s, code)) in bottom.into_iter().enumerate() {
                let q = Rect::from_min_size(pos2(r.left() + i as f32 * (bw + 16.0), r.bottom() - 62.0), vec2(bw, 62.0));
                // Klávesu Esc obsluhuje ovládání hry, jinak by nabídku hned zase otevřelo.
                let hit = btn(ui, q, ("dole", i), "", SLATE) || (code != Key::Escape && key(code));
                let cap = Rect::from_min_size(q.min + vec2(9.0, 7.0), Vec2::splat(48.0));
                ui.painter().rect_stroke(cap, 3.0, Stroke::new(2.5, Color32::WHITE), StrokeKind::Inside);
                put(ui, cap, k, if k.len() > 1 { 18.0 } else { 23.0 }, Color32::WHITE);
                put(ui, Rect::from_min_max(pos2(cap.right() + 4.0, q.top()), q.max), s, 18.0, Color32::WHITE);
                if hit {
                    match i {
                        0 => self.m.ask = Some(Ask::Reset),
                        1 => self.m.ask = Some(Ask::Leave),
                        _ => self.close_menu(store),
                    }
                }
            }
        });
        out
    }

    pub(super) fn close_menu(&mut self, store: &mut Store) {
        self.menu = false;
        self.m.ask = None;
        self.m.view = None;
        self.m.credits = false;
        store.profile.save();
    }

    /// Esc uvnitř nabídky: zavře nejdřív otázku nebo kartu hráče, teprve pak celou nabídku.
    pub(super) fn menu_back(&mut self, store: &mut Store) {
        if self.m.ask.take().is_none() && self.m.view.take().is_none() && !std::mem::take(&mut self.m.credits) {
            self.close_menu(store);
        }
    }

    fn menu_tabs(&mut self, ui: &mut Ui, r: Rect, key: &dyn Fn(Key) -> bool) {
        ui.painter().rect_filled(r, 3.0, SLATE);
        let names = [t("Hráči"), t("Nastavení"), t("Hlášení"), t("Nápověda"), t("Nahrávání")];
        let w = r.width() / names.len() as f32;
        if key(Key::Tab) {
            self.m.tab = (self.m.tab + 1) % names.len();
            (self.m.ask, self.m.view, self.m.credits) = (None, None, false);
        }
        for (i, s) in names.into_iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2(i as f32 * w, 0.0), vec2(w, r.height()));
            let resp = ui.interact(q, Id2::unique(("zalozka", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = self.m.tab == i;
            let c = if on || resp.hovered() { Color32::WHITE } else { SOFT };
            tab_icon(ui.painter(), i, q.left_center() + vec2(30.0, -2.0), c);
            let g = fit(ui.painter(), s, 17.0, w - 58.0, c);
            ui.painter().galley(q.left_center() + vec2(50.0, -g.size().y * 0.5 - 1.0), g, c);
            if on {
                ui.painter().rect_filled(Rect::from_min_max(pos2(q.left(), q.bottom() - 5.0), q.max), 1.0, BLUE);
            }
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, s));
            if resp.clicked() {
                self.m.tab = i;
                (self.m.ask, self.m.view, self.m.credits) = (None, None, false);
            }
        }
    }

    fn confirm(&mut self, ui: &mut Ui, a: Ask, store: &mut Store, out: &mut Out) {
        ui.add_space(70.0);
        let s = if a == Ask::Reset { t("Opravdu chceš obnovit postavu?") } else { t("Opravdu chceš odejít ze hry?") };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
        put(ui, r, s, 26.0, Color32::WHITE);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        let q = Rect::from_center_size(r.center(), vec2(r.width().min(460.0), 50.0));
        let (yes, no) = q.split_left_right_at_fraction(0.5);
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        if btn(ui, yes.shrink2(vec2(6.0, 0.0)), "ano", if a == Ask::Reset { t("Obnovit") } else { t("Odejít") }, if a == Ask::Reset { SLATE } else { RED }) || enter {
            if a == Ask::Reset {
                self.client.send(&C2S::Reset);
            } else {
                *out = Out::Leave(None);
            }
            self.close_menu(store);
        }
        if btn(ui, no.shrink2(vec2(6.0, 0.0)), "ne", t("Zůstat"), SLATE) {
            self.m.ask = None;
        }
    }

    fn avatar_of(&self, p: Id) -> Avatar {
        self.client.dm.get(p).map(|i| Avatar::decode(i.text(Prop::Avatar))).unwrap_or_default()
    }

    /// Tlačítko přátelství podle toho, kdo koho o co požádal.
    fn friend_button(&mut self, ui: &mut Ui, r: Rect, p: Id, store: &mut Store) {
        let name = self.client.dm.name(p).to_string();
        let (s, fill, act) = if store.profile.is_friend(&name) {
            (t("Přátelé"), shade(GREEN, 0.75), false)
        } else if self.m.asks_in.contains(&p) {
            (t("Přijmout"), GREEN, true)
        } else if self.m.asks_out.contains(&p) {
            (t("Odesláno"), shade(SLATE, 0.8), false)
        } else {
            (t("Přidat přítele"), SLATE, true)
        };
        if btn(ui, r, ("pritel", p), s, fill) && act {
            self.answer(p, true);
        }
    }

    /// Odpoví na žádost, nebo pošle vlastní.
    pub(super) fn answer(&mut self, p: Id, yes: bool) {
        self.client.send(&C2S::Friend { to: p, yes });
        if yes && !self.m.asks_in.contains(&p) {
            self.m.asks_out.push(p);
        }
        self.m.asks_in.retain(|x| *x != p);
    }

    fn players_tab(&mut self, ui: &mut Ui, store: &mut Store) {
        let r = row(ui, ROW);
        let env = Rect::from_center_size(r.left_center() + vec2(32.0, 0.0), vec2(24.0, 18.0));
        let st = Stroke::new(2.0, Color32::WHITE);
        ui.painter().rect_stroke(env, 1.0, st, StrokeKind::Inside);
        ui.painter().line(vec![env.left_top() + vec2(1.0, 1.0), env.center() + vec2(0.0, 2.0), env.right_top() + vec2(-1.0, 1.0)], st);
        label(ui, r, 64.0, r.width() - 300.0, t("Pozvat kamarády do hry"));
        let b = Rect::from_min_max(pos2(r.right() - 216.0, r.top() + 8.0), r.max - vec2(12.0, 8.0));
        if btn(ui, b, "pozvat", t("Zkopírovat adresu"), SLATE) {
            let addr = match &self.server {
                Some(s) if self.lan => local_ip().map(|ip| format!("{ip}:{}", s.port)),
                Some(_) => None,
                None => Some(self.addr.clone()),
            };
            match addr {
                Some(a) => {
                    ui.ctx().copy_text(a.clone());
                    store.toast(t("Adresa je ve schránce"), a);
                }
                None => store.toast(t("Hra není otevřená pro síť"), t("Pusť ji znovu se zaškrtnutým „Pustit hráče ze sítě“.")),
            }
        }
        for p in self.client.dm.children(self.client.dm.service(Class::Players)).to_vec() {
            let own = Some(p) == self.client.me;
            let name = self.client.dm.name(p).to_string();
            ui::need(ui.ctx(), &name);
            let r = row(ui, ROW);
            let head = Rect::from_center_size(r.left_center() + vec2(32.0, 0.0), Vec2::splat(42.0));
            ui.painter().circle_filled(head.center(), 22.0, Color32::from_white_alpha(120));
            ui::picture(ui.painter(), head, store.other_thumb(&self.avatar_of(p), "head"), 21.0);
            label(ui, r, 64.0, r.width() - 64.0 - 420.0, &name);
            let q = |right: f32, w: f32| Rect::from_min_max(pos2(r.right() - right - w, r.top() + 8.0), pos2(r.right() - right, r.bottom() - 8.0));
            if own {
                put(ui, q(12.0, 170.0), t("To jsi ty"), 15.0, SOFT);
            } else {
                self.friend_button(ui, q(12.0, 170.0), p, store);
                let f = q(328.0, 40.0);
                if btn(ui, f, ("vlajka", p), "", SLATE) {
                    self.m.tab = 2;
                    self.m.whom = Some(p);
                }
                flag(ui.painter(), f.center() + vec2(0.5, 0.0), 11.0, Color32::WHITE);
            }
            if btn(ui, q(192.0, 126.0), ("karta", p), t("Zobrazit"), SLATE) {
                self.m.view = Some(p);
            }
        }
    }

    fn player_card(&mut self, ui: &mut Ui, p: Id, store: &mut Store) {
        let name = self.client.dm.name(p).to_string();
        let own = Some(p) == self.client.me;
        let r = row(ui, 330.0);
        let pic = Rect::from_min_size(r.min + vec2(15.0, 15.0), Vec2::splat(300.0));
        ui::picture(ui.painter(), pic, store.other_thumb(&self.avatar_of(p), "body"), 4.0);
        let x = pic.right() + 24.0;
        let w = r.right() - x - 18.0;
        let g = fit(ui.painter(), &name, 28.0, w, Color32::WHITE);
        ui.painter().galley(pos2(x, r.top() + 18.0), g, Color32::WHITE);
        let mut y = r.top() + 62.0;
        for s in self.stat_names() {
            let line = i18n::shown(format!("{}: {}", i18n::game_raw(&s, 0), self.stat(p, &s)));
            ui.painter().text(pos2(x, y), Align2::LEFT_TOP, line, font(16.0), Color32::from_gray(225));
            y += 23.0;
        }
        let mut y = r.bottom() - 15.0;
        let mut slot = |h: f32| {
            y -= h + 8.0;
            Rect::from_min_size(pos2(x, y + 8.0), vec2(w.min(300.0), h))
        };
        if btn(ui, slot(40.0), "zpet", t("Zpět na seznam"), SLATE) {
            self.m.view = None;
        }
        if own {
            return;
        }
        if self.client.host && btn(ui, slot(40.0), "vyhodit", t("Vyhodit ze hry"), RED) {
            self.client.send(&C2S::Kick(p));
            self.m.view = None;
        }
        let muted = self.m.muted.contains(&name);
        if btn(ui, slot(40.0), "ztlumit", if muted { t("Zrušit ztlumení chatu") } else { t("Ztlumit chat hráče") }, SLATE) && !self.m.muted.remove(&name) {
            self.m.muted.insert(name);
        }
        self.friend_button(ui, slot(40.0), p, store);
    }

    fn settings_tab(&mut self, ui: &mut Ui, store: &mut Store) {
        let line = |ui: &mut Ui, s: &str| {
            let r = row(ui, 50.0);
            label(ui, r, 20.0, r.width() * 0.45, s);
            Rect::from_min_max(pos2(r.left() + r.width() * 0.5, r.top() + 9.0), r.max - vec2(14.0, 9.0))
        };
        let r = line(ui, t("Jazyk"));
        ui::need(ui.ctx(), "日本語");
        let names: Vec<String> = LANGS.iter().map(|l| l.name.to_string()).collect();
        if let Some(i) = combo(ui, r, "jazyk", i18n::lang().name, &names) {
            store.profile.settings.lang = LANGS[i].code.into();
            i18n::set(LANGS[i].code);
            ui::set_fonts(ui.ctx());
        }
        let s = &mut store.profile.settings;
        let r = line(ui, &i18n::shown(format!("{}: {:.0} %", i18n::raw("Hlasitost"), s.volume * 100.0)));
        if let Some(v) = steps(ui, r, "hlasitost", s.volume) {
            s.volume = v;
            store.audio.volume = v;
            store.audio.play("coin");
        }
        let much = |v: f32| if v > 0.0 { format!("{:.0} %", v * 100.0) } else { i18n::raw("vypnuto").into() };
        let r = line(ui, &i18n::shown(format!("{}: {}", i18n::raw("Hudba ve hrách"), much(s.music))));
        if let Some(v) = steps(ui, r, "hudba", s.music) {
            s.music = v;
        }
        let r = line(ui, &i18n::shown(format!("{}: {}", i18n::raw("Zvuky vložené do her"), much(s.files))));
        if let Some(v) = steps(ui, r, "soubory", s.files) {
            s.files = v;
        }
        let r = line(ui, &i18n::shown(format!("{}: {}", i18n::raw("Citlivost myši"), ui::number(s.sensitivity as f64))));
        if let Some(v) = steps(ui, r, "citlivost", (s.sensitivity - 0.2) / 3.0) {
            s.sensitivity = 0.2 + v * 3.0;
        }
        let r = line(ui, &i18n::shown(format!("{}: {:.0}°", i18n::raw("Zorné pole"), s.fov)));
        if let Some(v) = steps(ui, r, "pole", (s.fov - 50.0) / 60.0) {
            s.fov = 50.0 + v * 60.0;
        }
        let r = line(ui, t("Stíny"));
        if switch(ui, r, "stiny", s.shadows) {
            s.shadows = !s.shadows;
        }
        let r = line(ui, t("Stébla trávy"));
        if switch(ui, r, "trava", s.grass) {
            s.grass = !s.grass;
        }
        let r = line(ui, t("Zámek kamery za postavou (L)"));
        if switch(ui, r, "zamek", self.lock) {
            self.lock = !self.lock;
        }
        let r = line(ui, t("Grafika (po dalším spuštění)"));
        let names: Vec<String> = gfx::LIST.iter().map(|g| t(g.1).to_string()).collect();
        if let Some(i) = combo(ui, r, "grafika", &names[gfx::index(&s.gfx)], &names) {
            s.gfx = gfx::LIST[i].0.into();
        }
        let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let r = line(ui, t("Celá obrazovka (F11)"));
        if switch(ui, r, "celo", full) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(!full));
        }
        let s = if let Some(s) = &self.server { tr!("Server běží u tebe, port {}. Ping {} ms, {} FPS.", s.port, self.client.ping_ms.round(), self.fps.round()) } else { tr!("Ping {} ms, {} FPS.", self.client.ping_ms.round(), self.fps.round()) };
        ui.label(RichText::new(s).font(font(13.5)).color(SOFT));
        ui.label(RichText::new(gfx::running(&store.r.rs.adapter)).font(font(13.5)).color(SOFT));
    }

    fn report_tab(&mut self, ui: &mut Ui, store: &mut Store) {
        let others: Vec<(Id, String)> = self.client.dm.children(self.client.dm.service(Class::Players)).iter().filter(|p| Some(**p) != self.client.me).map(|p| (*p, self.client.dm.name(*p).to_string())).collect();
        if !others.iter().any(|o| Some(o.0) == self.m.whom) {
            self.m.whom = None;
        }
        let r = row(ui, 50.0);
        label(ui, r, 20.0, r.width() * 0.4, t("Koho nahlásit"));
        let q = |r: Rect| Rect::from_min_max(pos2(r.left() + r.width() * 0.45, r.top() + 9.0), r.max - vec2(14.0, 9.0));
        let mut names = vec![t("Celou hru").to_string()];
        names.extend(others.iter().map(|o| o.1.clone()));
        let now = others.iter().position(|o| Some(o.0) == self.m.whom).map_or(0, |i| i + 1);
        if let Some(i) = combo(ui, q(r), "koho", &names[now], &names) {
            self.m.whom = (i > 0).then(|| others[i - 1].0);
        }
        let r = row(ui, 50.0);
        label(ui, r, 20.0, r.width() * 0.4, t("Důvod"));
        let why = REASONS.map(|x| t(x).to_string());
        if let Some(i) = combo(ui, q(r), "duvod", &why[self.m.reason], &why) {
            self.m.reason = i;
        }
        let r = row(ui, 130.0);
        let e = r.shrink(12.0);
        ui.painter().rect_filled(e, 3.0, Color32::from_white_alpha(235));
        let mut c = ui.new_child(UiBuilder::new().max_rect(e.shrink(6.0)));
        c.visuals_mut().override_text_color = None;
        c.add(TextEdit::multiline(&mut self.m.text).char_limit(300).desired_rows(4).desired_width(f32::INFINITY).frame(egui::Frame::NONE).text_color(TEXT).hint_text(RichText::new(t("Co se stalo? (nepovinné)")).color(Color32::from_gray(110))));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        if btn(ui, Rect::from_center_size(r.center(), vec2(240.0, 44.0)), "odeslat", t("Odeslat hlášení"), shade(BLUE, 0.8)) {
            self.client.send(&C2S::Report { who: self.m.whom, reason: self.m.reason as u8, text: std::mem::take(&mut self.m.text) });
            store.toast(t("Hlášení odesláno"), t("Dostane ho ten, kdo server spustil."));
            self.close_menu(store);
        }
        ui::para(ui, i18n::raw("Hlášení nejde žádné firmě. Uvidí ho hráč, který server spustil, a uloží se u něj do souboru hlaseni.txt. Obtěžujícího hráče můžeš hned ztlumit přes Hráči a Zobrazit."), font(14.0), SOFT);
    }

    fn help_tab(&mut self, ui: &mut Ui) {
        let keys = [
            ("W A S D", t("pohyb")),
            (t("Mezerník"), t("skok")),
            (t("Pravé tlačítko"), t("otáčení kamery")),
            (t("Kolečko, I a O"), t("přiblížení")),
            ("L", t("zámek kamery")),
            (t("Levé tlačítko"), t("použít nebo kliknout")),
            ("1–9", t("nástroje z batohu")),
            ("/", t("chat")),
            ("G", t("emoty, v chatu třeba /e dance")),
            ("Tab", t("seznam hráčů")),
            ("Esc", t("nabídka")),
            ("F9", t("nahrávání videa")),
            ("F11", t("celá obrazovka")),
            ("F12", t("snímek obrazovky")),
            // Poslední je sám na řádku, protože je nejdelší.
            (t("Ve vodě"), t("mezerník nahoru, pohled dolů = potopit")),
        ];
        let half = (ui.available_width() - 10.0) * 0.5;
        ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
        let n = keys.len() - 1;
        for pair in keys[..n].chunks(2).chain([&keys[n..]]) {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            for (i, (k, what)) in pair.iter().enumerate() {
                let wide = *k == keys[n].0;
                let q = Rect::from_min_size(r.min + vec2(i as f32 * (half + 10.0), 0.0), vec2(if wide { r.width() } else { half }, 44.0));
                ui.painter().rect_filled(q, 3.0, Color32::from_white_alpha(38));
                let cap = Rect::from_min_size(q.min + vec2(8.0, 8.0), vec2(half * 0.4, 28.0));
                ui.painter().rect_filled(cap, 3.0, SLATE);
                put(ui, cap, k, 14.5, Color32::WHITE);
                label(ui, q, half * 0.4 + 22.0, q.width() - half * 0.4 - 32.0, what);
            }
        }
        // Kdo vytvořil obrázek oblohy a zvuky, musí být ve hře vidět, licence CC BY to vyžaduje.
        let r = row(ui, 44.0);
        label(ui, r, 14.0, r.width() - 260.0, t("Autoři a licence souborů v téhle hře"));
        if btn(ui, Rect::from_min_max(pos2(r.right() - 216.0, r.top() + 5.0), r.max - vec2(8.0, 5.0)), "autori", t("Zobrazit"), SLATE) {
            self.m.credits = true;
        }
    }

    fn credits_view(&mut self, ui: &mut Ui, store: &mut Store) {
        let r = row(ui, 44.0);
        label(ui, r, 14.0, r.width() - 260.0, t("Autoři a licence"));
        if btn(ui, Rect::from_min_max(pos2(r.right() - 216.0, r.top() + 5.0), r.max - vec2(8.0, 5.0)), "zpet-napoveda", t("Zpět"), SLATE) {
            self.m.credits = false;
        }
        if let Some(who) = store.place(&self.id).map(|p| p.meta.creator.clone()) {
            ui.label(RichText::new(tr!("Autor hry: {}", who)).font(font(14.5)).color(SOFT));
        }
        if let Some(l) = crate::credits::show(ui, &crate::credits::of(&self.client.dm), true) {
            ui.ctx().copy_text(l.clone());
            store.toast(t("Odkaz je ve schránce"), l);
        }
    }

    fn record_tab(&mut self, ui: &mut Ui, store: &mut Store) {
        let line = |ui: &mut Ui, a: &str, b: &str| {
            let r = row(ui, 74.0);
            label(ui, r.with_max_y(r.top() + 42.0), 20.0, r.width() - 270.0, a);
            let g = ui.painter().layout_no_wrap(b.into(), font(13.5), SOFT);
            ui.painter().galley(r.min + vec2(20.0, 42.0), g, SOFT);
            Rect::from_min_max(pos2(r.right() - 234.0, r.top() + 15.0), r.max - vec2(14.0, 15.0))
        };
        let r = line(ui, t("Snímek obrazovky"), t("Uloží obrázek PNG. Zkratka F12."));
        if btn(ui, r, "snimek", t("Vyfotit"), SLATE) {
            store.rec.photo();
            self.close_menu(store);
        }
        let on = store.rec.running();
        let r = line(ui, t("Video"), t("Uloží MP4 bez zvuku, nejvýš 30 minut. Zkratka F9."));
        if btn(ui, r, "video", if on.is_some() { t("Zastavit nahrávání") } else { t("Začít nahrávat") }, if on.is_some() { RED } else { SLATE }) {
            store.rec.toggle();
            self.close_menu(store);
        }
        let r = line(ui, t("Hotové snímky a videa"), t("Složka „snimky“ mezi daty hráče."));
        if btn(ui, r, "slozka", t("Otevřít složku"), SLATE) {
            crate::record::open_dir();
        }
    }
}
