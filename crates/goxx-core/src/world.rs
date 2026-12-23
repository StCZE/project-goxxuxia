//! Stav běžící hry na serveru: hráči, postavy, zdraví, nástroje, replikace.

use crate::avatar::Avatar;
use crate::controller::CharState;
use crate::dm::{Change, Class, Dm, Id, Prop, Value};
use crate::drive;
use crate::math::{CF, Rng};
use crate::net::{CharMsg, InstMsg, S2C, pack_quat};
use crate::physics::{Physics, ROOT_HEIGHT};
use crate::sound::{RANGE, Tone};
use crate::terrain::Terrain;
use crate::weather;
use glam::Vec3;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Nil,
    Inst(Id),
    Num(f64),
    Str(String),
    V3(Vec3),
    Bool(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

pub struct PlayerRt {
    pub avatar: Avatar,
    pub tp_seq: u32,
    pub state: CharState,
    pub vel: Vec3,
    pub yaw: f32,
    pub touching: HashSet<Id>,
    pub dead: bool,
    pub last_use: f64,
    pub last_state: f64,
    /// Sedačka, na které hráč sedí, a kdy naposledy vstal.
    pub seat: Option<Id>,
    pub stood: f64,
    /// Odkdy a dokdy hraje emote, který si hráč pustil.
    pub emote: Option<(f64, f64)>,
}

pub struct Tween {
    pub id: Id,
    pub from: CF,
    pub to: CF,
    pub start: f64,
    pub dur: f64,
}

pub struct World {
    pub dm: Dm,
    pub phys: Physics,
    pub time: f64,
    pub events: VecDeque<(Id, &'static str, Vec<Arg>)>,
    /// Zprávy klientům; None = všem.
    pub out: Vec<(Option<Id>, S2C)>,
    pub log: Vec<(Level, String)>,
    pub players: BTreeMap<Id, PlayerRt>,
    pub respawns: Vec<(f64, Id)>,
    pub debris: Vec<(f64, Id)>,
    pub tweens: Vec<Tween>,
    pub new_scripts: Vec<Id>,
    pub removed: Vec<Id>,
    /// Události, na které je napojený nějaký skript.
    pub wanted: HashSet<(Id, &'static str)>,
    /// Uložená data hráčů: jméno → klíč → hodnota.
    pub data: HashMap<String, serde_json::Map<String, serde_json::Value>>,
    pub rng: Rng,
    pub filter: crate::filter::Filter,
    pub kicks: Vec<(Id, String)>,
    /// Čekající žádosti o přátelství (kdo, koho).
    pub friend_asks: HashSet<(Id, Id)>,
    known: HashSet<Id>,
    /// Terén, jaký už klienti mají, a jaký byl na začátku hry.
    sent: Terrain,
    pub first_land: Terrain,
    /// Díly, kterými pohnul skript; pošlou se s časem kvůli interpolaci.
    pub script_moved: Vec<Id>,
    /// Hodiny ve hře při minulém kroku, kdy se naposledy poslaly a kdy se samo změní počasí.
    last_clock: f64,
    clock_sent: f64,
    weather_at: Option<f64>,
}

const RESPAWN_DELAY: f64 = 3.0;

impl World {
    pub fn new(mut dm: Dm) -> Self {
        let mut w = World {
            new_scripts: dm.iter().filter(|i| i.class == Class::Script).map(|i| i.id).collect(),
            phys: Physics::new(false),
            time: 0.0,
            events: VecDeque::new(),
            out: vec![],
            log: vec![],
            players: BTreeMap::new(),
            respawns: vec![],
            debris: vec![],
            tweens: vec![],
            removed: vec![],
            wanted: HashSet::new(),
            data: HashMap::new(),
            rng: Rng::from_time(),
            filter: Default::default(),
            kicks: vec![],
            friend_asks: HashSet::new(),
            known: HashSet::new(),
            script_moved: vec![],
            last_clock: clock_of(&dm),
            clock_sent: 0.0,
            weather_at: None,
            sent: dm.terrain.clone(),
            first_land: dm.terrain.clone(),
            dm: {
                dm.changes.clear();
                dm
            },
        };
        w.new_scripts.sort();
        let ws = w.dm.workspace();
        w.phys.sync(&w.dm, &[Change::Parent(ws)]);
        // Skripty smí střílet paprsky hned při startu, ještě před prvním krokem fyziky.
        w.phys.refresh_queries();
        w.known = w.dm.subtree(w.dm.root).into_iter().filter(|i| w.replicated(*i)).collect();
        w
    }

    pub fn emit(&mut self, id: Id, ev: &'static str, args: Vec<Arg>) {
        if self.wanted.contains(&(id, ev)) && self.events.len() < 20_000 {
            self.events.push_back((id, ev, args));
        }
    }
    pub fn info(&mut self, l: Level, s: impl Into<String>) {
        if self.log.len() < 2000 {
            self.log.push((l, s.into()));
        }
    }

    /// Hodiny, východ a západ slunce a střídání počasí.
    fn run_sky(&mut self, dt: f64) {
        let id = self.dm.service(Class::Lighting);
        weather::turn_clock(&mut self.dm, dt, 0.0);
        let now = clock_of(&self.dm);
        let old = std::mem::replace(&mut self.last_clock, now);
        for (mark, ev) in [(6.0, "Sunrise"), (18.0, "Sunset")] {
            if weather::passed(old, now, mark) {
                self.emit(id, ev, vec![]);
            }
        }
        let Some(l) = self.dm.get(id) else { return };
        let (day, every, kind) = (l.num(Prop::DayLength), l.num(Prop::WeatherMinutes) as f64, l.enumv(Prop::Weather));
        if day > 0.0 && self.time - self.clock_sent > 5.0 {
            self.clock_sent = self.time;
            self.dm.changes.push(Change::Prop(id, Prop::ClockTime));
        }
        if every <= 0.0 {
            self.weather_at = None;
            return;
        }
        let wait = every.max(0.1) * 60.0 * self.rng.range(0.7, 1.3) as f64;
        // Když autor čekání zkrátí, neplatí už to staré.
        let due = *self.weather_at.get_or_insert(self.time + wait);
        if due > self.time + every.max(0.1) * 60.0 * 1.3 {
            self.weather_at = Some(self.time + wait);
        } else if self.time >= due {
            self.weather_at = Some(self.time + wait);
            let next = weather::next_weather(kind, &mut self.rng);
            let _ = self.dm.set(id, Prop::Weather, Value::Enum(next));
        }
    }

    // ── Hráči a postavy ─────────────────────────────────────────────────

    pub fn add_player(&mut self, name: &str, avatar: Avatar) -> Id {
        let players = self.dm.service(Class::Players);
        let mut unique = name.to_string();
        let mut n = 2;
        while self.dm.find_child(players, &unique).is_some() {
            unique = format!("{name}{n}");
            n += 1;
        }
        let id = self.dm.create(Class::Player);
        self.dm.set_name(id, &unique);
        self.dm.put(id, Prop::UserId, Value::Num(id as f64));
        self.dm.put(id, Prop::Avatar, Value::Str(avatar.encode()));
        self.dm.create_in(Class::Folder, "Backpack", id);
        self.dm.set_parent(id, Some(players));
        self.players.insert(
            id,
            PlayerRt {
                avatar,
                tp_seq: 0,
                state: CharState::Fall,
                vel: Vec3::ZERO,
                yaw: 0.0,
                touching: HashSet::new(),
                dead: true,
                last_use: 0.0,
                last_state: 0.0,
                seat: None,
                emote: None,
                stood: 0.0,
            },
        );
        self.emit(players, "PlayerAdded", vec![Arg::Inst(id)]);
        self.respawns.push((self.time + 0.05, id));
        id
    }

    pub fn remove_player(&mut self, id: Id) {
        self.vacate(id);
        if self.players.remove(&id).is_none() {
            return;
        }
        self.respawns.retain(|r| r.1 != id);
        self.friend_asks.retain(|a| a.0 != id && a.1 != id);
        if let Some(c) = self.character(id) {
            self.dm.destroy(c);
        }
        self.dm.destroy(id);
    }

    pub fn character(&self, player: Id) -> Option<Id> {
        self.dm.get(player)?.refv(Prop::Character).filter(|c| self.dm.exists(*c))
    }
    pub fn char_root(&self, player: Id) -> Option<Id> {
        self.dm.character_root(self.character(player)?)
    }
    pub fn humanoid(&self, player: Id) -> Option<Id> {
        self.dm.child_of_class(self.character(player)?, Class::Humanoid)
    }
    pub fn player_of_character(&self, model: Id) -> Option<Id> {
        self.players.keys().copied().find(|p| self.character(*p) == Some(model))
    }

    fn spawn_point(&mut self, player: Id) -> CF {
        let up = |i: &crate::dm::Inst| {
            let c = i.cf();
            let l = c.look();
            CF::yaw(c.p + Vec3::Y * (i.size().y * 0.5 + ROOT_HEIGHT + 0.1), (-l.x).atan2(-l.z))
        };
        if let Some(i) = self.dm.get(player).and_then(|p| p.refv(Prop::RespawnLocation)).and_then(|r| self.dm.get(r)) {
            return up(i);
        }
        let mut spawns: Vec<Id> = self
            .dm
            .iter()
            .filter(|i| i.class == Class::SpawnLocation && i.bool(Prop::Enabled))
            .map(|i| i.id)
            .filter(|i| self.dm.is_descendant(*i, self.dm.workspace()))
            .collect();
        spawns.sort();
        if spawns.is_empty() {
            return CF::xyz(0.0, 20.0, 0.0);
        }
        let i = (self.rng.next_f32() * spawns.len() as f32) as usize % spawns.len();
        let mut c = up(self.dm.get(spawns[i]).unwrap());
        let half = self.dm.get(spawns[i]).unwrap().size() * 0.25;
        c.p += Vec3::new(self.rng.range(-half.x, half.x), 0.0, self.rng.range(-half.z, half.z));
        c
    }

    pub fn load_character(&mut self, player: Id) {
        if !self.players.contains_key(&player) {
            return;
        }
        self.respawns.retain(|r| r.1 != player);
        self.vacate(player);
        if let Some(old) = self.character(player) {
            self.dm.destroy(old);
        }
        let at = self.spawn_point(player);
        let name = self.dm.name(player).to_string();
        let model = self.dm.create(Class::Model);
        self.dm.set_name(model, &name);
        let hum = self.dm.create_in(Class::Humanoid, "Humanoid", model);
        let root = self.dm.create_in(Class::Part, "HumanoidRootPart", model);
        self.dm.put(root, Prop::Size, Value::V3(Vec3::new(2.0, 5.0, 1.0)));
        self.dm.put(root, Prop::Transparency, Value::Num(1.0));
        self.dm.put(root, Prop::CFrame, Value::CF(at));
        let ws = self.dm.workspace();
        self.dm.set_parent(model, Some(ws));
        self.dm.put(player, Prop::Character, Value::Ref(Some(model)));
        let p = self.players.get_mut(&player).unwrap();
        p.dead = false;
        p.state = CharState::Fall;
        p.touching.clear();
        self.wanted.insert((hum, "Died"));
        // Nová výbava z StarterPacku.
        if let Some(bp) = self.dm.find_child(player, "Backpack") {
            for t in self.dm.children(bp).to_vec() {
                self.dm.destroy(t);
            }
            for t in self.dm.children(self.dm.service(Class::StarterPack)).to_vec() {
                if let Some(c) = self.dm.clone_tree(t) {
                    self.dm.set_parent(c, Some(bp));
                }
            }
        }
        self.emit(player, "CharacterAdded", vec![Arg::Inst(model)]);
    }

    fn die(&mut self, player: Id) {
        let Some(p) = self.players.get_mut(&player) else { return };
        if std::mem::replace(&mut p.dead, true) {
            return;
        }
        p.state = CharState::Dead;
        let (av, vel) = (p.avatar.clone(), p.vel);
        self.vacate(player);
        self.equip(player, None);
        if let Some(h) = self.humanoid(player) {
            self.emit(h, "Died", vec![]);
        }
        self.respawns.push((self.time + RESPAWN_DELAY, player));
        let Some(root) = self.char_root(player).and_then(|r| self.dm.get(r)).map(|r| r.cf()) else { return };
        self.out.push((None, S2C::Sound { tone: Tone::Built(sound_id("death")), pos: Some(root.p), volume: 0.8, pitch: 1.0, range: RANGE, of: None }));
        // Postava se rozpadne na kostky.
        let limbs = [
            (Vec3::new(0.0, 1.95, 0.0), Vec3::new(1.2, 1.2, 1.2), av.head),
            (Vec3::new(0.0, 0.4, 0.0), Vec3::new(2.0, 1.9, 1.0), av.torso),
            (Vec3::new(-1.5, 0.4, 0.0), Vec3::new(0.95, 1.9, 0.95), av.arms),
            (Vec3::new(1.5, 0.4, 0.0), Vec3::new(0.95, 1.9, 0.95), av.arms),
            (Vec3::new(-0.5, -1.6, 0.0), Vec3::new(0.95, 1.9, 0.95), av.legs),
            (Vec3::new(0.5, -1.6, 0.0), Vec3::new(0.95, 1.9, 0.95), av.legs),
        ];
        let ws = self.dm.workspace();
        for (o, s, c) in limbs {
            let d = self.dm.create(Class::Part);
            self.dm.set_name(d, "Debris");
            self.dm.put(d, Prop::Size, Value::V3(s));
            self.dm.put(d, Prop::Color, Value::Color(c));
            self.dm.put(d, Prop::CFrame, Value::CF(root * CF::at(o)));
            let kick = root.r * o * 6.0 + Vec3::new(self.rng.range(-6.0, 6.0), 14.0, self.rng.range(-6.0, 6.0));
            self.dm.put(d, Prop::Velocity, Value::V3(vel.clamp_length_max(40.0) * 0.5 + kick));
            self.dm.set_parent(d, Some(ws));
            self.debris.push((self.time + RESPAWN_DELAY + 1.0, d));
        }
    }

    pub fn damage(&mut self, humanoid: Id, n: f64) {
        if let Some(h) = self.dm.get(humanoid) {
            let hp = (h.num(Prop::Health) as f64 - n).clamp(0.0, h.num(Prop::MaxHealth) as f64);
            let _ = self.dm.set(humanoid, Prop::Health, Value::Num(hp));
        }
    }

    pub fn equip(&mut self, player: Id, tool: Option<Id>) {
        let (Some(ch), Some(bp)) = (self.character(player), self.dm.find_child(player, "Backpack")) else { return };
        let held: Vec<Id> = self.dm.children(ch).iter().copied().filter(|c| self.dm.class(*c) == Some(Class::Tool)).collect();
        for t in held {
            if Some(t) != tool {
                self.dm.set_parent(t, Some(bp));
                self.emit(t, "Unequipped", vec![]);
            }
        }
        let dead = self.players.get(&player).is_none_or(|p| p.dead);
        if let Some(t) = tool {
            if !dead && self.dm.parent(t) == Some(bp) && self.dm.class(t) == Some(Class::Tool) {
                self.dm.set_parent(t, Some(ch));
                self.emit(t, "Equipped", vec![Arg::Inst(player)]);
            }
        }
    }

    pub fn activate(&mut self, player: Id, target: Vec3) {
        let Some(ch) = self.character(player) else { return };
        let Some(t) = self.dm.child_of_class(ch, Class::Tool) else { return };
        let ti = self.dm.get(t).unwrap();
        let (cool, on) = (ti.num(Prop::Cooldown) as f64, ti.bool(Prop::Enabled));
        let time = self.time;
        let Some(p) = self.players.get_mut(&player) else { return };
        if p.dead || !on || time - p.last_use < cool * 0.9 || !target.is_finite() {
            return;
        }
        p.last_use = time;
        self.out.push((None, S2C::ToolUsed(player)));
        self.emit(t, "Activated", vec![Arg::V3(target)]);
    }

    pub fn click(&mut self, player: Id, part: Id) {
        let mut cur = Some(part);
        while let Some(c) = cur {
            if let Some(d) = self.dm.child_of_class(c, Class::ClickDetector) {
                let max = self.dm.get(d).unwrap().num(Prop::MaxDistance);
                let from = self.char_root(player).and_then(|r| self.dm.get(r)).map(|r| r.cf().p);
                let to = self.dm.get(part).map(|i| (i.cf().p, i.size().length() * 0.5));
                if let (Some(a), Some((b, r))) = (from, to) {
                    if a.distance(b) <= max + r + 2.0 {
                        self.emit(d, "MouseClick", vec![Arg::Inst(player)]);
                    }
                }
                return;
            }
            cur = self.dm.parent(c);
        }
    }

    /// Poloha postavy od klienta. Klient svou postavu řídí sám, server hlídá jen rozumnou rychlost.
    pub fn char_state(&mut self, player: Id, seq: u32, pos: Vec3, yaw: f32, vel: Vec3, state: CharState) {
        let Some(root) = self.char_root(player) else { return };
        let speed = self.humanoid(player).and_then(|h| self.dm.get(h)).map(|h| h.num(Prop::WalkSpeed)).unwrap_or(16.0);
        let old = self.dm.get(root).unwrap().cf();
        let time = self.time;
        let Some(p) = self.players.get_mut(&player) else { return };
        if p.dead || p.seat.is_some() || seq != p.tp_seq || !pos.is_finite() || !vel.is_finite() || !yaw.is_finite() {
            return;
        }
        let dt = (time - p.last_state).clamp(0.0, 1.0) as f32;
        let d = pos - old.p;
        let limit = (speed * 1.6 + 110.0) * dt + 10.0;
        if Vec3::new(d.x, 0.0, d.z).length() > limit || d.y > 200.0 * dt + 12.0 {
            self.dm.changes.push(Change::Prop(root, Prop::CFrame));
            p.last_state = time;
            return;
        }
        p.last_state = time;
        p.vel = vel.clamp_length_max(400.0);
        p.yaw = yaw;
        p.state = if state == CharState::Dead { CharState::Idle } else { state };
        let c = CF::yaw(pos, yaw);
        let _ = self.dm.set_quiet(root, Prop::CFrame, Value::CF(c));
        self.phys.place_part(root, &c);
        // Zpráva, že hráč už stojí, může dorazit chvilku po emotu.
        if state != CharState::Idle && self.players.get(&player).and_then(|p| p.emote).is_some_and(|e| self.time - e.0 > 0.3) {
            self.stop_emote(player);
        }
    }

    /// Pustí hráči emote. Neznámý se nepustí, vsedě taky ne a chůze ho hned ukončí.
    pub fn emote(&mut self, player: Id, cmd: &str) {
        let time = self.time;
        let (Some(e), Some(h)) = (crate::emote::find(cmd), self.humanoid(player)) else { return };
        let Some(p) = self.players.get_mut(&player).filter(|p| !p.dead && p.seat.is_none()) else { return };
        p.emote = Some((time, if e.len > 0.0 { time + e.len as f64 } else { f64::INFINITY }));
        let _ = self.dm.set(h, Prop::Emote, Value::Str(e.cmd.into()));
        self.emit(player, "Emoted", vec![Arg::Str(e.cmd.into())]);
    }

    fn stop_emote(&mut self, player: Id) {
        if self.players.get_mut(&player).and_then(|p| p.emote.take()).is_some() {
            if let Some(h) = self.humanoid(player) {
                let _ = self.dm.set(h, Prop::Emote, Value::Str(String::new()));
            }
        }
    }

    // ── Sedačky a auta ──────────────────────────────────────────────────

    /// Posadí hráče. Vrací false, když je obsazeno nebo to nejde.
    pub fn sit(&mut self, player: Id, seat: Id) -> bool {
        let Some(i) = self.dm.get(seat).filter(|i| i.class.is_seat() && i.bool(Prop::Enabled)) else { return false };
        if i.refv(Prop::Occupant).is_some_and(|o| self.dm.exists(o)) || !self.dm.is_descendant(seat, self.dm.workspace()) {
            return false;
        }
        let wheel = i.class == Class::VehicleSeat;
        if self.char_root(player).is_none() || self.players.get(&player).is_none_or(|p| p.dead) {
            return false;
        }
        self.vacate(player);
        if wheel {
            self.equip(player, None);
            // Autem hýbe řidič, ne fyzika.
            for p in drive::car_parts(&self.dm, seat) {
                let _ = self.dm.set(p, Prop::Anchored, Value::Bool(true));
            }
        }
        let time = self.time;
        let p = self.players.get_mut(&player).unwrap();
        (p.seat, p.state, p.vel, p.last_state) = (Some(seat), CharState::Sit, Vec3::ZERO, time);
        self.dm.put(seat, Prop::Occupant, Value::Ref(Some(player)));
        self.emit(seat, "Occupied", vec![Arg::Inst(player)]);
        true
    }

    /// Uvolní sedačku, postavu nechá, kde je.
    fn vacate(&mut self, player: Id) -> Option<Id> {
        let time = self.time;
        let p = self.players.get_mut(&player)?;
        let seat = p.seat.take()?;
        (p.stood, p.state) = (time, CharState::Fall);
        if self.dm.exists(seat) {
            self.dm.put(seat, Prop::Occupant, Value::Ref(None));
            self.emit(seat, "Vacated", vec![Arg::Inst(player)]);
        }
        Some(seat)
    }

    /// Hráč vstane a postaví se vedle sedačky (u auta vedle dveří).
    pub fn stand(&mut self, player: Id) {
        let Some(seat) = self.vacate(player) else { return };
        let (Some(root), Some(c)) = (self.char_root(player), self.dm.get(seat).map(|i| i.cf())) else { return };
        let (lo, hi) = drive::extent(&self.dm, seat);
        let l = c.look();
        let yaw = CF::yaw(c.p, (-l.x).atan2(-l.z));
        let own = drive::car_parts(&self.dm, seat);
        let chair = own.len() == 1;
        let (left, right) = (Vec3::new(lo.x - 1.8, 0.0, 0.0), Vec3::new(hi.x + 1.8, 0.0, 0.0));
        let (front, back) = (Vec3::new(0.0, 0.0, lo.z - 1.8), Vec3::new(0.0, 0.0, hi.z + 1.8));
        // Z auta se vystupuje dveřmi, ze židle dopředu.
        let spots = if chair { [front, left, right, back] } else { [left, right, back, front] };
        self.phys.refresh_queries();
        let free = spots.iter().find_map(|s| {
            let from = yaw.point(*s) + Vec3::Y * 3.0;
            // Mezi sedačkou a místem nesmí být zeď.
            let head = c.p + Vec3::Y * 3.0;
            let own = |id: Id| own.contains(&id) || self.phys.is_character(id);
            if self.phys.raycast(head, from - head, head.distance(from), true, &own).is_some() {
                return None;
            }
            let h = self.phys.raycast(from, Vec3::NEG_Y, if chair { 8.0 } else { 14.0 }, true, &|_| false).filter(|h| h.dist > 0.01)?;
            let at = h.point + Vec3::Y * (ROOT_HEIGHT + 0.12);
            self.phys.capsule_free(at).then_some(at)
        });
        let at = free.unwrap_or(c.p + Vec3::Y * (hi.y + ROOT_HEIGHT + 0.5));
        self.dm.put(root, Prop::CFrame, Value::CF(CF::yaw(at, (-l.x).atan2(-l.z))));
    }

    /// Poloha auta od klienta řidiče.
    pub fn drive(&mut self, player: Id, seq: u32, seat: Id, cf: CF) {
        let Some(p) = self.players.get(&player) else { return };
        if p.seat != Some(seat) || seq != p.tp_seq || !cf.is_finite() || self.dm.class(seat) != Some(Class::VehicleSeat) {
            return;
        }
        let i = self.dm.get(seat).unwrap();
        let (old, max) = (i.cf(), i.num(Prop::MaxSpeed).clamp(0.0, 200.0));
        let dt = (self.time - p.last_state).clamp(0.0, 1.0) as f32;
        let d = cf.p - old.p;
        self.players.get_mut(&player).unwrap().last_state = self.time;
        if Vec3::new(d.x, 0.0, d.z).length() > (max * 1.5 + 20.0) * dt + 5.0 || d.y > (max + 40.0) * dt + 4.0 {
            self.dm.changes.push(Change::Prop(seat, Prop::CFrame));
            return;
        }
        self.players.get_mut(&player).unwrap().vel = (d / dt.max(1.0 / 60.0)).clamp_length_max(200.0);
        let m = CF::new(cf.p, cf.r.normalize()) * old.inverse();
        for id in drive::car_parts(&self.dm, seat) {
            let Some(c) = self.dm.get(id).map(|i| m * i.cf()) else { continue };
            let _ = self.dm.set_quiet(id, Prop::CFrame, Value::CF(c));
            self.phys.place_part(id, &c);
            self.script_moved.push(id);
        }
    }

    // ── Krok světa ──────────────────────────────────────────────────────

    /// Zpracuje nahromaděné změny stromu. Vrací zprávy pro klienty.
    pub fn apply_changes(&mut self) {
        let changes = std::mem::take(&mut self.dm.changes);
        if changes.is_empty() {
            return;
        }
        self.phys.sync(&self.dm, &changes);
        for c in &changes {
            match *c {
                Change::Prop(id, p) => {
                    if self.wanted.contains(&(id, "Changed")) {
                        self.emit(id, "Changed", vec![Arg::Str(p.name().into())]);
                    }
                    if p == Prop::Weather {
                        let name = self.dm.get(id).map_or("", |i| i.enum_name(p));
                        self.emit(id, "WeatherChanged", vec![Arg::Str(name.into())]);
                    }
                    if p == Prop::Health {
                        let Some(i) = self.dm.get(id) else { continue };
                        let hp = i.num(Prop::Health);
                        self.emit(id, "HealthChanged", vec![Arg::Num(hp as f64)]);
                        if hp <= 0.0 {
                            if let Some(pl) = self.dm.parent(id).and_then(|m| self.player_of_character(m)) {
                                self.die(pl);
                            } else {
                                self.emit(id, "Died", vec![]);
                            }
                        }
                    }
                    // Postavu nebo řízené auto přesunul skript: řidič o tom musí vědět.
                    if p == Prop::CFrame {
                        let own = self.phys.is_character(id);
                        let pl = if own {
                            self.dm.parent(id).and_then(|m| self.player_of_character(m))
                        } else {
                            let s = self.dm.get(id).filter(|i| i.class == Class::VehicleSeat);
                            s.and_then(|i| i.refv(Prop::Occupant)).filter(|p| self.players.contains_key(p))
                        };
                        if let (Some(pl), true) = (pl, own) {
                            self.vacate(pl);
                        }
                        if let (Some(pl), Some(cf)) = (pl, self.dm.get(id).map(|i| i.cf())) {
                            let time = self.time;
                            let rt = self.players.get_mut(&pl).unwrap();
                            rt.tp_seq += 1;
                            rt.last_state = time;
                            self.out.push((Some(pl), S2C::Teleport { seq: rt.tp_seq, cf, car: (!own).then_some(id) }));
                        }
                    }
                }
                Change::Parent(id) => {
                    for d in self.dm.subtree(id) {
                        if self.dm.class(d) == Some(Class::Script) {
                            self.new_scripts.push(d);
                        }
                    }
                    if let Some(p) = self.dm.parent(id) {
                        self.emit(p, "ChildAdded", vec![Arg::Inst(id)]);
                    }
                }
                Change::Removed(id) => self.removed.push(id),
                Change::Name(_) | Change::Terrain => {}
            }
        }
        self.replicate(&changes);
    }

    /// Posune svět o jeden krok (fyzika, dotyky, respawny, úklid).
    pub fn tick(&mut self, dt: f32) {
        self.time += dt as f64;
        let time = self.time;
        self.run_sky(dt as f64);
        for i in (0..self.tweens.len()).rev() {
            let t = &self.tweens[i];
            let k = ((time - t.start) / t.dur).clamp(0.0, 1.0) as f32;
            let s = k * k * (3.0 - 2.0 * k);
            let (id, c) = (t.id, t.from.lerp(&t.to, s));
            let alive = self.dm.set(id, Prop::CFrame, Value::CF(c)).is_ok();
            if k >= 1.0 || !alive {
                self.tweens.swap_remove(i);
            }
        }
        let due: Vec<Id> = self.debris.iter().filter(|d| d.0 <= time).map(|d| d.1).collect();
        self.debris.retain(|d| d.0 > time);
        for d in due {
            self.dm.destroy(d);
        }
        let due: Vec<Id> = self.respawns.iter().filter(|d| d.0 <= time).map(|d| d.1).collect();
        self.respawns.retain(|d| d.0 > time);
        for p in due {
            self.load_character(p);
        }
        self.apply_changes();
        self.phys.time = time as f32;
        self.phys.step(&mut self.dm, dt);
        for (pos, speed) in std::mem::take(&mut self.phys.splashes) {
            self.out.push((None, S2C::Splash { pos, speed }));
        }
        for (a, b, on) in std::mem::take(&mut self.phys.touches) {
            // Dotyky postav řeší kapslový test níže.
            if self.phys.is_character(a) || self.phys.is_character(b) {
                continue;
            }
            let ev = if on { "Touched" } else { "TouchEnded" };
            self.emit(a, ev, vec![Arg::Inst(b)]);
            self.emit(b, ev, vec![Arg::Inst(a)]);
        }
        let fall = self.dm.get(self.dm.workspace()).map(|w| w.num(Prop::FallHeight)).unwrap_or(-120.0);
        for id in self.phys.moved.clone() {
            if self.dm.get(id).is_some_and(|i| i.cf().p.y < fall) {
                self.dm.destroy(id);
            }
        }
        for pl in self.players.keys().copied().collect::<Vec<_>>() {
            let Some(root) = self.char_root(pl) else { continue };
            if self.players[&pl].dead {
                continue;
            }
            if self.players[&pl].emote.is_some_and(|e| time > e.1) || self.players[&pl].seat.is_some() {
                self.stop_emote(pl);
            }
            // Sedící postava jede se sedačkou.
            if let Some(s) = self.players[&pl].seat {
                match self.dm.get(s).filter(|i| self.dm.is_descendant(i.id, self.dm.workspace())).map(drive::sitting) {
                    Some(c) => {
                        let _ = self.dm.set_quiet(root, Prop::CFrame, Value::CF(c));
                        self.phys.place_part(root, &c);
                        let l = c.look();
                        self.players.get_mut(&pl).unwrap().yaw = (-l.x).atan2(-l.z);
                    }
                    None => {
                        self.vacate(pl);
                    }
                }
            }
            let at = self.dm.get(root).unwrap().cf().p;
            let now: HashSet<Id> = self.phys.touching_character(at, root).into_iter().collect();
            let old = std::mem::replace(&mut self.players.get_mut(&pl).unwrap().touching, now.clone());
            for id in now.difference(&old) {
                self.emit(*id, "Touched", vec![Arg::Inst(root)]);
                self.emit(root, "Touched", vec![Arg::Inst(*id)]);
                let rt = &self.players[&pl];
                if rt.seat.is_none() && time - rt.stood > 1.5 && self.dm.class(*id).is_some_and(|c| c.is_seat()) {
                    self.sit(pl, *id);
                }
            }
            for id in old.difference(&now) {
                self.emit(*id, "TouchEnded", vec![Arg::Inst(root)]);
            }
            if let Some(h) = self.humanoid(pl) {
                let hi = self.dm.get(h).unwrap();
                let (hp, max) = (hi.num(Prop::Health), hi.num(Prop::MaxHealth));
                if at.y < fall {
                    let _ = self.dm.set(h, Prop::Health, Value::Num(0.0));
                } else if hp > 0.0 && hp < max {
                    // Pomalé léčení, jednou za sekundu kvůli síti.
                    if (time as u64) != ((time - dt as f64) as u64) {
                        let _ = self.dm.set(h, Prop::Health, Value::Num((hp + 1.0).min(max) as f64));
                    }
                }
            }
        }
    }

    // ── Replikace ───────────────────────────────────────────────────────

    fn replicated(&self, id: Id) -> bool {
        let mut cur = Some(id);
        while let Some(c) = cur {
            match self.dm.class(c) {
                Some(Class::Script) | None => return false,
                Some(
                    Class::Workspace | Class::Players | Class::Lighting | Class::ReplicatedStorage | Class::Teams | Class::Terrain | Class::DataModel,
                ) => return true,
                Some(k) if k.is_service() => return false,
                _ => cur = self.dm.parent(c),
            }
        }
        false
    }

    fn inst_msg(&self, id: Id) -> InstMsg {
        let i = self.dm.get(id).unwrap();
        InstMsg {
            id,
            class: i.class,
            name: i.name.clone(),
            parent: i.parent,
            props: i.props.iter().zip(i.class.defaults()).filter(|((_, v), (_, d))| v != d).map(|(p, _)| p.clone()).collect(),
        }
    }

    pub fn full_tree(&self) -> S2C {
        S2C::Tree(self.dm.subtree(self.dm.root).into_iter().filter(|i| self.known.contains(i)).map(|i| self.inst_msg(i)).collect())
    }

    /// Celý terén po částech, aby se vešel do limitu zprávy.
    pub fn full_terrain(&self) -> Vec<S2C> {
        let keys: Vec<_> = self.sent.keys().collect();
        keys.chunks(512).map(|k| S2C::Terrain(k.iter().map(|k| (*k, self.sent.pack(*k))).collect())).collect()
    }

    fn replicate(&mut self, changes: &[Change]) {
        if changes.contains(&Change::Terrain) {
            let keys = self.dm.terrain.diff(&self.sent).data;
            self.sent = self.dm.terrain.clone();
            for k in keys.chunks(512) {
                self.out.push((None, S2C::Terrain(k.iter().map(|k| (*k, self.sent.pack(*k))).collect())));
            }
        }
        let mut gone = vec![];
        let mut added: Vec<InstMsg> = vec![];
        let mut fresh: HashSet<Id> = HashSet::new();
        let mut parents = vec![];
        let mut names = vec![];
        let mut seen: HashSet<(Id, Option<Prop>)> = HashSet::new();
        let mut props = vec![];
        for c in changes {
            match *c {
                Change::Removed(id) => {
                    if self.known.remove(&id) {
                        gone.push(id);
                    }
                }
                Change::Parent(id) if self.dm.exists(id) => {
                    let now = self.replicated(id);
                    if now && !self.known.contains(&id) {
                        // Neznámý rodič přijde na řadu sám a vezme s sebou celý podstrom.
                        if !self.dm.parent(id).is_some_and(|p| self.known.contains(&p)) {
                            continue;
                        }
                        for d in self.dm.subtree(id) {
                            if self.replicated(d) && self.known.insert(d) {
                                fresh.insert(d);
                                added.push(self.inst_msg(d));
                            }
                        }
                    } else if !now && self.known.contains(&id) {
                        for d in self.dm.subtree(id) {
                            if self.known.remove(&d) {
                                gone.push(d);
                            }
                        }
                    } else if now && !fresh.contains(&id) {
                        parents.push((id, self.dm.parent(id)));
                    }
                }
                _ => {}
            }
        }
        for c in changes {
            match *c {
                Change::Prop(id, p) if self.known.contains(&id) && !fresh.contains(&id) => {
                    if p == Prop::CFrame {
                        self.script_moved.push(id);
                    } else if seen.insert((id, Some(p))) {
                        if let Some(v) = self.dm.get(id).and_then(|i| i.get(p)) {
                            props.push((id, p, v.clone()));
                        }
                    }
                }
                Change::Name(id) if self.known.contains(&id) && !fresh.contains(&id) => {
                    names.push((id, self.dm.name(id).to_string()));
                }
                _ => {}
            }
        }
        for (some, m) in [
            (!added.is_empty(), S2C::Tree(added)),
            (!parents.is_empty(), S2C::Parents(parents)),
            (!gone.is_empty(), S2C::Remove(gone)),
            (!names.is_empty(), S2C::Names(names)),
            (!props.is_empty(), S2C::Props(props)),
        ] {
            if some {
                self.out.push((None, m));
            }
        }
    }

    pub fn motion(&self, moved: &HashSet<Id>) -> S2C {
        let parts = moved
            .iter()
            .filter(|i| self.known.contains(i))
            .filter_map(|i| self.dm.get(*i))
            .map(|i| {
                let c = i.cf();
                (i.id, c.p, pack_quat(c.r))
            })
            .collect();
        let chars = self
            .players
            .iter()
            .filter_map(|(id, p)| {
                let pos = self.dm.get(self.char_root(*id)?)?.cf().p;
                Some(CharMsg { player: *id, pos, yaw: p.yaw, vel: p.vel, state: p.state })
            })
            .collect();
        S2C::Motion { time: self.time as f32, parts, chars }
    }
}

fn clock_of(dm: &Dm) -> f64 {
    match dm.get(dm.service(Class::Lighting)).and_then(|l| l.get(Prop::ClockTime)) {
        Some(Value::Num(n)) => *n,
        _ => 12.0,
    }
}

pub fn sound_id(name: &str) -> u8 {
    crate::dm::SOUNDS.iter().position(|s| *s == name).unwrap_or(0) as u8
}
