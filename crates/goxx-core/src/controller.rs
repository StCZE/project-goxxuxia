//! Pohyb postavy. Běží na klientovi hráče (vlastní postava reaguje okamžitě) a v testech.

use crate::dm::{Class, Dm, Id, Prop};
use crate::math::CF;
use crate::physics::{CHAR_HEIGHT, Physics, ROOT_HEIGHT};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

const STEP: f32 = 1.35;
const RADIUS: f32 = 0.9;
const HALF: f32 = (CHAR_HEIGHT - STEP) * 0.5 - RADIUS;
const CENTER: f32 = STEP + HALF + RADIUS;
const SNAP: f32 = 0.6;
const MIN_GROUND_NY: f32 = 0.6;
/// O kolik je plovoucí postava ponořená a od jaké hloubky se dá plavat.
const DRAFT: f32 = 3.9;
const DEEP: f32 = 3.3;
/// Při menší gravitaci (nahoru i dolů) se postava ve vzduchu vznáší a letí, kam míří.
const WEIGHTLESS: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CharState {
    #[default]
    Idle,
    Run,
    Jump,
    Fall,
    Climb,
    Dead,
    Sit,
    Swim,
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Vodorovný směr pohybu ve světě, délka nejvýš 1.
    pub dir: Vec3,
    pub jump: bool,
    /// Potápění a vynoření podle sklonu pohledu (−1 dolů, 1 nahoru), platí jen ve vodě.
    pub dive: f32,
    /// Plyn (1 vpřed, −1 vzad) a volant (1 doleva) pro řízení auta.
    pub throttle: f32,
    pub steer: f32,
}

/// Co se v kroku stalo (pro zvuky a efekty).
#[derive(Clone, Copy, Default, Debug)]
pub struct StepEvents {
    pub jumped: bool,
    pub landed: Option<f32>,
    pub sprung: bool,
    /// Rychlost, jakou postava dopadla do vody.
    pub splash: Option<f32>,
}

pub struct Controller {
    pub feet: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub state: CharState,
    pub grounded: bool,
    pub ground: Option<Id>,
    pub walk_speed: f32,
    pub jump_power: f32,
    pub gravity: f32,
    /// Vyhlazení výšky při chůzi do schodů (přičíst k vykreslené poloze).
    pub step_offset: f32,
    ground_cf: CF,
    thrown: bool,
    climb_normal: Option<Vec3>,
    climb_cooldown: f32,
    swimming: bool,
    /// Po výskoku z vody chvíli platí běžný let.
    leap: f32,
}

pub fn turn_towards(from: f32, to: f32, max: f32) -> f32 {
    let mut d = (to - from) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    from + d.clamp(-max, max)
}

impl Controller {
    pub fn new(root: CF) -> Self {
        let l = root.look();
        Controller {
            feet: root.p - Vec3::Y * ROOT_HEIGHT,
            vel: Vec3::ZERO,
            yaw: (-l.x).atan2(-l.z),
            state: CharState::Fall,
            grounded: false,
            ground: None,
            walk_speed: 16.0,
            jump_power: 50.0,
            gravity: 196.2,
            step_offset: 0.0,
            ground_cf: CF::IDENTITY,
            thrown: false,
            climb_normal: None,
            climb_cooldown: 0.0,
            swimming: false,
            leap: 0.0,
        }
    }
    pub fn root(&self) -> CF {
        CF::yaw(self.feet + Vec3::Y * ROOT_HEIGHT, self.yaw)
    }
    pub fn teleport(&mut self, root: CF) {
        let keep = (self.walk_speed, self.jump_power, self.gravity);
        *self = Controller::new(root);
        (self.walk_speed, self.jump_power, self.gravity) = keep;
    }
    /// Odhodí postavu (výbuch, katapult).
    pub fn launch(&mut self, v: Vec3) {
        self.vel += v;
        self.thrown = true;
        self.grounded = false;
        self.ground = None;
        self.climb_normal = None;
        self.feet.y += 0.05;
    }

    fn probe_ground(&self, ph: &Physics, top: f32, bottom: f32) -> Option<(f32, Id)> {
        let mut best: Option<(f32, Id)> = None;
        for i in 0..9 {
            let off = if i == 0 {
                Vec3::ZERO
            } else {
                let a = (i - 1) as f32 * TAU / 8.0;
                Vec3::new(a.cos(), 0.0, a.sin()) * RADIUS * 0.8
            };
            let from = Vec3::new(self.feet.x, top, self.feet.z) + off;
            let Some(h) = ph.raycast(from, Vec3::NEG_Y, top - bottom, true, &|_| false) else { continue };
            if h.dist < 1e-3 || h.normal.y < MIN_GROUND_NY {
                continue;
            }
            // Na svahu dopočítá výšku pod středem postavy.
            let y = h.point.y + (h.normal.x * off.x + h.normal.z * off.z) / h.normal.y;
            if best.is_none_or(|b| y > b.0) {
                best = Some((y, h.id));
            }
        }
        best
    }

    fn find_truss(&self, dm: &Dm, ph: &Physics, dir: Vec3) -> Option<Vec3> {
        [0.4, 2.0, 3.4].iter().find_map(|y| {
            let h = ph.raycast(self.feet + Vec3::Y * *y, dir, RADIUS + 0.7, true, &|_| false)?;
            (dm.class(h.id) == Some(Class::TrussPart)).then_some(h.normal)
        })
    }

    /// Plavání: bez pokynu postava drží hlavu nad hladinou, jinak plave tam, kam míří.
    fn swim(&mut self, ph: &Physics, input: Input, dir: Vec3, deep: f32, dt: f32) {
        self.grounded = false;
        self.ground = None;
        self.climb_normal = None;
        self.thrown = false;
        self.step_offset = 0.0;
        let speed = self.walk_speed * 0.8;
        let top = deep < DRAFT + 0.5;
        let c = Vec3::Y * CENTER;
        let up = if input.jump { 1.0 } else { input.dive.clamp(-1.0, 1.0) };
        // U břehu nebo mola mezerník postavu vyhoupne ven.
        if input.jump && top && dir != Vec3::ZERO {
            let wall = [0.6, 2.0, 3.6].iter().any(|y| ph.raycast(self.feet + Vec3::Y * *y, dir, RADIUS + 1.0, true, &|_| false).is_some());
            if wall {
                self.vel = dir * self.walk_speed * 0.6 + Vec3::Y * self.jump_power * 0.9;
                self.leap = 0.45;
                self.state = CharState::Jump;
                return;
            }
        }
        // Tělo samo stoupá k hladině, při plavání vpřed pomaleji, aby šlo prohlížet dno.
        let rest = ((deep - DRAFT) * 3.0).clamp(-6.0, if dir == Vec3::ZERO { 6.0 } else { 4.5 });
        let vy = if up < -0.05 {
            up * speed
        } else if up > 0.05 {
            // Na hladině se nahoru dál nepluje.
            (up * speed).min(((deep - DRAFT + 0.5) * 4.0).max(-3.0))
        } else {
            rest
        };
        let flat = dir * speed * (1.0 - 0.5 * up.abs().min(1.0));
        let want = Vec3::new(flat.x, vy, flat.z);
        self.vel += (want - self.vel) * (1.0 - (-6.0 * dt).exp());
        let (at, normals) = ph.slide_capsule(self.feet + c, HALF, RADIUS, self.vel * dt);
        self.feet = at - c;
        for n in normals {
            let into = self.vel.dot(n);
            if into < 0.0 {
                self.vel -= n * into;
            }
        }
        // Spodek kapsle je nad chodidly, tak se u dna drží odstup zvlášť.
        if let Some((y, _)) = self.probe_ground(ph, self.feet.y + STEP + 0.4, self.feet.y - 0.05) {
            if self.feet.y < y {
                self.feet.y += (y - self.feet.y).min(14.0 * dt);
                self.vel.y = self.vel.y.max(0.0);
            }
        }
        if dir.length_squared() > 0.01 {
            self.yaw = turn_towards(self.yaw, (-dir.x).atan2(-dir.z), 8.0 * dt);
        }
        self.state = CharState::Swim;
    }

    pub fn step(&mut self, dm: &Dm, ph: &Physics, input: Input, dt: f32) -> StepEvents {
        let mut ev = StepEvents::default();
        if self.state == CharState::Dead {
            return ev;
        }
        let dir = Vec3::new(input.dir.x, 0.0, input.dir.z).clamp_length_max(1.0);
        self.climb_cooldown = (self.climb_cooldown - dt).max(0.0);

        // Pohyb s pohyblivou plošinou a jezdícím pásem.
        let mut belt = Vec3::ZERO;
        if let Some(g) = self.ground.and_then(|g| dm.get(g)) {
            let now = g.cf();
            if !now.close_to(&self.ground_cf) && now.p.distance(self.ground_cf.p) < 12.0 {
                let d = now * self.ground_cf.inverse();
                self.feet = d.point(self.feet);
                let l = d.r * Vec3::NEG_Z;
                self.yaw += (-l.x).atan2(-l.z);
            }
            self.ground_cf = now;
            if g.bool(Prop::Anchored) {
                belt = g.v3(Prop::Velocity);
            }
        }
        let c = Vec3::Y * CENTER;
        if dm.terrain.buried(self.feet + c) {
            // Terén postavu zasypal (kopání, štětec): vynese ji na povrch.
            self.feet = dm.terrain.surface_above(self.feet + c);
            self.vel = Vec3::ZERO;
        }
        self.feet = ph.push_out(self.feet + c, HALF, RADIUS) - c;

        // Voda: hloubka od chodidel k hladině.
        self.leap = (self.leap - dt).max(0.0);
        let level = ph.surface(dm, self.feet, 1.0, 0.0);
        let deep = level.map_or(0.0, |l| l - self.feet.y);
        let swim = self.leap == 0.0 && deep > if self.swimming { DEEP - 0.6 } else { DEEP } && !(self.grounded && deep < DEEP);
        if swim && !self.swimming && self.vel.y < -12.0 {
            ev.splash = Some(-self.vel.y);
        }
        self.swimming = swim;
        if swim {
            self.swim(ph, input, dir, deep, dt);
            return ev;
        }

        // Šplhání po žebříku.
        let toward = self.climb_normal.map(|n| -n).unwrap_or(dir);
        let truss = if self.climb_cooldown == 0.0 && toward != Vec3::ZERO {
            self.find_truss(dm, ph, toward.normalize())
        } else {
            None
        };
        let climbing = match truss {
            Some(n) => {
                let push = dir.dot(-n);
                if (self.grounded && push < 0.3) || self.thrown { None } else { Some((n, push)) }
            }
            None => None,
        };
        if let Some((n, push)) = climbing {
            self.climb_normal = Some(n);
            self.grounded = false;
            self.ground = None;
            let v = if push > 0.3 { 1.0 } else if push < -0.3 { -1.0 } else { 0.0 };
            self.vel = Vec3::new(0.0, v * self.walk_speed * 0.7, 0.0) - n * 2.0;
            self.yaw = turn_towards(self.yaw, n.x.atan2(n.z), 14.0 * dt);
            if input.jump {
                self.vel = n * self.walk_speed + Vec3::Y * self.jump_power * 0.7;
                self.climb_normal = None;
                self.climb_cooldown = 0.35;
                ev.jumped = true;
            }
        } else {
            if self.climb_normal.take().is_some() && self.vel.y > 0.0 && dir != Vec3::ZERO {
                // Přehoupnutí přes horní hranu.
                self.vel = dir * self.walk_speed + Vec3::Y * 26.0;
                self.climb_cooldown = 0.25;
            }
            let target = dir * self.walk_speed + Vec3::new(belt.x, 0.0, belt.z);
            let accel = if self.thrown { 30.0 } else if self.grounded { 260.0 } else { 150.0 };
            let cur = Vec3::new(self.vel.x, 0.0, self.vel.z);
            let d = (target - cur).clamp_length_max(accel * dt);
            self.vel.x += d.x;
            self.vel.z += d.z;
            if self.grounded && input.jump {
                self.vel.y = self.jump_power;
                self.grounded = false;
                self.ground = None;
                ev.jumped = true;
            }
            if self.grounded && self.gravity < -WEIGHTLESS {
                // Gravitace táhne vzhůru, na zemi se postava neudrží.
                self.vel.y = 1.0;
                self.grounded = false;
                self.ground = None;
            }
            if !self.grounded {
                self.vel.y = (self.vel.y - self.gravity * dt).clamp(-260.0, 260.0);
                if self.gravity.abs() < WEIGHTLESS && !self.thrown {
                    // Ve stavu beztíže se letí jako ve vodě: mezerník nahoru, pohled dolů dolů.
                    let up = if input.jump { 1.0 } else { input.dive.clamp(-1.0, 1.0) };
                    self.vel.y += (up * self.walk_speed * 0.8 - self.vel.y) * (1.0 - (-1.6 * dt).exp());
                }
            }
        }

        // Posun těla s klouzáním.
        let before = self.feet;
        let was_grounded = self.grounded;
        let (at, normals) = ph.slide_capsule(self.feet + c, HALF, RADIUS, self.vel * dt);
        self.feet = at - c;
        for n in normals {
            let into = self.vel.dot(n);
            if into < 0.0 && !(was_grounded && n.y > 0.0) {
                self.vel -= n * into;
            }
        }

        // Země pod nohama.
        self.grounded = false;
        if self.vel.y <= 0.01 && self.climb_normal.is_none_or(|_| self.vel.y < 0.0) {
            let top = before.y.max(self.feet.y) + STEP;
            let reach = if was_grounded { SNAP } else { 0.05 };
            if let Some((y, id)) = self.probe_ground(ph, top, self.feet.y - SNAP) {
                if self.feet.y <= y + reach {
                    let impact = -self.vel.y;
                    if was_grounded {
                        self.step_offset += self.feet.y - y;
                    }
                    self.feet.y = y;
                    let spring = dm.get(id).map(|i| i.num(Prop::Elasticity)).unwrap_or(0.0);
                    if spring >= 1.0 && !was_grounded {
                        self.vel.y = 90.0 * spring;
                        ev.sprung = true;
                    } else {
                        if !was_grounded {
                            ev.landed = Some(impact);
                        }
                        self.vel.y = 0.0;
                        self.grounded = true;
                        self.thrown = false;
                        self.climb_normal = None;
                        if self.ground != Some(id) {
                            self.ground = Some(id);
                            self.ground_cf = dm.get(id).map(|i| i.cf()).unwrap_or_default();
                        }
                    }
                }
            }
        }
        if !self.grounded {
            self.ground = None;
        }
        self.step_offset = (self.step_offset * (-14.0 * dt).exp()).clamp(-2.0, 2.0);

        if dir.length_squared() > 0.01 && self.climb_normal.is_none() {
            self.yaw = turn_towards(self.yaw, (-dir.x).atan2(-dir.z), 14.0 * dt);
        }
        self.state = if self.climb_normal.is_some() {
            CharState::Climb
        } else if self.grounded {
            if dir.length_squared() > 0.01 { CharState::Run } else { CharState::Idle }
        } else if self.vel.y > 0.0 {
            CharState::Jump
        } else {
            CharState::Fall
        };
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dm::Value;

    struct Sim {
        dm: Dm,
        ph: Physics,
        c: Controller,
    }
    fn sim(parts: &[(Vec3, Vec3)]) -> Sim {
        let mut dm = Dm::new();
        let ws = dm.workspace();
        for (p, s) in parts {
            let id = dm.create_in(Class::Part, "P", ws);
            dm.put(id, Prop::CFrame, Value::CF(CF::at(*p)));
            dm.put(id, Prop::Size, Value::V3(*s));
            dm.put(id, Prop::Anchored, Value::Bool(true));
        }
        let mut ph = Physics::new(true);
        let ch = std::mem::take(&mut dm.changes);
        ph.sync(&dm, &ch);
        ph.refresh_queries();
        Sim { dm, ph, c: Controller::new(CF::xyz(0.0, 6.0, 0.0)) }
    }
    impl Sim {
        fn run(&mut self, dir: Vec3, jump: bool, t: f32) {
            for _ in 0..(t * 60.0) as u32 {
                let ch = std::mem::take(&mut self.dm.changes);
                self.ph.sync(&self.dm, &ch);
                self.ph.refresh_queries();
                self.c.step(&self.dm, &self.ph, Input { dir, jump, ..Input::default() }, 1.0 / 60.0);
            }
        }
    }
    const FLOOR: (Vec3, Vec3) = (Vec3::new(0.0, -1.0, 0.0), Vec3::new(200.0, 2.0, 200.0));

    #[test]
    fn walks_at_walk_speed_and_stands_on_floor() {
        let mut s = sim(&[FLOOR]);
        s.run(Vec3::ZERO, false, 1.0);
        assert!(s.c.grounded && s.c.feet.y.abs() < 0.01, "{:?}", s.c.feet);
        s.run(Vec3::X, false, 2.0);
        assert!((s.c.feet.x - 32.0).abs() < 2.0, "x={}", s.c.feet.x);
        assert_eq!(s.c.state, CharState::Run);
    }

    #[test]
    fn flies_without_gravity_and_returns_with_it() {
        let mut s = sim(&[FLOOR]);
        s.run(Vec3::ZERO, false, 1.0);
        s.c.gravity = 0.0;
        s.run(Vec3::ZERO, false, 1.0);
        assert!(s.c.grounded, "bez pokynu stojí na zemi");
        s.run(Vec3::X, true, 2.0);
        let top = s.c.feet.y;
        assert!(top > 20.0 && s.c.feet.x > 20.0, "{:?}", s.c.feet);
        s.run(Vec3::ZERO, false, 4.0);
        let rest = s.c.feet.y;
        s.run(Vec3::ZERO, false, 1.0);
        assert!((s.c.feet.y - rest).abs() < 0.2, "bez pokynu zůstane viset");
        for _ in 0..90 {
            s.c.step(&s.dm, &s.ph, Input { dive: -1.0, ..Input::default() }, 1.0 / 60.0);
        }
        assert!(s.c.feet.y < rest - 8.0, "pohledem dolů se klesá");
        s.c.gravity = 196.2;
        s.run(Vec3::ZERO, false, 3.0);
        assert!(s.c.grounded && s.c.feet.y.abs() < 0.01);
        s.c.gravity = -40.0;
        s.run(Vec3::ZERO, false, 1.0);
        assert!(s.c.feet.y > 10.0, "záporná gravitace zvedne i stojící postavu");
    }

    #[test]
    fn jump_height_is_about_six_studs() {
        let mut s = sim(&[FLOOR]);
        s.run(Vec3::ZERO, false, 1.0);
        s.run(Vec3::ZERO, true, 1.0 / 60.0 + 0.001);
        let mut top: f32 = 0.0;
        for _ in 0..60 {
            s.run(Vec3::ZERO, false, 0.0167);
            top = top.max(s.c.feet.y);
        }
        assert!(top > 5.4 && top < 6.8, "top={top}");
        assert!(s.c.grounded);
    }

    #[test]
    fn wall_blocks_but_steps_do_not() {
        let wall = (Vec3::new(10.0, 5.0, 0.0), Vec3::new(2.0, 10.0, 40.0));
        let mut s = sim(&[FLOOR, wall]);
        s.run(Vec3::X, false, 2.0);
        assert!(s.c.feet.x < 8.3 && s.c.feet.x > 7.5, "x={}", s.c.feet.x);
        s.run(Vec3::new(0.7, 0.0, 0.7), false, 1.0);
        assert!(s.c.feet.z > 6.0, "klouže podél zdi, z={}", s.c.feet.z);

        let mut parts = vec![FLOOR];
        for i in 0..6 {
            let h = 1.0 + i as f32;
            parts.push((Vec3::new(8.0 + 2.0 * i as f32, h * 0.5, 0.0), Vec3::new(2.0, h, 20.0)));
        }
        let mut s = sim(&parts);
        s.run(Vec3::X, false, 1.2);
        assert!(s.c.feet.y > 4.5, "vyšel schody, y={}", s.c.feet.y);
    }

    #[test]
    fn stands_on_narrow_ledge_and_rides_platform() {
        let mut s = sim(&[(Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, 2.0, 1.0))]);
        s.run(Vec3::ZERO, false, 1.0);
        assert!(s.c.grounded);
        let id = s.dm.children(s.dm.workspace())[0];
        for i in 0..120 {
            s.dm.put(id, Prop::CFrame, Value::CF(CF::xyz(i as f32 * 0.1, -1.0 + i as f32 * 0.05, 0.0)));
            s.run(Vec3::ZERO, false, 0.0167);
        }
        assert!(s.c.grounded && (s.c.feet.x - 11.9).abs() < 0.3 && s.c.feet.y > 5.5, "{:?}", s.c.feet);
    }

    fn sea(s: &mut Sim, level: f64) {
        let t = s.dm.service(Class::Terrain);
        for (p, v) in [(Prop::WaterEnabled, Value::Bool(true)), (Prop::WaterLevel, Value::Num(level)), (Prop::WaveSize, Value::Num(0.0))] {
            s.dm.put(t, p, v);
        }
    }

    #[test]
    fn swims_dives_and_climbs_out() {
        let shore = (Vec3::new(40.0, 4.0, 0.0), Vec3::new(20.0, 10.0, 60.0));
        let mut s = sim(&[(Vec3::new(0.0, -21.0, 0.0), Vec3::new(200.0, 2.0, 200.0)), shore]);
        sea(&mut s, 8.0);
        s.c.feet = Vec3::new(0.0, 30.0, 0.0);
        s.run(Vec3::ZERO, false, 4.0);
        assert_eq!(s.c.state, CharState::Swim);
        assert!((s.c.feet.y - (8.0 - DRAFT)).abs() < 0.2, "hlava nad vodou, y={}", s.c.feet.y);
        // Potopí se ke dnu a zase vyplave.
        for _ in 0..180 {
            s.c.step(&s.dm, &s.ph, Input { dive: -1.0, ..Input::default() }, 1.0 / 60.0);
        }
        assert!(s.c.feet.y < -19.0 && s.c.feet.y > -20.3, "y={}", s.c.feet.y);
        s.run(Vec3::ZERO, true, 4.0);
        assert!(s.c.feet.y > 3.5, "y={}", s.c.feet.y);
        s.run(Vec3::X, false, 4.0);
        assert!((s.c.feet.x - 28.6).abs() < 1.5 && s.c.state == CharState::Swim, "{:?}", s.c.feet);
        s.run(Vec3::X, true, 1.2);
        assert!(s.c.feet.y > 8.5 && s.c.feet.x > 29.5, "vylezl na břeh {:?} {:?}", s.c.feet, s.c.state);
    }

    #[test]
    fn walks_on_terrain_and_wades_in_shallow_water() {
        use crate::terrain::{GRASS, SAND};
        let mut s = sim(&[]);
        s.dm.sculpt(|t| t.block(CF::xyz(0.0, -10.0, 0.0), Vec3::new(240.0, 20.0, 120.0), Some(GRASS)));
        // Pozvolný kopec: 20 studů na 80.
        s.dm.sculpt(|t| t.fill(Vec3::new(20.0, 0.0, -40.0), Vec3::new(110.0, 30.0, 40.0), Some(SAND), |p| ((p.x - 20.0) * 0.25).min(20.0) - p.y));
        s.c.feet = Vec3::new(0.0, 6.0, 0.0);
        s.run(Vec3::ZERO, false, 1.0);
        assert!(s.c.grounded && s.c.feet.y.abs() < 0.5, "{:?}", s.c.feet);
        assert_eq!(s.c.ground, Some(s.dm.service(Class::Terrain)));
        s.run(Vec3::X, false, 5.0);
        assert!(s.c.feet.x > 72.0 && (s.c.feet.y - (s.c.feet.x - 20.0) * 0.25).abs() < 1.0, "{:?}", s.c.feet);
        assert_eq!(s.c.state, CharState::Run);
        // Po pás ve vodě se ještě jde po dně.
        s.c.feet = Vec3::new(-20.0, 0.5, 0.0);
        sea(&mut s, 2.4);
        s.run(Vec3::Z, false, 1.0);
        assert!(s.c.state == CharState::Run && s.c.feet.y.abs() < 0.5, "{:?} {:?}", s.c.feet, s.c.state);
        // Zasypaná postava vyleze na povrch.
        let at = s.c.feet;
        s.dm.sculpt(|t| t.ball(at + Vec3::Y * 2.0, 16.0, Some(GRASS)));
        s.run(Vec3::ZERO, false, 0.5);
        assert!(s.c.feet.y > 14.0, "{:?}", s.c.feet);
    }

    #[test]
    fn climbs_truss() {
        let mut s = sim(&[FLOOR, (Vec3::new(9.0, 9.0, 0.0), Vec3::new(8.0, 20.0, 10.0))]);
        let ws = s.dm.workspace();
        let t = s.dm.create_in(Class::TrussPart, "T", ws);
        s.dm.put(t, Prop::CFrame, Value::CF(CF::xyz(4.0, 9.5, 0.0)));
        s.dm.put(t, Prop::Size, Value::V3(Vec3::new(2.0, 19.0, 2.0)));
        let mut on_top = false;
        for _ in 0..150 {
            s.run(Vec3::X, false, 0.0167);
            on_top |= s.c.grounded && (s.c.feet.y - 19.0).abs() < 0.1;
        }
        assert!(on_top, "feet={:?} {:?}", s.c.feet, s.c.state);
    }
}
