#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Project Goxxuxia: klient, domovské stránky a studio v jednom okně.

mod audio;
mod code;
mod credits;
mod decode;
mod figure;
mod game;
mod gfx;
mod i18n;
mod items;
mod land;
mod mesh;
mod moves;
mod profile;
mod record;
mod render;
mod scene;
mod site;
mod sky;
mod store;
mod studio;
mod tones;
mod ui;
mod update;

use eframe::egui::{self, *};
use game::{Loading, Out, Session};
use profile::Profile;
use render::Renderer;
use site::{Go, Page, Site};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use store::Store;
use studio::{End, Studio};

/// Přepínače pro automatické snímky (kontrola vzhledu bez klikání).
#[derive(Default, Clone)]
struct Args {
    shot: Option<String>,
    wait: f32,
    page: String,
    tab: usize,
    play: Option<String>,
    join: Option<String>,
    studio: Option<String>,
    drive: Vec<(String, f32)>,
    size: Option<(f32, f32)>,
    /// Kód jazyka jen pro tento běh (nastavení hráče se nemění).
    lang: Option<String>,
    /// Simulované vstupy: "click:640,400;text:Ahoj;key:Enter;wait:0.5"
    script: std::collections::VecDeque<(String, String)>,
}

fn parse() -> Args {
    let mut a = Args { wait: 1.0, ..Default::default() };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let v = it.next().unwrap_or_default();
        match k.as_str() {
            "--shot" => a.shot = Some(v),
            "--wait" => a.wait = v.parse().unwrap_or(1.0),
            "--page" => a.page = v,
            "--tab" => a.tab = v.parse().unwrap_or(0),
            "--play" => a.play = Some(v),
            // místo:nic | místo:skript | místo:zkouska
            "--studio" => a.studio = Some(v),
            "--join" => a.join = Some(v),
            "--lang" => a.lang = Some(v),
            // např. "w:2,wj:0.5,chat:0" = 2 s dopředu, půl sekundy se skokem, zpráva do chatu
            "--drive" => a.drive = v.split(',').filter_map(|s| s.split_once(':')).map(|(k, t)| (k.to_string(), t.parse().unwrap_or(0.0))).collect(),
            "--ui" => a.script = v.split(';').filter_map(|s| s.split_once(':')).map(|(k, t)| (k.trim().to_string(), t.to_string())).collect(),
            "--size" => a.size = v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))),
            _ => eprintln!("neznámý přepínač {k}"),
        }
    }
    a
}

enum View {
    Site,
    Loading(Loading),
    Game(Box<Session>),
    Studio(Box<Studio>),
}

struct App {
    store: Store,
    site: Site,
    view: View,
    args: Args,
    error: Option<String>,
    began: std::time::Instant,
    shot: Arc<Mutex<Option<Arc<ColorImage>>>>,
    asked: bool,
    pause: std::time::Instant,
    pause_len: f32,
    pick: gfx::Pick,
    /// Kolikátý snímek; po pár snímcích je jasné, že grafika funguje.
    frames: u32,
    running: Arc<AtomicBool>,
    /// Verze, na kterou se hra právě aktualizovala.
    fresh: Option<String>,
    restart: Arc<AtomicBool>,
}

impl App {
    fn go(&mut self, g: Go) {
        match g {
            Go::Play { id, lan } => {
                if let Some(p) = self.store.place(&id) {
                    self.view = View::Loading(Loading::host(&self.store, &id, p.dm.clone(), lan));
                }
            }
            Go::Join { addr, title } => self.view = View::Loading(Loading::join(&self.store, &addr, &title)),
            Go::Edit(id) => {
                if let Some(p) = self.store.place(&id) {
                    let (mut dm, path) = (p.dm.clone(), p.path.clone());
                    if path.is_none() {
                        dm.meta.title = i18n::fill(i18n::raw("{} (kopie)"), &[&i18n::game_raw(&dm.meta.title, 0)]);
                        dm.meta.description = i18n::game_raw(&dm.meta.description, 0);
                        dm.meta.creator = self.store.profile.name.clone();
                    }
                    self.view = View::Studio(Box::new(Studio::new(dm, path)));
                }
            }
            Go::New(n) => self.view = View::Studio(Box::new(Studio::new(site::template(n, &self.store.profile.name), None))),
        }
    }

    fn screenshot(&mut self, ctx: &Context) {
        let Some(path) = self.args.shot.clone() else { return };
        ctx.request_repaint();
        // U hry se čas počítá až od vstupu do světa.
        if matches!(self.view, View::Loading(_)) {
            self.began = std::time::Instant::now();
        }
        let done = self.shot.lock().unwrap().take();
        if let Some(img) = done {
            let px: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
            if let Err(e) = image::save_buffer(&path, &px, img.resolution()[0] as u32, img.resolution()[1] as u32, image::ColorType::Rgba8) {
                eprintln!("{path}: {e}");
            }
            if let View::Game(g) = &self.view {
                println!("{}", g.speed());
            }
            eframe::App::on_exit(self);
            std::process::exit(0);
        } else if !self.args.script.is_empty() {
            self.began = std::time::Instant::now();
        } else if !self.asked && self.began.elapsed().as_secs_f32() > self.args.wait {
            self.asked = true;
            let slot = self.shot.clone();
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |i| *slot.lock().unwrap() = Some(i))));
        }
    }

    fn overlays(&mut self, ctx: &Context) {
        self.store.toasts.retain(|t| t.2.elapsed().as_secs_f32() < 4.5);
        let toasts = self.store.toasts.clone();
        for (i, (t, d, _)) in toasts.iter().rev().enumerate() {
            Area::new(Id::unique(("toast", i))).order(Order::Foreground).anchor(Align2::RIGHT_BOTTOM, vec2(-18.0, -18.0 - i as f32 * 74.0)).show(ctx, |ui| {
                egui::Frame::new().fill(Color32::from_rgb(0x2A, 0x2F, 0x37)).corner_radius(5.0).inner_margin(14.0).show(ui, |ui| {
                    ui.set_width(270.0);
                    ui.label(RichText::new(t).font(ui::bold(15.0)).color(Color32::WHITE));
                    ui.label(RichText::new(d).font(ui::font(13.5)).color(Color32::from_gray(200)));
                });
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if let Some(e) = self.error.clone() {
            let m = Modal::new(Id::unique("chyba")).frame(egui::Frame::new().fill(ui::CARD).corner_radius(6.0).inner_margin(26.0)).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(i18n::t("Odpojeno")).font(ui::font(24.0)));
                ui::para(ui, &i18n::game_raw(&e, 0), ui::font(15.0), ui::TEXT);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if update::other_version(&e) && update::available() && ui::button_sized(ui, i18n::t("Hledat aktualizaci"), ui::Kind::Green, vec2(180.0, 38.0), 16.0).clicked() {
                        self.store.updater.check(&mut self.store.profile, true);
                        return true;
                    }
                    ui::button_sized(ui, i18n::t("Rozumím"), ui::Kind::Blue, vec2(130.0, 38.0), 16.0).clicked()
                })
                .inner
            });
            if m.inner || m.should_close() {
                self.error = None;
            }
        }
    }

    /// F12 vyfotí obrazovku, F9 zapne a vypne video (jen ve hře).
    fn record(&mut self, ctx: &Context) {
        let playing = matches!(self.view, View::Game(_)) || matches!(&self.view, View::Studio(s) if s.testing());
        let (photo, video) = ctx.input(|i| (i.key_pressed(Key::F12), i.key_pressed(Key::F9)));
        if photo {
            self.store.rec.photo();
        }
        if (video && playing) || (!playing && self.store.rec.running().is_some()) {
            self.store.rec.toggle();
        }
        for d in self.store.rec.update(ctx) {
            let (ok, bad, r) = match d {
                record::Done::Photo(r) => (i18n::t("Snímek uložen"), i18n::t("Snímek se nepovedl"), r),
                record::Done::Video(r) => (i18n::t("Video uloženo"), i18n::t("Video se nepovedlo"), r),
            };
            match r {
                Ok(p) => self.store.toast(ok, p.file_name().unwrap_or_default().to_string_lossy()),
                Err(e) => self.store.toast(bad, e),
            }
        }
    }

    fn leave(&mut self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::None));
        ctx.send_viewport_cmd(ViewportCommand::CursorVisible(true));
    }
}

impl App {
    /// Přehraje další krok simulovaných vstupů. Stisk a uvolnění jdou v různých snímcích jako od skutečné myši.
    fn simulate(&mut self, raw: &mut RawInput) {
        if self.pause.elapsed().as_secs_f32() < self.pause_len || matches!(self.view, View::Loading(_)) {
            return;
        }
        let Some((cmd, arg)) = self.args.script.pop_front() else { return };
        let n: Vec<f32> = arg.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let at = if n.len() > 1 { pos2(n[0], n[1]) } else { Pos2::ZERO };
        let press = |button, pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE };
        let mut then = |v: &[(&str, String)]| v.iter().rev().for_each(|(a, b)| self.args.script.push_front((a.to_string(), b.clone())));
        self.pause_len = 0.03;
        match cmd.as_str() {
            "move" => raw.events.push(Event::PointerMoved(at)),
            "down" => raw.events.extend([Event::PointerMoved(at), press(PointerButton::Primary, true)]),
            "up" => raw.events.extend([Event::PointerMoved(at), press(PointerButton::Primary, false)]),
            "rdown" => raw.events.extend([Event::PointerMoved(at), press(PointerButton::Secondary, true)]),
            "rup" => raw.events.extend([Event::PointerMoved(at), press(PointerButton::Secondary, false)]),
            "click" => then(&[("move", arg.clone()), ("down", arg.clone()), ("up", arg.clone())]),
            "rclick" => then(&[("move", arg.clone()), ("rdown", arg.clone()), ("rup", arg.clone())]),
            "drag" if n.len() == 4 => {
                let p = |k: f32| format!("{},{}", n[0] + (n[2] - n[0]) * k, n[1] + (n[3] - n[1]) * k);
                then(&[("move", p(0.0)), ("down", p(0.0)), ("move", p(0.2)), ("move", p(0.5)), ("move", p(0.8)), ("move", p(1.0)), ("up", p(1.0))]);
            }
            "text" => raw.events.push(Event::Text(arg)),
            "key" => {
                let (m, k) = arg.strip_prefix("ctrl+").map_or((Modifiers::NONE, arg.as_str()), |k| (Modifiers::COMMAND | Modifiers::CTRL, k));
                if let Some(key) = Key::from_name(k) {
                    for pressed in [true, false] {
                        raw.events.push(Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: m });
                    }
                }
            }
            "wait" => self.pause_len = n.first().copied().unwrap_or(0.0),
            _ => eprintln!("neznámý krok {cmd}"),
        }
        self.pause = std::time::Instant::now();
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        if !self.args.script.is_empty() {
            ctx.request_repaint();
            self.simulate(raw);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.store.begin_frame();
        self.frames = self.frames.saturating_add(1);
        // Klidná stránka by se sama nepřekreslovala a grafika by zůstala nepotvrzená.
        if self.frames < 20 {
            ctx.request_repaint();
        }
        if self.frames == 20 {
            self.running.store(true, Ordering::Relaxed);
            update::works();
            if let Some(v) = self.fresh.take() {
                self.store.toast(i18n::t("Hra je aktualizovaná"), tr!("Verze {}", v));
            } else if let Some(v) = update::returned() {
                self.store.toast(i18n::t("Aktualizace se nepovedla"), tr!("Verze {} se nerozběhla, běží dál ta předchozí.", v));
            }
            if self.pick.works(&mut self.store.profile) {
                self.store.toast(i18n::t("Vybraná grafika se nespustila"), i18n::shown(format!("{}: {}", i18n::raw("Místo ní běží"), gfx::running(&self.store.r.rs.adapter))));
            }
        }
        let mut next = None;
        match &mut self.view {
            View::Site => {
                if let Some(g) = self.site.show(ui, &mut self.store) {
                    self.go(g);
                }
                let s = &mut self.store;
                s.updater.tick(&ctx, &mut s.profile);
                s.updater.window(&ctx);
                self.restart.store(s.updater.restart, Ordering::Relaxed);
            }
            View::Loading(l) => match l.show(ui, &mut self.store) {
                Some(Ok(mut s)) => {
                    s.drive = std::mem::take(&mut self.args.drive);
                    next = Some(View::Game(Box::new(s)));
                }
                Some(Err(e)) => {
                    self.error = Some(e);
                    next = Some(View::Site);
                }
                None => {}
            },
            View::Studio(st) => {
                if let End::Close = st.show(ui, &mut self.store) {
                    st.close(&mut self.store, &ctx);
                    if ctx.input(|i| i.viewport().close_requested()) {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    self.site.page = Page::Create;
                    next = Some(View::Site);
                }
            }
            View::Game(g) => {
                if let Out::Leave(why) = g.show(ui, &mut self.store) {
                    g.close(&mut self.store);
                    self.error = why;
                    if let Some(p) = self.store.place(&g.id) {
                        self.site.page = Page::Detail(p.id.clone());
                    }
                    self.leave(&ctx);
                    next = Some(View::Site);
                }
            }
        }
        if let Some(v) = next {
            self.view = v;
        }
        self.record(&ctx);
        self.overlays(&ctx);
        self.screenshot(&ctx);
    }

    fn on_exit(&mut self) {
        if let View::Game(g) = &mut self.view {
            g.close(&mut self.store);
        }
        self.store.profile.save();
    }
}

/// Ikona okna: stejná kostka jako v horní liště, spočítaná po bodech.
fn window_icon() -> IconData {
    const N: usize = 64;
    let mut rgba = vec![0u8; N * N * 4];
    for (i, px) in rgba.chunks_mut(4).enumerate() {
        let (x, y) = (((i % N) as f32 + 0.5) / N as f32 * 2.1 - 1.05, ((i / N) as f32 + 0.5) / N as f32 * 2.1 - 1.05);
        let edge = x.abs() * 0.5 / 0.87;
        if x.abs() > 0.87 || y.abs() > 1.0 - edge {
            continue;
        }
        let mut c = if y < -edge { [0xFF, 0xA9, 0x4D] } else if x < 0.0 { [0xF0, 0x7A, 0x22] } else { [0xC2, 0x55, 0x10] };
        // Písmeno G na levé stěně v jejích zkosených souřadnicích.
        let (u, v) = ((x + 0.87) / 0.87, y + 0.5 - 0.5 * (x + 0.87) / 0.87);
        let bar = |u0: f32, u1: f32, v0: f32, v1: f32| u > u0 && u < u1 && v > v0 && v < v1;
        if bar(0.16, 0.86, 0.14, 0.34) || bar(0.16, 0.36, 0.14, 0.88) || bar(0.16, 0.86, 0.68, 0.88) || bar(0.66, 0.86, 0.43, 0.88) || bar(0.5, 0.86, 0.43, 0.6) {
            c = [255, 255, 255];
        }
        px.copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    IconData { rgba, width: N as u32, height: N as u32 }
}

fn main() -> eframe::Result {
    let fresh = match update::boot() {
        update::Boot::Leave => return Ok(()),
        update::Boot::Fresh(v) => Some(v),
        update::Boot::Go => None,
    };
    let args = parse();
    let mut profile = Profile::load();
    let code = args.lang.clone().unwrap_or_else(|| profile.settings.lang.clone());
    i18n::set(if code.is_empty() { i18n::system() } else { &code });
    let pick = gfx::Pick::new(&mut profile);
    let size = args.size.unwrap_or((1280.0, 760.0));
    let running = Arc::new(AtomicBool::new(false));
    let restart = Arc::new(AtomicBool::new(false));
    let restarts = restart.clone();
    let test = args.shot.is_some();
    let mut opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Project Goxxuxia").with_icon(window_icon()).with_inner_size([size.0, size.1]).with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    opt.wgpu_options.wgpu_setup = pick.setup();
    let again = pick.clone();
    let ok = running.clone();
    let start = move || eframe::run_native(
        "Goxxuxia",
        opt,
        Box::new(move |cc| {
            ui::setup(&cc.egui_ctx);
            let _ = goxx_core::server::TRANSLATE.set(|s| i18n::game_raw(s, 0));
            let rs = cc.wgpu_render_state.clone().ok_or("wgpu")?;
            let mut site = Site::new();
            site.page = Site::by_name(&args.page);
            site.set_tab(args.tab);
            let mut app = App {
                store: Store::new(Renderer::new(rs), profile),
                site,
                view: View::Site,
                error: None,
                began: std::time::Instant::now(),
                shot: Default::default(),
                asked: false,
                pause: std::time::Instant::now(),
                pause_len: 1.0,
                pick,
                frames: 0,
                running,
                fresh,
                restart,
                args,
            };
            if let Some((id, what)) = app.args.studio.clone().map(|s| s.split_once(':').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((s, String::new()))) {
                app.go(if id == "nova" { Go::New(0) } else { Go::Edit(id) });
                if let View::Studio(st) = &mut app.view {
                    st.demo(&what, &app.store);
                }
            }
            if app.args.play.is_some() || app.args.join.is_some() {
                if app.store.profile.name.is_empty() {
                    app.store.profile.name = "Tester".into();
                }
                if let Some(a) = app.args.join.clone() {
                    app.go(Go::Join { title: a.clone(), addr: a });
                } else if let Some(id) = app.args.play.clone() {
                    app.go(Go::Play { id, lan: false });
                }
            }
            Ok(Box::new(app))
        }),
    );
    // Když grafika selže hned při startu, program to zkusí znovu s jinou.
    let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(start));
    let why = match &end {
        Ok(Ok(())) => {
            if restarts.load(Ordering::Relaxed) {
                update::relaunch();
            }
            return Ok(());
        }
        Ok(Err(e)) => e.to_string(),
        Err(p) => p.downcast_ref::<String>().cloned().or(p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default(),
    };
    if !ok.load(Ordering::Relaxed) && !test {
        again.failed(&why.chars().take(500).collect::<String>());
        return Ok(());
    }
    match end {
        Ok(r) => r,
        Err(p) => std::panic::resume_unwind(p),
    }
}
