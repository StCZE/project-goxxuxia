//! Domovské stránky: hry, katalog, postava, tvorba, síť, profil.

use crate::figure::{Anim, Pose};
use crate::i18n::{self, t};
use crate::tr;
use crate::game::{medal, settings_ui};
use crate::render::{Camera, Frame as Scene3, Target};
use crate::store::{Store, WARE_TABS, Ware, body_cam, studio_env};
use crate::ui::{self, *};
use eframe::egui::{self, *};
use goxx_core::avatar::{Avatar, clean_name};
use goxx_core::controller::CharState;
use goxx_core::math::rgb;
use goxx_core::{CF, Vec3};

#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    Home,
    Games,
    Detail(String),
    /// Autoři a licence souborů v jedné hře.
    Credits(String),
    Catalog,
    Avatar,
    Create,
    Lan,
    Profile,
    Friends,
    Settings,
}

/// Co má aplikace udělat po kliknutí na stránce.
pub enum Go {
    Play { id: String, lan: bool },
    Join { addr: String, title: String },
    Edit(String),
    New(usize),
}

pub struct Site {
    pub page: Page,
    search: String,
    name: String,
    tab: usize,
    owned_only: bool,
    /// Hledání a řazení v katalogu.
    find: String,
    sort: usize,
    part: usize,
    lan_play: bool,
    ask: Option<Ask>,
    preview: Option<Target>,
    spin: f32,
    anim: Anim,
    walk: bool,
    addr: String,
}

enum Ask {
    Buy(Ware),
    Delete(String),
    Unfriend(String),
    New,
}

/// Paleta barev těla: vlastní výběr, ne převzatá tabulka.
const PALETTE: &[u32] = &[
    0xF7DCC0, 0xF2C9A0, 0xD9A06E, 0xB0743F, 0x7D4B28, 0x4E2E1B, 0xFFFFFF, 0xC9CED4, 0x7E868F, 0x33383F, 0x14161A, 0xE0533D,
    0xF07A22, 0xF9B233, 0xFFE05C, 0xA8D94A, 0x4CB04F, 0x1E7A46, 0x3CC6B0, 0x54B8F0, 0x2E6FB5, 0x2F3B57, 0x6A45B8, 0xC05BD0,
    0xF26FA0, 0x8C2F39, 0x6B7A3A, 0x9AC6A0, 0xB8E0F2, 0xF6C6D6,
];

pub const TEMPLATES: [(&str, &str); 3] = [
    ("Travnatá deska", "Rovná louka se startem. Nejlepší začátek."),
    ("Ostrovy ve vodě", "Pár ostrůvků pro skákačku."),
    ("Prázdný svět", "Jen start ve vzduchu a nic víc."),
];

pub const SORTS: [&str; 4] = ["Podle katalogu", "Od nejlevnějších", "Od nejdražších", "Podle názvu"];
fn sort_wares(w: &mut [Ware], by: usize) {
    match by {
        1 => w.sort_by_key(|w| (w.reward().is_some(), w.price())),
        2 => w.sort_by_key(|w| (w.reward().is_some(), std::cmp::Reverse(w.price()))),
        3 => w.sort_by_cached_key(|w| w.name().to_lowercase()),
        _ => {}
    }
}

impl Site {
    pub fn new() -> Self {
        Site {
            page: Page::Home,
            search: String::new(),
            name: String::new(),
            tab: 0,
            owned_only: false,
            find: String::new(),
            sort: 0,
            part: 0,
            lan_play: false,
            ask: None,
            preview: None,
            spin: 0.35,
            anim: Anim::default(),
            walk: false,
            addr: String::new(),
        }
    }

    pub fn by_name(n: &str) -> Page {
        match n {
            "hry" => Page::Games,
            "katalog" => Page::Catalog,
            "postava" => Page::Avatar,
            "tvorba" => Page::Create,
            "sit" => Page::Lan,
            "profil" => Page::Profile,
            "pratele" => Page::Friends,
            "nastaveni" => Page::Settings,
            n if n.starts_with("hra:") => Page::Detail(n[4..].into()),
            n if n.starts_with("autori:") => Page::Credits(n[7..].into()),
            _ => Page::Home,
        }
    }

    pub fn set_tab(&mut self, t: usize) {
        self.tab = t;
    }

    pub fn show(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        if s.profile.name.is_empty() {
            self.welcome(ui, s);
            return None;
        }
        s.poll_lan(ui.ctx());
        let col = theme(s.profile.settings.theme);
        egui::Panel::top("lista").exact_size(46.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(col)).show(ui, |ui| self.topbar(ui, s));
        egui::Panel::left("menu").exact_size(178.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, LINE))).show(ui, |ui| self.sidebar(ui, s));
        let mut go = None;
        CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| {
            ScrollArea::vertical().id_salt(format!("{:?}", self.page)).auto_shrink(false).show(ui, |ui| {
                let w = (ui.available_width() - 40.0).min(1080.0);
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - w) * 0.5).max(16.0));
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.add_space(12.0);
                        go = match self.page.clone() {
                            Page::Home => self.home(ui, s),
                            Page::Games => self.games(ui, s),
                            Page::Detail(id) => self.detail(ui, s, &id),
                            Page::Credits(id) => self.credits(ui, s, &id),
                            Page::Catalog => self.catalog(ui, s),
                            Page::Avatar => self.avatar(ui, s),
                            Page::Create => self.create(ui, s),
                            Page::Lan => self.lan(ui, s),
                            Page::Profile => self.profile(ui, s),
                            Page::Friends => self.friends(ui, s),
                            Page::Settings => self.settings(ui, s),
                        };
                        ui.add_space(30.0);
                    });
                });
            });
        });
        self.dialogs(ui, s).or(go)
    }

    fn open(&mut self, p: Page) {
        self.page = p;
    }

    // ── Rám stránky ─────────────────────────────────────────────────────

    fn topbar(&mut self, ui: &mut Ui, s: &mut Store) {
        let r = ui.max_rect();
        let logo_r = Rect::from_min_size(r.min, vec2(178.0, r.height()));
        let resp = ui.interact(logo_r, Id::unique("logo"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui::logo(ui.painter(), logo_r.left_center() + vec2(26.0, 0.0), 14.0, true);
        ui.painter().text(logo_r.left_center() + vec2(48.0, -1.0), Align2::LEFT_CENTER, "Goxxuxia", bold(20.0), Color32::WHITE);
        if resp.clicked() {
            self.open(Page::Home);
        }
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 190.0, r.top()), r.max - vec2(14.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
        for (n, p) in [("Hry", Page::Games), ("Katalog", Page::Catalog), ("Tvorba", Page::Create)] {
            let g = c.painter().layout_no_wrap(t(n).into(), bold(16.0), Color32::WHITE);
            let (q, resp) = c.allocate_exact_size(vec2(g.size().x + 26.0, 46.0), Sense::click());
            if resp.hovered() || self.page == p {
                c.painter().rect_filled(q, 0.0, Color32::from_white_alpha(if self.page == p { 45 } else { 28 }));
            }
            c.painter().galley(q.center() - g.size() * 0.5, g, Color32::WHITE);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.open(p);
            }
        }
        c.add_space(14.0);
        let w = (c.available_width() - 240.0).clamp(120.0, 460.0);
        let e = c.add(TextEdit::singleline(&mut self.search).desired_width(w).margin(Margin::symmetric(10, 6)).hint_text(t("Hledat hry")).background_color(Color32::WHITE).text_color(TEXT));
        if e.changed() && !self.search.is_empty() && self.page != Page::Games {
            self.open(Page::Games);
        }
        c.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let g = ui.painter().layout_no_wrap(s.profile.name.clone(), bold(15.0), Color32::WHITE);
            let (q, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 46.0), Sense::click());
            let h = Rect::from_center_size(q.left_center() + vec2(15.0, 0.0), Vec2::splat(30.0));
            ui.painter().circle_filled(h.center(), 16.0, Color32::from_white_alpha(70));
            ui::picture(ui.painter(), h, s.portrait("head"), 15.0);
            ui.painter().galley(pos2(h.right() + 8.0, q.center().y - g.size().y * 0.5), g, Color32::WHITE);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.open(Page::Profile);
            }
            ui.add_space(8.0);
            let sum = ui::number(s.profile.goxy as f64);
            let g = ui.painter().layout_no_wrap(sum, bold(15.0), Color32::WHITE);
            let (q, resp) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 46.0), Sense::hover());
            ui::coin(ui.painter(), q.left_center() + vec2(11.0, 0.0), 9.5);
            ui.painter().galley(q.left_center() + vec2(26.0, -g.size().y * 0.5), g, Color32::WHITE);
            resp.on_hover_text(t("Goxy: herní mince. Získáš je za odznaky a denní odměnu."));
        });
    }

    fn sidebar(&mut self, ui: &mut Ui, s: &mut Store) {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(10.0);
        let col = theme(s.profile.settings.theme);
        let badge = s.lan.len();
        let online = s.profile.friends.iter().filter(|f| s.friend_at(&f.name).is_some()).count();
        for (icon, name, p, n) in [
            ("🏠", "Domů", Page::Home, 0),
            ("👤", "Profil", Page::Profile, 0),
            ("👥", "Přátelé", Page::Friends, online),
            ("👕", "Postava", Page::Avatar, 0),
            ("🎮", "Hry", Page::Games, 0),
            ("📶", "Hra v síti", Page::Lan, badge),
            ("🛒", "Katalog", Page::Catalog, 0),
            ("🔧", "Tvorba", Page::Create, 0),
            ("⚙", "Nastavení", Page::Settings, 0),
        ] {
            let on = self.page == p;
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 39.0), Sense::click());
            let pt = ui.painter();
            if on || resp.hovered() {
                pt.rect_filled(r, 0.0, if on { Color32::from_rgb(0xEC, 0xF3, 0xFA) } else { Color32::from_rgb(0xF3, 0xF5, 0xF7) });
            }
            if on {
                pt.rect_filled(Rect::from_min_size(r.min, vec2(4.0, r.height())), 0.0, col);
            }
            let c = if on || resp.hovered() { col } else { Color32::from_rgb(0x4A, 0x51, 0x5A) };
            pt.text(r.left_center() + vec2(28.0, 0.0), Align2::CENTER_CENTER, icon, font(18.0), c);
            let g = ui::fit(pt, t(name), font(16.0), r.width() - if n > 0 { 88.0 } else { 56.0 }, if on { col } else { TEXT });
            pt.galley(pos2(r.left() + 50.0, r.center().y - 1.0 - g.size().y * 0.5), g, TEXT);
            if n > 0 {
                let q = r.right_center() - vec2(22.0, 0.0);
                pt.circle_filled(q, 10.0, ORANGE);
                pt.text(q, Align2::CENTER_CENTER, n, bold(12.0), Color32::WHITE);
            }
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, t(name)));
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.open(p);
            }
        }
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            let ready = s.profile.last_daily != crate::profile::now() / 86400;
            ui.add_enabled_ui(ready, |ui| {
                if ui::button_fit(ui, if ready { t("Denní odměna") } else { t("Odměna zítra") }, Kind::Orange, vec2(150.0, 36.0), 15.0).clicked() && s.profile.claim_daily() {
                    s.profile.save();
                    s.audio.play("buy");
                    s.toast(t("Denní odměna"), tr!("+{} goxů", 25));
                }
            });
        });
    }

    // ── Stránky ─────────────────────────────────────────────────────────

    fn tiles(&mut self, ui: &mut Ui, s: &mut Store, ids: &[String]) {
        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
        ui.horizontal_wrapped(|ui| {
            for id in ids {
                let tex = s.place_thumb(ui.ctx(), id);
                let Some(p) = s.place(id) else { continue };
                let n = s.playing(&p.meta.title);
                let pl = s.profile.played.get(id);
                let (line, line_color) = if n > 0 {
                    (tr!("V síti hraje: {}", n), GREEN)
                } else {
                    match pl.filter(|p| p.visits > 0) {
                        Some(x) => (tr!("Hráno {}", ui::ago_raw(x.last)), DIM),
                        None => (i18n::game(&p.meta.genre), DIM),
                    }
                };
                let fav = pl.is_some_and(|p| p.favorite);
                let mine = p.path.is_some();
                let tag = if fav { Some(("♥".into(), RED)) } else { mine.then(|| (t("Moje").into(), Color32::from_rgb(0x2E, 0x6F, 0xB5))) };
                let title = i18n::game(&p.meta.title);
                if ui::tile(ui, Tile { tex, title: &title, line, line_color, tag, size: vec2(200.0, 112.5) }).clicked() {
                    self.page = Page::Detail(id.clone());
                }
            }
        });
    }

    fn home(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        ui.horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(112.0), Sense::click());
            ui.painter().circle_filled(r.center(), 57.0, LINE);
            ui.painter().circle_filled(r.center(), 56.0, Color32::WHITE);
            ui::picture(ui.painter(), r.shrink(1.0), s.portrait("head"), 55.0);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.open(Page::Avatar);
            }
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.add_space(30.0);
                ui.label(RichText::new(tr!("Ahoj, {}!", s.profile.name)).font(font(36.0)).color(TEXT));
            });
        });
        let mut go = self.friend_strip(ui, s);
        go = self.servers(ui, s, t("Právě se hraje v tvé síti"), true).or(go);
        let mut recent: Vec<(u64, String)> = s.places.iter().filter_map(|p| s.profile.played.get(&p.id).filter(|x| x.visits > 0).map(|x| (x.last, p.id.clone()))).collect();
        recent.sort_by(|a, b| b.0.cmp(&a.0));
        let recent: Vec<String> = recent.into_iter().map(|r| r.1).take(8).collect();
        if !recent.is_empty() {
            if section(ui, t("Pokračovat"), true) {
                self.open(Page::Games);
            }
            self.tiles(ui, s, &recent);
        }
        let fresh: Vec<String> = s.places.iter().filter(|p| p.path.is_none() && !recent.contains(&p.id)).map(|p| p.id.clone()).collect();
        if !fresh.is_empty() {
            if section(ui, t("Doporučené pro tebe"), recent.is_empty()) {
                self.open(Page::Games);
            }
            self.tiles(ui, s, &fresh);
        }
        let mine: Vec<String> = s.places.iter().filter(|p| p.path.is_some() && !recent.contains(&p.id)).map(|p| p.id.clone()).take(8).collect();
        if !mine.is_empty() {
            section(ui, t("Moje hry"), false);
            self.tiles(ui, s, &mine);
        }
        go
    }

    /// Pruh s kulatými portréty přátel; zelená tečka = právě hraje v místní síti.
    fn friend_strip(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        let mut list = s.profile.friends.clone();
        if list.is_empty() {
            return None;
        }
        list.sort_by_key(|f| (s.friend_at(&f.name).is_none(), std::cmp::Reverse(f.seen)));
        if section(ui, &tr!("Přátelé ({})", list.len()), true) {
            self.open(Page::Friends);
        }
        let mut go = None;
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for f in list.into_iter().take((ui.available_width() / 98.0) as usize) {
                    let at = s.friend_at(&f.name).cloned();
                    let (r, resp) = ui.allocate_exact_size(vec2(84.0, 104.0), Sense::click());
                    let c = r.center_top() + vec2(0.0, 40.0);
                    ui.painter().circle_filled(c, 39.0, if resp.hovered() { DIM } else { LINE });
                    ui::picture(ui.painter(), Rect::from_center_size(c, Vec2::splat(76.0)), s.other_thumb(&f.avatar, "head"), 38.0);
                    if at.is_some() {
                        ui.painter().circle(c + vec2(28.0, 28.0), 8.0, GREEN, Stroke::new(2.0, CARD));
                    }
                    let g = ui.painter().layout_no_wrap(f.name.chars().take(12).collect(), font(13.5), TEXT);
                    ui.painter().galley(pos2(r.center().x - g.size().x * 0.5, r.top() + 84.0), g, TEXT);
                    ui::need(ui.ctx(), &f.name);
                    let tip = at.as_ref().map_or_else(|| tr!("Naposledy spolu {}", ui::ago_raw(f.seen)), |l| tr!("Hraje: {}", i18n::game_raw(&l.place, 0)));
                    if resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        match at {
                            Some(l) => go = Some(Go::Join { addr: l.addr, title: l.place }),
                            None => self.open(Page::Friends),
                        }
                    }
                }
            });
        });
        go
    }

    fn friends(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        let mut go = None;
        section(ui, t("Přátelé"), false);
        ui::para(ui, i18n::raw("Přítele přidáš ve hře: Esc, záložka Hráči a „Přidat přítele“. Druhý hráč to musí potvrdit."), font(15.0), DIM);
        ui.add_space(6.0);
        let mut list = s.profile.friends.clone();
        list.sort_by_key(|f| (s.friend_at(&f.name).is_none(), f.name.to_lowercase()));
        for f in list {
            let at = s.friend_at(&f.name).cloned();
            ui::need(ui.ctx(), &f.name);
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 33.0, LINE);
                    ui::picture(ui.painter(), r, s.other_thumb(&f.avatar, "head"), 32.0);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.add_space(8.0);
                        ui.label(RichText::new(&f.name).font(bold(17.0)));
                        match &at {
                            Some(l) => ui.label(RichText::new(tr!("Hraje: {}", i18n::game_raw(&l.place, 0))).color(GREEN)),
                            None => ui.label(RichText::new(tr!("Naposledy spolu {}", ui::ago_raw(f.seen))).color(DIM)),
                        };
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, t("Odebrat"), Kind::Plain).clicked() {
                            self.ask = Some(Ask::Unfriend(f.name.clone()));
                        }
                        if let Some(l) = at {
                            if button(ui, t("Připojit se"), Kind::Green).clicked() {
                                go = Some(Go::Join { addr: l.addr, title: l.place });
                            }
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
        go
    }

    fn servers(&mut self, ui: &mut Ui, s: &mut Store, title: &str, hide_empty: bool) -> Option<Go> {
        let mut go = None;
        if s.lan.is_empty() && hide_empty {
            return None;
        }
        section(ui, title, false);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            if s.lan.is_empty() {
                ui.label(RichText::new(if s.lan_known { t("Nikdo teď v síti nehraje. Spusť hru s volbou „Pustit hráče ze sítě“ a ostatní ji tu uvidí.") } else { t("Hledám servery…") }).color(DIM));
            }
            for l in s.lan.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(i18n::game(&l.place)).font(bold(16.0)));
                    ui.label(RichText::new(format!("{}  ·  {}/{}  ·  {}", i18n::game(&l.host), l.players, l.max_players, l.addr)).color(DIM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(l.players < l.max_players, |ui| {
                            if button(ui, t("Připojit se"), Kind::Green).clicked() {
                                go = Some(Go::Join { addr: l.addr.clone(), title: l.place.clone() });
                            }
                        });
                    });
                });
            }
        });
        go
    }

    fn games(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        let q = self.search.trim().to_lowercase();
        let hit = |p: &crate::store::Place| q.is_empty() || [&p.meta.title, &p.meta.genre, &p.meta.description].iter().any(|x| x.to_lowercase().contains(&q) || i18n::game_raw(x, 0).to_lowercase().contains(&q));
        let list = |f: &dyn Fn(&crate::store::Place) -> bool| -> Vec<String> { s.places.iter().filter(|p| hit(p) && f(p)).map(|p| p.id.clone()).collect() };
        let fav = list(&|p| s.profile.played.get(&p.id).is_some_and(|x| x.favorite));
        let (all, mine) = (list(&|p| p.path.is_none()), list(&|p| p.path.is_some()));
        let groups = [(t("Oblíbené"), fav), (if q.is_empty() { t("Všechny hry") } else { t("Nalezené hry") }, all), (t("Moje hry"), mine)];
        if groups.iter().all(|g| g.1.is_empty()) {
            section(ui, t("Hry"), false);
            ui.label(RichText::new(tr!("Nic neodpovídá hledání „{}“.", self.search)).color(DIM));
        }
        for (name, ids) in groups {
            if !ids.is_empty() {
                section(ui, name, false);
                self.tiles(ui, s, &ids);
            }
        }
        None
    }

    fn detail(&mut self, ui: &mut Ui, s: &mut Store, id: &str) -> Option<Go> {
        let mut go = None;
        let tex = s.place_thumb(ui.ctx(), id);
        let Some(p) = s.place(id) else {
            self.open(Page::Games);
            return None;
        };
        let (m, mine) = (p.meta.clone(), p.path.is_some());
        let stop = blocked(&p.dm);
        let played = s.profile.played.get(id).cloned().unwrap_or_default();
        ui.add_space(6.0);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let w = (ui.available_width() * 0.6).min(620.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::hover());
                ui::picture(ui.painter(), r, tex, 3.0);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add(Label::new(RichText::new(i18n::game(&m.title)).font(font(30.0))).wrap());
                    ui.label(RichText::new(tr!("Autor: {}", m.creator)).color(DIM));
                    ui.add_space((w * 9.0 / 16.0 - 253.0).max(8.0));
                    if ui::button_fit(ui, &format!("▶  {}", t("Hrát")), Kind::Green, vec2(ui.available_width(), 56.0), 24.0).clicked() {
                        go = Some(Go::Play { id: id.into(), lan: self.lan_play && stop.is_none() });
                    }
                    ui.add_space(6.0);
                    match &stop {
                        Some(why) => {
                            ui::para(ui, why, font(13.5), RED);
                        }
                        None => {
                            ui.checkbox(&mut self.lan_play, t("Pustit hráče ze sítě")).on_hover_text(t("Ostatní počítače v místní síti hru uvidí a mohou se připojit. Windows se může zeptat na povolení ve firewallu."));
                        }
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if button(ui, &format!("{} {}", if played.favorite { "♥" } else { "♡" }, if played.favorite { t("Oblíbená") } else { t("Oblíbit") }), Kind::Plain).clicked() {
                            let e = s.profile.played.entry(id.into()).or_default();
                            e.favorite = !e.favorite;
                            s.profile.save();
                        }
                        if button(ui, if mine { t("Upravit") } else { t("Upravit kopii") }, Kind::Plain).clicked() {
                            go = Some(Go::Edit(id.into()));
                        }
                    });
                    ui.add_space(2.0);
                    if button(ui, t("Autoři a licence"), Kind::Plain).clicked() {
                        self.open(Page::Credits(id.into()));
                    }
                });
            });
        });
        section(ui, t("Popis"), false);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui::para(ui, &i18n::game_raw(&m.description, 0), font(15.0), TEXT);
            ui.add_space(10.0);
            ui.separator();
            ui.columns(4, |c| {
                for (u, (a, b)) in c.iter_mut().zip([
                    (t("Žánr"), i18n::game(&m.genre)),
                    (t("Hráčů nejvýš"), m.max_players.to_string()),
                    (t("Tvoje návštěvy"), played.visits.to_string()),
                    (t("Odehráno"), if played.seconds == 0 { "–".into() } else { ui::duration(played.seconds) }),
                ]) {
                    u.vertical_centered(|ui| {
                        ui.label(RichText::new(a).color(DIM).font(font(13.0)));
                        ui.label(RichText::new(b).font(bold(16.0)));
                    });
                }
            });
        });
        let badges: Vec<_> = s.profile.badges.iter().filter(|b| b.place == id).cloned().collect();
        if !badges.is_empty() {
            section(ui, t("Tvoje odznaky z této hry"), false);
            badge_row(ui, &badges, None);
        }
        let live: Vec<_> = s.lan.iter().filter(|l| l.place == m.title).cloned().collect();
        if !live.is_empty() {
            let keep = std::mem::replace(&mut s.lan, live);
            go = self.servers(ui, s, t("Servery v síti"), true).or(go);
            s.lan = keep;
        }
        go
    }

    /// Kdo vytvořil soubory, které jsou ve hře, a za jakých podmínek se smí používat.
    fn credits(&mut self, ui: &mut Ui, s: &mut Store, id: &str) -> Option<Go> {
        let Some(p) = s.place(id) else {
            self.open(Page::Games);
            return None;
        };
        let (m, list) = (p.meta.clone(), crate::credits::of(&p.dm));
        section(ui, t("Autoři a licence"), false);
        ui.horizontal(|ui| {
            if button(ui, t("Zpět na hru"), Kind::Plain).clicked() {
                self.open(Page::Detail(id.into()));
            }
            ui.add_space(6.0);
            ui.add(Label::new(RichText::new(i18n::game(&m.title)).font(bold(18.0))).truncate());
        });
        ui.add_space(2.0);
        ui.label(RichText::new(tr!("Autor hry: {}", m.creator)).color(DIM));
        ui.add_space(8.0);
        if let Some(l) = crate::credits::show(ui, &list, false) {
            ui.ctx().copy_text(l.clone());
            s.toast(t("Odkaz je ve schránce"), l);
        }
        None
    }

    fn catalog(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        section(ui, t("Katalog"), false);
        ui.horizontal_wrapped(|ui| self.tabs(ui));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.find).desired_width(220.0).margin(Margin::symmetric(10, 6)).hint_text(t("Hledat v katalogu")));
            ComboBox::from_id_salt("razeni").width(150.0).selected_text(t(SORTS[self.sort])).show_ui(ui, |ui| {
                for (i, n) in SORTS.iter().enumerate() {
                    ui.selectable_value(&mut self.sort, i, t(n));
                }
            });
            ui.add_space(6.0);
            ui.checkbox(&mut self.owned_only, t("Jen to, co ještě nemám"));
        });
        ui.add_space(10.0);
        // Hledá se ve všech kartách najednou.
        let q = self.find.trim().to_lowercase();
        let all: Vec<Ware> = if q.is_empty() { Ware::of_tab(self.tab) } else { (0..WARE_TABS.len()).flat_map(Ware::of_tab).collect() };
        let mut wares: Vec<Ware> = all.into_iter().filter(|w| (!self.owned_only || !s.owns(*w)) && (q.is_empty() || w.name().to_lowercase().contains(&q))).collect();
        sort_wares(&mut wares, self.sort);
        if wares.is_empty() {
            ui.label(RichText::new(if q.is_empty() { t("Tady už máš všechno.").to_string() } else { tr!("Nic neodpovídá hledání „{}“.", self.find) }).color(DIM));
        }
        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
        ui.horizontal_wrapped(|ui| {
            for w in wares {
                let tex = s.ware_thumb(w);
                let own = s.owns(w);
                let line = if own { t("V inventáři").into() } else if w.reward().is_some() { t("Za odznak").into() } else if w.price() == 0 { t("Zdarma").into() } else { tr!("{} goxů", w.price()) };
                let c = if own { DIM } else if w.reward().is_some() { Color32::from_rgb(0x7A, 0x4F, 0xC0) } else if w.price() == 0 { GREEN } else { Color32::from_rgb(0xB3, 0x7A, 0x0C) };
                let tag = s.wearing(w).then(|| (t("Máš na sobě").into(), Color32::from_rgb(0x2E, 0x6F, 0xB5)));
                if ui::tile(ui, Tile { tex, title: w.name(), line, line_color: c, tag, size: Vec2::splat(150.0) }).clicked() {
                    if own {
                        s.wear(w);
                        s.audio.play("click");
                    } else {
                        // Věci na záda ukáže zkoušení zezadu.
                        self.spin = if self.tab == 2 { 2.7 } else { 0.35 };
                        self.ask = Some(Ask::Buy(w));
                    }
                }
            }
        });
        None
    }

    fn tabs(&mut self, ui: &mut Ui) {
        for (i, name) in WARE_TABS.iter().enumerate() {
            if button(ui, t(name), if self.tab == i { Kind::Blue } else { Kind::Plain }).clicked() {
                self.tab = i;
            }
        }
    }

    fn avatar(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        section(ui, t("Postava"), false);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                card(ui, |ui| {
                    let size = vec2(300.0, 380.0);
                    let (r, resp) = ui.allocate_exact_size(size, Sense::drag());
                    let av = s.profile.avatar.clone();
                    self.preview3d(ui, r, s, &av, &body_cam());
                    if resp.dragged() {
                        self.spin += resp.drag_delta().x * 0.012;
                    }
                    resp.on_hover_cursor(CursorIcon::Grab);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.walk, t("Chůze na místě"));
                        ui.label(RichText::new(t("Táhnutím otočíš")).font(font(13.0)).color(DIM));
                    });
                });
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(t("Barvy těla")).font(bold(16.0)));
                    ui.horizontal_wrapped(|ui| {
                        for (i, name) in [t("Hlava"), t("Tričko"), t("Ruce"), t("Nohy"), t("Vzor trička"), t("Vzor kalhot")].iter().enumerate() {
                            if button_sized(ui, name, if self.part == i { Kind::Blue } else { Kind::Plain }, vec2(0.0, 28.0), 13.5).clicked() {
                                self.part = i;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    ui.horizontal_wrapped(|ui| {
                        let a = &mut s.profile.avatar;
                        let slot = [&mut a.head, &mut a.torso, &mut a.arms, &mut a.legs, &mut a.shirt_color, &mut a.pants_color].into_iter().nth(self.part).unwrap();
                        let mut hit = false;
                        for c in PALETTE {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                            let on = *slot == rgb(*c);
                            ui.painter().rect_filled(r, 4.0, ui::col(rgb(*c)));
                            ui.painter().rect_stroke(r, 4.0, if on { Stroke::new(3.0, Color32::from_rgb(0x1E, 0x88, 0xE0)) } else { Stroke::new(1.0, Color32::from_black_alpha(50)) }, StrokeKind::Inside);
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                *slot = rgb(*c);
                                hit = true;
                            }
                        }
                        if hit {
                            s.profile.save();
                        }
                    });
                });
                ui.add_space(8.0);
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(t("Šatník")).font(bold(16.0)));
                    ui.horizontal_wrapped(|ui| self.tabs(ui));
                    ui.add_space(6.0);
                    let mine: Vec<Ware> = Ware::of_tab(self.tab).into_iter().filter(|w| s.owns(*w)).collect();
                    if mine.is_empty() {
                        ui.label(RichText::new(t("Zatím nic. Podívej se do katalogu.")).color(DIM));
                    }
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    ui.horizontal_wrapped(|ui| {
                        for w in mine {
                            let tex = s.ware_thumb(w);
                            let (r, resp) = ui.allocate_exact_size(vec2(92.0, 112.0), Sense::click());
                            let on = s.wearing(w);
                            ui::picture(ui.painter(), Rect::from_min_size(r.min, Vec2::splat(92.0)), tex, 4.0);
                            ui.painter().rect_stroke(Rect::from_min_size(r.min, Vec2::splat(92.0)), 4.0, if on { Stroke::new(3.0, Color32::from_rgb(0x1E, 0x88, 0xE0)) } else { Stroke::new(1.0, LINE) }, StrokeKind::Inside);
                            ui::clipped(ui.painter(), r.left_bottom() - vec2(0.0, 18.0), w.name(), font(12.5), TEXT, 92.0, 1);
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                s.wear(w);
                                s.audio.play("click");
                            }
                        }
                    });
                    if button(ui, t("Otevřít katalog"), Kind::Plain).clicked() {
                        self.page = Page::Catalog;
                    }
                });
            });
        });
        None
    }

    fn preview3d(&mut self, ui: &mut Ui, r: Rect, s: &mut Store, av: &Avatar, cam: &Camera) {
        ui.ctx().request_repaint();
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        let k = ui.ctx().pixels_per_point();
        let px = ((r.width() * k) as u32, (r.height() * k) as u32);
        if self.preview.as_ref().is_none_or(|t| t.size != px) {
            let old = self.preview.take().and_then(|t| t.egui_id);
            let mut t = s.r.target(px.0, px.1);
            s.r.register(&mut t, old);
            self.preview = Some(t);
        }
        let mut f = Scene3::default();
        let root = CF::yaw(Vec3::ZERO, self.spin);
        let (vel, state) = if self.walk { (root.look() * 16.0, CharState::Run) } else { (Vec3::ZERO, CharState::Idle) };
        let pose = Pose { root, vel, state, avatar: av, tool: &[], alpha: 1.0, emote: "" };
        self.anim.update(&pose, dt);
        self.anim.draw(&pose, &mut f);
        let mut disc = crate::render::Inst::new(&CF::xyz(0.0, -2.72, 0.0), goxx_core::vec3(4.6, 0.2, 4.6), rgb(0xB9C4CF), 1.0);
        disc.size[3] = 0.05;
        f.push(crate::mesh::Mesh::Cylinder, disc);
        let t = self.preview.as_ref().unwrap();
        s.r.draw(t, cam, &studio_env([0.84, 0.88, 0.93]), &mut f);
        ui::picture(ui.painter(), r, t.egui_id, 3.0);
    }

    fn create(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        let mut go = None;
        section(ui, t("Tvorba"), false);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(t("Postav si vlastní hru")).font(bold(18.0)));
                    ui.set_max_width(ui.available_width() - 170.0);
                    ui::para(ui, i18n::raw("Studio má průzkumník, vlastnosti, krajinu, stavebnice a skripty v Lua. Hotovou hru hned zkusíš s kamarády v síti."), font(15.0), DIM);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button_sized(ui, t("Nová hra"), Kind::Green, vec2(130.0, 42.0), 17.0).clicked() {
                        self.ask = Some(Ask::New);
                    }
                });
            });
        });
        section(ui, t("Moje hry"), false);
        let mine: Vec<String> = s.places.iter().filter(|p| p.path.is_some()).map(|p| p.id.clone()).collect();
        if mine.is_empty() {
            ui::para(ui, i18n::raw("Zatím tu nic není. Založ novou hru, nebo otevři kopii některé z hotových a podívej se, jak je udělaná."), font(15.0), DIM);
        }
        for id in mine {
            let tex = s.place_thumb(ui.ctx(), &id);
            let p = s.place(&id).unwrap();
            let (m, lan) = (p.meta.clone(), self.lan_play && blocked(&p.dm).is_none());
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(142.0, 80.0), Sense::hover());
                    ui::picture(ui.painter(), r, tex, 3.0);
                    ui.vertical(|ui| {
                        ui.add_space(10.0);
                        ui.label(RichText::new(i18n::game(&m.title)).font(bold(17.0)));
                        ui.label(RichText::new(tr!("{} · hráčů nejvýš: {}", i18n::game_raw(&m.genre, 0), m.max_players)).color(DIM));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, t("Smazat"), Kind::Plain).clicked() {
                            self.ask = Some(Ask::Delete(id.clone()));
                        }
                        if button(ui, t("Upravit"), Kind::Blue).clicked() {
                            go = Some(Go::Edit(id.clone()));
                        }
                        if button(ui, t("Hrát"), Kind::Green).clicked() {
                            go = Some(Go::Play { id: id.clone(), lan });
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
        section(ui, t("Hotové hry k rozebrání"), false);
        ui.horizontal_wrapped(|ui| {
            for (id, name) in s.places.iter().filter(|p| p.path.is_none()).map(|p| (p.id.clone(), i18n::game(&p.meta.title))) {
                if button(ui, &name, Kind::Plain).on_hover_text(t("Otevře ve Studiu kopii, původní hra zůstane beze změny.")).clicked() {
                    go = Some(Go::Edit(id));
                }
            }
        });
        go
    }

    fn lan(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        let mut go = self.servers(ui, s, t("Servery v tvé síti"), false);
        section(ui, t("Připojit se na adresu"), false);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui::para(ui, i18n::raw("Adresu a port najde hostitel v nabídce hry (Esc). Přes internet musí mít přesměrovaný port."), font(15.0), DIM);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if self.addr.is_empty() {
                    self.addr = s.profile.last_address.clone();
                }
                let e = ui.add(TextEdit::singleline(&mut self.addr).desired_width(300.0).margin(Margin::symmetric(10, 7)).hint_text("192.168.0.10:53640"));
                let ok = !self.addr.trim().is_empty();
                ui.add_enabled_ui(ok, |ui| {
                    if button(ui, t("Připojit"), Kind::Green).clicked() || (ok && e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                        let a = self.addr.trim().to_string();
                        let a = if a.contains(':') { a } else { format!("{a}:{}", goxx_core::net::DEFAULT_PORT) };
                        s.profile.last_address = a.clone();
                        s.profile.save();
                        go = Some(Go::Join { title: a.clone(), addr: a });
                    }
                });
            });
        });
        go
    }

    fn profile(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(220.0), Sense::hover());
                ui::picture(ui.painter(), r, s.portrait("body"), 4.0);
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&s.profile.name).font(font(34.0)));
                    ui.label(RichText::new(tr!("Dní v Goxxuxii: {}", crate::profile::now().saturating_sub(s.profile.created) / 86400 + 1)).color(DIM));
                    ui.add_space(14.0);
                    let visits: u32 = s.profile.played.values().map(|p| p.visits).sum();
                    let secs: u64 = s.profile.played.values().map(|p| p.seconds).sum();
                    Grid::new("cisla").spacing([36.0, 4.0]).show(ui, |ui| {
                        for name in [t("Návštěvy her"), t("Odehráno"), t("Odznaky"), t("Věci v šatníku")] {
                            ui.label(RichText::new(name).color(DIM).font(font(13.5)));
                        }
                        ui.end_row();
                        let n = s.profile.items.len() + s.profile.faces.len() + s.profile.shirts.len() + s.profile.pants.len() + crate::figure::REWARDS.iter().filter(|r| s.owns(Ware::Item(r.0))).count();
                        for t in [visits.to_string(), if secs == 0 { "–".into() } else { ui::duration(secs) }, s.profile.badges.len().to_string(), n.to_string()] {
                            ui.label(RichText::new(t).font(bold(19.0)));
                        }
                    });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if button(ui, t("Upravit postavu"), Kind::Plain).clicked() {
                            self.page = Page::Avatar;
                        }
                        if button(ui, t("Snímky a videa"), Kind::Plain).clicked() {
                            crate::record::open_dir();
                        }
                    });
                });
            });
        });
        section(ui, t("Odznaky"), false);
        if s.profile.badges.is_empty() {
            ui::para(ui, i18n::raw("Odznaky získáš hraním: za sesbírané mince, doběhnutou dráhu nebo přežitou katastrofu."), font(15.0), DIM);
        } else {
            let names = s.places.iter().map(|p| (p.id.clone(), i18n::game(&p.meta.title))).collect();
            let mut b = s.profile.badges.clone();
            b.reverse();
            badge_row(ui, &b, Some(names));
        }
        None
    }

    fn settings(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        section(ui, t("Nastavení"), false);
        let before = serde_json::to_string(&s.profile.settings).unwrap_or_default();
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.columns(2, |c| {
                settings_ui(&mut c[0], s);
                let ui = &mut c[1];
                ui.label(RichText::new(t("Jazyk")).font(bold(16.0)));
                ui::language(ui, &mut s.profile.settings.lang, 190.0);
                ui.add_space(14.0);
                ui.label(RichText::new(t("Jméno hráče")).font(bold(16.0)));
                if self.name.is_empty() {
                    self.name = s.profile.name.clone();
                }
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.name).desired_width(190.0).char_limit(20).margin(Margin::symmetric(8, 6)));
                    let n = clean_name(&self.name);
                    ui.add_enabled_ui(n != s.profile.name && !self.name.trim().is_empty(), |ui| {
                        if button(ui, t("Uložit"), Kind::Blue).clicked() {
                            s.profile.name = n.clone();
                            self.name = n;
                            s.profile.save();
                            s.toast(t("Uloženo"), t("Nové jméno uvidí ostatní při dalším připojení."));
                        }
                    });
                });
                ui.add_space(14.0);
                ui.label(RichText::new(t("Barva horní lišty")).font(bold(16.0)));
                ui.horizontal(|ui| {
                    for (i, (name, col)) in THEMES.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                        ui.painter().rect_filled(r, 4.0, *col);
                        if s.profile.settings.theme == i {
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, "✔", font(18.0), Color32::WHITE);
                        }
                        if resp.on_hover_text(t(name)).clicked() {
                            s.profile.settings.theme = i;
                        }
                    }
                });
                ui.add_space(14.0);
                ui.label(RichText::new(t("Grafika (po dalším spuštění)")).font(bold(16.0)));
                let gfx = &mut s.profile.settings.gfx;
                ComboBox::from_id_salt("grafika").width(190.0).selected_text(t(crate::gfx::LIST[crate::gfx::index(gfx)].1)).show_ui(ui, |ui| {
                    for (code, name) in crate::gfx::LIST {
                        ui.selectable_value(gfx, code.to_string(), t(name));
                    }
                });
                ui.label(RichText::new(crate::gfx::running(&s.r.rs.adapter)).font(font(13.0)).color(DIM));
                ui.add_space(14.0);
                s.updater.settings(ui, &mut s.profile);
                ui.add_space(14.0);
                ui.label(RichText::new(t("Data hráče a vlastní hry")).font(bold(16.0)));
                ui.add(Label::new(RichText::new(crate::profile::root().display().to_string()).font(font(13.0)).color(DIM)).wrap().selectable(true));
            });
        });
        if ui.input(|i| !i.pointer.any_down()) && before != serde_json::to_string(&s.profile.settings).unwrap_or_default() || ui.input(|i| i.pointer.any_released()) {
            s.profile.save();
        }
        None
    }

    fn welcome(&mut self, ui: &mut Ui, s: &mut Store) {
        let r = ui.max_rect();
        let col = theme(s.profile.settings.theme);
        ui.painter().rect_filled(r, 0.0, col);
        for i in 0..26 {
            let h = |k: f32| (i as f32 * k).sin() * 43758.547 % 1.0;
            let c = pos2(r.left() + h(12.98).abs() * r.width(), r.top() + h(78.23).abs() * r.height());
            ui.painter().rect_filled(Rect::from_center_size(c, Vec2::splat(30.0 + 90.0 * h(37.7).abs())), 6.0, Color32::from_white_alpha(9));
        }
        Area::new(Id::unique("vitej")).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(CARD).corner_radius(8.0).inner_margin(34.0).show(ui, |ui| {
                ui.set_width(380.0);
                ui.vertical_centered(|ui| {
                    ui::language(ui, &mut s.profile.settings.lang, 150.0);
                    let (q, _) = ui.allocate_exact_size(vec2(100.0, 92.0), Sense::hover());
                    ui::logo(ui.painter(), q.center(), 42.0, false);
                    ui.label(RichText::new("Project Goxxuxia").font(font(30.0)));
                    ui.label(RichText::new(t("Hraj hry z kostek a stav si vlastní.")).color(DIM));
                    ui.add_space(18.0);
                    let e = ui.add(TextEdit::singleline(&mut self.name).desired_width(300.0).char_limit(20).font(font(18.0)).margin(Margin::symmetric(12, 9)).hint_text(t("Jak ti budeme říkat?")));
                    if !e.has_focus() && self.name.is_empty() {
                        e.request_focus();
                    }
                    ui.label(RichText::new(t("Písmena, číslice a podtržítko, nejvýš 20 znaků.")).font(font(12.5)).color(DIM));
                    ui.add_space(12.0);
                    let ok = self.name.chars().any(|c| c.is_alphanumeric());
                    ui.add_enabled_ui(ok, |ui| {
                        if button_sized(ui, t("Začít hrát"), Kind::Green, vec2(300.0, 46.0), 19.0).clicked() || (ok && ui.input(|i| i.key_pressed(Key::Enter))) {
                            s.profile.name = clean_name(&self.name);
                            self.name.clear();
                            s.profile.save();
                            s.audio.play("win");
                        }
                    });
                });
            });
        });
    }

    fn dialogs(&mut self, ui: &mut Ui, s: &mut Store) -> Option<Go> {
        let ask = self.ask.take()?;
        let (mut keep, mut go) = (true, None);
        let m = Modal::new(Id::unique("dotaz")).frame(egui::Frame::new().fill(CARD).corner_radius(6.0).inner_margin(24.0)).show(ui.ctx(), |ui| match &ask {
            Ask::Buy(w) => {
                ui.set_width(340.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(w.name()).font(font(24.0)));
                    let (r, resp) = ui.allocate_exact_size(vec2(260.0, 300.0), Sense::drag());
                    let av = w.on(&s.profile.avatar);
                    self.preview3d(ui, r, s, &av, &w.fitting_cam());
                    if resp.dragged() {
                        self.spin += resp.drag_delta().x * 0.012;
                    }
                    resp.on_hover_cursor(CursorIcon::Grab);
                    ui.label(RichText::new(t("Takhle ti to bude slušet. Táhnutím otočíš.")).font(font(13.0)).color(DIM));
                    ui.add_space(6.0);
                    if let Some((_, place, _, title)) = w.reward() {
                        let game = s.place(place).map(|p| i18n::game(&p.meta.title)).unwrap_or_default();
                        ui::para(ui, &tr!("Nedá se koupit. Dostaneš ji za odznak „{}“ ve hře {}.", i18n::game(title), game), font(15.0), TEXT);
                        return;
                    }
                    let short = w.price().saturating_sub(s.profile.goxy);
                    ui.label(if w.price() == 0 {
                        t("Je zdarma.").to_string()
                    } else if short > 0 {
                        tr!("Stojí {} goxů, ještě ti chybí {}.", w.price(), short)
                    } else {
                        tr!("Stojí {} goxů. Zbude ti {}.", w.price(), s.profile.goxy - w.price())
                    });
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if let Some(r) = w.reward() {
                        if button_sized(ui, t("Hrát"), Kind::Green, vec2(180.0, 38.0), 16.0).clicked() {
                            go = Some(Go::Play { id: r.1.into(), lan: false });
                            keep = false;
                        }
                    } else {
                        ui.add_enabled_ui(s.profile.goxy >= w.price(), |ui| {
                            if button_sized(ui, t("Vzít a obléct"), Kind::Green, vec2(180.0, 38.0), 16.0).clicked() {
                                match s.buy(*w) {
                                    Ok(()) => {
                                        if !s.wearing(*w) {
                                            s.wear(*w);
                                        }
                                        s.audio.play("buy");
                                    }
                                    Err(e) => s.toast(t("Nejde to"), e),
                                }
                                keep = false;
                            }
                        });
                    }
                    if button_sized(ui, t("Zavřít"), Kind::Plain, vec2(130.0, 38.0), 16.0).clicked() {
                        keep = false;
                    }
                });
            }
            Ask::Delete(id) => {
                ui.set_width(380.0);
                let name = s.place(id).map(|p| p.meta.title.clone()).unwrap_or_default();
                ui.label(RichText::new(tr!("Smazat hru „{}“?", name)).font(font(22.0)));
                ui::para(ui, i18n::raw("Soubor se přesune do složky „kos“ mezi daty hráče, takže se dá vrátit."), font(15.0), DIM);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if button_sized(ui, t("Smazat"), Kind::Red, vec2(130.0, 38.0), 16.0).clicked() {
                        if let Err(e) = trash(s, id) {
                            s.toast(t("Smazání se nepovedlo"), e);
                        }
                        keep = false;
                    }
                    if button_sized(ui, t("Nechat"), Kind::Plain, vec2(130.0, 38.0), 16.0).clicked() {
                        keep = false;
                    }
                });
            }
            Ask::Unfriend(name) => {
                ui.set_width(380.0);
                ui.label(RichText::new(tr!("Odebrat z přátel hráče {}?", name)).font(font(22.0)));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if button_sized(ui, t("Odebrat"), Kind::Red, vec2(130.0, 38.0), 16.0).clicked() {
                        s.profile.friends.retain(|f| f.name != *name);
                        s.profile.save();
                        keep = false;
                    }
                    if button_sized(ui, t("Nechat"), Kind::Plain, vec2(130.0, 38.0), 16.0).clicked() {
                        keep = false;
                    }
                });
            }
            Ask::New => {
                ui.set_width(420.0);
                ui.label(RichText::new(t("Nová hra")).font(font(24.0)));
                ui.add_space(6.0);
                for (i, (name, d)) in TEMPLATES.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(420.0, 58.0), Sense::click());
                    ui.painter().rect_filled(r, 4.0, if resp.hovered() { Color32::from_rgb(0xEA, 0xF3, 0xFC) } else { Color32::from_rgb(0xF6, 0xF7, 0xF9) });
                    ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
                    ui.painter().text(r.min + vec2(14.0, 9.0), Align2::LEFT_TOP, t(name), bold(16.0), TEXT);
                    ui.painter().text(r.min + vec2(14.0, 32.0), Align2::LEFT_TOP, t(d), font(13.5), DIM);
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        go = Some(Go::New(i));
                        keep = false;
                    }
                }
                ui.add_space(6.0);
                if button(ui, t("Zrušit"), Kind::Plain).clicked() {
                    keep = false;
                }
            }
        });
        if keep && !m.should_close() {
            self.ask = Some(ask);
        }
        go
    }

}

/// Proč hra nesmí do sítě, i s radou, co s tím.
fn blocked(dm: &goxx_core::Dm) -> Option<String> {
    let (name, why) = goxx_core::sound::blocked(&dm.sounds)?;
    Some(i18n::fill(i18n::raw("Do sítě hra nemůže kvůli zvuku „{}“: {}. Oprav to ve Studiu v okně Zvuky."), &[&name, &i18n::raw(why)]))
}

fn trash(s: &mut Store, id: &str) -> Result<(), String> {
    let p = s.place(id).and_then(|p| p.path.clone()).ok_or(t("Hra nemá soubor."))?;
    let dir = crate::profile::root().join("kos");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("{}-{}", crate::profile::now(), p.file_name().unwrap_or_default().to_string_lossy());
    std::fs::rename(&p, dir.join(name)).map_err(|e| e.to_string())?;
    s.places.retain(|x| x.id != id);
    s.forget_thumb(&format!("place:{id}"));
    Ok(())
}

fn badge_row(ui: &mut Ui, b: &[crate::profile::Badge], places: Option<Vec<(String, String)>>) {
    ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
    ui.horizontal_wrapped(|ui| {
        for x in b.iter().take(60) {
            let (r, _) = ui.allocate_exact_size(vec2(240.0, 66.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, 3.0, CARD);
            p.rect_stroke(r, 3.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
            medal(p, r.left_center() + vec2(34.0, -3.0), 18.0);
            ui::clipped(p, r.min + vec2(66.0, 12.0), &i18n::game(&x.title), bold(15.0), TEXT, 166.0, 1);
            let from = places.as_ref().and_then(|l| l.iter().find(|q| q.0 == x.place)).map(|q| q.1.clone());
            ui::clipped(p, r.min + vec2(66.0, 34.0), &from.unwrap_or_else(|| ago(x.when)), font(13.0), DIM, 166.0, 1);
        }
    });
}

/// Přeloží jména dílů ze šablon a stavebnic do jazyka, ve kterém se zrovna staví.
pub fn localize_names(dm: &mut goxx_core::Dm) {
    let names: Vec<_> = dm.iter().filter(|i| !i.class.is_service()).map(|i| (i.id, i.name.clone())).collect();
    for (id, n) in names {
        let new = i18n::raw(&n);
        if new != n {
            dm.set_name(id, new);
        }
    }
}

/// Základ nové hry podle šablony.
pub fn template(n: usize, author: &str) -> goxx_core::Dm {
    let src = match n {
        0 => "local d = Instance.new('Part') d.Name='Deska' d.Size=Vector3.new(200,2,200) d.Position=Vector3.new(0,-1,0) d.Anchored=true d.Material='Grass' d.Color=Color3.fromHex('5BAA46') d.Parent=workspace
              local s = Instance.new('SpawnLocation') s.Position=Vector3.new(0,0.5,0) s.Studs=true s.Parent=workspace",
        1 => "local v = Instance.new('Part') v.Name='Voda' v.Size=Vector3.new(400,4,400) v.Position=Vector3.new(0,-12,0) v.Anchored=true v.CanCollide=false v.Material='Water' v.Transparency=0.35 v.Color=Color3.fromHex('2E86D0') v.Parent=workspace
              for i=0,5 do local o=Instance.new('Part') o.Name='Ostrov' o.Shape='Cylinder' o.Size=Vector3.new(18,12,18) o.Position=Vector3.new((i%2)*7-3,-6+i*1.5,-i*25) o.Anchored=true o.Material='Grass' o.Color=Color3.fromHex('63B34C') o.Parent=workspace end
              local s = Instance.new('SpawnLocation') s.Position=Vector3.new(-3,0.5,0) s.Studs=true s.Parent=workspace",
        _ => "local s = Instance.new('SpawnLocation') s.Position=Vector3.new(0,0.5,0) s.Size=Vector3.new(12,1,12) s.Studs=true s.Parent=workspace",
    };
    let mut dm = goxx_core::server::build_place(src, "šablona").expect("šablona je platná (hlídá test)");
    localize_names(&mut dm);
    dm.meta = goxx_core::dm::Meta {
        title: i18n::raw("Moje hra").into(),
        creator: author.into(),
        description: i18n::raw("Moje první hra v Goxxuxii.").into(),
        genre: "Ostatní".into(),
        max_players: 12,
        cam_from: goxx_core::vec3(34.0, 24.0, 44.0),
        cam_to: goxx_core::vec3(0.0, 0.0, 0.0),
    };
    dm
}


#[cfg(test)]
mod tests {
    use super::*;
    use goxx_core::Class;
    #[test]
    fn templates_are_playable() {
        for i in 0..TEMPLATES.len() {
            let dm = template(i, "A");
            assert!(dm.child_of_class(dm.workspace(), Class::SpawnLocation).is_some());
            let text = serde_json::to_string(&dm.to_json()).unwrap();
            assert_eq!(goxx_core::Dm::from_json(&text).unwrap().len(), dm.len());
        }
    }
}
