//! Běžící hra: připojení, kamera, ovládání a herní rozhraní.

mod menu;
mod sounds;

use crate::audio::Ear;
use crate::i18n::{self, t};
use crate::render::{Camera, Frame, Target};
use crate::scene::Scene;
use crate::store::Store;
use crate::tr;
use crate::ui::{self, *};
use eframe::egui::{self, *};
use goxx_core::client::{ClientEvent, GameClient};
use goxx_core::controller::{CharState, Input};
use goxx_core::emote::{self, EMOTES};
use goxx_core::net::C2S;
use goxx_core::server::{ServerConfig, ServerHandle, start};
use goxx_core::{Class, Dm, Id, Prop, Value, Vec3, vec3};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

pub const TEST: &str = "zkouska";

type Joined = Result<(Option<ServerHandle>, GameClient), String>;

/// Připojování běží na pozadí, okno mezitím kreslí načítací obrazovku.
pub struct Loading {
    pub id: String,
    title: String,
    creator: String,
    rx: Receiver<Joined>,
    got: Option<(Option<ServerHandle>, GameClient)>,
    began: Instant,
    lan: bool,
    addr: String,
}

impl Loading {
    fn spawn(id: String, title: String, creator: String, f: impl FnOnce() -> Joined + Send + 'static) -> Self {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
        Loading { id, title, creator, rx, got: None, began: Instant::now(), lan: false, addr: String::new() }
    }

    /// Spustí server hry na tomto počítači a připojí se k němu.
    pub fn host(s: &Store, id: &str, dm: Dm, lan: bool) -> Self {
        Self::run(s, id, dm, lan, true)
    }
    /// Zkouška ze Studia: nic neukládá a není vidět v síti.
    pub fn test(s: &Store, dm: Dm) -> Self {
        Self::run(s, TEST, dm, false, false)
    }
    fn run(s: &Store, id: &str, dm: Dm, lan: bool, keep: bool) -> Self {
        let (name, av, m) = (s.profile.name.clone(), s.profile.avatar.clone(), dm.meta.clone());
        let key = id.to_string();
        let l = Self::spawn(id.into(), m.title.clone(), m.creator.clone(), move || {
            let srv = start(ServerConfig {
                place: dm,
                place_id: key,
                port: 0,
                lan,
                max_players: m.max_players.clamp(1, 50) as usize,
                save_dir: keep.then(|| crate::profile::root().join("data")),
                host_name: name.clone(),
            })?;
            let c = GameClient::connect(&format!("127.0.0.1:{}", srv.port), &name, &av)?;
            Ok((Some(srv), c))
        });
        Loading { lan, ..l }
    }

    pub fn join(s: &Store, addr: &str, title: &str) -> Self {
        let (name, av, a) = (s.profile.name.clone(), s.profile.avatar.clone(), addr.to_string());
        let id = s.places.iter().find(|p| p.meta.title == title).map(|p| p.id.clone()).unwrap_or_else(|| format!("sit-{title}"));
        let l = Self::spawn(id, title.into(), addr.into(), move || Ok((None, GameClient::connect(&a, &name, &av)?)));
        Loading { addr: addr.into(), ..l }
    }

    pub fn show(&mut self, ui: &mut Ui, store: &mut Store) -> Option<Result<Session, String>> {
        ui.ctx().request_repaint();
        if self.got.is_none() {
            match self.rx.try_recv() {
                Ok(Ok(v)) => self.got = Some(v),
                Ok(Err(e)) => return Some(Err(e)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Some(Err(i18n::raw("Server se nepodařilo spustit.").into())),
                _ => {}
            }
        }
        if let Some((_, c)) = &mut self.got {
            c.update(0.0, Input::default());
            if let Some(e) = &c.closed {
                return Some(Err(e.clone()));
            }
            if c.ctl.is_some() && self.began.elapsed() > Duration::from_millis(700) {
                let (srv, c) = self.got.take().unwrap();
                return Some(Ok(Session { lan: self.lan, addr: self.addr.clone(), ..Session::new(self.id.clone(), srv, c) }));
            }
        }
        if self.began.elapsed() > Duration::from_secs(15) {
            return Some(Err(i18n::raw("Server neodpovídá.").into()));
        }
        let r = ui.max_rect();
        let tex = store.place_thumb(ui.ctx(), &self.id).filter(|_| store.place(&self.id).is_some());
        let p = ui.painter();
        p.rect_filled(r, 0.0, Color32::from_rgb(0x1C, 0x20, 0x27));
        if let Some(t) = tex {
            let s = (r.width() / 16.0).max(r.height() / 9.0);
            p.image(t, Rect::from_center_size(r.center(), vec2(16.0, 9.0) * s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_gray(70));
        }
        let c = r.center();
        ui::logo(p, c - vec2(0.0, 130.0), 44.0, false);
        p.text(c - vec2(0.0, 40.0), Align2::CENTER_CENTER, i18n::game(&self.title), font(38.0), Color32::WHITE);
        p.text(c - vec2(0.0, 4.0), Align2::CENTER_CENTER, tr!("Autor: {}", self.creator), font(17.0), Color32::from_gray(200));
        let sec = self.began.elapsed().as_secs_f32();
        for i in 0..5 {
            let k = ((sec * 3.0 - i as f32 * 0.45).sin() * 0.5 + 0.5).powi(2);
            let q = Rect::from_center_size(c + vec2((i as f32 - 2.0) * 26.0, 60.0), Vec2::splat(9.0 + 8.0 * k));
            p.rect_filled(q, 2.0, ORANGE.gamma_multiply(0.45 + 0.55 * k));
        }
        p.text(c + vec2(0.0, 100.0), Align2::CENTER_CENTER, t("Vstupuješ do hry…"), font(15.0), Color32::from_gray(190));
        None
    }
}

pub enum Out {
    Stay,
    Leave(Option<String>),
}

struct Toast {
    title: String,
    text: String,
    badge: bool,
    /// Žádost o přátelství s tlačítky Přijmout a Odmítnout.
    ask: Option<Id>,
    at: Instant,
}
impl Toast {
    fn life(&self) -> f32 {
        if self.ask.is_some() { 20.0 } else { 5.0 }
    }
}

pub struct Session {
    pub id: String,
    pub server: Option<ServerHandle>,
    pub client: GameClient,
    scene: Scene,
    frame: Frame,
    target: Option<Target>,
    yaw: f32,
    pitch: f32,
    dist: f32,
    shown_dist: f32,
    lock: bool,
    grabbed: bool,
    pub menu: bool,
    chat_open: bool,
    list_open: bool,
    bag_open: bool,
    emotes_open: bool,
    /// Chat se otevřel lomítkem; samotné lomítko se do řádku nepíše.
    chat_slash: Option<Instant>,
    chat_text: String,
    chat_focus: bool,
    chat: Vec<(String, String)>,
    chat_at: Instant,
    bubbles: HashMap<String, (String, Instant)>,
    toasts: Vec<Toast>,
    hp: f32,
    hurt: f32,
    began: Instant,
    saved: u64,
    fps: f32,
    /// Zbývající kroky automatického ovládání (jen pro kontrolní snímky).
    pub drive: Vec<(String, f32)>,
    cam: Camera,
    first: bool,
    lan: bool,
    /// Adresa cizího serveru, ke kterému je hráč připojený.
    addr: String,
    m: menu::Menu,
    met: Option<Instant>,
    pops: Vec<(String, Color32, Instant)>,
    panel: Option<Panel>,
    /// Kdy naposledy hrálo zrnko zvuku motoru a kdy hráč usedl.
    hum: Instant,
    /// Kdy se naposledy ozval déšť a vítr a jak moc je hráč pod střechou.
    heard: [f32; 2],
    roof: f32,
    seated: Option<Instant>,
    sounds: sounds::Sounds,
    /// Kdo z ostatních hráčů je právě ve vodě.
    swimmers: HashSet<Id>,
    /// Úhel kamery proti autu se srovnává, dokud hráč sám neotáčí.
    turned: Instant,
}

/// Panel s textem, který poslal skript hry.
struct Panel {
    id: String,
    title: String,
    text: String,
    button: String,
}

const GLASS: Color32 = Color32::from_rgba_premultiplied(18, 20, 24, 150);

impl Session {
    fn new(id: String, server: Option<ServerHandle>, client: GameClient) -> Self {
        let scene = Scene::of(&client.dm);
        let sounds = sounds::Sounds::of(&client.dm);
        let yaw = client.ctl.as_ref().map_or(0.0, |c| c.yaw);
        Session {
            id,
            server,
            client,
            scene,
            frame: Frame::default(),
            target: None,
            yaw,
            pitch: -0.28,
            dist: 14.0,
            shown_dist: 14.0,
            lock: false,
            grabbed: false,
            menu: false,
            chat_open: true,
            list_open: true,
            bag_open: true,
            emotes_open: false,
            chat_slash: None,
            chat_text: String::new(),
            chat_focus: false,
            chat: vec![(String::new(), t("Vítej! Stiskni / nebo klikni sem a napiš zprávu.").into())],
            chat_at: Instant::now(),
            bubbles: HashMap::new(),
            toasts: vec![],
            hp: 100.0,
            hurt: 0.0,
            began: Instant::now(),
            saved: 0,
            fps: 60.0,
            drive: vec![],
            cam: Camera::look(Vec3::Z, Vec3::ZERO, 70.0),
            first: true,
            lan: false,
            addr: String::new(),
            m: Default::default(),
            met: None,
            pops: vec![],
            panel: None,
            hum: Instant::now(),
            heard: [0.0; 2],
            roof: 0.0,
            seated: None,
            sounds,
            swimmers: HashSet::new(),
            turned: Instant::now(),
        }
    }

    fn look(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        vec3(-sy * cp, sp, -cy * cp)
    }

    pub fn close(&mut self, store: &mut Store) {
        let s = self.began.elapsed().as_secs() - self.saved;
        if self.id != TEST {
            store.visit(&self.id, false, s);
        }
        if let Some(t) = self.target.as_mut().and_then(|t| t.egui_id.take()) {
            store.r.rs.renderer.write().free_texture(&t);
        }
        if let Some(s) = &mut self.server {
            s.stop();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, store: &mut Store) -> Out {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0005, 0.1);
        self.fps += (1.0 / dt - self.fps) * 0.05;
        if std::mem::take(&mut self.first) && self.id != TEST {
            store.visit(&self.id, true, 0);
        }
        // Odehraný čas průběžně ukládat, ať ho pád programu nesmaže.
        let played = self.began.elapsed().as_secs();
        if played >= self.saved + 60 && self.id != TEST {
            store.visit(&self.id, false, played - self.saved);
            self.saved = played;
        }

        let rect = ui.max_rect();
        let resp = ui.interact(rect, Id2::unique("svet"), Sense::click_and_drag());
        let input = self.controls(&ctx, &resp, store, dt);
        let ev = self.client.update(dt, input);
        if let Some(e) = &self.client.closed {
            return Out::Leave(Some(e.clone()));
        }
        if (self.first_person() || self.lock) && self.client.me.and_then(|m| self.client.seat(m)).is_none() {
            if let Some(c) = &mut self.client.ctl {
                c.yaw = self.yaw;
            }
        }
        let feet = self.client.ctl.as_ref().map_or(Vec3::ZERO, |c| c.feet);
        if ev.jumped {
            store.audio.play("jump");
        }
        if ev.sprung {
            store.audio.play("spring");
        }
        if let Some(v) = ev.landed.filter(|v| *v > 25.0) {
            store.audio.play("land");
            self.scene.dust(feet, ((v / 8.0) as usize).min(16));
        }
        if let Some(v) = ev.splash {
            store.audio.play_id(goxx_core::world::sound_id("splash"), (v / 50.0).clamp(0.3, 1.0), 1.0, None);
            self.scene.splash(feet + Vec3::Y * 3.5, v);
        }
        self.others_swim(store);
        self.ride_along(store, dt);
        self.scene.sync(&self.client.dm, &self.client.changes, &self.client.moved);
        self.events(&ctx, store);
        self.camera(store, dt);
        self.play_sounds(store);
        self.draw(ui, rect, store, dt);
        self.labels(ui, rect);
        self.pointer(&resp, rect, &ctx, store);
        let out = self.hud(ui, rect, store, dt);
        if self.menu {
            return self.pause_menu(ui, rect, store);
        }
        out
    }

    fn ear(&self) -> Ear {
        Ear { at: self.cam.cf.p, right: self.cam.cf.right() }
    }

    /// Zvuky ze světa hry i soubory, které do ní autor vložil.
    fn play_sounds(&mut self, store: &Store) {
        let set = &store.profile.settings;
        // Kdo má cizí zvuky vypnuté, ten je ani nestahuje.
        if set.files > 0.0 {
            self.client.want_sounds();
        }
        for name in self.sounds.sync(&self.client.dm, &self.client.changes, self.ear(), &store.audio, set) {
            self.toasts.push(Toast { title: tr!("Zvuk „{}“ nejde přehrát, soubor je poškozený.", name), text: String::new(), badge: false, ask: None, at: Instant::now() });
        }
    }

    /// Ostatní hráči při skoku do vody taky cákají.
    fn others_swim(&mut self, store: &Store) {
        let ear = self.ear();
        let c = &self.client;
        for p in c.dm.children(c.dm.service(Class::Players)).iter().filter(|p| Some(**p) != c.me) {
            let Some(v) = c.view(*p) else { continue };
            if v.state != CharState::Swim {
                self.swimmers.remove(p);
            } else if self.swimmers.insert(*p) && v.vel.y < -10.0 {
                self.scene.splash(v.cf.p, -v.vel.y);
                store.audio.play_id(goxx_core::world::sound_id("splash"), 0.6, 1.0, Some((v.cf.p, ear)));
            }
        }
    }

    /// Při jízdě kamera dohání směr auta a hraje motor.
    fn ride_along(&mut self, store: &Store, dt: f32) {
        let seat = self.client.me.and_then(|m| self.client.seat(m));
        if seat.is_none() {
            self.seated = None;
            return;
        }
        self.seated.get_or_insert_with(Instant::now);
        let Some(d) = &self.client.drive else { return };
        let l = d.cf.look();
        let k = (d.speed.abs() / 14.0).min(1.0) * (self.turned.elapsed().as_secs_f32() - 0.8).clamp(0.0, 1.0);
        if d.speed > 0.0 && self.drive.first().is_none_or(|d| !matches!(d.0.as_str(), "l" | "r")) {
            let e = goxx_core::controller::turn_towards(0.0, (-l.x).atan2(-l.z) - self.yaw, 9.0);
            self.yaw += e * (1.0 - (-3.2 * k * dt).exp());
        }
        let pitch = 0.75 + (d.speed.abs() / 45.0).min(1.6);
        if self.hum.elapsed().as_secs_f32() > 0.15 / pitch {
            self.hum = Instant::now();
            store.audio.play_id(goxx_core::world::sound_id("engine"), 0.22 + (d.speed.abs() / 300.0).min(0.2), pitch, None);
        }
    }

    /// Déšť, vítr a hrom; pod střechou tlumeně.
    fn weather_sounds(&mut self, store: &Store, dt: f32) {
        let m = self.scene.sky.mood();
        let play = |name: &str, volume: f32, pitch: f32| store.audio.play_id(goxx_core::world::sound_id(name), volume, pitch, None);
        for (v, p) in self.scene.sky.thunder.drain(..) {
            play("thunder", v * (1.0 - 0.35 * self.roof), p * (1.0 - 0.15 * self.roof));
        }
        let wind = ((m.wind.length() - 7.0) / 38.0).clamp(0.0, 1.0);
        self.heard.iter_mut().for_each(|h| *h += dt);
        if m.rain < 0.02 && wind < 0.02 {
            return;
        }
        let eye = self.cam.cf.p;
        let phys = &self.client.phys;
        let under = phys.raycast(eye, Vec3::Y, 160.0, true, &|id| phys.is_character(id)).is_some();
        self.roof += (under as u8 as f32 - self.roof) * (1.0 - (-4.0 * dt).exp());
        let dull = 1.0 - 0.3 * self.roof;
        if m.rain > 0.02 && self.heard[0] > 1.2 / dull {
            self.heard[0] = 0.0;
            play("rain", (0.12 + 0.5 * m.rain) * (1.0 - 0.5 * self.roof), dull);
        }
        if wind > 0.02 && self.heard[1] > 2.0 / dull {
            self.heard[1] = 0.0;
            play("wind", 0.75 * wind * (1.0 - 0.6 * self.roof), dull);
        }
    }

    fn first_person(&self) -> bool {
        self.dist < 1.0
    }

    fn controls(&mut self, ctx: &Context, resp: &Response, store: &mut Store, dt: f32) -> Input {
        let typing = ctx.egui_wants_keyboard_input();
        let (mut dir, mut jump) = (Vec2::ZERO, false);
        let driving = self.client.drive.is_some();
        ctx.input(|i| {
            if i.key_pressed(Key::Escape) && !typing {
                if self.menu { self.menu_back(store) } else { self.menu = true }
            }
        });
        if !self.menu {
            ctx.input(|i| {
                if !typing {
                    let k = |a: Key| i.key_down(a);
                    dir.y += (k(Key::W) || k(Key::ArrowUp)) as i32 as f32 - (k(Key::S) || k(Key::ArrowDown)) as i32 as f32;
                    dir.x += k(Key::D) as i32 as f32 - k(Key::A) as i32 as f32;
                    jump = k(Key::Space);
                    // V autě šipky do stran řídí, jinak otáčejí kamerou.
                    let side = k(Key::ArrowRight) as i32 as f32 - k(Key::ArrowLeft) as i32 as f32;
                    if driving {
                        dir.x = (dir.x + side).clamp(-1.0, 1.0);
                    } else {
                        self.yaw -= side * 2.4 * dt;
                    }
                    if k(Key::I) {
                        self.dist = (self.dist - 25.0 * dt).max(0.5);
                    }
                    if k(Key::O) {
                        self.dist = (self.dist + 25.0 * dt).min(90.0);
                    }
                    if i.key_pressed(Key::Slash) || i.events.iter().any(|e| matches!(e, Event::Text(t) if t == "/")) {
                        self.chat_open = true;
                        self.chat_focus = true;
                        self.chat_slash = Some(Instant::now());
                    }
                    if i.key_pressed(Key::Tab) {
                        self.list_open = !self.list_open;
                    }
                    if i.key_pressed(Key::G) {
                        self.emotes_open = !self.emotes_open;
                    }
                    if i.key_pressed(Key::L) {
                        self.lock = !self.lock;
                    }
                    if i.key_pressed(Key::F11) {
                        let f = i.viewport().fullscreen.unwrap_or(false);
                        ctx_later(ctx, ViewportCommand::Fullscreen(!f));
                    }
                }
                if resp.hovered() {
                    let w = i.smooth_scroll_delta().y;
                    self.dist = (self.dist * (1.0 - w * 0.004).clamp(0.5, 1.6)).clamp(0.5, 90.0);
                    if w < 0.0 && self.dist < 2.0 {
                        self.dist = 2.5;
                    } else if w > 0.0 && self.dist < 2.0 {
                        self.dist = 0.5;
                    }
                }
            });
            self.pick_tool(ctx, typing, store);
        }
        while let Some((k, t)) = self.drive.first_mut() {
            *t -= dt;
            match k.as_str() {
                "w" => dir.y = 1.0,
                "s" => dir.y = -1.0,
                "a" => dir.x = -1.0,
                "d" => dir.x = 1.0,
                "wj" => {
                    dir.y = 1.0;
                    jump = true;
                }
                "j" => jump = true,
                "l" => self.yaw += 1.5 * dt,
                "r" => self.yaw -= 1.5 * dt,
                "u" => self.pitch += dt,
                "n" => self.pitch -= dt,
                "in" => self.dist = (self.dist - 12.0 * dt).max(0.5),
                "menu" => {
                    self.menu = true;
                    self.m.tab = *t as usize;
                    *t = 0.0;
                }
                "autori" => {
                    self.menu = true;
                    (self.m.tab, self.m.credits) = (3, true);
                    *t = 0.0;
                }
                "chat" => {
                    self.client.send(&C2S::Chat("Ahoj všichni!".into()));
                    *t = 0.0;
                }
                "sprosty" => {
                    self.client.send(&C2S::Chat("ty kurvo, k.u.r.v.a, fuck!".into()));
                    *t = 0.0;
                }
                "tool" => {
                    if let Some((id, held)) = self.client.me.and_then(|m| self.client.tools(m).first().copied()) {
                        if !held {
                            self.client.send(&C2S::Equip(Some(id)));
                        }
                    }
                    *t = 0.0;
                }
                k if k.starts_with('/') => {
                    self.client.send(&C2S::Emote(k[1..].into()));
                    *t = 0.0;
                }
                _ => {}
            }
            if *t <= 0.0 {
                self.drive.remove(0);
            }
            break;
        }

        // Pravé tlačítko otáčí kamerou; v první osobě a při zámku (L) stačí hýbat myší.
        let want = !self.menu && (resp.dragged_by(PointerButton::Secondary) || ((self.first_person() || self.lock) && !typing && self.drive.is_empty() && ctx.input(|i| i.focused)));
        if want != self.grabbed {
            self.grabbed = want;
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(if want { CursorGrab::Locked } else { CursorGrab::None }));
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(!want));
        } else if want {
            self.turned = Instant::now();
            let m = ctx.input(|i| i.pointer.motion().unwrap_or(i.pointer.delta()));
            let k = 0.0042 * store.profile.settings.sensitivity;
            self.yaw -= m.x * k;
            self.pitch = (self.pitch - m.y * k).clamp(-1.45, 1.35);
        }
        self.yaw = self.yaw.rem_euclid(std::f32::consts::TAU);
        let (s, c) = self.yaw.sin_cos();
        let d = vec3(-s, 0.0, -c) * dir.y + vec3(c, 0.0, -s) * dir.x;
        // Ve vodě se plave tam, kam míří pohled; mírný sklon kamery nechá hráče na hladině.
        let y = self.look().y * dir.y;
        let dive = if y < -0.45 { (y + 0.45) / 0.35 } else if y > 0.3 { (y - 0.3) / 0.35 } else { 0.0 };
        Input { dir: d.normalize_or_zero(), jump, dive: dive.clamp(-1.0, 1.0), throttle: dir.y, steer: -dir.x }
    }

    fn pick_tool(&mut self, ctx: &Context, typing: bool, store: &Store) {
        if typing {
            return;
        }
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        // Na české klávesnici leží na číselné řadě znaky ě š č…, proto se bere fyzická klávesa.
        let hit = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key { key, physical_key, pressed: true, repeat: false, .. } => keys.iter().position(|k| Some(*k) == *physical_key || k == key),
                _ => None,
            })
        });
        if let Some((id, held)) = hit.and_then(|n| self.client.me.and_then(|m| self.client.tools(m).get(n).copied())) {
            self.client.send(&C2S::Equip((!held).then_some(id)));
            store.audio.play("click");
        }
    }

    fn events(&mut self, ctx: &Context, store: &mut Store) {
        let ear = self.ear();
        for e in std::mem::take(&mut self.client.events) {
            match e {
                ClientEvent::Chat { from, text } => {
                    if self.m.muted.contains(&from) {
                        continue;
                    }
                    ui::need(ctx, &format!("{from}{text}"));
                    let text = if from.is_empty() { i18n::game(&text) } else { i18n::shown(text) };
                    if !from.is_empty() {
                        self.bubbles.insert(from.clone(), (text.clone(), Instant::now()));
                        store.audio.play_id(goxx_core::world::sound_id("click"), 0.3, 1.0, None);
                    }
                    self.chat.push((from, text));
                    if self.chat.len() > 200 {
                        self.chat.remove(0);
                    }
                    self.chat_at = Instant::now();
                }
                ClientEvent::Sound { tone, pos, volume, pitch, range, of } => self.sounds.ring(sounds::Shot { tone, pos, volume, pitch, range, of }),
                ClientEvent::SoundStop(id) => self.sounds.stop(id),
                ClientEvent::Clip(n) => self.sounds.arrived(&self.client.dm, n),
                ClientEvent::Boom { pos, radius } => {
                    self.scene.boom(pos, radius);
                    store.audio.play_id(goxx_core::world::sound_id("boom"), 1.0, 1.0, Some((pos, ear)));
                }
                ClientEvent::Splash { pos, speed } => {
                    self.scene.splash(pos, speed);
                    store.audio.play_id(goxx_core::world::sound_id("splash"), (speed / 45.0).clamp(0.3, 1.2), 1.0, Some((pos, ear)));
                }
                ClientEvent::ToolUsed(p) => {
                    self.scene.swing(p);
                    let at = self.client.view(p).map(|v| (v.cf.p, ear));
                    store.audio.play_id(goxx_core::world::sound_id("swing"), 0.5, 1.0, at);
                }
                ClientEvent::Badge { id, title, reward } => {
                    if self.id == TEST {
                        self.toasts.push(Toast { title: t("Odznak (jen zkouška)").into(), text: i18n::game(&title), badge: true, ask: None, at: Instant::now() });
                    } else if let Some(r) = store.profile.award(&self.id, &id, &title, reward) {
                        store.profile.save();
                        store.audio.play("win");
                        self.toasts.push(Toast { title: t("Získáváš odznak!").into(), text: i18n::shown(format!("{}  {}", i18n::game_raw(&title, 0), i18n::fill(i18n::raw("+{} goxů"), &[&r]))), badge: true, ask: None, at: Instant::now() });
                    }
                }
                ClientEvent::Notice(s) => {
                    store.audio.play("notify");
                    self.toasts.push(Toast { title: i18n::game(&s), text: String::new(), badge: false, ask: None, at: Instant::now() });
                }
                ClientEvent::Popup { text, color } => {
                    store.audio.play("coin");
                    self.pops.push((i18n::game(&text), ui::col(color), Instant::now()));
                    let n = self.pops.len().saturating_sub(8);
                    self.pops.drain(..n);
                }
                ClientEvent::Panel { id, title, text, button } => {
                    let look = |s: &str| i18n::game(s);
                    ui::need(ctx, &format!("{title}{text}{button}"));
                    self.panel = (!text.is_empty()).then(|| Panel { id, title: look(&title), text: look(&text), button: look(&button) });
                }
                ClientEvent::FriendAsk(p) => {
                    let name = self.client.dm.name(p).to_string();
                    if !self.m.muted.contains(&name) && !store.profile.is_friend(&name) {
                        store.audio.play("notify");
                        self.m.asks_in.push(p);
                        self.toasts.push(Toast { title: tr!("{} chce být tvůj přítel", name), text: String::new(), badge: false, ask: Some(p), at: Instant::now() });
                    }
                }
                ClientEvent::FriendOk(p) => {
                    let (name, look) = (self.client.dm.name(p).to_string(), self.client.dm.get(p).map(|i| i.text(Prop::Avatar).to_string()).unwrap_or_default());
                    self.m.asks_out.retain(|x| *x != p);
                    store.profile.meet(&name, goxx_core::avatar::Avatar::decode(&look), true);
                    store.profile.save();
                    store.audio.play("win");
                    self.toasts.push(Toast { title: tr!("{} je teď tvůj přítel", name), text: String::new(), badge: false, ask: None, at: Instant::now() });
                }
            }
        }
        // U přátel ve stejné hře si pamatovat poslední setkání a aktuální podobu.
        if self.met.is_none_or(|m| m.elapsed().as_secs() > 30) {
            self.met = Some(Instant::now());
            let dm = &self.client.dm;
            for p in dm.children(dm.service(Class::Players)).iter().filter(|p| Some(**p) != self.client.me) {
                store.profile.meet(dm.name(*p), goxx_core::avatar::Avatar::decode(dm.get(*p).map_or("", |i| i.text(Prop::Avatar))), false);
            }
        }
        self.toasts.retain(|t| t.at.elapsed().as_secs_f32() < t.life() && t.ask.is_none_or(|p| self.m.asks_in.contains(&p) && self.client.dm.exists(p)));
        self.bubbles.retain(|_, b| b.1.elapsed().as_secs_f32() < 7.0);
    }

    fn camera(&mut self, store: &Store, dt: f32) {
        let me = self.client.me.unwrap_or(0);
        let look = self.look();
        let cf = goxx_core::CF::look_at(Vec3::ZERO, look);
        if let Some(v) = self.client.view(me).filter(|v| v.state != CharState::Dead) {
            let mut focus = v.cf.p + vec3(0.0, 1.95, 0.0);
            if self.lock && !self.first_person() {
                focus += cf.right() * 1.6;
            }
            let mut d = if self.first_person() { 0.0 } else { self.dist };
            // Auto je velké, kamera poodstoupí.
            let car = self.client.drive.as_ref();
            if d > 0.0 && car.is_some() {
                d = d.max(9.0) + 7.0;
            }
            if d > 0.0 {
                let dm = &self.client.dm;
                let phys = &self.client.phys;
                let skip = |id: Id| phys.is_character(id) || dm.get(id).is_none_or(|i| i.class != Class::Terrain && (i.num(Prop::Transparency) > 0.3 || i.size().max_element() < 1.5 || dm.character_of(id).is_some() || car.is_some_and(|c| c.owns(id))));
                if let Some(h) = phys.raycast(focus, -look, d + 0.5, true, &skip) {
                    d = (h.dist - 0.5).max(0.6);
                }
            }
            // Přiblížit hned (kamera nesmí do zdi), oddálit plynule.
            self.shown_dist = if d < self.shown_dist { d } else { self.shown_dist + (d - self.shown_dist) * (1.0 - (-9.0 * dt).exp()) };
            self.cam = Camera { cf: goxx_core::CF::new(focus - look * self.shown_dist, cf.r), fov: store.profile.settings.fov.to_radians() };
        } else {
            self.cam.cf.r = cf.r;
        }
        if self.cam.cf.p.y < -110.0 {
            self.cam.cf.p.y = -110.0;
        }
    }

    fn draw(&mut self, ui: &mut Ui, rect: Rect, store: &mut Store, dt: f32) {
        let ppp = ui.ctx().pixels_per_point();
        let px = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
        if self.target.as_ref().is_none_or(|t| t.size != px) {
            let old = self.target.take().and_then(|t| t.egui_id);
            let mut t = store.r.target(px.0, px.1);
            store.r.register(&mut t, old);
            self.target = Some(t);
        }
        self.frame.reset();
        let me_alpha = ((self.shown_dist - 1.2) / 2.0).clamp(0.0, 1.0);
        self.scene.draw_figures(&self.client, me_alpha, dt, &mut self.frame);
        self.scene.time = self.client.phys.time - dt;
        self.scene.rough = Some(self.client.phys.rough);
        self.scene.sky.calm = !store.profile.settings.flashes;
        self.scene.draw_world(&self.client.dm, self.cam.cf.p, dt, &mut self.frame);
        self.weather_sounds(store, dt);
        self.scene.draw_signs(&self.client.dm, self.cam.cf.p, ui.ctx(), &mut self.frame);
        store.r.shadows = store.profile.settings.shadows;
        store.r.grass = store.profile.settings.grass;
        store.r.effects = store.profile.settings.drops;
        let t = self.target.as_ref().unwrap();
        store.r.draw(t, &self.cam, &self.scene.sky.env(&self.client.dm), &mut self.frame);
        ui.painter().image(t.egui_id.unwrap(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    /// Kolik snímků za sekundu hra zvládá; vypisuje se u kontrolního snímku.
    pub fn speed(&self) -> String {
        format!("{:.0} snímků za sekundu", self.fps)
    }

    fn project(&self, rect: Rect, w: Vec3) -> Option<(Pos2, f32)> {
        let v = self.cam.view_proj(rect.width() / rect.height()) * w.extend(1.0);
        if v.w < 0.3 {
            return None;
        }
        Some((pos2(rect.center().x + v.x / v.w * rect.width() * 0.5, rect.center().y - v.y / v.w * rect.height() * 0.5), v.w))
    }

    fn labels(&self, ui: &Ui, rect: Rect) {
        let p = ui.painter().with_clip_rect(rect);
        let dm = &self.client.dm;
        let eye = self.cam.cf.p;
        for l in &self.scene.labels {
            let Some(i) = dm.get(*l).filter(|i| i.bool(Prop::Enabled)) else { continue };
            let Some(at) = i.parent.and_then(|q| anchor_of(dm, q)) else { continue };
            let max = i.num(Prop::MaxDistance);
            let at = at + i.v3(Prop::Offset);
            let d = at.distance(eye);
            if d > max {
                continue;
            }
            let Some((s, _)) = self.project(rect, at) else { continue };
            let fade = ((max - d) / (max * 0.15)).clamp(0.0, 1.0);
            let size = (i.num(Prop::TextSize) * (40.0 / d.max(12.0)).clamp(0.45, 1.25)).clamp(9.0, 60.0);
            let mut y = s.y;
            for line in i18n::game(i.text(Prop::Text)).lines().rev() {
                y = ui::outlined(&p, pos2(s.x, y), Align2::CENTER_BOTTOM, line, bold(size), ui::col(i.color(Prop::Color)).gamma_multiply(fade)).top();
            }
        }
        for q in dm.children(dm.service(Class::Players)) {
            let Some(v) = self.client.view(*q).filter(|v| v.state != CharState::Dead) else { continue };
            let name = dm.name(*q);
            let own = Some(*q) == self.client.me;
            let d = v.cf.p.distance(eye);
            if d > 130.0 || (own && self.shown_dist < 1.5) {
                continue;
            }
            let Some((s, _)) = self.project(rect, v.cf.p + vec3(0.0, 3.4, 0.0)) else { continue };
            let size = (18.0 * (30.0 / d.max(14.0)).clamp(0.6, 1.1)).max(10.0);
            let mut top = s.y;
            if !own {
                if let Some(h) = self.client.humanoid(*q) {
                    let k = h.num(Prop::Health) / h.num(Prop::MaxHealth).max(1.0);
                    if k < 0.999 {
                        bar(&p, Rect::from_center_size(s, vec2(46.0, 5.0)), k);
                        top -= 6.0;
                    }
                }
                top = ui::outlined(&p, pos2(s.x, top), Align2::CENTER_BOTTOM, name, bold(size), self.team_color(*q).unwrap_or(Color32::WHITE)).top();
            }
            if let Some((t, at)) = self.bubbles.get(name) {
                let a = ((7.0 - at.elapsed().as_secs_f32()) * 2.0).clamp(0.0, 1.0);
                let g = p.layout(t.clone(), font(15.0), TEXT.gamma_multiply(a), 220.0);
                let r = Rect::from_min_size(pos2(s.x - g.size().x * 0.5 - 10.0, top - g.size().y - 24.0), g.size() + vec2(20.0, 12.0));
                p.rect_filled(r, 8.0, Color32::WHITE.gamma_multiply(a * 0.94));
                p.add(Shape::convex_polygon(
                    vec![r.center_bottom() + vec2(-6.0, -1.0), r.center_bottom() + vec2(6.0, -1.0), r.center_bottom() + vec2(0.0, 8.0)],
                    Color32::WHITE.gamma_multiply(a * 0.94),
                    Stroke::NONE,
                ));
                p.galley(r.min + vec2(10.0, 6.0), g, TEXT);
            }
        }
    }

    /// Kliknutí do světa: použití nástroje nebo klikací díl.
    fn pointer(&mut self, resp: &Response, rect: Rect, ctx: &Context, store: &Store) {
        if self.menu {
            return;
        }
        let locked = self.first_person() || self.lock;
        let at = if locked { Some(rect.center()) } else { resp.hover_pos() };
        let pressed = ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary)) && (locked || resp.contains_pointer()) && !ctx.is_pointer_over_egui_popup();
        let Some(at) = at else { return };
        let ndc = vec2((at.x - rect.center().x) / rect.width() * 2.0, (rect.center().y - at.y) / rect.height() * 2.0);
        let t = (self.cam.fov * 0.5).tan();
        let c = self.cam.cf;
        let dir = (c.look() + c.right() * ndc.x * t * rect.width() / rect.height() + c.up() * ndc.y * t).normalize();
        let me = self.client.me.unwrap_or(0);
        let own = self.client.character(me);
        let dm = &self.client.dm;
        let hit = self.client.phys.raycast(c.p, dir, 1000.0, false, &|id| own.is_some() && dm.character_of(id) == own || dm.get(id).is_none_or(|i| i.num(Prop::Transparency) > 0.98));
        let mut target = None;
        if let Some(h) = &hit {
            let mut cur = Some(h.id);
            while let Some(k) = cur {
                if let Some(d) = dm.child_of_class(k, Class::ClickDetector) {
                    let r = dm.get(d).unwrap().num(Prop::MaxDistance) + dm.get(h.id).map_or(0.0, |i| i.size().length() * 0.5);
                    if self.client.view(me).is_some_and(|v| v.cf.p.distance(h.point) <= r) {
                        target = Some(h.id);
                    }
                    break;
                }
                cur = dm.parent(k);
            }
        }
        if target.is_some() && !locked {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if locked {
            let p = ctx.layer_painter(LayerId::background());
            p.circle_stroke(rect.center(), 5.0, Stroke::new(1.5, if target.is_some() { ORANGE } else { Color32::from_white_alpha(200) }));
        }
        if pressed {
            if let Some(id) = target {
                self.client.send(&C2S::Click(id));
                store.audio.play("click");
            } else if own.is_some_and(|m| dm.child_of_class(m, Class::Tool).is_some()) {
                self.client.send(&C2S::Activate(hit.map_or(c.p + dir * 300.0, |h| h.point)));
            }
        }
    }

    // ── Rozhraní ────────────────────────────────────────────────────────

    fn hud(&mut self, ui: &mut Ui, rect: Rect, store: &mut Store, dt: f32) -> Out {
        let me = self.client.me.unwrap_or(0);
        let p = ui.painter().with_clip_rect(rect);
        let (hp, max) = self.client.humanoid(me).map_or((0.0, 100.0), |h| (h.num(Prop::Health), h.num(Prop::MaxHealth).max(1.0)));
        if hp < self.hp - 0.5 {
            self.hurt = (self.hurt + (self.hp - hp) / max * 2.0 + 0.25).min(1.0);
        }
        self.hp = hp;
        self.hurt = (self.hurt - dt * 1.4).max(0.0);
        if self.hurt > 0.0 {
            vignette(&p, rect, Color32::from_rgba_unmultiplied(200, 20, 15, (self.hurt * 150.0) as u8));
        }

        // Horní lišta.
        let bar_r = Rect::from_min_size(rect.min, vec2(rect.width(), 38.0));
        p.rect_filled(bar_r, 0.0, GLASS);
        let icon = |ui: &mut Ui, n: usize, on: bool, tip: &str| {
            let r = Rect::from_min_size(rect.min + vec2(6.0 + n as f32 * 46.0, 0.0), vec2(42.0, 38.0));
            let resp = ui.interact(r, Id2::unique(("ikona", n)), Sense::click()).on_hover_text(tip);
            let c = if resp.hovered() { Color32::WHITE } else if on { Color32::from_rgb(0x6F, 0xC3, 0xFF) } else { Color32::from_gray(205) };
            (r.center(), c, resp.clicked())
        };
        let (c, col, hit) = icon(ui, 0, self.menu, t("Nabídka (Esc)"));
        for y in [-7.0, 0.0, 7.0] {
            p.line_segment([c + vec2(-10.0, y), c + vec2(10.0, y)], Stroke::new(3.0, col));
        }
        if hit {
            self.menu = !self.menu;
        }
        let (c, col, hit) = icon(ui, 1, self.chat_open, "Chat (/)");
        p.rect_filled(Rect::from_center_size(c - vec2(0.0, 2.0), vec2(23.0, 16.0)), 4.0, col);
        p.add(Shape::convex_polygon(vec![c + vec2(-6.0, 5.0), c + vec2(2.0, 5.0), c + vec2(-6.0, 12.0)], col, Stroke::NONE));
        for x in [-5.0, 0.0, 5.0] {
            p.circle_filled(c + vec2(x, -2.0), 1.6, Color32::from_gray(50));
        }
        if hit {
            self.chat_open = !self.chat_open;
        }
        let (c, col, hit) = icon(ui, 2, self.bag_open, t("Batoh"));
        p.rect_filled(Rect::from_center_size(c + vec2(0.0, 2.0), vec2(20.0, 18.0)), CornerRadius { nw: 7, ne: 7, sw: 3, se: 3 }, col);
        p.rect_filled(Rect::from_center_size(c + vec2(0.0, 5.0), vec2(12.0, 6.0)), 1.0, Color32::from_gray(50));
        p.circle_stroke(c + vec2(0.0, -8.0), 4.0, Stroke::new(2.0, col));
        if hit {
            self.bag_open = !self.bag_open;
        }
        let (c, col, hit) = icon(ui, 3, self.emotes_open, t("Emoty (G)"));
        // Tančící panáček.
        let pen = Stroke::new(2.6, col);
        p.circle_filled(c + vec2(1.0, -9.0), 3.6, col);
        for (a, b) in [((0.0, -5.0), (0.0, 3.0)), ((0.0, -4.0), (-7.0, -9.0)), ((0.0, -4.0), (7.0, -1.0)), ((0.0, 3.0), (-5.0, 11.0)), ((0.0, 3.0), (4.0, 6.0)), ((4.0, 6.0), (3.0, 11.0))] {
            p.line_segment([c + vec2(a.0, a.1), c + vec2(b.0, b.1)], pen);
        }
        if hit {
            self.emotes_open = !self.emotes_open;
        }

        let stats = self.stat_names();
        let name = self.client.dm.name(me).to_string();
        let mut x = rect.right() - 12.0;
        for s in stats.iter().rev() {
            let v = self.stat(me, s);
            let a = p.text(pos2(x, rect.top() + 11.0), Align2::RIGHT_CENTER, i18n::game(s), font(12.0), Color32::from_gray(190));
            let b = p.text(pos2(x, rect.top() + 26.0), Align2::RIGHT_CENTER, v, bold(15.0), Color32::WHITE);
            x = a.left().min(b.left()) - 18.0;
        }
        let nr = p.text(pos2(x, rect.top() + 13.0), Align2::RIGHT_CENTER, &name, bold(15.0), Color32::WHITE);
        let w = nr.width().max(110.0);
        bar(&p, Rect::from_min_size(pos2(x - w, rect.top() + 27.0), vec2(w, 5.0)), hp / max);

        if self.list_open && !self.menu {
            self.player_list(&p, rect, &stats);
        }
        if self.chat_open {
            self.chat_box(ui, rect);
        }
        if self.bag_open {
            self.hotbar(ui, rect, store);
        }
        if self.emotes_open && !self.menu {
            self.emote_box(ui, rect, store);
        }

        // Hlášky hry.
        let mut y = rect.top() + 54.0;
        let dm = &self.client.dm;
        let hints = dm.children(dm.workspace()).iter().chain(dm.children(me)).filter(|i| dm.class(**i) == Some(Class::Hint));
        for t in hints.filter_map(|i| dm.get(*i)).map(|i| i18n::game(i.text(Prop::Text))).filter(|t| !t.is_empty()) {
            let g = p.layout(t, bold(19.0), Color32::WHITE, rect.width() * 0.6);
            let r = Rect::from_center_size(pos2(rect.center().x, y + g.size().y * 0.5), g.size() + vec2(32.0, 12.0));
            p.rect_filled(r, 4.0, GLASS);
            p.galley(r.min + vec2(16.0, 6.0), g, Color32::WHITE);
            y = r.bottom() + 12.0;
        }
        if hp <= 0.0 {
            ui::outlined(&p, rect.center() - vec2(0.0, 40.0), Align2::CENTER_CENTER, t("Rozpadl ses na kostky!"), bold(34.0), Color32::WHITE);
            ui::outlined(&p, rect.center(), Align2::CENTER_CENTER, t("Za okamžik se poskládáš zpátky…"), font(17.0), Color32::from_gray(230));
        }

        self.mark(&p, rect);
        self.driving_hint(&p, rect);
        self.panel(ui, rect);
        self.popups(&p, rect);

        // Oznámení vpravo dole.
        let mut y = rect.bottom() - 16.0 - if self.pops.is_empty() { 0.0 } else { 96.0 };
        let mut reply = None;
        for t in self.toasts.iter().rev() {
            let age = t.at.elapsed().as_secs_f32();
            let k = (age * 5.0).min(1.0) * ((t.life() - age) * 3.0).clamp(0.0, 1.0);
            let h = if t.ask.is_some() { 84.0 } else if t.text.is_empty() { 44.0 } else { 62.0 };
            let g = p.layout(t.title.clone(), bold(15.0), Color32::WHITE, 230.0);
            let h = h + g.size().y - 20.0;
            let r = Rect::from_min_size(pos2(rect.right() - 16.0 - 300.0 * k, y - h), vec2(300.0, h));
            p.rect_filled(r, 5.0, Color32::from_rgba_unmultiplied(20, 23, 28, 215));
            if t.badge {
                medal(&p, r.left_center() + vec2(30.0, 0.0), 17.0);
            } else {
                p.circle_filled(r.left_center() + vec2(30.0, 0.0), 13.0, Color32::from_rgb(0x2E, 0x8B, 0xDD));
                p.text(r.left_center() + vec2(30.0, 0.0), Align2::CENTER_CENTER, "i", bold(17.0), Color32::WHITE);
            }
            let hh = g.size().y;
            p.galley(r.min + vec2(58.0, 12.0), g, Color32::WHITE);
            p.text(r.min + vec2(58.0, 14.0 + hh), Align2::LEFT_TOP, &t.text, font(14.0), Color32::from_rgb(0xFF, 0xD2, 0x6B));
            if let Some(q) = t.ask {
                for (i, (s, fill)) in [(i18n::t("Přijmout"), GREEN), (i18n::t("Odmítnout"), Color32::from_rgb(0x4B, 0x51, 0x5E))].into_iter().enumerate() {
                    let b = Rect::from_min_size(r.left_bottom() + vec2(58.0 + i as f32 * 116.0, -40.0), vec2(108.0, 28.0));
                    let e = ui.interact(b, Id2::unique(("zadost", q, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    p.rect_filled(b, 3.0, if e.hovered() { shade(fill, 1.2) } else { fill });
                    p.text(b.center(), Align2::CENTER_CENTER, s, bold(13.5), Color32::WHITE);
                    if e.clicked() {
                        reply = Some((q, i == 0));
                    }
                }
            }
            y -= h + 8.0;
        }
        if let Some((q, yes)) = reply {
            self.answer(q, yes);
        }
        if let Some(d) = store.rec.running() {
            let c = pos2(rect.left() + 162.0, rect.top() + 19.0);
            if d.as_millis() % 1000 < 600 {
                p.circle_filled(c, 7.0, RED);
            }
            p.text(c + vec2(14.0, 0.0), Align2::LEFT_CENTER, format!("{}:{:02}", d.as_secs() / 60, d.as_secs() % 60), bold(15.0), Color32::WHITE);
        }
        Out::Stay
    }

    /// Šipka k cíli, který určil skript (třeba dům, kam se veze pizza).
    fn mark(&self, p: &Painter, rect: Rect) {
        let Some((at, text)) = &self.client.mark else { return };
        let me = self.client.ctl.as_ref().map_or(Vec3::ZERO, |c| c.feet);
        let r = rect.shrink2(vec2(70.0, 90.0));
        let aim = *at + vec3(0.0, 5.0, 0.0);
        let to = aim - self.cam.cf.p;
        let side = vec2(to.dot(self.cam.cf.right()), -to.dot(self.cam.cf.up()));
        let (c, off) = match self.project(rect, aim) {
            Some((s, _)) if r.contains(s) => (s, None),
            // Mimo obraz: šipka na okraji ukazuje, kam se otočit.
            _ => {
                let v = if side.length() > 1e-3 { side.normalized() } else { vec2(0.0, 1.0) };
                let k = (r.width() * 0.5 / v.x.abs().max(1e-4)).min(r.height() * 0.5 / v.y.abs().max(1e-4));
                (r.center() + v * k, Some(v))
            }
        };
        let v = off.unwrap_or(vec2(0.0, 1.0));
        let n = vec2(-v.y, v.x);
        let hop = v * ((self.began.elapsed().as_secs_f32() * 4.0).sin() * 4.0);
        let tip = c + hop;
        for (k, col) in [(1.18, Color32::from_black_alpha(170)), (1.0, ORANGE)] {
            p.add(Shape::convex_polygon(vec![tip + v * 4.0 * k, tip - v * 20.0 * k + n * 15.0 * k, tip - v * 20.0 * k - n * 15.0 * k], col, Stroke::NONE));
        }
        let line = i18n::shown(format!("{} · {} m", i18n::game_raw(text, 0), (me.distance(*at) * 0.28).round()));
        let at = pos2(tip.x, if v.y < -0.4 { tip.y + 40.0 } else { tip.y - 26.0 });
        let g = p.layout_no_wrap(line, bold(15.0), Color32::WHITE);
        let x = at.x.clamp(rect.left() + g.size().x * 0.5 + 12.0, rect.right() - g.size().x * 0.5 - 12.0);
        let b = Rect::from_center_size(pos2(x, at.y - 8.0), g.size() + vec2(14.0, 6.0));
        p.rect_filled(b, 4.0, GLASS);
        p.galley(b.min + vec2(7.0, 3.0), g, Color32::WHITE);
    }

    /// Nápověda k sezení a řízení, u auta i rychlost.
    fn driving_hint(&self, p: &Painter, rect: Rect) {
        let Some(at) = self.seated else { return };
        let c = pos2(rect.center().x, rect.bottom() - 96.0);
        if let Some(d) = &self.client.drive {
            let v = tr!("{} km/h", (d.speed.abs() * 1.1).round());
            ui::outlined(p, c, Align2::CENTER_BOTTOM, &v, bold(24.0), Color32::WHITE);
        }
        let a = ((9.0 - at.elapsed().as_secs_f32()) * 1.5).clamp(0.0, 1.0);
        if a > 0.0 {
            let s = if self.client.drive.is_some() { t("Řízení: W, A, S, D   ·   Mezerník: vystoupit") } else { t("Mezerník: vstát") };
            ui::outlined(p, c - vec2(0.0, 34.0), Align2::CENTER_BOTTOM, s, bold(15.0), Color32::WHITE.gamma_multiply(a));
        }
    }

    /// Panel s vysvětlením, tlačítkem a křížkem.
    fn panel(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(q) = self.panel.as_ref().filter(|_| !self.menu) else { return };
        let w = 330.0f32.min(rect.width() * 0.4);
        let right = if self.list_open { self.list_width() + 14.0 } else { 14.0 };
        let p = ui.painter().clone();
        let head = ui::fit(&p, &q.title, bold(18.0), w - 70.0, Color32::WHITE);
        let body = p.layout(q.text.clone(), font(15.5), Color32::from_gray(235), w - 36.0);
        let r = Rect::from_min_size(pos2(rect.right() - right - w, rect.top() + 46.0), vec2(w, body.size().y + 118.0));
        p.rect_filled(r, 6.0, Color32::from_rgba_unmultiplied(22, 25, 31, 232));
        p.rect_filled(Rect::from_min_size(r.min, vec2(w, 38.0)), CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, ORANGE);
        p.galley(pos2(r.left() + 16.0, r.top() + 19.0 - head.size().y * 0.5), head, Color32::WHITE);
        p.galley(r.min + vec2(18.0, 52.0), body, Color32::WHITE);
        let x = Rect::from_center_size(pos2(r.right() - 20.0, r.top() + 19.0), Vec2::splat(26.0));
        let close = ui.interact(x, Id2::unique("panel-zavrit"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let c = if close.hovered() { Color32::WHITE } else { Color32::from_white_alpha(200) };
        for s in [1.0, -1.0] {
            p.line_segment([x.center() + vec2(-6.0, -6.0 * s), x.center() + vec2(6.0, 6.0 * s)], Stroke::new(2.5, c));
        }
        let b = Rect::from_min_size(pos2(r.left() + 18.0, r.bottom() - 48.0), vec2(w - 36.0, 34.0));
        let ok = ui.interact(b, Id2::unique("panel-dal"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        p.rect_filled(b, 4.0, if ok.hovered() { shade(GREEN, 1.2) } else { GREEN });
        let g = ui::fit(&p, &q.button, bold(16.0), b.width() - 16.0, Color32::WHITE);
        p.galley(b.center() - g.size() * 0.5, g, Color32::WHITE);
        // Kliknutí do panelu nemá zároveň používat nástroj ve světě.
        ui.interact(Rect::from_min_max(r.min + vec2(0.0, 38.0), pos2(r.right(), b.top())), Id2::unique("panel-telo"), Sense::click());
        if ok.clicked() || close.clicked() {
            self.client.send(&C2S::Panel { id: self.panel.take().unwrap().id, ok: ok.clicked() });
        }
    }

    /// Odměny typu „+10“ vyplouvají vpravo dole.
    fn popups(&mut self, p: &Painter, rect: Rect) {
        const LIFE: f32 = 2.2;
        self.pops.retain(|x| x.2.elapsed().as_secs_f32() < LIFE);
        for (i, (s, c, at)) in self.pops.iter().rev().enumerate() {
            let k = at.elapsed().as_secs_f32() / LIFE;
            let a = ((1.0 - k) * 3.0).min(1.0);
            let size = 34.0 * (1.0 + 0.5 * (1.0 - k * 9.0).max(0.0));
            let at = pos2(rect.right() - 34.0, rect.bottom() - 40.0 - k.sqrt() * 60.0 - i as f32 * 34.0);
            ui::outlined(p, at, Align2::RIGHT_CENTER, s, bold(size), c.gamma_multiply(a));
        }
    }

    fn team_color(&self, player: Id) -> Option<Color32> {
        let dm = &self.client.dm;
        let c = dm.get(dm.get(player)?.refv(Prop::Team)?)?.color(Prop::Color);
        Some(ui::col(c))
    }

    /// Názvy sloupců tabulky hráčů podle složky `leaderstats`.
    fn stat_names(&self) -> Vec<String> {
        let dm = &self.client.dm;
        let mut v: Vec<String> = vec![];
        for p in dm.children(dm.service(Class::Players)) {
            for s in dm.find_child(*p, "leaderstats").map(|l| dm.children(l)).unwrap_or(&[]) {
                let n = dm.name(*s);
                if v.len() < 4 && !v.iter().any(|x| x == n) {
                    v.push(n.into());
                }
            }
        }
        v
    }
    fn stat(&self, p: Id, name: &str) -> String {
        let dm = &self.client.dm;
        let v = dm.find_child(p, "leaderstats").and_then(|l| dm.find_child(l, name)).and_then(|v| dm.get(v)).and_then(|i| i.get(Prop::Value));
        match v {
            Some(Value::Num(n)) => ui::number(*n),
            Some(Value::Str(s)) => s.chars().take(14).collect(),
            Some(Value::Bool(b)) => if *b { t("ano") } else { t("ne") }.into(),
            _ => "–".into(),
        }
    }

    fn list_width(&self) -> f32 {
        150.0 + self.stat_names().len() as f32 * 74.0
    }
    fn player_list(&self, p: &Painter, rect: Rect, stats: &[String]) {
        let dm = &self.client.dm;
        let w = self.list_width();
        let mut r = Rect::from_min_size(pos2(rect.right() - w - 4.0, rect.top() + 42.0), vec2(w, 24.0));
        let cell = |r: Rect, i: usize| r.right() - (stats.len() - i) as f32 * 74.0 + 37.0;
        if !stats.is_empty() {
            p.rect_filled(r, 0.0, GLASS);
            for (i, s) in stats.iter().enumerate() {
                p.text(pos2(cell(r, i), r.center().y), Align2::CENTER_CENTER, i18n::game(s), font(12.5), Color32::from_gray(200));
            }
            r = r.translate(vec2(0.0, 25.0));
        }
        let mut list: Vec<Id> = dm.children(dm.service(Class::Players)).to_vec();
        if let Some(s) = stats.first() {
            let score = |q: &Id| dm.find_child(*q, "leaderstats").and_then(|l| dm.find_child(l, s)).and_then(|v| dm.get(v)).map_or(0.0, |i| i.num(Prop::Value));
            list.sort_by(|a, b| score(b).total_cmp(&score(a)));
        }
        // Hry s týmy mají hráče pohromadě pod barevným nadpisem se součtem.
        let teams: Vec<Id> = dm.children(dm.service(Class::Teams)).iter().copied().filter(|t| dm.class(*t) == Some(Class::Team)).collect();
        let team = |q: Id| dm.get(q).and_then(|i| i.refv(Prop::Team)).filter(|t| teams.contains(t));
        let mut rows: Vec<(Option<Id>, Id)> = vec![];
        for t in &teams {
            rows.push((Some(*t), 0));
            rows.extend(list.iter().filter(|q| team(**q) == Some(*t)).map(|q| (None, *q)));
        }
        rows.extend(list.iter().filter(|q| team(**q).is_none()).map(|q| (None, *q)));
        let fits = ((rect.bottom() - r.top() - 130.0) / 25.0).max(6.0) as usize;
        for (head, q) in rows.into_iter().take(fits) {
            if let Some(t) = head {
                let c = ui::col(dm.get(t).map_or([1.0; 3], |i| i.color(Prop::Color)));
                p.rect_filled(r, 0.0, shade(c, 0.72).gamma_multiply(0.88));
                ui::clipped(p, r.left_top() + vec2(9.0, 3.0), &i18n::game(dm.name(t)), bold(13.5), Color32::WHITE, 132.0, 1);
                for (i, s) in stats.iter().enumerate() {
                    let sum = |q: &Id| dm.find_child(*q, "leaderstats").and_then(|l| dm.find_child(l, s)).and_then(|v| dm.get(v)).and_then(|v| match v.get(Prop::Value) {
                        Some(Value::Num(n)) => Some(*n),
                        _ => None,
                    });
                    let n: f64 = list.iter().filter(|q| team(**q) == Some(t)).filter_map(sum).fold(0.0, |a, b| a + b);
                    p.text(pos2(cell(r, i), r.center().y), Align2::CENTER_CENTER, ui::number(n), bold(13.5), Color32::WHITE);
                }
                r = r.translate(vec2(0.0, 25.0));
                continue;
            }
            let own = Some(q) == self.client.me;
            p.rect_filled(r, 0.0, if own { Color32::from_rgba_unmultiplied(30, 90, 150, 165) } else { GLASS });
            ui::clipped(p, r.left_top() + vec2(9.0, 2.0), dm.name(q), if own { bold(14.5) } else { font(14.5) }, Color32::WHITE, 132.0, 1);
            for (i, s) in stats.iter().enumerate() {
                p.text(pos2(cell(r, i), r.center().y), Align2::CENTER_CENTER, self.stat(q, s), bold(13.5), Color32::WHITE);
            }
            r = r.translate(vec2(0.0, 25.0));
        }
    }

    fn chat_box(&mut self, ui: &mut Ui, rect: Rect) {
        let r = Rect::from_min_size(rect.min + vec2(8.0, 46.0), vec2((rect.width() * 0.3).clamp(280.0, 400.0), (rect.height() * 0.28).clamp(150.0, 230.0)));
        let fresh = (1.0 - (self.chat_at.elapsed().as_secs_f32() - 9.0) / 2.0).clamp(0.25, 1.0);
        let field = Id2::unique("chat-pole");
        let active = ui.memory(|m| m.has_focus(field)) || ui.rect_contains_pointer(r);
        let a = if active { 1.0 } else { fresh };
        let p = ui.painter().clone();
        p.rect_filled(r, 4.0, GLASS.gamma_multiply(if active { 1.0 } else { fresh * 0.8 }));
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(10.0, 6.0), r.max - vec2(8.0, 40.0))));
        ScrollArea::vertical().stick_to_bottom(true).auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for (from, text) in &self.chat {
                let mut j = epaint::text::LayoutJob::default();
                let white = Color32::WHITE.gamma_multiply(a);
                if !from.is_empty() {
                    let who = self.client.dm.find_child(self.client.dm.service(Class::Players), from);
                    let c = who.and_then(|q| self.team_color(q)).unwrap_or_else(|| name_color(from)).gamma_multiply(a);
                    j.append(&format!("{from}: "), 0.0, TextFormat { font_id: bold(15.0), color: c, ..Default::default() });
                }
                let c = if from.is_empty() { Color32::from_rgb(0xFF, 0xD9, 0x8A).gamma_multiply(a) } else { white };
                j.append(text, 0.0, TextFormat { font_id: font(15.0), color: c, ..Default::default() });
                ui.add(Label::new(j).wrap());
            }
        });
        let er = Rect::from_min_max(pos2(r.left() + 8.0, r.bottom() - 34.0), r.max - vec2(8.0, 8.0));
        p.rect_filled(er, 3.0, Color32::from_white_alpha((if active { 235.0 } else { 110.0 * fresh }) as u8));
        let e = ui.put(
            er.shrink2(vec2(6.0, 2.0)),
            TextEdit::singleline(&mut self.chat_text)
                .id(field)
                .frame(egui::Frame::NONE)
                .char_limit(200)
                .text_color(TEXT)
                .align(Align2::LEFT_CENTER)
                .hint_text(RichText::new(t("Napiš zprávu a potvrď Enterem")).color(Color32::from_gray(90))),
        );
        if std::mem::take(&mut self.chat_focus) {
            e.request_focus();
            self.chat_text.clear();
        }
        // Lomítko, kterým se chat otevřel, do řádku nepatří. Další už ano, začíná jím příkaz.
        if self.chat_text == "/" && self.chat_slash.is_some_and(|t| t.elapsed().as_millis() < 120) {
            self.chat_text.clear();
        }
        if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            let t = self.chat_text.trim().to_string();
            match emote::command(&t, self.chat_slash.is_some()) {
                Some(emote::Command::Play(e)) => self.client.send(&C2S::Emote(e.into())),
                Some(emote::Command::Unknown(e)) => {
                    let list = EMOTES.iter().map(|e| e.cmd).collect::<Vec<_>>().join(", ");
                    let text = if e.is_empty() { list } else { format!("{}: {e}\n{list}", i18n::raw("Tenhle emote neznám")) };
                    self.chat.push((String::new(), i18n::shown(text)));
                    self.chat_at = Instant::now();
                }
                None if !t.is_empty() => self.client.send(&C2S::Chat(t)),
                None => {}
            }
            self.chat_text.clear();
            self.chat_slash = None;
        }
    }

    /// Nabídka emotů u spodního okraje.
    fn emote_box(&mut self, ui: &mut Ui, rect: Rect, store: &Store) {
        const COLS: usize = 4;
        let (w, h, gap) = (142.0f32.min((rect.width() - 80.0) / COLS as f32), 40.0, 6.0);
        let rows = EMOTES.len().div_ceil(COLS) as f32;
        let size = vec2(COLS as f32 * (w + gap) + gap, rows * (h + gap) + gap + 26.0);
        let r = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 88.0 - size.y * 0.5), size);
        ui.interact(r, Id2::unique("emoty-podklad"), Sense::click());
        let p = ui.painter().clone();
        p.rect_filled(r, 6.0, Color32::from_rgba_unmultiplied(22, 25, 31, 225));
        p.text(r.center_bottom() - vec2(0.0, 16.0), Align2::CENTER_CENTER, t("V chatu stačí napsat třeba /e dance. Pohybem emote skončí."), font(13.0), Color32::from_gray(190));
        let now = self.client.me.and_then(|m| self.client.humanoid(m)).map_or("", |h| h.text(Prop::Emote)).to_string();
        for (i, e) in EMOTES.iter().enumerate() {
            let at = r.min + vec2(gap + (i % COLS) as f32 * (w + gap), gap + (i / COLS) as f32 * (h + gap));
            let q = Rect::from_min_size(at, vec2(w, h));
            let b = ui.interact(q, Id2::unique(("emote", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = now == e.cmd;
            p.rect_filled(q, 4.0, if on { ORANGE } else { Color32::from_white_alpha(if b.hovered() { 62 } else { 30 }) });
            let g = ui::fit(&p, t(e.name), bold(14.5), w - 12.0, Color32::WHITE);
            p.galley(pos2(q.center().x - g.size().x * 0.5, q.top() + 3.0), g, Color32::WHITE);
            p.text(pos2(q.center().x, q.bottom() - 10.0), Align2::CENTER_CENTER, format!("/e {}", e.cmd), font(11.5), Color32::from_gray(if on { 255 } else { 180 }));
            if b.clicked() {
                self.client.send(&C2S::Emote(e.cmd.into()));
                store.audio.play("click");
                self.emotes_open = false;
            }
        }
    }

    fn hotbar(&mut self, ui: &mut Ui, rect: Rect, store: &Store) {
        let Some(me) = self.client.me else { return };
        let tools = self.client.tools(me);
        let n = tools.len().min(9);
        let s = 62.0;
        let x0 = rect.center().x - n as f32 * (s + 5.0) * 0.5;
        for (i, (id, held)) in tools.into_iter().take(9).enumerate() {
            let r = Rect::from_min_size(pos2(x0 + i as f32 * (s + 5.0), rect.bottom() - s - 12.0), Vec2::splat(s));
            let t = self.client.dm.get(id);
            let tip = t.map_or(String::new(), |t| i18n::game(t.text(Prop::ToolTip)));
            let resp = ui.interact(r, Id2::unique(("nastroj", id)), Sense::click());
            let p = ui.painter();
            p.rect_filled(r, 4.0, GLASS);
            p.rect_stroke(r, 4.0, Stroke::new(if held { 3.0 } else { 1.0 }, if held { Color32::from_rgb(0x4F, 0xB4, 0xFF) } else { Color32::from_white_alpha(70) }), StrokeKind::Inside);
            p.text(r.min + vec2(6.0, 3.0), Align2::LEFT_TOP, i + 1, bold(12.0), Color32::from_gray(200));
            let g = p.layout(i18n::game(self.client.dm.name(id)), bold(13.0), Color32::WHITE, s - 6.0);
            p.galley(r.center() - g.size() * 0.5 + vec2(0.0, 5.0), g, Color32::WHITE);
            if resp.clicked() {
                self.client.send(&C2S::Equip((!held).then_some(id)));
                store.audio.play("click");
            }
            if !tip.is_empty() {
                resp.on_hover_text(tip);
            }
        }
    }
}

use egui::Id as Id2;

fn ctx_later(ctx: &Context, c: ViewportCommand) {
    // Příkaz se nesmí poslat zevnitř `ctx.input`, proto až na konci snímku.
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        ctx.send_viewport_cmd(c);
        ctx.request_repaint();
    });
}

trait PopupCheck {
    fn is_pointer_over_egui_popup(&self) -> bool;
}
impl PopupCheck for Context {
    fn is_pointer_over_egui_popup(&self) -> bool {
        self.input(|i| i.pointer.interact_pos()).and_then(|p| self.layer_id_at(p)).is_some_and(|l| l.order != Order::Background)
    }
}

fn anchor_of(dm: &Dm, id: Id) -> Option<Vec3> {
    let i = dm.get(id)?;
    if i.class.is_part() {
        return Some(i.cf().p);
    }
    dm.character_root(id).and_then(|r| dm.get(r)).map(|r| r.cf().p).or_else(|| dm.bounds(id).map(|(a, b)| (a + b) * 0.5))
}

fn bar(p: &Painter, r: Rect, k: f32) {
    let k = k.clamp(0.0, 1.0);
    p.rect_filled(r, 2.0, Color32::from_black_alpha(130));
    let c = if k > 0.5 { Color32::from_rgb(0x3F, 0xC4, 0x62) } else if k > 0.25 { Color32::from_rgb(0xF2, 0xB6, 0x32) } else { Color32::from_rgb(0xE0, 0x42, 0x36) };
    p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * k, r.height())), 2.0, c);
}

pub fn medal(p: &Painter, c: Pos2, r: f32) {
    for s in [-1.0, 1.0] {
        p.add(Shape::convex_polygon(
            vec![c + vec2(-0.1 * s, 0.4) * r, c + vec2(0.75 * s, 0.4) * r, c + vec2(0.85 * s, 1.5) * r, c + vec2(0.4 * s, 1.2) * r],
            Color32::from_rgb(0x2E, 0x7D, 0xD1),
            Stroke::NONE,
        ));
    }
    p.circle_filled(c, r, Color32::from_rgb(0xD9, 0x95, 0x18));
    p.circle_filled(c, r * 0.8, Color32::from_rgb(0xFF, 0xCB, 0x3D));
    let pts: Vec<Pos2> = (0..10)
        .map(|i| {
            let a = i as f32 * std::f32::consts::PI / 5.0;
            c + vec2(a.sin(), -a.cos()) * r * if i % 2 == 0 { 0.6 } else { 0.27 }
        })
        .collect();
    for i in 0..5 {
        p.add(Shape::convex_polygon(vec![c, pts[(i * 2 + 9) % 10], pts[i * 2], pts[i * 2 + 1]], Color32::WHITE, Stroke::NONE));
    }
}

fn vignette(p: &Painter, r: Rect, c: Color32) {
    let mut m = Mesh::default();
    let i = r.shrink2(r.size() * 0.22);
    for (a, col) in [(r, c), (i, Color32::TRANSPARENT)] {
        for q in [a.left_top(), a.right_top(), a.right_bottom(), a.left_bottom()] {
            m.colored_vertex(q, col);
        }
    }
    for k in 0..4u32 {
        let n = (k + 1) % 4;
        m.add_triangle(k, n, n + 4);
        m.add_triangle(k, n + 4, k + 4);
    }
    p.add(m);
}

fn name_color(n: &str) -> Color32 {
    let h = n.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    [0xFF9A6B, 0x7CC7FF, 0x9BE37C, 0xFFD25E, 0xE79BFF, 0x6FE3D0, 0xFF8FB3][h as usize % 7].pipe(|c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8))
}
trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl Pipe for u32 {}

/// Kolik kapek a vloček se má kreslit.
pub const DROPS: [&str; 3] = ["Žádný", "Méně", "Všechen"];

pub fn settings_ui(ui: &mut Ui, store: &mut Store) {
    ui.label(RichText::new(t("Hra")).font(bold(16.0)));
    let s = &mut store.profile.settings;
    let slider = |ui: &mut Ui, name: &str, shown: String, v: &mut f32, r: std::ops::RangeInclusive<f32>| {
        ui.label(i18n::shown(format!("{}: {shown}", i18n::raw(name))));
        ui.spacing_mut().slider_width = 200.0;
        ui.add(Slider::new(v, r).show_value(false))
    };
    if slider(ui, "Hlasitost", format!("{:.0} %", s.volume * 100.0), &mut s.volume, 0.0..=1.0).drag_stopped() {
        store.audio.volume = s.volume;
        store.audio.play("coin");
    }
    store.audio.volume = s.volume;
    slider(ui, "Hudba ve hrách", format!("{:.0} %", s.music * 100.0), &mut s.music, 0.0..=1.0);
    let off = i18n::raw("vypnuto").to_string();
    slider(ui, "Zvuky vložené do her", if s.files > 0.0 { format!("{:.0} %", s.files * 100.0) } else { off }, &mut s.files, 0.0..=1.0).on_hover_text(t("Soubory, které do hry přidal její autor. Vypnuté se ani nestahují."));
    slider(ui, "Citlivost myši", ui::number(s.sensitivity as f64), &mut s.sensitivity, 0.2..=4.0);
    slider(ui, "Zorné pole", format!("{:.0}°", s.fov), &mut s.fov, 50.0..=110.0);
    ui.add_space(4.0);
    ui.checkbox(&mut s.shadows, t("Stíny"));
    ui.checkbox(&mut s.grass, t("Stébla trávy"));
    ui.checkbox(&mut s.flashes, t("Záblesky při bouřce"));
    ui.add_space(4.0);
    ui.label(t("Déšť a sníh"));
    ui.horizontal(|ui| {
        for (i, name) in DROPS.into_iter().enumerate() {
            ui.selectable_value(&mut s.drops, i as u8, t(name));
        }
    });
}
