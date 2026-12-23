//! Fyzika nad rapier3d. Na serveru simuluje díly, na klientovi slouží jen pro kolize a paprsky.

use crate::dm::{Change, Class, Dm, Id, Inst, Prop, Value};
use crate::math::CF;
use crate::terrain::{self, Key, Terrain};
use crate::water::{self, Sea};
use crate::weather::{self, Weather};
use glam::Vec3;
use rapier3d::parry;
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

pub const CHAR_HEIGHT: f32 = 5.2;
/// Výška kořenové části (středu kapsle) nad chodidly.
pub const ROOT_HEIGHT: f32 = CHAR_HEIGHT * 0.5;

fn pose(c: &CF) -> Pose {
    Pose::from_parts(c.p, c.r)
}
fn cf(p: &Pose) -> CF {
    CF::new(p.translation, p.rotation)
}

struct Asm {
    body: Option<RigidBodyHandle>,
    parts: Vec<(Id, ColliderHandle, CF)>,
    dynamic: bool,
    character: bool,
    kinematic: bool,
}

#[derive(Default)]
struct Collector(Mutex<Vec<(ColliderHandle, ColliderHandle, bool)>>);
impl EventHandler for Collector {
    fn handle_collision_event(&self, _: &RigidBodySet, _: &ColliderSet, e: CollisionEvent, _: Option<&ContactPair>) {
        let (a, b, s) = match e {
            CollisionEvent::Started(a, b, _) => (a, b, true),
            CollisionEvent::Stopped(a, b, _) => (a, b, false),
        };
        self.0.lock().unwrap().push((a, b, s));
    }
    fn handle_contact_force_event(&self, _: f32, _: &RigidBodySet, _: &ColliderSet, _: &ContactPair, _: f32) {}
    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

pub struct Physics {
    w: PhysicsWorld,
    asms: HashMap<Id, Asm>,
    part_asm: HashMap<Id, Id>,
    conveyors: HashSet<Id>,
    client: bool,
    dirty_queries: bool,
    /// Terén, ze kterého jsou postavené kolize; proti němu se hledají změny.
    land: Terrain,
    land_hit: HashMap<Key, ColliderHandle>,
    land_new: bool,
    terrain: Id,
    pub sea: Option<Sea>,
    /// Díly z vody, do kterých se dá ponořit.
    waters: HashSet<Id>,
    /// Díly, ve kterých platí jiná gravitace.
    zones: HashSet<Id>,
    /// Tělesa, na která teď působí síla zóny.
    pulled: Vec<RigidBodyHandle>,
    /// Kolikrát jsou vlny vyšší kvůli počasí, a kam se výška právě blíží.
    pub rough: f32,
    rough_to: f32,
    /// Tělesa, která jsou právě ve vodě.
    wet: HashSet<Id>,
    /// Čas serveru pro vlny.
    pub time: f32,
    last_g: f32,
    /// Kde v posledním kroku něco spadlo do vody a jak rychle.
    pub splashes: Vec<(Vec3, f32)>,
    /// Díly, kterými fyzika v posledním kroku pohnula.
    pub moved: Vec<Id>,
    /// Začátky a konce dotyků dílů z posledního kroku.
    pub touches: Vec<(Id, Id, bool)>,
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub id: Id,
    pub point: Vec3,
    pub normal: Vec3,
    pub dist: f32,
}

fn is_character_root(dm: &Dm, i: &Inst) -> bool {
    i.name == "HumanoidRootPart"
        && i.parent.is_some_and(|p| dm.child_of_class(p, Class::Humanoid).is_some())
}

impl Physics {
    pub fn new(client: bool) -> Self {
        let mut w = PhysicsWorld::new();
        w.integration_parameters.length_unit = 3.0;
        Physics {
            w,
            asms: HashMap::new(),
            part_asm: HashMap::new(),
            conveyors: HashSet::new(),
            client,
            dirty_queries: true,
            land: Terrain::default(),
            land_hit: HashMap::new(),
            land_new: false,
            terrain: 0,
            sea: None,
            waters: HashSet::new(),
            zones: HashSet::new(),
            pulled: vec![],
            rough: 1.0,
            rough_to: 1.0,
            wet: HashSet::new(),
            time: 0.0,
            last_g: 0.0,
            splashes: vec![],
            moved: vec![],
            touches: vec![],
        }
    }

    /// Klíč tělesa, do kterého díl patří (sám sebe, nebo tuhý model). None = nesimuluje se.
    fn desired(&self, dm: &Dm, id: Id) -> Option<Id> {
        let i = dm.get(id)?;
        if !i.class.is_part() {
            return None;
        }
        if self.client && is_character_root(dm, i) {
            return None;
        }
        let ws = dm.workspace();
        let (mut cur, mut rigid) = (i.parent, None);
        while let Some(c) = cur {
            if c == ws {
                return Some(if self.client || i.bool(Prop::Loose) { id } else { rigid.unwrap_or(id) });
            }
            let ci = dm.get(c)?;
            if ci.class == Class::Tool {
                return None;
            }
            if ci.class == Class::Model && ci.bool(Prop::Rigid) {
                rigid = Some(c);
            }
            cur = ci.parent;
        }
        None
    }

    pub fn sync(&mut self, dm: &Dm, changes: &[Change]) {
        if changes.is_empty() {
            return;
        }
        self.terrain = dm.service(Class::Terrain);
        let ws = dm.workspace();
        if changes.iter().any(|c| matches!(c, Change::Terrain) || *c == Change::Parent(ws)) {
            self.sync_land(dm);
        }
        let sky = dm.service(Class::Lighting);
        if changes.iter().any(|c| matches!(c, Change::Parent(i) | Change::Prop(i, Prop::Weather | Prop::WeatherPower) if *i == sky || *i == ws)) {
            self.rough_to = Weather::of(dm).roughness();
            if changes.contains(&Change::Parent(ws)) {
                self.rough = self.rough_to;
            }
        }
        if changes.iter().any(|c| matches!(c, Change::Parent(i) | Change::Prop(i, _) if *i == self.terrain || *i == ws)) {
            self.sea = Sea::of(dm, self.rough);
        }
        let mut dirty: HashSet<Id> = HashSet::new();
        let mut placed: Vec<Id> = vec![];
        let mark = |s: &Self, id: Id, d: &mut HashSet<Id>| {
            if let Some(k) = s.part_asm.get(&id) {
                d.insert(*k);
            }
            if let Some(k) = s.desired(dm, id) {
                d.insert(k);
            }
        };
        for c in changes {
            match *c {
                Change::Parent(id) => {
                    for d in dm.subtree(id) {
                        mark(self, d, &mut dirty);
                        self.check_water(dm, d);
                        if dm.class(d) == Some(Class::GravityZone) {
                            if dm.is_descendant(d, ws) { self.zones.insert(d) } else { self.zones.remove(&d) };
                            self.last_g = f32::NAN;
                        }
                    }
                }
                Change::Removed(id) => {
                    self.waters.remove(&id);
                    if self.zones.remove(&id) {
                        self.last_g = f32::NAN;
                    }
                    if let Some(k) = self.part_asm.get(&id) {
                        dirty.insert(*k);
                    }
                }
                Change::Prop(id, p) => {
                    if self.zones.contains(&id) {
                        // Bez probuzení by ležící věci změnu zóny nepoznaly.
                        self.last_g = f32::NAN;
                    }
                    match p {
                    Prop::Size | Prop::Shape | Prop::Anchored | Prop::Friction | Prop::Elasticity | Prop::Loose => mark(self, id, &mut dirty),
                    Prop::CanCollide | Prop::Material | Prop::Density => {
                        self.check_water(dm, id);
                        mark(self, id, &mut dirty);
                    }
                    Prop::Rigid => {
                        for d in dm.descendants(id) {
                            mark(self, d, &mut dirty);
                        }
                    }
                    Prop::CFrame => placed.push(id),
                    Prop::Velocity => self.apply_velocity(dm, id),
                    _ => {}
                    }
                }
                Change::Name(_) | Change::Terrain => {}
            }
        }
        for id in placed {
            let Some(k) = self.part_asm.get(&id).copied() else { continue };
            if dirty.contains(&k) {
                continue;
            }
            let asm = &self.asms[&k];
            if asm.parts.len() > 1 {
                dirty.insert(k);
            } else if let Some(i) = dm.get(id) {
                self.place(k, &i.cf());
            }
        }
        for k in dirty {
            self.rebuild(dm, k);
        }
        self.dirty_queries = true;
    }

    /// Přestaví kolize bloků terénu, které se od minula změnily.
    fn sync_land(&mut self, dm: &Dm) {
        let keys: Vec<Key> = dm.terrain.diff(&self.land).mesh.into_iter().collect();
        if keys.is_empty() {
            return;
        }
        self.land = dm.terrain.clone();
        // Vnitřní hrany by na serveru drncaly s padajícími díly; klient počítá jen paprsky a postavu.
        let flags = if self.client { TriMeshFlags::empty() } else { TriMeshFlags::FIX_INTERNAL_EDGES };
        let land = &self.land;
        let shapes = terrain::parallel(&keys, |k| {
            let m = land.mesh(k);
            if m.idx.is_empty() { None } else { SharedShape::trimesh_with_flags(m.pos, m.idx, flags).ok() }
        });
        for (k, s) in keys.into_iter().zip(shapes) {
            if let Some(h) = self.land_hit.remove(&k) {
                self.w.colliders.remove(h, &mut self.w.islands, &mut self.w.bodies, &mut self.w.soft_bodies, true);
            }
            if let Some(s) = s {
                let c = ColliderBuilder::new(s).friction(0.6).restitution(0.05).user_data(self.terrain as u128);
                self.land_hit.insert(k, self.w.colliders.insert(c));
            }
        }
        self.land_new = true;
        self.dirty_queries = true;
    }
    /// Vymění celý svět, ale hotové kolize terénu si nechá (krok zpět ve Studiu).
    pub fn reload(&mut self, dm: &Dm) {
        let old = std::mem::replace(self, Physics::new(self.client));
        let handles = old.land_hit;
        for (k, h) in handles {
            if let Some(c) = old.w.colliders.get(h) {
                self.land_hit.insert(k, self.w.colliders.insert(c.clone()));
            }
        }
        self.land = old.land;
        self.sync(dm, &[Change::Parent(dm.workspace())]);
    }

    fn check_water(&mut self, dm: &Dm, id: Id) {
        let water = dm.get(id).is_some_and(|i| i.class.is_part() && i.enum_name(Prop::Material) == "Water" && !i.bool(Prop::CanCollide));
        if water && dm.is_descendant(id, dm.workspace()) {
            self.waters.insert(id);
        } else {
            self.waters.remove(&id);
        }
    }
    /// Výška hladiny v místě bodu, pokud je bod ve vodě. Smí být i `above` studů nad hladinou nebo `below` pod dnem.
    pub fn surface(&self, dm: &Dm, p: Vec3, above: f32, below: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        if let Some(s) = &self.sea {
            let y = s.height(p.x, p.z, self.time);
            if p.y < y + above {
                best = Some(y);
            }
        }
        for id in &self.waters {
            let Some(i) = dm.get(*id) else { continue };
            let (c, h) = (i.cf(), i.size() * 0.5);
            let l = c.inverse().point(p);
            let round = i.enumv(Prop::Shape) == 2 && Vec3::new(l.x, 0.0, l.z).length() > h.x.min(h.z);
            if l.x.abs() > h.x || l.z.abs() > h.z || round || l.y < -h.y - below || l.y > h.y + above {
                continue;
            }
            let y = c.point(Vec3::new(l.x, h.y, l.z)).y;
            if best.is_none_or(|b| y > b) {
                best = Some(y);
            }
        }
        best
    }
    /// Gravitace v místě: nejmenší zóna, ve které bod leží, jinak gravitace světa.
    pub fn gravity_at(&self, dm: &Dm, p: Vec3) -> f32 {
        let mut best = (f32::INFINITY, dm.get(dm.workspace()).map_or(196.2, |w| w.num(Prop::Gravity)));
        for i in self.zones.iter().filter_map(|z| dm.get(*z)) {
            let (l, h) = (i.cf().inverse().point(p).abs(), i.size() * 0.5);
            let inside = match i.enumv(Prop::Shape) {
                1 => l.length() <= h.min_element(),
                2 => l.y <= h.y && l.x.hypot(l.z) <= h.x.min(h.z),
                _ => l.cmple(h).all(),
            };
            let vol = h.x * h.y * h.z;
            if inside && vol < best.0 {
                best = (vol, i.num(Prop::Gravity));
            }
        }
        best.1.clamp(-1000.0, 1000.0)
    }

    /// Výška vln se po změně počasí mění pomalu. Klient to volá každý snímek, server v kroku fyziky.
    pub fn ease_sea(&mut self, dm: &Dm, dt: f32) {
        if self.rough != self.rough_to {
            self.rough = weather::ease(self.rough, self.rough_to, dt);
            self.sea = Sea::of(dm, self.rough);
        }
    }

    /// Tahá tělesa v zónách jinou silou než zbytek světa.
    fn pull_in_zones(&mut self, dm: &Dm, world: f32) {
        for h in self.pulled.drain(..) {
            if let Some(b) = self.w.bodies.get_mut(h) {
                b.reset_forces(false);
            }
        }
        if self.zones.is_empty() {
            return;
        }
        // Síla, ne impulz: ta se uvnitř kroku sčítá stejně jako gravitace, takže se obě přesně vyruší.
        for h in self.asms.values().filter(|a| a.dynamic).filter_map(|a| a.body) {
            let Some(b) = self.w.bodies.get(h).filter(|b| !b.is_sleeping()) else { continue };
            let g = self.gravity_at(dm, b.center_of_mass());
            if g != world {
                self.pulled.push(h);
                let up = (world - g) * b.mass();
                self.w.bodies[h].add_force(Vec3::Y * up, false);
            }
        }
    }

    pub fn has_water(&self) -> bool {
        self.sea.is_some() || !self.waters.is_empty()
    }
    pub fn terrain_id(&self) -> Id {
        self.terrain
    }

    /// Vztlak a odpor vody. Každý díl se zkouší v osmi bodech, takže se plovoucí věci samy srovnají.
    fn float(&mut self, dm: &Dm, dt: f32) {
        self.splashes.clear();
        if !self.has_water() {
            self.wet.clear();
            return;
        }
        let mut push: Vec<(Id, RigidBodyHandle, Vec<(Vec3, f32)>, f32, f32)> = vec![];
        for (k, asm) in &self.asms {
            let Some(h) = asm.body.filter(|_| asm.dynamic) else { continue };
            let Some(b) = self.w.bodies.get(h) else { continue };
            // V klidné vodě smí těleso usnout, na vlnách ne.
            if b.is_sleeping() && !(self.wet.contains(k) && self.sea.is_some_and(|s| s.size > 0.05)) {
                if self.wet.contains(k) {
                    push.push((*k, h, vec![], 1.0, 0.0));
                }
                continue;
            }
            let base = cf(b.position());
            let (mut up, mut under, mut total) = (vec![], 0.0, 0.0);
            for (id, ch, local) in &asm.parts {
                let (Some(i), Some(c)) = (dm.get(*id), self.w.colliders.get(*ch)) else { continue };
                let at = base * *local;
                let (h, v) = (i.size() * 0.5, c.shape().mass_properties(1.0).mass());
                total += v;
                let reach = h.length();
                let Some(top) = self.surface(dm, at.p, reach, reach) else { continue };
                let deep = at.p.y + reach < top - 2.0;
                let tall = ((at.r * Vec3::X * h.x).y.abs() + (at.r * Vec3::Y * h.y).y.abs() + (at.r * Vec3::Z * h.z).y.abs()) * 0.5;
                for n in 0..8 {
                    let s = |b: i32| if n >> b & 1 == 1 { 0.5 } else { -0.5 };
                    let p = at.point(h * Vec3::new(s(0), s(1), s(2)));
                    let y = if deep { top } else { self.surface(dm, p, tall, tall).unwrap_or(f32::MIN) };
                    let f = ((y - p.y) / (2.0 * tall).max(0.05) + 0.5).clamp(0.0, 1.0);
                    if f > 0.0 {
                        up.push((p, v / 8.0 * f));
                        under += v / 8.0 * f;
                    }
                }
            }
            if under > 0.0 {
                push.push((*k, h, up, under / total.max(1e-4), self.gravity_at(dm, base.p)));
            }
        }
        let mut wet = HashSet::new();
        for (k, h, up, part, gravity) in push {
            wet.insert(k);
            if up.is_empty() {
                continue;
            }
            let b = &mut self.w.bodies[h];
            let v = b.linvel();
            if !self.wet.contains(&k) && v.y < -14.0 {
                self.splashes.push((b.translation(), -v.y));
            }
            for (p, vol) in up {
                b.apply_impulse_at_point(Vec3::Y * vol * gravity * dt, p, true);
            }
            let v = b.linvel();
            let (side, down) = ((-2.2 * part * dt).exp(), (-6.5 * part * dt).exp());
            b.set_linvel(Vec3::new(v.x * side, v.y * down, v.z * side), true);
            b.set_angvel(b.angvel() * (-3.5 * part * dt).exp(), true);
        }
        self.wet = wet;
    }

    fn apply_velocity(&mut self, dm: &Dm, id: Id) {
        let (Some(i), Some(k)) = (dm.get(id), self.part_asm.get(&id)) else { return };
        let v = i.v3(Prop::Velocity);
        let asm = &self.asms[k];
        if asm.dynamic {
            if let Some(b) = asm.body.and_then(|b| self.w.bodies.get_mut(b)) {
                b.set_linvel(v, true);
            }
        } else if v.length_squared() > 1e-4 {
            self.conveyors.insert(id);
        } else {
            self.conveyors.remove(&id);
        }
    }

    fn place(&mut self, key: Id, c: &CF) {
        self.dirty_queries = true;
        let asm = self.asms.get_mut(&key).unwrap();
        let Some(h) = asm.body else {
            let ch = asm.parts[0].1;
            if let Some(co) = self.w.colliders.get_mut(ch) {
                co.set_position(pose(c));
            }
            return;
        };
        let b = &mut self.w.bodies[h];
        let far = b.translation().distance_squared(c.p) > 64.0;
        if asm.dynamic {
            b.set_position(pose(c), true);
        } else {
            if !asm.kinematic {
                asm.kinematic = true;
                b.set_body_type(RigidBodyType::KinematicPositionBased, true);
            }
            if far {
                b.set_position(pose(c), true);
            }
            b.set_next_kinematic_position(pose(c));
        }
    }

    /// Přesune samostatný díl bez zápisu do deníku změn (postavy hráčů).
    pub fn place_part(&mut self, id: Id, c: &CF) {
        if let Some(k) = self.part_asm.get(&id).copied() {
            if self.asms[&k].parts.len() == 1 {
                self.place(k, c);
            }
        }
    }

    fn collider(i: &Inst) -> ColliderBuilder {
        let h = i.size() * 0.5;
        let b = if i.class == Class::TrussPart {
            ColliderBuilder::cuboid(h.x, h.y, h.z)
        } else {
            match i.enumv(Prop::Shape) {
                1 => ColliderBuilder::ball(h.min_element()),
                2 => ColliderBuilder::cylinder(h.y, h.x.min(h.z)),
                3 => ColliderBuilder::convex_hull(&[
                    Vec3::new(-h.x, -h.y, -h.z),
                    Vec3::new(h.x, -h.y, -h.z),
                    Vec3::new(-h.x, -h.y, h.z),
                    Vec3::new(h.x, -h.y, h.z),
                    Vec3::new(-h.x, h.y, h.z),
                    Vec3::new(h.x, h.y, h.z),
                ])
                .unwrap_or_else(|| ColliderBuilder::cuboid(h.x, h.y, h.z)),
                _ => ColliderBuilder::cuboid(h.x, h.y, h.z),
            }
        };
        let own = i.num(Prop::Density);
        b.density(if own > 0.0 { own.clamp(0.01, 100.0) } else { water::density(i.enumv(Prop::Material)) })
            .friction(i.num(Prop::Friction).clamp(0.0, 5.0))
            .restitution(i.num(Prop::Elasticity).clamp(0.0, 1.0))
            .sensor(!i.bool(Prop::CanCollide))
            .user_data(i.id as u128)
            .active_events(ActiveEvents::COLLISION_EVENTS)
    }

    fn rebuild(&mut self, dm: &Dm, key: Id) {
        let mut vel = None;
        if let Some(old) = self.asms.remove(&key) {
            for (p, ch, _) in &old.parts {
                self.part_asm.remove(p);
                self.conveyors.remove(p);
                if old.body.is_none() {
                    self.w.colliders.remove(*ch, &mut self.w.islands, &mut self.w.bodies, &mut self.w.soft_bodies, false);
                }
            }
            if let Some(b) = old.body {
                if let Some(rb) = self.w.remove_body(b) {
                    if old.dynamic {
                        vel = Some((rb.linvel(), rb.angvel()));
                    }
                }
            }
        }
        let is_model = dm.class(key) == Some(Class::Model);
        let members: Vec<Id> = if is_model {
            dm.descendants(key).into_iter().filter(|p| self.desired(dm, *p) == Some(key)).collect()
        } else if self.desired(dm, key) == Some(key) {
            vec![key]
        } else {
            vec![]
        };
        if members.is_empty() {
            return;
        }
        // Díl mohl dřív patřit jinému tělesu; to se musí přestavět také.
        let stale: HashSet<Id> = members.iter().filter_map(|m| self.part_asm.get(m).copied()).collect();
        for s in stale {
            if s != key {
                self.rebuild(dm, s);
            }
        }
        let first = dm.get(members[0]).unwrap();
        let character = !is_model && is_character_root(dm, first);
        let anchored = members.iter().any(|m| dm.get(*m).unwrap().bool(Prop::Anchored));
        let dynamic = !anchored && !character && !self.client;
        let origin = first.cf();
        let mut asm = Asm { body: None, parts: vec![], dynamic, character, kinematic: character };
        if self.client {
            let c = Self::collider(first).position(pose(&origin));
            asm.parts.push((first.id, self.w.colliders.insert(c), CF::IDENTITY));
            if first.v3(Prop::Velocity).length_squared() > 1e-4 {
                self.conveyors.insert(first.id);
            }
        } else {
            let mut rb = if dynamic {
                RigidBodyBuilder::dynamic().ccd_enabled(first.size().min_element() < 1.0)
            } else if character {
                RigidBodyBuilder::kinematic_position_based()
            } else {
                RigidBodyBuilder::fixed()
            }
            .pose(pose(&origin))
            .angular_damping(0.4);
            if dynamic {
                let (lv, av) = vel.unwrap_or((first.v3(Prop::Velocity), Vec3::ZERO));
                rb = rb.linvel(lv).angvel(av);
            }
            let body = self.w.insert_body(rb);
            asm.body = Some(body);
            let inv = origin.inverse();
            for m in &members {
                let i = dm.get(*m).unwrap();
                let local = if *m == first.id { CF::IDENTITY } else { inv * i.cf() };
                let b = if character {
                    ColliderBuilder::capsule_y(ROOT_HEIGHT - 1.1, 1.1).friction(0.3).user_data(i.id as u128)
                } else {
                    Self::collider(i)
                };
                let ch = self.w.colliders.insert_with_parent(b.position(pose(&local)), body, &mut self.w.bodies);
                asm.parts.push((*m, ch, local));
                if anchored && i.v3(Prop::Velocity).length_squared() > 1e-4 {
                    self.conveyors.insert(*m);
                }
            }
        }
        for (p, _, _) in &asm.parts {
            self.part_asm.insert(*p, key);
        }
        self.asms.insert(key, asm);
    }

    /// Jeden krok simulace; zapíše nové pozice dílů do datového modelu.
    pub fn step(&mut self, dm: &mut Dm, dt: f32) {
        self.moved.clear();
        self.touches.clear();
        self.run_conveyors(dm);
        let g = dm.get(dm.workspace()).map(|w| w.num(Prop::Gravity)).unwrap_or(196.2);
        self.w.gravity = Vec3::new(0.0, -g, 0.0);
        // NAN = změnila se některá zóna. Bez probuzení by ležící díly změnu gravitace nepoznaly.
        if self.last_g != g {
            self.last_g = g;
            self.wake_all();
        }
        self.w.integration_parameters.dt = dt;
        self.ease_sea(dm, dt);
        self.float(dm, dt);
        self.pull_in_zones(dm, g);
        let ev = Collector::default();
        self.w.step_with_events(&(), &ev);
        self.dirty_queries = false;
        self.land_new = false;
        let mut buried = vec![];
        for asm in self.asms.values() {
            if !asm.dynamic {
                continue;
            }
            let Some(b) = asm.body.and_then(|b| self.w.bodies.get(b)) else { continue };
            if b.is_sleeping() {
                continue;
            }
            let base = cf(b.position());
            if !base.is_finite() {
                continue;
            }
            if dm.terrain.buried(base.p) {
                buried.push((asm.body.unwrap(), dm.terrain.surface_above(base.p)));
            }
            for (id, _, local) in &asm.parts {
                let c = base * *local;
                if dm.get(*id).is_some_and(|i| !i.cf().close_to(&c)) {
                    let _ = dm.set_quiet(*id, Prop::CFrame, Value::CF(c));
                    self.moved.push(*id);
                }
                let _ = dm.set_quiet(*id, Prop::Velocity, Value::V3(b.linvel()));
            }
        }
        // Co terén zasypal, vrátí se na povrch.
        for (h, at) in buried {
            if let Some(b) = self.w.bodies.get_mut(h) {
                b.set_translation(at + Vec3::Y * 2.0, true);
                b.set_linvel(Vec3::ZERO, true);
            }
        }
        for (a, b, started) in ev.0.into_inner().unwrap() {
            if let (Some(a), Some(b)) = (self.id_of(a), self.id_of(b)) {
                self.touches.push((a, b, started));
            }
        }
    }

    fn wake_all(&mut self) {
        for h in self.asms.values().filter(|a| a.dynamic).filter_map(|a| a.body) {
            if let Some(b) = self.w.bodies.get_mut(h) {
                b.wake_up(true);
            }
        }
    }

    fn run_conveyors(&mut self, dm: &Dm) {
        let mut push: Vec<(RigidBodyHandle, Vec3)> = vec![];
        for id in &self.conveyors {
            let Some(k) = self.part_asm.get(id) else { continue };
            let Some((_, ch, _)) = self.asms[k].parts.iter().find(|(p, _, _)| p == id) else { continue };
            let Some(v) = dm.get(*id).map(|i| i.v3(Prop::Velocity)) else { continue };
            for pair in self.w.narrow_phase.contact_pairs_with(*ch) {
                if !pair.has_any_active_contact() {
                    continue;
                }
                let other = if pair.collider1 == *ch { pair.collider2 } else { pair.collider1 };
                if let Some(b) = self.w.colliders.get(other).and_then(|c| c.parent()) {
                    push.push((b, v));
                }
            }
        }
        for (b, v) in push {
            if let Some(b) = self.w.bodies.get_mut(b) {
                if b.is_dynamic() {
                    let l = b.linvel();
                    b.set_linvel(Vec3::new(v.x, l.y.max(v.y), v.z), true);
                }
            }
        }
    }

    fn id_of(&self, c: ColliderHandle) -> Option<Id> {
        self.w.colliders.get(c).map(|c| c.user_data as Id)
    }

    /// Nový terén zpřístupní paprskům hned, bez čekání na krok fyziky.
    pub fn refresh_land(&mut self) {
        if self.land_new {
            self.dirty_queries = true;
            self.refresh_queries();
        }
    }

    /// Připraví vyhledávací strom po změnách poloh (na klientovi volat jednou za snímek).
    pub fn refresh_queries(&mut self) {
        self.land_new = false;
        if std::mem::take(&mut self.dirty_queries) {
            self.w.detect_collisions(&(), &());
        }
    }

    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32, solid_only: bool, skip: &dyn Fn(Id) -> bool) -> Option<RayHit> {
        let d = dir.normalize_or_zero();
        if d == Vec3::ZERO || !origin.is_finite() {
            return None;
        }
        let pred = |_: ColliderHandle, c: &Collider| !skip(c.user_data as Id);
        let mut f = QueryFilter::new().predicate(&pred);
        if solid_only {
            f = f.exclude_sensors();
        }
        let (h, r) = self.w.cast_ray_and_get_normal(&Ray::new(origin, d), max, true, f)?;
        Some(RayHit {
            id: self.id_of(h)?,
            point: origin + d * r.time_of_impact,
            normal: r.normal,
            dist: r.time_of_impact,
        })
    }

    /// Posune svislou kapsli po dráze `motion` s klouzáním po překážkách. Vrací novou polohu a normály nárazů.
    pub fn slide_capsule(&self, mut at: Vec3, half: f32, radius: f32, mut motion: Vec3) -> (Vec3, Vec<Vec3>) {
        const SKIN: f32 = 0.02;
        let shape = SharedShape::capsule_y(half, radius);
        let mut normals = vec![];
        for _ in 0..4 {
            let len = motion.length();
            if len < 1e-5 {
                break;
            }
            let dir = motion / len;
            let mut o = ShapeCastOptions::with_max_time_of_impact(len + SKIN);
            o.stop_at_penetration = false;
            let hit = self.w.cast_shape(&Pose::from_parts(at, glam::Quat::IDENTITY), dir, &*shape, o, QueryFilter::new().exclude_sensors());
            let Some((_, hit)) = hit else {
                at += motion;
                break;
            };
            let travel = (hit.time_of_impact - SKIN).clamp(0.0, len);
            at += dir * travel;
            let mut n = hit.normal1;
            if n.dot(dir) > 0.0 {
                n = -n;
            }
            normals.push(n);
            let rest = dir * (len - travel);
            motion = rest - n * rest.dot(n).min(0.0);
            // Klouzání nesmí obrátit směr (rohy).
            if motion.dot(dir) < -1e-3 {
                break;
            }
        }
        (at, normals)
    }

    /// Vejde se kvádr na dané místo?
    pub fn box_free(&self, at: &CF, half: Vec3, skip: &dyn Fn(Id) -> bool) -> bool {
        let shape = SharedShape::cuboid(half.x, half.y, half.z);
        let pred = |_: ColliderHandle, c: &Collider| !skip(c.user_data as Id);
        self.w.intersect_shape(pose(at), &*shape, QueryFilter::new().exclude_sensors().predicate(&pred)).next().is_none()
    }
    /// Kam až dojede kvádr po dráze `motion`: vzdálenost a normála překážky. None = cesta je volná.
    pub fn cast_box(&self, at: &CF, half: Vec3, motion: Vec3, skip: &dyn Fn(Id) -> bool) -> Option<(f32, Vec3)> {
        const SKIN: f32 = 0.03;
        let len = motion.length();
        let dir = motion / len.max(1e-6);
        let shape = SharedShape::cuboid(half.x, half.y, half.z);
        let pred = |_: ColliderHandle, c: &Collider| !skip(c.user_data as Id);
        let mut o = ShapeCastOptions::with_max_time_of_impact(len + SKIN);
        o.stop_at_penetration = false;
        let (_, hit) = self.w.cast_shape(&pose(at), dir, &*shape, o, QueryFilter::new().exclude_sensors().predicate(&pred))?;
        let n = if hit.normal1.dot(dir) > 0.0 { -hit.normal1 } else { hit.normal1 };
        Some(((hit.time_of_impact - SKIN).clamp(0.0, len), n))
    }
    /// Je na místě dost volno pro postavu?
    pub fn capsule_free(&self, root: Vec3) -> bool {
        let shape = SharedShape::capsule_y(ROOT_HEIGHT - 1.05, 0.95);
        let pred = |h: ColliderHandle, _: &Collider| self.id_of(h).is_none_or(|i| !self.is_character(i));
        self.w.intersect_shape(Pose::from_parts(root, glam::Quat::IDENTITY), &*shape, QueryFilter::new().exclude_sensors().predicate(&pred)).next().is_none()
    }

    /// Vytlačí kapsli z dílů, do kterých zasahuje.
    pub fn push_out(&self, mut at: Vec3, half: f32, radius: f32) -> Vec3 {
        let shape = SharedShape::capsule_y(half, radius);
        for _ in 0..3 {
            let p = Pose::from_parts(at, glam::Quat::IDENTITY);
            let mut worst: Option<(f32, Vec3)> = None;
            for (_, c) in self.w.intersect_shape(p, &*shape, QueryFilter::new().exclude_sensors()) {
                if let Ok(Some(k)) = parry::query::contact(&p, &*shape, c.position(), c.shape(), 0.0) {
                    if k.dist < -0.005 && worst.is_none_or(|w| k.dist < w.0) {
                        worst = Some((k.dist, k.normal1));
                    }
                }
            }
            let Some((d, n)) = worst else { break };
            at += n * d.max(-1.0);
        }
        at
    }

    /// Díly dotýkající se postavy (kapsle je o kousek větší než postava, aby chytla i podlahu).
    pub fn touching_character(&self, root: Vec3, own: Id) -> Vec<Id> {
        let shape = SharedShape::capsule_y(ROOT_HEIGHT - 1.0 + 0.1, 1.1);
        self.w
            .intersect_shape(Pose::from_parts(root, glam::Quat::IDENTITY), &*shape, QueryFilter::new())
            .map(|(_, c)| c.user_data as Id)
            .filter(|i| *i != own)
            .collect()
    }

    pub fn in_radius(&self, center: Vec3, r: f32) -> Vec<Id> {
        let shape = SharedShape::ball(r);
        self.w
            .intersect_shape(Pose::from_parts(center, glam::Quat::IDENTITY), &*shape, QueryFilter::new())
            .map(|(_, c)| c.user_data as Id)
            .collect()
    }

    pub fn mass(&self, id: Id) -> f32 {
        let body = self.part_asm.get(&id).and_then(|k| self.asms[k].body);
        body.and_then(|b| self.w.bodies.get(b)).map(|b| b.mass()).unwrap_or(0.0)
    }

    pub fn impulse(&mut self, id: Id, v: Vec3, at: Option<Vec3>) {
        let Some(asm) = self.part_asm.get(&id).map(|k| &self.asms[k]) else { return };
        if !asm.dynamic || !v.is_finite() {
            return;
        }
        if let Some(b) = asm.body.and_then(|b| self.w.bodies.get_mut(b)) {
            match at {
                Some(p) => b.apply_impulse_at_point(v, p, true),
                None => b.apply_impulse(v, true),
            }
        }
    }

    /// Rozhodí volné díly od středu výbuchu; `pressure` je cílová změna rychlosti ve studech/s.
    pub fn explode(&mut self, dm: &Dm, center: Vec3, radius: f32, pressure: f32) -> Vec<Id> {
        let hit = self.in_radius(center, radius);
        let mut done = HashSet::new();
        for id in &hit {
            let Some(k) = self.part_asm.get(id).copied() else { continue };
            if !done.insert(k) || !self.asms[&k].dynamic {
                continue;
            }
            let Some(p) = dm.get(*id).map(|i| i.cf().p) else { continue };
            let d = p - center;
            let fall = 1.0 - (d.length() / radius).clamp(0.0, 0.85);
            let dir = (d.normalize_or(Vec3::Y) + Vec3::Y * 0.35).normalize();
            let m = self.mass(*id);
            self.impulse(*id, dir * pressure * fall * m, Some(p + Vec3::new(0.0, -0.2, 0.1)));
        }
        hit
    }

    pub fn body_count(&self) -> usize {
        self.asms.len()
    }
    pub fn is_character(&self, id: Id) -> bool {
        self.part_asm.get(&id).is_some_and(|k| self.asms[k].character)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(dm: &mut Dm, at: Vec3, size: Vec3, anchored: bool) -> Id {
        let ws = dm.workspace();
        let p = dm.create_in(Class::Part, "P", ws);
        dm.put(p, Prop::CFrame, Value::CF(CF::at(at)));
        dm.put(p, Prop::Size, Value::V3(size));
        dm.put(p, Prop::Anchored, Value::Bool(anchored));
        p
    }
    fn run(dm: &mut Dm, ph: &mut Physics, steps: u32) -> Vec<(Id, Id, bool)> {
        let mut t = vec![];
        for _ in 0..steps {
            let ch = std::mem::take(&mut dm.changes);
            ph.sync(dm, &ch);
            ph.step(dm, 1.0 / 60.0);
            t.extend(ph.touches.iter().copied());
        }
        t
    }

    #[test]
    fn box_falls_and_rests_on_floor() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        let floor = part(&mut dm, Vec3::ZERO, Vec3::new(50.0, 2.0, 50.0), true);
        let b = part(&mut dm, Vec3::new(0.0, 12.0, 0.0), Vec3::splat(2.0), false);
        let touches = run(&mut dm, &mut ph, 180);
        let y = dm.get(b).unwrap().cf().p.y;
        assert!((y - 2.0).abs() < 0.15, "y={y}");
        assert!(touches.iter().any(|t| t.2 && [t.0, t.1].contains(&floor) && [t.0, t.1].contains(&b)));
    }

    #[test]
    fn conveyor_moves_box() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        let belt = part(&mut dm, Vec3::ZERO, Vec3::new(80.0, 1.0, 8.0), true);
        dm.put(belt, Prop::Velocity, Value::V3(Vec3::new(10.0, 0.0, 0.0)));
        let b = part(&mut dm, Vec3::new(-20.0, 1.6, 0.0), Vec3::splat(2.0), false);
        run(&mut dm, &mut ph, 120);
        let x = dm.get(b).unwrap().cf().p.x;
        assert!(x > -5.0 && x < 5.0, "x={x}");
    }

    #[test]
    fn rigid_model_moves_as_one_and_breaks() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        part(&mut dm, Vec3::ZERO, Vec3::new(50.0, 2.0, 50.0), true);
        let a = part(&mut dm, Vec3::new(0.0, 10.0, 0.0), Vec3::splat(2.0), false);
        let b = part(&mut dm, Vec3::new(3.0, 10.0, 0.0), Vec3::splat(2.0), false);
        let ws = dm.workspace();
        let m = dm.create_in(Class::Model, "M", ws);
        dm.put(m, Prop::Rigid, Value::Bool(true));
        dm.set_parent(a, Some(m));
        dm.set_parent(b, Some(m));
        run(&mut dm, &mut ph, 60);
        assert_eq!(ph.body_count(), 2);
        let d = dm.get(a).unwrap().cf().p.distance(dm.get(b).unwrap().cf().p);
        assert!((d - 3.0).abs() < 0.01, "d={d}");
        dm.put(b, Prop::Loose, Value::Bool(true));
        run(&mut dm, &mut ph, 2);
        assert_eq!(ph.body_count(), 3);
        dm.destroy(m);
        run(&mut dm, &mut ph, 1);
        assert_eq!(ph.body_count(), 1);
    }

    #[test]
    fn explosion_throws_loose_parts() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        part(&mut dm, Vec3::ZERO, Vec3::new(50.0, 2.0, 50.0), true);
        let b = part(&mut dm, Vec3::new(3.0, 2.0, 0.0), Vec3::splat(2.0), false);
        run(&mut dm, &mut ph, 30);
        let hit = ph.explode(&dm, Vec3::new(0.0, 1.0, 0.0), 12.0, 80.0);
        assert!(hit.contains(&b));
        run(&mut dm, &mut ph, 20);
        assert!(dm.get(b).unwrap().cf().p.x > 6.0);
    }

    fn sea(dm: &mut Dm, level: f64, waves: f64) {
        let t = dm.service(Class::Terrain);
        dm.put(t, Prop::WaterEnabled, Value::Bool(true));
        dm.put(t, Prop::WaterLevel, Value::Num(level));
        dm.put(t, Prop::WaveSize, Value::Num(waves));
    }
    fn stuff(dm: &mut Dm, at: Vec3, material: &str) -> Id {
        let p = part(dm, at, Vec3::splat(4.0), false);
        let m = crate::dm::MATERIALS.iter().position(|m| *m == material).unwrap() as u8;
        dm.put(p, Prop::Material, Value::Enum(m));
        p
    }

    #[test]
    fn wood_floats_and_metal_sinks() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        part(&mut dm, Vec3::new(0.0, -31.0, 0.0), Vec3::new(200.0, 2.0, 200.0), true);
        sea(&mut dm, 0.0, 0.0);
        let wood = stuff(&mut dm, Vec3::new(0.0, 15.0, 0.0), "Wood");
        let ice = stuff(&mut dm, Vec3::new(20.0, 15.0, 0.0), "Ice");
        let metal = stuff(&mut dm, Vec3::new(-20.0, 15.0, 0.0), "Metal");
        let heavy = stuff(&mut dm, Vec3::new(40.0, 15.0, 0.0), "Wood");
        dm.put(heavy, Prop::Density, Value::Num(3.0));
        let mut splashes = 0;
        for _ in 0..600 {
            run(&mut dm, &mut ph, 1);
            splashes += ph.splashes.len();
        }
        let y = |dm: &Dm, i: Id| dm.get(i).unwrap().cf().p.y;
        assert!(y(&dm, wood).abs() < 0.4, "dřevo je napůl ponořené, y={}", y(&dm, wood));
        assert!((y(&dm, ice) + 1.6).abs() < 0.4, "led kouká jen kouskem, y={}", y(&dm, ice));
        assert!((y(&dm, metal) + 28.0).abs() < 0.3 && (y(&dm, heavy) + 28.0).abs() < 0.3);
        assert_eq!(splashes, 4);
        // Bez vody spadne na dno i dřevo.
        let t = dm.service(Class::Terrain);
        dm.put(t, Prop::WaterEnabled, Value::Bool(false));
        ph.wake_all();
        run(&mut dm, &mut ph, 200);
        assert!((y(&dm, wood) + 28.0).abs() < 0.3, "y={}", y(&dm, wood));
    }

    #[test]
    fn water_part_and_waves_carry_boxes() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        part(&mut dm, Vec3::ZERO, Vec3::new(100.0, 2.0, 100.0), true);
        let pool = stuff(&mut dm, Vec3::new(0.0, 6.0, 0.0), "Water");
        for (p, v) in [(Prop::Size, Value::V3(Vec3::new(30.0, 10.0, 30.0))), (Prop::Anchored, Value::Bool(true)), (Prop::CanCollide, Value::Bool(false))] {
            dm.put(pool, p, v);
        }
        let inside = stuff(&mut dm, Vec3::new(0.0, 18.0, 0.0), "Wood");
        let outside = stuff(&mut dm, Vec3::new(30.0, 18.0, 0.0), "Wood");
        run(&mut dm, &mut ph, 400);
        let y = |dm: &Dm, i: Id| dm.get(i).unwrap().cf().p.y;
        assert!((y(&dm, inside) - 11.0).abs() < 0.4, "y={}", y(&dm, inside));
        assert!((y(&dm, outside) - 3.0).abs() < 0.2, "y={}", y(&dm, outside));
        // Na vlnách se dřevo houpe a neusne.
        sea(&mut dm, 30.0, 3.0);
        ph.wake_all();
        run(&mut dm, &mut ph, 500);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..400 {
            ph.time = i as f32 / 60.0;
            run(&mut dm, &mut ph, 1);
            (lo, hi) = (lo.min(y(&dm, outside)), hi.max(y(&dm, outside)));
        }
        assert!(hi - lo > 1.5 && lo > 24.0 && hi < 36.0, "{lo} až {hi}");
    }

    #[test]
    fn zones_have_their_own_gravity() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        part(&mut dm, Vec3::ZERO, Vec3::new(200.0, 2.0, 50.0), true);
        let ws = dm.workspace();
        let zone = |dm: &mut Dm, x: f32, size: f32, g: f64| {
            let z = dm.create_in(Class::GravityZone, "Z", ws);
            dm.put(z, Prop::CFrame, Value::CF(CF::xyz(x, 1.0 + size * 0.5, 0.0)));
            dm.put(z, Prop::Size, Value::V3(Vec3::splat(size)));
            dm.put(z, Prop::Gravity, Value::Num(g));
            z
        };
        let still = zone(&mut dm, 40.0, 30.0, 0.0);
        zone(&mut dm, -40.0, 30.0, -60.0);
        let out = part(&mut dm, Vec3::new(0.0, 12.0, 0.0), Vec3::splat(2.0), false);
        let float = part(&mut dm, Vec3::new(40.0, 12.0, 0.0), Vec3::splat(2.0), false);
        let up = part(&mut dm, Vec3::new(-40.0, 2.0, 0.0), Vec3::splat(2.0), false);
        run(&mut dm, &mut ph, 60);
        let y = |dm: &Dm, i| dm.get(i).unwrap().cf().p.y;
        assert!((y(&dm, out) - 2.0).abs() < 0.2, "mimo zónu platí běžná gravitace: {}", y(&dm, out));
        assert!((y(&dm, float) - 12.0).abs() < 0.2, "v nulové gravitaci se vznáší: {}", y(&dm, float));
        assert!(y(&dm, up) > 20.0, "záporná gravitace zvedá: {}", y(&dm, up));
        // Menší zóna uvnitř větší má přednost.
        zone(&mut dm, 40.0, 10.0, 100.0);
        run(&mut dm, &mut ph, 1);
        assert_eq!(ph.gravity_at(&dm, Vec3::new(40.0, 5.0, 0.0)), 100.0);
        assert_eq!(ph.gravity_at(&dm, Vec3::new(40.0, 20.0, 0.0)), 0.0);
        assert!((ph.gravity_at(&dm, Vec3::ZERO) - 196.2).abs() < 0.01);
        // Zrušená zóna věc pustí na zem.
        dm.destroy(still);
        run(&mut dm, &mut ph, 90);
        assert!((y(&dm, float) - 2.0).abs() < 0.2, "po zrušení zóny spadne: {}", y(&dm, float));
    }

    #[test]
    fn gravity_change_wakes_parts_and_terrain_holds_them() {
        let (mut dm, mut ph) = (Dm::new(), Physics::new(false));
        dm.sculpt(|t| t.block(CF::xyz(0.0, -10.0, 0.0), Vec3::new(80.0, 20.0, 80.0), Some(1)));
        let b = stuff(&mut dm, Vec3::new(3.0, 12.0, 5.0), "Wood");
        let touches = run(&mut dm, &mut ph, 300);
        let y = |dm: &Dm| dm.get(b).unwrap().cf().p.y;
        assert!((y(&dm) - 2.0).abs() < 1.3, "leží na terénu, y={}", y(&dm));
        let land = dm.service(Class::Terrain);
        assert!(touches.iter().any(|t| t.2 && [t.0, t.1].contains(&land)));
        let ws = dm.workspace();
        dm.put(ws, Prop::Gravity, Value::Num(-20.0));
        run(&mut dm, &mut ph, 60);
        assert!(y(&dm) > 6.0, "záporná gravitace díl zvedne, y={}", y(&dm));
        // Zasypaný díl se vrátí na povrch.
        dm.put(ws, Prop::Gravity, Value::Num(196.2));
        run(&mut dm, &mut ph, 200);
        dm.sculpt(|t| t.ball(Vec3::new(3.0, 4.0, 5.0), 24.0, Some(1)));
        run(&mut dm, &mut ph, 200);
        assert!(y(&dm) > 24.0, "y={}", y(&dm));
    }
}
