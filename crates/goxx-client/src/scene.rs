//! Převod datového modelu na vykreslitelné instance. Díly se drží v mezipaměti a mění jen podle deníku změn.

use crate::figure::{Anim, Pose, dressed};
use crate::land::{LandChunk, Pool, SeaView};
use crate::mesh::Mesh;
use crate::sky::Sky;
use crate::render::{Frame, Inst, Particle, PointLight, TextVertex, lin};
use eframe::egui;
use goxx_core::avatar::Avatar;
use goxx_core::client::GameClient;
use goxx_core::controller::CharState;
use goxx_core::math::Rng;
use goxx_core::{CF, Change, Class, Dm, Id, Prop, Vec3, vec3};
use goxx_core::terrain::{Key, Terrain, parallel};
use goxx_core::water::{Sea, phase};
use goxx_core::weather::Weather;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

struct Draw {
    mesh: Mesh,
    inst: Inst,
    shadow: bool,
    truss: bool,
}

struct Puff {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
    grow: f32,
    color: [f32; 3],
    alpha: f32,
    add: bool,
    drag: f32,
    gravity: f32,
}

pub struct Scene {
    parts: HashMap<Id, Draw>,
    lights: HashSet<Id>,
    emitters: HashMap<Id, f32>,
    pub labels: HashSet<Id>,
    signs: HashSet<Id>,
    /// Modely s Humanoidem (hráči i postavy řízené skriptem).
    pub figures: HashSet<Id>,
    anims: HashMap<Id, Anim>,
    npc: HashMap<Id, (Vec3, Vec3)>,
    /// Vzhled a pracovní oblečení, ze kterých je hotový vzhled složený.
    avatars: HashMap<Id, (String, String, Avatar)>,
    puffs: Vec<Puff>,
    flashes: Vec<(Vec3, f32, f32)>,
    rng: Rng,
    land: HashMap<Key, Arc<LandChunk>>,
    /// Terén, ze kterého je `land` spočítaný.
    land_of: Terrain,
    /// Ploché díly z vody, které se kreslí jako hladina.
    pools: HashSet<Id>,
    /// Čas vln; ve hře ho nastavuje server, jinak běží sám.
    pub time: f32,
    /// Kolikrát jsou vlny vyšší kvůli počasí; ve hře podle fyziky.
    pub rough: Option<f32>,
    pub sky: Sky,
}

/// Je díl vodní hladina (bazén, jezero, moře), a ne třeba vodopád?
fn is_pool(i: &goxx_core::Inst) -> bool {
    let s = i.size();
    let flat = s.x.min(s.z);
    i.enum_name(Prop::Material) == "Water" && !i.bool(Prop::CanCollide) && matches!(i.enumv(Prop::Shape), 0 | 2) && flat >= 8.0 && s.y <= flat * 0.5 && i.cf().up().y > 0.99
}

pub fn part_inst(i: &goxx_core::Inst) -> (Mesh, Inst) {
    let mesh = match i.enumv(Prop::Shape) {
        _ if i.class == Class::TrussPart => Mesh::Cube,
        1 => Mesh::Ball,
        2 => Mesh::Cylinder,
        3 => Mesh::Wedge,
        _ => Mesh::Cube,
    };
    let mut size = i.size();
    if mesh == Mesh::Ball {
        size = Vec3::splat(size.min_element());
    } else if mesh == Mesh::Cylinder {
        let d = size.x.min(size.z);
        size = vec3(d, size.y, d);
    }
    let mut inst = Inst::new(&i.cf(), size, i.color(Prop::Color), i.enumv(Prop::Material) as f32)
        .alpha(1.0 - i.num(Prop::Transparency).clamp(0.0, 1.0));
    inst.size[3] = i.num(Prop::Reflectance).clamp(0.0, 1.0);
    inst.extra[1] = i.bool(Prop::Studs) as u8 as f32;
    (mesh, inst)
}

/// Rozloží žebřík na svislé tyče a příčky.
fn push_truss(f: &mut Frame, d: &Inst) {
    let cf = CF::new(d.pos(), goxx_core::Quat::from_array(d.quat));
    let s = vec3(d.size[0], d.size[1], d.size[2]);
    let bar = 0.28f32.min(s.x * 0.3).min(s.z * 0.3);
    let mut put = |o: Vec3, size: Vec3| {
        let mut i = *d;
        i.place(&(cf * CF::at(o)));
        i.size[..3].copy_from_slice(&size.to_array());
        f.push(Mesh::Cube, i);
    };
    let (hx, hz) = ((s.x - bar) * 0.5, (s.z - bar) * 0.5);
    for (x, z) in [(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz)] {
        put(vec3(x, 0.0, z), vec3(bar, s.y, bar));
    }
    let n = (s.y / 1.6).round().clamp(1.0, 200.0) as i32;
    for k in 0..n {
        let y = (k as f32 + 0.5) / n as f32 * s.y - s.y * 0.5;
        put(vec3(0.0, y, -hz), vec3(s.x, bar * 0.8, bar * 0.7));
        put(vec3(0.0, y, hz), vec3(s.x, bar * 0.8, bar * 0.7));
        put(vec3(-hx, y, 0.0), vec3(bar * 0.7, bar * 0.8, s.z));
        put(vec3(hx, y, 0.0), vec3(bar * 0.7, bar * 0.8, s.z));
    }
}

/// Díly nástroje v prostoru úchopu.
pub fn tool_parts(dm: &Dm, tool: Id) -> Vec<(Mesh, CF, Inst)> {
    dm.descendants(tool)
        .into_iter()
        .filter_map(|d| dm.get(d))
        .filter(|i| i.class.is_part())
        .map(|i| {
            let (m, inst) = part_inst(i);
            (m, i.cf(), inst)
        })
        .collect()
}

impl Default for Scene {
    fn default() -> Self {
        Scene {
            parts: HashMap::new(),
            lights: HashSet::new(),
            emitters: HashMap::new(),
            labels: HashSet::new(),
            signs: HashSet::new(),
            figures: HashSet::new(),
            anims: HashMap::new(),
            npc: HashMap::new(),
            avatars: HashMap::new(),
            puffs: vec![],
            flashes: vec![],
            rng: Rng::from_time(),
            land: HashMap::new(),
            land_of: Terrain::default(),
            pools: HashSet::new(),
            time: 0.0,
            rough: None,
            sky: Sky::default(),
        }
    }
}

impl Scene {
    /// Scéna bez terénu, když stačí díly a cedule.
    pub fn only_parts(dm: &Dm) -> Self {
        let mut s = Scene::default();
        for d in dm.subtree(dm.workspace()) {
            s.refresh(dm, d);
        }
        s
    }
    pub fn of(dm: &Dm) -> Self {
        let mut s = Scene::default();
        s.sync(dm, &[Change::Parent(dm.workspace())], &[]);
        s
    }

    /// Nový svět, ale terén se nepočítá znovu, pokud se nezměnil (krok zpět ve Studiu).
    pub fn reload(&mut self, dm: &Dm) {
        let old = std::mem::take(self);
        (self.land, self.land_of, self.time, self.sky) = (old.land, old.land_of, old.time, old.sky);
        self.sync(dm, &[Change::Parent(dm.workspace())], &[]);
    }

    fn sync_land(&mut self, dm: &Dm) {
        let keys: Vec<Key> = dm.terrain.diff(&self.land_of).mesh.into_iter().collect();
        self.land_of = dm.terrain.clone();
        let land = &self.land_of;
        for (k, m) in keys.iter().zip(parallel(&keys, |k| land.mesh(k))) {
            if m.idx.is_empty() {
                self.land.remove(k);
            } else {
                self.land.insert(*k, Arc::new(LandChunk::new(m)));
            }
        }
    }

    /// Terén, moře a bazény do snímku. Zjistí i to, jestli je kamera pod vodou.
    fn draw_land(&self, dm: &Dm, eye: Vec3, f: &mut Frame) {
        f.land.extend(self.land.values().cloned());
        let Some(t) = dm.get(dm.service(Class::Terrain)) else { return };
        f.grass = t.bool(Prop::GrassBlades);
        let tint = |c: [f32; 3], clear: f32| [c[0], c[1], c[2], 0.008 + 0.07 * (1.0 - clear).powi(2)];
        if let Some(s) = Sea::of(dm, self.rough.unwrap_or_else(|| Weather::of(dm).roughness())) {
            let (c, clear) = (lin(t.color(Prop::WaterColor)), t.num(Prop::WaterTransparency).clamp(0.0, 1.0));
            f.sea = Some(SeaView { level: s.level, waves: s.size, phase: phase(self.time, s.speed), color: [c[0], c[1], c[2], clear] });
            if eye.y < s.height(eye.x, eye.z, self.time) {
                f.under = Some(tint(c, clear));
            }
        }
        for i in self.pools.iter().filter_map(|p| dm.get(*p)) {
            let (cf, h) = (i.cf(), i.size() * 0.5);
            let (round, side) = (i.enumv(Prop::Shape) == 2, cf.right());
            let h = if round { Vec3::new(h.x.min(h.z), h.y, h.x.min(h.z)) } else { h };
            let (c, clear) = (lin(i.color(Prop::Color)), (i.num(Prop::Transparency) + 0.2).clamp(0.0, 1.0));
            let top = cf.p + Vec3::Y * h.y;
            f.pools.push(Pool { at: [top.x, top.y, top.z, round as u8 as f32], side: [side.x, side.z, h.x, h.z], color: [c[0], c[1], c[2], clear] });
            let l = cf.inverse().point(eye).abs();
            if l.cmplt(h).all() && (!round || vec3(l.x, 0.0, l.z).length() < h.x) {
                f.under = Some(tint(c, clear));
            }
        }
    }

    pub fn sync(&mut self, dm: &Dm, changes: &[Change], moved: &[Id]) {
        let ws = dm.workspace();
        if changes.iter().any(|c| matches!(c, Change::Terrain) || *c == Change::Parent(ws)) {
            self.sync_land(dm);
        }
        for c in changes {
            match *c {
                Change::Parent(id) => {
                    for d in dm.subtree(id) {
                        self.refresh(dm, d);
                    }
                }
                Change::Prop(id, _) => self.refresh(dm, id),
                Change::Removed(id) => self.forget(id),
                Change::Name(_) | Change::Terrain => {}
            }
        }
        for id in moved {
            if let (Some(d), Some(i)) = (self.parts.get_mut(id), dm.get(*id)) {
                d.inst.place(&i.cf());
            }
        }
    }

    fn forget(&mut self, id: Id) {
        self.parts.remove(&id);
        self.pools.remove(&id);
        self.lights.remove(&id);
        self.emitters.remove(&id);
        self.labels.remove(&id);
        self.signs.remove(&id);
        self.figures.remove(&id);
        self.anims.remove(&id);
        self.npc.remove(&id);
        self.avatars.remove(&id);
    }

    /// Je instance ve Workspace a není součástí drženého nástroje?
    fn shown(dm: &Dm, id: Id) -> bool {
        let ws = dm.workspace();
        let mut cur = dm.parent(id);
        while let Some(c) = cur {
            if c == ws {
                return true;
            }
            if dm.class(c) == Some(Class::Tool) && dm.parent(c) != Some(ws) {
                return false;
            }
            cur = dm.parent(c);
        }
        false
    }

    fn refresh(&mut self, dm: &Dm, id: Id) {
        let Some(i) = dm.get(id) else { return };
        let on = Self::shown(dm, id);
        match i.class {
            c if c.is_part() => {
                let root = i.name == "HumanoidRootPart" && i.parent.is_some_and(|p| dm.child_of_class(p, Class::Humanoid).is_some());
                self.pools.remove(&id);
                if on && is_pool(i) && i.num(Prop::Transparency) < 0.99 {
                    self.pools.insert(id);
                    self.parts.remove(&id);
                } else if on && !root && i.num(Prop::Transparency) < 0.99 {
                    let (mesh, inst) = part_inst(i);
                    self.parts.insert(id, Draw { mesh, inst, shadow: i.bool(Prop::CastShadow), truss: c == Class::TrussPart });
                } else {
                    self.parts.remove(&id);
                }
            }
            Class::PointLight => {
                if on { self.lights.insert(id) } else { self.lights.remove(&id) };
            }
            Class::ParticleEmitter => {
                if on {
                    self.emitters.entry(id).or_insert(0.0);
                } else {
                    self.emitters.remove(&id);
                }
            }
            Class::BillboardGui => {
                if on { self.labels.insert(id) } else { self.labels.remove(&id) };
            }
            Class::SurfaceGui => {
                if on { self.signs.insert(id) } else { self.signs.remove(&id) };
            }
            Class::Humanoid => {
                if let Some(m) = i.parent.filter(|m| dm.class(*m) == Some(Class::Model)) {
                    if on { self.figures.insert(m) } else { self.figures.remove(&m) };
                }
            }
            _ => {}
        }
    }

    pub fn avatar(&mut self, key: Id, text: &str, outfit: &str) -> Avatar {
        let make = || (text.into(), outfit.into(), dressed(&Avatar::decode(text), outfit));
        let e = self.avatars.entry(key).or_insert_with(make);
        if e.0 != text || e.1 != outfit {
            *e = make();
        }
        e.2.clone()
    }

    pub fn swing(&mut self, key: Id) {
        self.anims.entry(key).or_default().swing = 0.28;
    }

    pub fn figure(&mut self, key: Id, pose: &Pose, dt: f32, f: &mut Frame) {
        let a = self.anims.entry(key).or_default();
        a.update(pose, dt);
        if pose.alpha > 0.01 {
            a.draw(pose, f);
        }
    }

    /// Vykreslí postavy hráčů i skriptem řízené postavy. `me_alpha` schová vlastní postavu v pohledu první osoby.
    pub fn draw_figures(&mut self, c: &GameClient, me_alpha: f32, dt: f32, f: &mut Frame) {
        let mut owned = HashSet::new();
        for p in c.dm.children(c.dm.service(Class::Players)).to_vec() {
            let Some(m) = c.character(p) else { continue };
            owned.insert(m);
            let (Some(v), Some(i)) = (c.view(p), c.dm.get(p)) else { continue };
            let dead = v.state == CharState::Dead || c.humanoid(p).is_none_or(|h| h.num(Prop::Health) <= 0.0);
            if dead {
                continue;
            }
            let av = self.avatar(p, i.text(Prop::Avatar), i.text(Prop::Outfit));
            let emote = c.humanoid(p).map_or("", |h| h.text(Prop::Emote));
            let tool = c.dm.child_of_class(m, Class::Tool).map(|t| tool_parts(&c.dm, t)).unwrap_or_default();
            let alpha = if Some(p) == c.me { me_alpha } else { 1.0 };
            self.figure(p, &Pose { root: v.cf, vel: v.vel, state: v.state, avatar: &av, tool: &tool, alpha, emote }, dt, f);
        }
        self.draw_npcs(&c.dm, &owned, dt, f);
    }

    pub fn draw_npcs(&mut self, dm: &Dm, skip: &HashSet<Id>, dt: f32, f: &mut Frame) {
        for m in self.figures.iter().copied().filter(|m| !skip.contains(m)).collect::<Vec<_>>() {
            let Some(cf) = dm.character_root(m).and_then(|r| dm.get(r)).map(|r| r.cf()) else { continue };
            let e = self.npc.entry(m).or_insert((cf.p, Vec3::ZERO));
            if dt > 0.0 {
                let v = (cf.p - e.0) / dt;
                e.1 = e.1.lerp(v.clamp_length_max(60.0), (10.0 * dt).min(1.0));
                e.0 = cf.p;
            }
            let vel = e.1;
            let text = dm.find_child(m, "Avatar").and_then(|a| dm.get(a)).map(|a| a.text(Prop::Value).to_string()).unwrap_or_default();
            let av = self.avatar(m, &text, "");
            let emote = dm.child_of_class(m, Class::Humanoid).and_then(|h| dm.get(h)).map_or("", |h| h.text(Prop::Emote));
            let state = if vec3(vel.x, 0.0, vel.z).length() > 1.0 { CharState::Run } else { CharState::Idle };
            self.figure(m, &Pose { root: cf, vel, state, avatar: &av, tool: &[], alpha: 1.0, emote }, dt, f);
        }
    }

    pub fn draw_world(&mut self, dm: &Dm, eye: Vec3, dt: f32, f: &mut Frame) {
        self.time += dt;
        self.sky.update(dm, eye, self.time, dt, f);
        self.draw_land(dm, eye, f);
        for d in self.parts.values() {
            if d.truss {
                push_truss(f, &d.inst);
            } else if d.shadow || d.inst.at[3] < 0.995 {
                f.push(d.mesh, d.inst);
            } else {
                f.no_shadow[d.mesh as usize].push(d.inst);
            }
        }
        for l in &self.lights {
            let Some(i) = dm.get(*l).filter(|i| i.bool(Prop::Enabled)) else { continue };
            let Some(p) = i.parent.and_then(|p| dm.get(p)).filter(|p| p.class.is_part()) else { continue };
            let b = i.num(Prop::Brightness).clamp(0.0, 20.0);
            f.lights.push(PointLight { pos: p.cf().p, range: i.num(Prop::Range).clamp(0.5, 120.0), color: lin(i.color(Prop::Color)).map(|c| c * b) });
        }
        self.flashes.retain_mut(|(p, r, t)| {
            *t -= dt;
            let k = (*t / 0.35).max(0.0);
            f.lights.push(PointLight { pos: *p + Vec3::Y, range: *r * 2.2, color: [6.0 * k, 3.4 * k, 1.4 * k] });
            *t > 0.0
        });
        self.run_emitters(dm, eye, dt);
        self.run_puffs(dt, f);
    }

    /// Nápisy na stěnách. Text se vysází písmem rozhraní a promítne na plochu dílu.
    pub fn draw_signs(&self, dm: &Dm, eye: Vec3, ctx: &egui::Context, f: &mut Frame) {
        const PX: f32 = 40.0;
        let p = egui::Painter::new(ctx.clone(), egui::LayerId::background(), egui::Rect::EVERYTHING);
        for s in &self.signs {
            let Some(i) = dm.get(*s).filter(|i| i.bool(Prop::Enabled)) else { continue };
            let Some(part) = i.parent.and_then(|p| dm.get(p)).filter(|p| p.class.is_part() && p.num(Prop::Transparency) < 0.99) else { continue };
            let (cf, h) = (part.cf(), part.size() * 0.5);
            let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
            // Vpravo a nahoru z pohledu čtenáře, rozměry a vzdálenost stěny od středu.
            let (right, up, w, tall, depth) = match i.enumv(Prop::Face) {
                1 => (x, y, h.x, h.y, h.z),
                2 => (z, y, h.z, h.y, h.x),
                3 => (-z, y, h.z, h.y, h.x),
                4 => (x, -z, h.x, h.z, h.y),
                5 => (x, z, h.x, h.z, h.y),
                _ => (-x, y, h.x, h.y, h.z),
            };
            let n = right.cross(up);
            let to = eye - cf.point(n * depth);
            let far = to.length();
            if far > i.num(Prop::MaxDistance) || (cf.r * n).dot(to) <= 0.0 {
                continue;
            }
            let text = crate::i18n::game(i.text(Prop::Text));
            if text.is_empty() {
                continue;
            }
            crate::ui::need(ctx, &text);
            let (w, tall) = (w * 1.88, tall * 1.9);
            let line = i.num(Prop::TextSize);
            let font = crate::ui::bold(PX);
            let row = p.layout_no_wrap("Á".into(), font.clone(), egui::Color32::WHITE).size().y;
            let mut job = egui::text::LayoutJob::simple(text, font, egui::Color32::WHITE, if line > 0.0 { w / line * row } else { f32::INFINITY });
            job.halign = egui::Align::Center;
            let g = p.layout_job(job);
            let r = g.rect;
            let fit = (w / r.width().max(1.0)).min(tall / r.height().max(1.0));
            let k = if line > 0.0 { fit.min(line / row) } else { fit };
            let c = lin(i.color(Prop::Color)).map(|c| c * 1.15);
            let fade = ((i.num(Prop::MaxDistance) - far) / 12.0).clamp(0.0, 1.0);
            let lift = n * (depth + 0.03 + far * 0.0005);
            for row in &g.rows {
                let m = &row.visuals.mesh;
                for v in m.indices.iter().map(|v| &m.vertices[*v as usize]) {
                    let q = row.pos + v.pos.to_vec2() - r.center().to_vec2();
                    let at = cf.point(lift + right * q.x * k - up * q.y * k);
                    f.text.push(TextVertex { pos: at.to_array(), uv: [v.uv.x, v.uv.y], color: [c[0], c[1], c[2], fade] });
                }
            }
        }
    }

    fn run_emitters(&mut self, dm: &Dm, eye: Vec3, dt: f32) {
        let rng = &mut self.rng;
        for (id, acc) in self.emitters.iter_mut() {
            let Some(i) = dm.get(*id).filter(|i| i.bool(Prop::Enabled)) else { continue };
            let Some(p) = i.parent.and_then(|p| dm.get(p)).filter(|p| p.class.is_part()) else { continue };
            let (cf, half) = (p.cf(), p.size() * 0.5);
            if cf.p.distance(eye) > 220.0 || self.puffs.len() > 5000 {
                continue;
            }
            *acc = (*acc + dt * i.num(Prop::Rate).clamp(0.0, 300.0)).min(30.0);
            while *acc >= 1.0 {
                *acc -= 1.0;
                let o = vec3(rng.range(-half.x, half.x), half.y, rng.range(-half.z, half.z));
                let j = vec3(rng.range(-1.0, 1.0), rng.range(0.0, 1.0), rng.range(-1.0, 1.0));
                let (speed, size, life) = (i.num(Prop::Speed), i.num(Prop::ParticleSize).clamp(0.05, 20.0), i.num(Prop::Lifetime).clamp(0.05, 10.0));
                let color = lin(i.color(Prop::Color));
                let base = Puff {
                    pos: cf.point(o),
                    vel: Vec3::Y * speed + j * speed * 0.35,
                    age: 0.0,
                    life: life * rng.range(0.7, 1.2),
                    size,
                    grow: 0.0,
                    color,
                    alpha: 0.8,
                    add: true,
                    drag: 0.4,
                    gravity: 0.0,
                };
                self.puffs.push(match i.enumv(Prop::Style) {
                    0 => Puff { grow: -size * 0.7, color: color.map(|c| c * 2.2), ..base },
                    1 => Puff { grow: size * 1.2, alpha: 0.35, add: false, ..base },
                    _ => Puff { size: size * 0.35, grow: -size * 0.1, color: color.map(|c| c * 2.5), vel: base.vel + j * speed * 0.6, gravity: 9.0, ..base },
                });
            }
        }
    }

    fn run_puffs(&mut self, dt: f32, f: &mut Frame) {
        // Kouř odnáší vítr.
        let wind = self.sky.mood().wind * 0.35;
        self.puffs.retain_mut(|p| {
            p.age += dt;
            if !p.add && p.gravity <= 0.0 {
                p.pos += wind * (p.age / p.life).min(1.0) * dt;
            }
            p.vel *= (-p.drag * dt).exp();
            p.vel.y -= p.gravity * dt;
            p.pos += p.vel * dt;
            let k = p.age / p.life;
            if k >= 1.0 {
                return false;
            }
            let r = (p.size * 0.5 + p.grow * k * 0.5).max(0.02);
            let a = p.alpha * (1.0 - k) * (k * 12.0).min(1.0);
            f.particles.push(Particle {
                at: [p.pos.x, p.pos.y, p.pos.z, if p.add { -r } else { r }],
                color: [p.color[0], p.color[1], p.color[2], a],
            });
            true
        });
    }

    pub fn boom(&mut self, at: Vec3, radius: f32) {
        self.flashes.push((at, radius, 0.35));
        for i in 0..70 {
            let r = &mut self.rng;
            let d = vec3(r.range(-1.0, 1.0), r.range(-0.3, 1.2), r.range(-1.0, 1.0)).normalize_or(Vec3::Y);
            let v = d * radius * r.range(0.8, 3.2);
            let smoke = i % 3 == 0;
            self.puffs.push(Puff {
                pos: at + d * radius * 0.1,
                vel: v,
                age: 0.0,
                life: if smoke { r.range(0.8, 1.6) } else { r.range(0.25, 0.7) },
                size: radius * r.range(0.15, 0.4),
                grow: if smoke { radius * 0.4 } else { -radius * 0.1 },
                color: if smoke { [0.09, 0.085, 0.08] } else { [3.2, r.range(0.8, 1.9), 0.25] },
                alpha: if smoke { 0.55 } else { 0.9 },
                add: !smoke,
                drag: 3.2,
                gravity: if smoke { -3.0 } else { 0.0 },
            });
        }
    }

    /// Cáknutí: kapky vyletí do stran a spadnou zpátky.
    pub fn splash(&mut self, at: Vec3, speed: f32) {
        let k = (speed / 40.0).clamp(0.35, 1.6);
        for i in 0..(46.0 * k) as usize {
            let r = &mut self.rng;
            let (a, out) = (r.range(0.0, std::f32::consts::TAU), r.range(2.0, 11.0) * k);
            let mist = i % 4 == 0;
            self.puffs.push(Puff {
                pos: at + vec3(a.cos(), 0.0, a.sin()) * r.range(0.3, 1.8),
                vel: vec3(a.cos() * out, r.range(9.0, 26.0) * k * if mist { 0.4 } else { 1.0 }, a.sin() * out),
                age: 0.0,
                life: r.range(0.4, 0.9),
                size: if mist { 1.0 } else { r.range(0.12, 0.32) },
                grow: if mist { 1.6 } else { 0.0 },
                color: [0.75, 0.88, 0.95],
                alpha: if mist { 0.22 } else { 0.75 },
                add: false,
                drag: 0.6,
                gravity: if mist { 14.0 } else { 58.0 },
            });
        }
    }

    pub fn dust(&mut self, at: Vec3, n: usize) {
        for _ in 0..n {
            let r = &mut self.rng;
            let d = vec3(r.range(-1.0, 1.0), 0.15, r.range(-1.0, 1.0));
            self.puffs.push(Puff {
                pos: at + d * 0.6,
                vel: d * 5.0,
                age: 0.0,
                life: r.range(0.3, 0.6),
                size: 0.7,
                grow: 1.0,
                color: [0.55, 0.52, 0.46],
                alpha: 0.3,
                add: false,
                drag: 4.0,
                gravity: -1.0,
            });
        }
    }
}
