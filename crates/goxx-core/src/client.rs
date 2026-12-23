//! Klientská strana hry bez grafiky: zrcadlo světa ze serveru, interpolace a vlastní postava.

use crate::avatar::Avatar;
use crate::controller::{CharState, Controller, Input, StepEvents};
use crate::dm::{Change, Class, Dm, Id, Prop, Value};
use crate::drive::{self, Drive};
use crate::math::CF;
use crate::net::{C2S, ClientConn, S2C, unpack_quat};
use crate::physics::Physics;
use crate::sound::{self, Clip, ClipInfo, Tone};
use crate::weather;
use glam::Vec3;
use std::collections::{HashMap, VecDeque};

/// O kolik se ostatní objekty zobrazují pozadu, aby byl pohyb plynulý.
const DELAY: f32 = 0.085;
const SNAP_DIST: f32 = 14.0;

#[derive(Debug, Clone)]
pub enum ClientEvent {
    Chat { from: String, text: String },
    Sound { tone: Tone, pos: Option<Vec3>, volume: f32, pitch: f32, range: f32, of: Option<Id> },
    SoundStop(Id),
    /// Vložený zvuk dorazil celý.
    Clip(u16),
    Boom { pos: Vec3, radius: f32 },
    ToolUsed(Id),
    Badge { id: String, title: String, reward: u32 },
    Notice(String),
    /// Hráč chce být přítel / přátelství potvrdili oba.
    FriendAsk(Id),
    FriendOk(Id),
    Popup { text: String, color: [f32; 3] },
    Splash { pos: Vec3, speed: f32 },
    /// Prázdný `text` panel zavře.
    Panel { id: String, title: String, text: String, button: String },
}

#[derive(Clone, Copy)]
pub struct CharView {
    pub cf: CF,
    pub vel: Vec3,
    pub state: CharState,
}

struct Remote {
    samples: VecDeque<(f32, CharView)>,
    now: CharView,
}

pub struct GameClient {
    conn: ClientConn,
    pub dm: Dm,
    pub phys: Physics,
    pub place: String,
    pub me: Option<Id>,
    /// Server běží na tomto počítači, hráč ho smí spravovat.
    pub host: bool,
    pub ctl: Option<Controller>,
    pub events: Vec<ClientEvent>,
    /// Důvod odpojení, pokud spojení skončilo.
    pub closed: Option<String>,
    /// Změny stromu a pohnuté díly od posledního snímku (pro vykreslovací cache).
    pub changes: Vec<Change>,
    pub moved: Vec<Id>,
    pub ping_ms: f32,
    /// Ukazatel k cíli a jeho popisek.
    pub mark: Option<(Vec3, String)>,
    /// Auto, které hráč řídí.
    pub drive: Option<Drive>,
    /// Kdo sedí na které sedačce.
    seats: HashMap<Id, Id>,
    jump_held: bool,
    parts: HashMap<Id, VecDeque<(f32, CF)>>,
    chars: HashMap<Id, Remote>,
    tp_seq: u32,
    clock: f32,
    latest: f32,
    send_acc: f32,
    ping_acc: f32,
    ping_sent: Option<(u32, std::time::Instant)>,
    /// O kolik hodin se hodiny ve hře rozešly se serverem; dorovnává se po troškách.
    clock_off: f64,
    /// Soubory zvuků, které ještě nedorazily celé.
    coming: HashMap<u16, Vec<u8>>,
    /// Už si klient o zvuky řekl?
    asked: bool,
}

impl GameClient {
    pub fn connect(addr: &str, name: &str, avatar: &Avatar) -> Result<Self, String> {
        Ok(GameClient {
            conn: ClientConn::connect(addr, name, avatar)?,
            dm: Dm::empty(),
            phys: Physics::new(true),
            place: String::new(),
            me: None,
            host: false,
            ctl: None,
            events: vec![],
            closed: None,
            changes: vec![],
            moved: vec![],
            ping_ms: 0.0,
            mark: None,
            drive: None,
            seats: HashMap::new(),
            jump_held: false,
            parts: HashMap::new(),
            chars: HashMap::new(),
            tp_seq: 0,
            clock: 0.0,
            latest: 0.0,
            send_acc: 0.0,
            ping_acc: 0.0,
            ping_sent: None,
            clock_off: 0.0,
            coming: HashMap::new(),
            asked: false,
        })
    }
    /// Řekne serveru o soubory zvuků vložených do hry. Pošle je jen jednou, další volání nic nedělají.
    pub fn want_sounds(&mut self) {
        if !self.asked && !self.dm.sounds.is_empty() {
            self.asked = true;
            self.send(&C2S::WantSounds);
        }
    }
    pub fn send(&self, m: &C2S) {
        self.conn.send(m);
    }
    pub fn character(&self, player: Id) -> Option<Id> {
        self.dm.get(player)?.refv(Prop::Character).filter(|c| self.dm.exists(*c))
    }
    pub fn humanoid(&self, player: Id) -> Option<&crate::dm::Inst> {
        self.dm.get(self.dm.child_of_class(self.character(player)?, Class::Humanoid)?)
    }
    /// Nástroje hráče v pořadí, v jakém je dostal (držené i v batohu).
    pub fn tools(&self, player: Id) -> Vec<(Id, bool)> {
        let bp = self.dm.find_child(player, "Backpack").map(|b| self.dm.children(b)).unwrap_or(&[]);
        let ch = self.character(player).map(|c| self.dm.children(c)).unwrap_or(&[]);
        let is_tool = |i: &&Id| self.dm.class(**i) == Some(Class::Tool);
        let mut v: Vec<(Id, bool)> =
            bp.iter().filter(is_tool).map(|i| (*i, false)).chain(ch.iter().filter(is_tool).map(|i| (*i, true))).collect();
        v.sort();
        v
    }
    /// Sedačka, na které hráč sedí.
    pub fn seat(&self, player: Id) -> Option<Id> {
        self.seats.get(&player).copied().filter(|s| self.dm.exists(*s))
    }
    pub fn view(&self, player: Id) -> Option<CharView> {
        if let Some(s) = self.seat(player).and_then(|s| self.dm.get(s)) {
            let vel = if Some(player) == self.me { self.ctl.as_ref()?.vel } else { self.chars.get(&player)?.now.vel };
            return Some(CharView { cf: drive::sitting(s), vel, state: CharState::Sit });
        }
        if Some(player) == self.me {
            let c = self.ctl.as_ref()?;
            let mut cf = c.root();
            cf.p.y += c.step_offset;
            return Some(CharView { cf, vel: c.vel, state: c.state });
        }
        self.chars.get(&player).map(|r| r.now)
    }

    fn receive(&mut self) {
        while self.closed.is_none() {
            match self.conn.rx.try_recv() {
                Ok(Ok(m)) => self.apply(m),
                Ok(Err(e)) => self.closed = Some(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => self.closed = Some("spojení skončilo".into()),
            }
        }
    }

    fn apply(&mut self, m: S2C) {
        match m {
            S2C::Welcome { player, place, host } => {
                self.me = Some(player);
                self.host = host;
                self.place = place;
            }
            S2C::Tree(list) => {
                for i in list {
                    if let Some((_, Value::Ref(Some(p)))) = i.props.iter().find(|p| p.0 == Prop::Occupant) {
                        self.seats.insert(*p, i.id);
                    }
                    self.dm.insert_raw(i.id, i.class, i.name, i.parent, i.props);
                }
            }
            S2C::Remove(ids) => {
                for i in ids {
                    self.dm.destroy(i);
                    self.parts.remove(&i);
                    self.chars.remove(&i);
                }
            }
            S2C::Props(list) => {
                for (id, p, v) in list {
                    if let (Prop::Occupant, Value::Ref(who)) = (p, &v) {
                        self.seats.retain(|_, s| *s != id);
                        if let Some(w) = who {
                            self.seats.insert(*w, id);
                        }
                    }
                    if let (Prop::ClockTime, Value::Num(to)) = (p, &v) {
                        // Běžící hodiny posouvá klient sám, server ho jen občas srovná.
                        let l = self.dm.get(id).map_or((0.0, 0.0), |l| (l.num(Prop::DayLength), l.num(Prop::ClockTime) as f64));
                        let off = weather::between(l.1, *to);
                        if l.0 > 0.0 && off.abs() < 0.5 {
                            self.clock_off = off;
                            continue;
                        }
                        self.clock_off = 0.0;
                    }
                    let _ = self.dm.set(id, p, v);
                }
            }
            S2C::Names(list) => {
                for (id, n) in list {
                    self.dm.set_name(id, &n);
                }
            }
            S2C::Parents(list) => {
                for (id, p) in list {
                    self.dm.set_parent(id, p);
                }
            }
            S2C::Motion { time, parts, chars } => {
                self.latest = time;
                for (id, p, q) in parts {
                    // Vlastní auto řídí tenhle klient, server ho jen opakuje.
                    if self.drive.as_ref().is_some_and(|d| d.owns(id)) {
                        continue;
                    }
                    let c = CF::new(p, unpack_quat(q));
                    let Some(now) = self.dm.get(id).map(|i| i.cf()) else { continue };
                    let s = self.parts.entry(id).or_default();
                    if s.back().map(|b| b.1).unwrap_or(now).p.distance(c.p) > SNAP_DIST {
                        s.clear();
                    } else if s.is_empty() {
                        s.push_back((time - 1.0 / 30.0, now));
                    }
                    s.push_back((time, c));
                }
                for c in chars {
                    let v = CharView { cf: CF::yaw(c.pos, c.yaw), vel: c.vel, state: c.state };
                    let r = self.chars.entry(c.player).or_insert(Remote { samples: VecDeque::new(), now: v });
                    if r.samples.back().is_some_and(|b| b.1.cf.p.distance(c.pos) > SNAP_DIST) {
                        r.samples.clear();
                    }
                    r.samples.push_back((time, v));
                }
            }
            S2C::Teleport { seq, cf, car: Some(seat) } => {
                self.tp_seq = seq;
                if let Some(d) = self.drive.as_mut().filter(|d| d.seat == seat) {
                    d.place(cf);
                }
            }
            S2C::Teleport { seq, cf, car: None } => {
                self.tp_seq = seq;
                if let Some(me) = self.me {
                    self.seats.remove(&me);
                }
                match &mut self.ctl {
                    Some(c) if c.state != CharState::Dead => c.teleport(cf),
                    c => *c = Some(Controller::new(cf)),
                }
            }
            S2C::Launch(v) => {
                if let Some(c) = self.ctl.as_mut().filter(|c| c.state != CharState::Sit) {
                    c.launch(v);
                }
            }
            S2C::Pong(n) => {
                if let Some((k, t)) = self.ping_sent {
                    if k == n {
                        self.ping_ms = t.elapsed().as_secs_f32() * 1000.0;
                        self.ping_sent = None;
                    }
                }
            }
            S2C::Kick(r) => self.closed = Some(r),
            S2C::Chat { from, text } => self.events.push(ClientEvent::Chat { from, text }),
            S2C::Sound { tone, pos, volume, pitch, range, of } => self.events.push(ClientEvent::Sound { tone, pos, volume, pitch, range, of }),
            S2C::SoundStop(id) => self.events.push(ClientEvent::SoundStop(id)),
            S2C::Sounds(list) => {
                // Pořadí musí sedět se serverem, proto se nevyhovující zvuk nevynechá, jen zůstane bez souboru.
                self.dm.sounds = list.into_iter().take(sound::MAX_COUNT).map(|i| Clip { info: ClipInfo::clean(i), data: Default::default() }).collect();
            }
            S2C::SoundData { n, part } => self.receive_clip(n, part),
            S2C::Boom { pos, radius } => self.events.push(ClientEvent::Boom { pos, radius }),
            S2C::ToolUsed(p) => self.events.push(ClientEvent::ToolUsed(p)),
            S2C::Badge { id, title, reward } => self.events.push(ClientEvent::Badge { id, title, reward }),
            S2C::Notice(t) => self.events.push(ClientEvent::Notice(t)),
            S2C::FriendAsk(p) => self.events.push(ClientEvent::FriendAsk(p)),
            S2C::FriendOk(p) => self.events.push(ClientEvent::FriendOk(p)),
            S2C::Popup { text, color } => self.events.push(ClientEvent::Popup { text, color }),
            S2C::Panel { id, title, text, button } => self.events.push(ClientEvent::Panel { id, title, text, button }),
            S2C::Terrain(list) => {
                self.dm.sculpt(|t| {
                    let mut all = crate::terrain::Touched::default();
                    for (k, b) in list {
                        all.data.extend(t.unpack(k, &b).into_iter().flat_map(|t| t.data));
                    }
                    all
                });
            }
            S2C::Splash { pos, speed } => self.events.push(ClientEvent::Splash { pos, speed }),
            S2C::Mark { pos, text } => self.mark = pos.map(|p| (p, text)),
        }
    }

    /// Poskládá soubor zvuku. Víc bajtů, než server ohlásil nebo než dovolují meze, se nepřijme.
    fn receive_clip(&mut self, n: u16, part: Vec<u8>) {
        let Some(c) = self.dm.sounds.get(n as usize).filter(|c| self.asked && c.data.is_empty()) else { return };
        let size = c.info.size as usize;
        let before: usize = self.dm.sounds.iter().map(|c| c.data.len()).sum();
        let b = self.coming.entry(n).or_default();
        if size > sound::MAX_FILE || b.len() + part.len() > size || before + size > sound::MAX_TOTAL {
            self.coming.remove(&n);
            return;
        }
        b.extend(part);
        if b.len() == size {
            self.dm.sounds[n as usize].data = self.coming.remove(&n).unwrap_or_default().into();
            self.events.push(ClientEvent::Clip(n));
        }
    }

    fn interpolate(&mut self, dt: f32) {
        let target = self.latest - DELAY;
        self.clock += dt;
        let e = target - self.clock;
        if e.abs() > 0.4 { self.clock = target } else { self.clock += e * (4.0 * dt).min(1.0) }
        let t = self.clock;
        let (dm, phys, moved) = (&mut self.dm, &mut self.phys, &mut self.moved);
        self.parts.retain(|id, s| {
            while s.len() > 1 && s[1].0 <= t {
                s.pop_front();
            }
            let c = match (s.front(), s.get(1)) {
                (Some(a), Some(b)) => a.1.lerp(&b.1, ((t - a.0) / (b.0 - a.0).max(1e-4)).clamp(0.0, 1.0)),
                (Some(a), None) => a.1,
                _ => return false,
            };
            if !matches!(dm.set_quiet(*id, Prop::CFrame, Value::CF(c)), Ok(true)) {
                // Díl se už nehýbe (nebo zmizel): poslední vzorek je na místě.
                return s.len() > 1;
            }
            phys.place_part(*id, &c);
            moved.push(*id);
            true
        });
        for r in self.chars.values_mut() {
            while r.samples.len() > 1 && r.samples[1].0 <= t {
                r.samples.pop_front();
            }
            if let (Some(a), Some(b)) = (r.samples.front(), r.samples.get(1)) {
                let k = ((t - a.0) / (b.0 - a.0).max(1e-4)).clamp(0.0, 1.0);
                r.now = CharView { cf: a.1.cf.lerp(&b.1.cf, k), vel: a.1.vel.lerp(b.1.vel, k), state: a.1.state };
            } else if let Some(a) = r.samples.front() {
                r.now = a.1;
            }
        }
    }

    /// Sezení a řízení. Vrací, zda hráč sedí.
    fn ride(&mut self, me: Id, dt: f32, input: Input) -> bool {
        let held = std::mem::replace(&mut self.jump_held, input.jump);
        let jump = input.jump && !held;
        let Some(seat) = self.seat(me) else {
            self.drive = None;
            if let Some(c) = self.ctl.as_mut().filter(|c| c.state == CharState::Sit) {
                c.state = CharState::Fall;
            }
            return false;
        };
        if self.drive.as_ref().is_none_or(|d| d.seat != seat) {
            self.drive = Drive::new(&self.dm, seat);
            if let Some(d) = &self.drive {
                self.parts.retain(|id, _| !d.owns(*id));
            }
        }
        if let Some(d) = &mut self.drive {
            // Skript mohl autu mezitím přidat nebo ubrat díly.
            if self.changes.iter().any(|c| matches!(c, Change::Parent(_) | Change::Removed(_) | Change::Prop(_, Prop::MaxSpeed | Prop::Torque | Prop::TurnSpeed))) {
                d.refresh(&self.dm);
            }
            let gravity = self.phys.gravity_at(&self.dm, d.cf.p);
            let steps = (dt / (1.0 / 90.0)).ceil().clamp(1.0, 12.0);
            for _ in 0..steps as u32 {
                d.step(&self.dm, &self.phys, input.throttle, input.steer, gravity, dt.min(0.12) / steps);
            }
            for (id, c) in d.poses() {
                if matches!(self.dm.set_quiet(id, Prop::CFrame, Value::CF(c)), Ok(true)) {
                    self.phys.place_part(id, &c);
                    self.moved.push(id);
                }
            }
        }
        let at = self.dm.get(seat).map(drive::sitting).unwrap_or_default();
        if let Some(c) = &mut self.ctl {
            let l = at.look();
            let keep = c.feet;
            c.feet = at.p - Vec3::Y * crate::physics::ROOT_HEIGHT;
            c.vel = self.drive.as_ref().map_or_else(|| (c.feet - keep) / dt.max(1e-3), |d| d.velocity()).clamp_length_max(200.0);
            c.yaw = (-l.x).atan2(-l.z);
            c.state = CharState::Sit;
            c.step_offset = 0.0;
        }
        if jump {
            self.send(&C2S::Stand);
        }
        true
    }

    /// Zpracuje síť a posune svět o snímek. `changes` a `moved` platí do dalšího volání.
    pub fn update(&mut self, dt: f32, input: Input) -> StepEvents {
        self.moved.clear();
        self.receive();
        self.interpolate(dt);
        self.changes = std::mem::take(&mut self.dm.changes);
        let fix = self.clock_off * (dt as f64 * 1.5).min(1.0);
        self.clock_off -= fix;
        weather::turn_clock(&mut self.dm, dt as f64, fix);
        self.phys.time = self.clock;
        self.phys.ease_sea(&self.dm, dt);
        self.phys.sync(&self.dm, &self.changes);
        self.phys.refresh_queries();

        let mut ev = StepEvents::default();
        let me = self.me.unwrap_or(0);
        let seated = self.ride(me, dt, input);
        let hum = self.humanoid(me).map(|h| (h.num(Prop::Health), h.num(Prop::WalkSpeed), h.num(Prop::JumpPower)));
        let gravity = self.ctl.as_ref().map_or(196.2, |c| self.phys.gravity_at(&self.dm, c.root().p));
        if let (Some(c), Some((hp, speed, jump))) = (&mut self.ctl, hum) {
            (c.walk_speed, c.jump_power, c.gravity) = (speed, jump, gravity);
            if hp <= 0.0 {
                c.state = CharState::Dead;
            }
            let steps = (dt / (1.0 / 90.0)).ceil().clamp(1.0, 12.0);
            let h = dt.min(0.12) / steps;
            for _ in 0..if seated { 0 } else { steps as u32 } {
                let e = c.step(&self.dm, &self.phys, input, h);
                ev.jumped |= e.jumped;
                ev.sprung |= e.sprung;
                ev.landed = ev.landed.or(e.landed);
                ev.splash = ev.splash.or(e.splash);
            }
            let root = c.root();
            if let Some(r) = self.character(me).and_then(|m| self.dm.character_root(m)) {
                let _ = self.dm.set_quiet(r, Prop::CFrame, Value::CF(root));
            }
        }
        self.send_acc += dt;
        if self.send_acc >= 1.0 / 30.0 {
            self.send_acc = (self.send_acc - 1.0 / 30.0).min(1.0 / 30.0);
            if let Some(d) = &self.drive {
                self.send(&C2S::Drive { seq: self.tp_seq, seat: d.seat, cf: d.cf });
            } else if let Some(c) = self.ctl.as_ref().filter(|c| !seated && c.state != CharState::Dead) {
                let r = c.root();
                self.send(&C2S::State { seq: self.tp_seq, pos: r.p, yaw: c.yaw, vel: c.vel, state: c.state });
            }
        }
        self.ping_acc += dt;
        if self.ping_acc > 2.0 {
            self.ping_acc = 0.0;
            let n = self.ping_sent.map(|p| p.0 + 1).unwrap_or(1);
            self.ping_sent = Some((n, std::time::Instant::now()));
            self.send(&C2S::Ping(n));
        }
        ev
    }
}
