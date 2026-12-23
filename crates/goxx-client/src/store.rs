//! Sdílené věci všech obrazovek: knihovna her, náhledy, hledání v síti.

use crate::audio::Audio;
use crate::i18n::t;
use crate::tr;
use crate::figure::{Anim, ITEMS, Pose, Slot, item};
use crate::profile::{Profile, now, root, write_safe};
use crate::render::{Camera, Env, Frame, Renderer};
use crate::scene::Scene;
use crate::sky::env_of;
use eframe::egui::TextureId;
use eframe::wgpu;
use goxx_core::avatar::Avatar;
use goxx_core::controller::CharState;
use goxx_core::dm::Meta;
use goxx_core::math::rgb;
use goxx_core::net::LanInfo;
use goxx_core::{CF, Dm, Vec3, places, vec3};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

pub struct Place {
    pub id: String,
    pub meta: Meta,
    pub dm: Dm,
    /// Soubor na disku u vlastních her.
    pub path: Option<PathBuf>,
}

pub fn places_dir() -> PathBuf {
    root().join("hry")
}

pub fn load_places() -> Vec<Place> {
    let mut v: Vec<Place> = places::builtin()
        .iter()
        .map(|b| {
            let dm = b.dm();
            Place { id: b.id.into(), meta: dm.meta.clone(), dm, path: None }
        })
        .collect();
    let mut mine: Vec<PathBuf> = std::fs::read_dir(places_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "goxx"))
        .collect();
    mine.sort();
    for p in mine {
        let r = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Dm::from_json(&t));
        match r {
            Ok(dm) => v.push(Place { id: place_id(&p), meta: dm.meta.clone(), dm, path: Some(p) }),
            Err(e) => eprintln!("{}: {e}", p.display()),
        }
    }
    v
}

pub fn place_id(p: &std::path::Path) -> String {
    format!("moje-{}", p.file_stem().unwrap_or_default().to_string_lossy())
}

/// Volné jméno souboru pro novou hru.
pub fn new_path(title: &str) -> PathBuf {
    let base: String = title.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(40).collect::<String>().to_lowercase();
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { "hra".into() } else { base };
    let dir = places_dir();
    (1..)
        .map(|n| dir.join(if n == 1 { format!("{base}.goxx") } else { format!("{base}-{n}.goxx") }))
        .find(|p| !p.exists())
        .unwrap()
}

pub struct Store {
    pub r: Renderer,
    pub audio: Audio,
    pub rec: crate::record::Recorder,
    pub profile: Profile,
    pub places: Vec<Place>,
    pub lan: Vec<LanInfo>,
    pub lan_known: bool,
    lan_rx: Option<Receiver<Vec<LanInfo>>>,
    lan_last: Option<Instant>,
    thumbs: HashMap<String, (wgpu::Texture, TextureId)>,
    /// Jazyk náhledů her a kolik snímků už jsou nápisy dané hry vysázené v atlasu písma.
    signs: (&'static str, HashMap<String, u8>),
    budget: u32,
    pub toasts: Vec<(String, String, Instant)>,
    pub updater: crate::update::Updater,
}

impl Store {
    pub fn new(r: Renderer, mut profile: Profile) -> Self {
        undress_unowned(&mut profile);
        let mut r = r;
        r.shadows = profile.settings.shadows;
        r.grass = profile.settings.grass;
        Store {
            audio: Audio::new(profile.settings.volume),
            rec: crate::record::Recorder::new(),
            r,
            profile,
            places: load_places(),
            lan: vec![],
            lan_known: false,
            lan_rx: None,
            lan_last: None,
            thumbs: HashMap::new(),
            signs: ("", HashMap::new()),
            budget: 2,
            toasts: vec![],
            updater: Default::default(),
        }
    }

    pub fn toast(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.toasts.push((title.into(), text.into(), Instant::now()));
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    pub fn place(&self, id: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.id == id)
    }

    /// Kolik lidí hraje hru na serverech nalezených v místní síti.
    pub fn playing(&self, title: &str) -> u32 {
        self.lan.iter().filter(|l| l.place == title).map(|l| l.players).sum()
    }

    /// Spouští hledání serverů na pozadí, nejvýš jednou za pár sekund.
    pub fn poll_lan(&mut self, ctx: &eframe::egui::Context) {
        if let Some(rx) = &self.lan_rx {
            match rx.try_recv() {
                Ok(v) => {
                    self.lan = v;
                    self.lan_known = true;
                    self.lan_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.lan_rx = None,
                _ => {}
            }
        } else if self.lan_last.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
            self.lan_last = Some(Instant::now());
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(goxx_core::server::lan_scan());
                ctx.request_repaint();
            });
            self.lan_rx = Some(rx);
        }
        ctx.request_repaint_after(Duration::from_secs(4));
    }

    pub fn begin_frame(&mut self) {
        self.budget = 3;
    }

    pub fn forget_thumb(&mut self, key: &str) {
        if let Some((_, id)) = self.thumbs.remove(key) {
            self.r.rs.renderer.write().free_texture(&id);
        }
    }

    fn thumb(&mut self, key: &str, size: (u32, u32), draw: impl FnOnce(&mut Self) -> (Camera, Env, Frame)) -> Option<TextureId> {
        if let Some(t) = self.thumbs.get(key) {
            return Some(t.1);
        }
        if self.budget == 0 {
            return None;
        }
        self.budget -= 1;
        let (cam, env, mut f) = draw(self);
        let mut t = self.r.target(size.0, size.1);
        self.r.draw(&t, &cam, &env, &mut f);
        self.r.register(&mut t, None);
        let id = t.egui_id.unwrap();
        self.thumbs.insert(key.into(), (t.out, id));
        Some(id)
    }

    pub fn place_thumb(&mut self, ctx: &eframe::egui::Context, id: &str) -> Option<TextureId> {
        let lang = crate::i18n::lang().code;
        if self.signs.0 != lang {
            self.signs = (lang, HashMap::new());
            for k in self.thumbs.keys().filter(|k| k.starts_with("place:")).cloned().collect::<Vec<_>>() {
                self.forget_thumb(&k);
            }
        }
        // Písmena cedulí se do atlasu nahrají až na konci snímku a nové písmo platí až od dalšího,
        // náhled proto pár snímků počká.
        let seen = self.signs.1.get(id).copied().unwrap_or(0);
        if seen < 4 {
            if let Some(p) = self.place(id) {
                let mut f = Frame::default();
                Scene::only_parts(&p.dm).draw_signs(&p.dm, p.dm.meta.cam_from, ctx, &mut f);
                let none = f.text.is_empty();
                self.signs.1.insert(id.into(), if none { 4 } else { seen + 1 });
                if !none {
                    ctx.request_repaint();
                    return None;
                }
            }
        }
        self.thumb(&format!("place:{id}"), (640, 360), |s| {
            let Some(p) = s.place(id) else { return (Camera::look(Vec3::Z, Vec3::ZERO, 60.0), Env::default(), Frame::default()) };
            let (cam, env, mut f) = place_shot(&p.dm);
            Scene::only_parts(&p.dm).draw_signs(&p.dm, cam.cf.p, ctx, &mut f);
            (cam, env, f)
        })
    }

    /// Portrét hráče; `kind` = "head" (hlava) nebo "body" (celá postava).
    pub fn portrait(&mut self, kind: &str) -> Option<TextureId> {
        let key = format!("me:{kind}:{}", self.profile.avatar.encode());
        if !self.thumbs.contains_key(&key) {
            let old: Vec<String> = self.thumbs.keys().filter(|k| k.starts_with(&format!("me:{kind}:"))).cloned().collect();
            for k in old {
                self.forget_thumb(&k);
            }
        }
        let (cam, a) = (if kind == "head" { head_cam() } else { body_cam() }, self.profile.avatar.clone());
        self.thumb(&key, (320, 320), |_| (cam, studio_env([0.80, 0.86, 0.92]), figure_frame(&a, 0.0)))
    }

    /// Podoba jiného hráče; drží se jen omezený počet posledních.
    pub fn other_thumb(&mut self, a: &Avatar, kind: &str) -> Option<TextureId> {
        let key = format!("other:{kind}:{}", a.encode());
        if !self.thumbs.contains_key(&key) && self.thumbs.keys().filter(|k| k.starts_with("other:")).count() > 80 {
            if let Some(k) = self.thumbs.keys().find(|k| k.starts_with("other:")).cloned() {
                self.forget_thumb(&k);
            }
        }
        let cam = if kind == "head" { head_cam() } else { body_cam() };
        self.thumb(&key, if kind == "head" { (128, 128) } else { (320, 320) }, |_| (cam, studio_env([0.80, 0.86, 0.92]), figure_frame(a, 0.0)))
    }

    /// Server v místní síti, na kterém přítel právě je.
    pub fn friend_at(&self, name: &str) -> Option<&LanInfo> {
        self.lan.iter().find(|l| l.names.iter().any(|n| n == name))
    }

    pub fn item_thumb(&mut self, id: u16) -> Option<TextureId> {
        self.thumb(&format!("item:{id}"), (256, 256), |_| {
            let mut a = mannequin();
            a.items = vec![id];
            // Vysoké věci, třeba balónky, potřebují záběr z větší dálky.
            let tall = item(id).map_or(0.0, |i| i.pieces.iter().fold(0.0f32, |m, p| m.max(p.1[1] + p.2[1] * 0.5)));
            let cam = match item(id).map(|i| i.slot) {
                Some(Slot::Back) if tall > 2.2 => Camera::look(vec3(4.6, 3.2, 8.6), vec3(0.0, 1.4, 0.4), 40.0),
                Some(Slot::Neck) => Camera::look(vec3(-1.1, 2.1, -4.4), vec3(0.0, 1.2, 0.0), 32.0),
                Some(Slot::Shoulder) => Camera::look(vec3(-2.9, 2.9, -4.0), vec3(-1.15, 1.95, 0.0), 30.0),
                Some(Slot::Back) => Camera::look(vec3(3.6, 2.6, 6.4), vec3(0.0, 0.5, 0.2), 38.0),
                Some(Slot::Face) => Camera::look(vec3(-1.1, 2.4, -3.6), vec3(0.0, 2.05, 0.0), 32.0),
                _ => Camera::look(vec3(-1.6, 3.7, -4.6), vec3(0.0, 2.75, 0.0), 40.0),
            };
            (cam, studio_env([0.93, 0.94, 0.95]), figure_frame(&a, 0.0))
        })
    }

    pub fn face_thumb(&mut self, id: u8) -> Option<TextureId> {
        self.thumb(&format!("face:{id}"), (256, 256), |_| {
            let a = Avatar { face: id, head: rgb(0xF2C9A0), ..mannequin() };
            (Camera::look(vec3(-0.5, 2.15, -3.6), vec3(0.0, 2.02, 0.0), 26.0), studio_env([0.93, 0.94, 0.95]), figure_frame(&a, 0.0))
        })
    }

    pub fn shirt_thumb(&mut self, id: u8) -> Option<TextureId> {
        self.thumb(&format!("shirt:{id}"), (256, 256), |_| {
            let a = Avatar { shirt: id, torso: rgb(0x2E6FB5), shirt_color: rgb(0xFFD23C), ..mannequin() };
            (Camera::look(vec3(-1.3, 1.2, -5.6), vec3(0.0, 0.45, 0.0), 34.0), studio_env([0.93, 0.94, 0.95]), figure_frame(&a, 0.0))
        })
    }

    pub fn pants_thumb(&mut self, id: u8) -> Option<TextureId> {
        self.thumb(&format!("pants:{id}"), (256, 256), |_| {
            let skin = rgb(0xF2C9A0);
            let a = Avatar { pants: id, legs: rgb(0x33568C), pants_color: rgb(0xFFD23C), arms: skin, ..mannequin() };
            (Camera::look(vec3(-1.9, -0.7, -5.4), vec3(0.0, -1.5, 0.0), 32.0), studio_env([0.93, 0.94, 0.95]), figure_frame(&a, 0.0))
        })
    }

    pub fn owns(&self, k: Ware) -> bool {
        k.owned_by(&self.profile)
    }

    pub fn buy(&mut self, k: Ware) -> Result<(), String> {
        let price = k.price();
        if self.owns(k) {
            return Err(t("Tohle už máš.").into());
        }
        if k.reward().is_some() {
            return Err(t("Tohle se dá získat jen za odznak.").into());
        }
        if self.profile.goxy < price {
            return Err(tr!("Chybí ti {} goxů. Získáš je za odznaky a denní odměnu.", price - self.profile.goxy));
        }
        self.profile.goxy -= price;
        match k {
            Ware::Item(i) => self.profile.items.insert(i),
            Ware::Face(i) => self.profile.faces.insert(i),
            Ware::Shirt(i) => self.profile.shirts.insert(i),
            Ware::Pants(i) => self.profile.pants.insert(i),
        };
        self.profile.save();
        Ok(())
    }

    /// Nasadí (nebo sundá) věc na postavu.
    pub fn wear(&mut self, k: Ware) {
        match k {
            Ware::Item(i) if self.wearing(k) => self.profile.avatar.items.retain(|x| *x != i),
            _ => self.profile.avatar = k.on(&self.profile.avatar),
        }
        self.profile.save();
    }

    pub fn wearing(&self, k: Ware) -> bool {
        let a = &self.profile.avatar;
        match k {
            Ware::Item(i) => a.items.contains(&i),
            Ware::Face(i) => a.face == i,
            Ware::Shirt(i) => a.shirt == i,
            Ware::Pants(i) => a.pants == i,
        }
    }

    pub fn ware_thumb(&mut self, k: Ware) -> Option<TextureId> {
        match k {
            Ware::Item(i) => self.item_thumb(i),
            Ware::Face(i) => self.face_thumb(i),
            Ware::Shirt(i) => self.shirt_thumb(i),
            Ware::Pants(i) => self.pants_thumb(i),
        }
    }

    /// Zapíše dohranou návštěvu hry.
    pub fn visit(&mut self, id: &str, start: bool, seconds: u64) {
        let e = self.profile.played.entry(id.into()).or_default();
        e.last = now();
        e.visits += start as u32;
        e.seconds += seconds;
        self.profile.save();
    }

    pub fn save_place(&mut self, dm: &Dm, path: &PathBuf) -> Result<String, String> {
        let text = serde_json::to_string(&dm.to_json()).map_err(|e| e.to_string())?;
        write_safe(path, &text)?;
        let id = place_id(path);
        self.forget_thumb(&format!("place:{id}"));
        self.places = load_places();
        Ok(id)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ware {
    Item(u16),
    Face(u8),
    Shirt(u8),
    Pants(u8),
}
impl Ware {
    /// Odznak, za který se věc dostane, když se nedá koupit.
    pub fn reward(self) -> Option<&'static (u16, &'static str, &'static str, &'static str)> {
        match self {
            Ware::Item(i) => crate::figure::REWARDS.iter().find(|r| r.0 == i),
            _ => None,
        }
    }
    pub fn owned_by(self, p: &Profile) -> bool {
        if let Some((_, place, badge, _)) = self.reward() {
            return p.has_badge(place, badge);
        }
        match self {
            Ware::Item(i) => p.items.contains(&i),
            Ware::Face(i) => p.faces.contains(&i),
            Ware::Shirt(i) => p.shirts.contains(&i),
            Ware::Pants(i) => p.pants.contains(&i),
        }
    }
    /// Záběr, ve kterém je věc při zkoušení dobře vidět.
    pub fn fitting_cam(self) -> Camera {
        let slot = if let Ware::Item(i) = self { item(i).map(|i| i.slot) } else { None };
        match (self, slot) {
            (Ware::Face(_), _) | (_, Some(Slot::Face)) => Camera::look(vec3(-0.6, 2.3, -4.6), vec3(0.0, 1.75, 0.0), 36.0),
            (_, Some(Slot::Neck | Slot::Shoulder)) => Camera::look(vec3(-1.2, 2.3, -5.6), vec3(0.0, 1.2, 0.0), 38.0),
            _ => body_cam(),
        }
    }
    /// Postava s touhle věcí na sobě. Na jednom místě může být jen jedna.
    pub fn on(self, a: &Avatar) -> Avatar {
        let mut a = a.clone();
        match self {
            Ware::Face(i) => a.face = i,
            Ware::Shirt(i) => a.shirt = i,
            Ware::Pants(i) => a.pants = i,
            Ware::Item(i) => {
                if let Some(it) = item(i) {
                    a.items.retain(|x| item(*x).is_some_and(|o| o.slot != it.slot));
                    a.items.push(i);
                }
            }
        }
        a
    }
    pub fn price(self) -> u32 {
        match self {
            Ware::Item(i) => item(i).map_or(0, |x| x.price),
            Ware::Face(i) => crate::figure::FACES.get(i as usize).map_or(0, |x| x.1),
            Ware::Shirt(i) => crate::figure::SHIRTS.get(i as usize).map_or(0, |x| x.1),
            Ware::Pants(i) => crate::figure::PANTS.get(i as usize).map_or(0, |x| x.1),
        }
    }
    pub fn name(self) -> &'static str {
        t(match self {
            Ware::Item(i) => item(i).map_or("?", |x| x.name),
            Ware::Face(i) => crate::figure::FACES.get(i as usize).map_or("?", |x| x.0),
            Ware::Shirt(i) => crate::figure::SHIRTS.get(i as usize).map_or("?", |x| x.0),
            Ware::Pants(i) => crate::figure::PANTS.get(i as usize).map_or("?", |x| x.0),
        })
    }
    pub fn of_tab(tab: usize) -> Vec<Ware> {
        let of = |s: &[Slot]| ITEMS.iter().filter(|i| s.contains(&i.slot)).map(|i| Ware::Item(i.id)).collect();
        match tab {
            0 => of(&[Slot::Hat]),
            1 => of(&[Slot::Face]),
            2 => of(&[Slot::Back]),
            3 => of(&[Slot::Neck, Slot::Shoulder]),
            4 => (0..crate::figure::FACES.len() as u8).map(Ware::Face).collect(),
            5 => (0..crate::figure::SHIRTS.len() as u8).map(Ware::Shirt).collect(),
            _ => (0..crate::figure::PANTS.len() as u8).map(Ware::Pants).collect(),
        }
    }
}
pub const WARE_TABS: [&str; 7] = ["Klobouky", "Brýle a vousy", "Na záda", "Krk a ramena", "Obličeje", "Trička", "Kalhoty"];

/// Sundá věci, které hráč nemá, třeba po ruční úpravě souboru s profilem.
fn undress_unowned(p: &mut Profile) {
    let mut items = std::mem::take(&mut p.avatar.items);
    items.retain(|i| Ware::Item(*i).owned_by(p));
    p.avatar.items = items;
}

fn mannequin() -> Avatar {
    let c = rgb(0xC9CED4);
    Avatar { head: c, torso: rgb(0xAEB5BD), arms: c, legs: rgb(0x8D959E), face: 0, shirt: 0, shirt_color: c, items: vec![], ..Avatar::default() }
}

pub fn studio_env(bg: [f32; 3]) -> Env {
    Env { background: Some(bg), clock: 15.0, ..Env::default() }
}
pub fn head_cam() -> Camera {
    Camera::look(vec3(-1.1, 2.9, -4.4), vec3(0.0, 2.15, 0.0), 36.0)
}
pub fn body_cam() -> Camera {
    Camera::look(vec3(-2.6, 1.9, -8.6), vec3(0.0, 0.35, 0.0), 40.0)
}

pub fn figure_frame(a: &Avatar, yaw: f32) -> Frame {
    let mut f = Frame::default();
    let p = Pose { root: CF::yaw(Vec3::ZERO, yaw), vel: Vec3::ZERO, state: CharState::Idle, avatar: a, tool: &[], alpha: 1.0, emote: "" };
    let mut an = Anim::default();
    an.update(&p, 0.3);
    an.draw(&p, &mut f);
    f
}

/// Náhledový záběr hry podle kamery uložené v popisu.
pub fn place_shot(dm: &Dm) -> (Camera, Env, Frame) {
    let mut s = Scene::of(dm);
    let (mut from, mut to) = (dm.meta.cam_from, dm.meta.cam_to);
    if from.distance(to) < 0.1 {
        (from, to) = match dm.bounds(dm.workspace()) {
            Some((a, b)) => ((a + b) * 0.5 + (b - a).length().min(200.0) * vec3(0.4, 0.45, 0.5), (a + b) * 0.5),
            None => (vec3(20.0, 20.0, 30.0), Vec3::ZERO),
        };
    }
    let cam = Camera::look(from, to, 60.0);
    let mut f = Frame::default();
    for _ in 0..45 {
        f.reset();
        s.draw_world(dm, from, 1.0 / 30.0, &mut f);
    }
    s.draw_npcs(dm, &HashSet::new(), 0.0, &mut f);
    (cam, env_of(dm), f)
}

#[cfg(test)]
mod ware_tests {
    use super::*;

    #[test]
    fn every_ware_has_its_tab_and_place() {
        let all: Vec<Ware> = (0..WARE_TABS.len()).flat_map(Ware::of_tab).collect();
        let n = ITEMS.len() + crate::figure::FACES.len() + crate::figure::SHIRTS.len() + crate::figure::PANTS.len();
        assert_eq!(all.len(), n);
        // Obleču úplně všechno: na každém místě zůstane jen poslední věc.
        let a = all.iter().fold(Avatar::default(), |a, w| w.on(&a));
        let mut slots: Vec<Slot> = a.items.iter().map(|i| item(*i).unwrap().slot).collect();
        assert_eq!(slots.len(), 5, "{slots:?}");
        slots.dedup();
        assert_eq!(slots.len(), 5);
        assert_eq!(Avatar::decode(&a.encode()), a, "postava se posílá po síti celá");
    }

    #[test]
    fn badge_rewards_stay_on_after_restart() {
        let (id, place, badge, title) = crate::figure::REWARDS[0];
        let mut p = Profile::default();
        p.avatar.items = vec![1, id, 45];
        undress_unowned(&mut p);
        assert_eq!(p.avatar.items, [1], "bez odznaku a bez koupě zůstane jen kšiltovka");
        p.award(place, badge, title, 10);
        p.avatar.items = vec![1, id];
        undress_unowned(&mut p);
        assert_eq!(p.avatar.items, [1, id]);
        assert!(!Ware::Item(45).owned_by(&p) && Ware::Item(id).owned_by(&p));
    }

    #[test]
    fn old_profiles_get_plain_trousers() {
        let a = Avatar::decode(r#"{"head":[1,1,1],"shirt":3,"items":[1,13]}"#);
        assert_eq!((a.pants, a.shirt, a.items.len()), (0, 3, 2));
        // Pracovní kalhoty zakryjí vzor, tričko a klobouk ze hry jen to, co samy nahrazují.
        let worn = crate::figure::dressed(&Avatar { pants: 3, items: vec![1, 61], ..Avatar::default() }, r#"{"legs":[0,0,0],"items":[101]}"#);
        assert_eq!((worn.pants, worn.items), (0, vec![61, 101]));
    }
}
