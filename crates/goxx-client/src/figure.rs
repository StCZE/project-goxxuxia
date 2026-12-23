//! Postavička: kostra, animace a předměty z katalogu.

pub use crate::items::*;
use crate::mesh::Mesh;
use crate::moves::{self, Rig};
use crate::render::{Frame, Inst, lin};
use goxx_core::avatar::{Avatar, Outfit};
use goxx_core::controller::CharState;
use goxx_core::{CF, Vec3, math::rgb, vec3};
use std::f32::consts::{FRAC_PI_2, PI};

const MAT_PLASTIC: f32 = 1.0;
const MAT_FACE: f32 = 20.0;
const MAT_SHIRT: f32 = 21.0;
const MAT_PANTS: f32 = 22.0;

/// Vzhled s pracovním oblečením ze hry navrch. Čepice nahradí čepici, brýle a podobné zůstanou.
pub fn dressed(a: &Avatar, outfit: &str) -> Avatar {
    let mut a = a.clone();
    let Some(o) = Outfit::decode(outfit) else { return a };
    let used: Vec<Slot> = o.items.iter().filter_map(|i| item(*i)).map(|i| i.slot).collect();
    a.items.retain(|i| item(*i).is_none_or(|i| !used.contains(&i.slot)));
    a.items.extend(o.items);
    for (to, from) in [(&mut a.torso, o.torso), (&mut a.arms, o.arms), (&mut a.legs, o.legs), (&mut a.shirt_color, o.shirt_color), (&mut a.pants_color, o.pants_color)] {
        *to = from.unwrap_or(*to);
    }
    a.shirt = o.shirt.unwrap_or(a.shirt);
    // Pracovní kalhoty jsou bez vzoru, pokud si ho hra sama neřekne.
    a.pants = o.pants.or(o.legs.map(|_| 0)).unwrap_or(a.pants);
    a.sanitized()
}

/// Stav animace jedné postavy, žije mezi snímky.
#[derive(Clone, Default)]
pub struct Anim {
    phase: f32,
    run: f32,
    air: f32,
    climb: f32,
    hold: f32,
    sit: f32,
    swim: f32,
    /// Sklon těla při plavání (0 = svisle).
    tilt: f32,
    /// Zbývající čas máchnutí nástrojem.
    pub swing: f32,
    time: f32,
    /// Puštěný emote, čas od jeho začátku a jak moc je vidět.
    emote: Option<&'static goxx_core::emote::Emote>,
    since: f32,
    show: f32,
}

pub struct Pose<'a> {
    pub root: CF,
    pub vel: Vec3,
    pub state: CharState,
    pub avatar: &'a Avatar,
    /// Díly drženého nástroje (tvar, rámec vůči ruce, instance).
    pub tool: &'a [(Mesh, CF, Inst)],
    pub alpha: f32,
    /// Příkaz emotu (`dance`), prázdný = žádný.
    pub emote: &'a str,
}

impl Anim {
    pub fn update(&mut self, p: &Pose, dt: f32) {
        let k = |v: &mut f32, to: f32, s: f32| *v += (to - *v) * (1.0 - (-s * dt).exp());
        let speed = vec3(p.vel.x, 0.0, p.vel.z).length();
        self.time += dt;
        self.swing = (self.swing - dt).max(0.0);
        k(&mut self.run, if p.state == CharState::Run { (speed / 16.0).clamp(0.25, 1.35) } else { 0.0 }, 14.0);
        k(&mut self.air, matches!(p.state, CharState::Jump | CharState::Fall) as u8 as f32, 16.0);
        k(&mut self.climb, (p.state == CharState::Climb) as u8 as f32, 16.0);
        k(&mut self.sit, (p.state == CharState::Sit) as u8 as f32, 18.0);
        let swims = p.state == CharState::Swim;
        k(&mut self.swim, swims as u8 as f32, 9.0);
        let to = if swims && p.vel.length() > 2.0 { FRAC_PI_2 - (p.vel.y).atan2(speed.max(0.5)) } else { 0.1 };
        k(&mut self.tilt, to.clamp(0.0, 2.7) * (swims as u8 as f32) * if speed < 2.0 && p.vel.y > 0.0 { 0.0 } else { 1.0 }, 6.0);
        k(&mut self.hold, !p.tool.is_empty() as u8 as f32, 18.0);
        let on = goxx_core::emote::find(p.emote).filter(|_| p.state == CharState::Idle);
        self.since += dt;
        if let Some(e) = on.filter(|e| self.emote.is_none_or(|q| q.cmd != e.cmd)) {
            (self.emote, self.since) = (Some(e), 0.0);
        }
        let shown = on.is_some_and(|e| e.len == 0.0 || self.since < e.len);
        k(&mut self.show, shown as u8 as f32, if shown { 12.0 } else { 16.0 });
        if on.is_none() && self.show < 0.02 {
            self.emote = None;
        }
        self.phase += dt * if self.climb > 0.5 { p.vel.y * 0.75 } else { speed.max(6.0) * 0.62 };
    }

    pub fn draw(&self, p: &Pose, f: &mut Frame) {
        let a = p.avatar;
        let s = self.phase.sin();
        let mix = |x: f32, y: f32, t: f32| x + (y - x) * t;
        let breath = (self.time * 1.8).sin();
        // Úhly končetin: kladné = dopředu/nahoru.
        let mut leg = [s * 0.85 * self.run, -s * 0.85 * self.run];
        let mut arm = [-s * 0.85 * self.run + breath * 0.03, s * 0.85 * self.run - breath * 0.03];
        for (i, l) in leg.iter_mut().enumerate() {
            let dir = if i == 0 { 1.0 } else { -1.0 };
            *l = mix(*l, dir * 0.22, self.air);
            *l = mix(*l, 0.35 + s * dir * 0.5, self.climb);
            *l = mix(*l, FRAC_PI_2, self.sit);
            *l = mix(*l, 0.1 + (self.time * 9.0).sin() * dir * 0.42, self.swim);
        }
        for (i, x) in arm.iter_mut().enumerate() {
            let dir = if i == 0 { 1.0 } else { -1.0 };
            *x = mix(*x, 2.7 + breath * 0.08 * dir, self.air);
            *x = mix(*x, 2.5 - s * dir * 0.45, self.climb);
            *x = mix(*x, 1.05, self.sit);
            // Kraul: ruce se střídají nad hlavou; na místě jen šlapou vodu.
            let lying = (self.tilt / 1.2).clamp(0.0, 1.0);
            let crawl = 1.55 + (self.time * 4.6 + if i == 0 { 0.0 } else { PI }).sin() * 1.45;
            let tread = 0.95 + (self.time * 3.4).sin() * dir * 0.3;
            *x = mix(*x, mix(tread, crawl, lying), self.swim);
        }
        let swing = if self.swing > 0.0 { ((1.0 - self.swing / 0.28) * PI).sin() } else { 0.0 };
        arm[1] = mix(arm[1], FRAC_PI_2 - swing * 1.15 + if swing > 0.0 { 0.5 * (1.0 - swing) } else { 0.0 }, self.hold * (1.0 - self.climb));

        let bob = (self.phase * 2.0).cos().abs() * 0.10 * self.run;
        let out = 0.03 * (1.0 + self.air * 4.0);
        let mut rig = Rig {
            lift: vec3(0.0, bob, 0.0),
            turn: vec3(-0.06 * self.run - self.tilt, 0.0, 0.0),
            bend: 0.0,
            head: vec3(breath * 0.015 + 0.04 * self.run, 0.0, 0.0),
            arm: arm.map(|a| [a, out]),
            leg: leg.map(|l| [l, 0.0]),
        };
        if let Some(m) = self.emote.and_then(|e| moves::pose(e.cmd, self.since)) {
            rig = rig.mix(&m, self.show);
            // Věc v ruce zůstane vepředu.
            rig.arm[1][0] = mix(rig.arm[1][0], arm[1], self.hold);
        }
        let body = p.root * CF::xyz(rig.lift.x, rig.lift.y, rig.lift.z) * CF::angles(rig.turn.x, rig.turn.y, rig.turn.z);
        let top = body * CF::xyz(0.0, -0.6, 0.0) * CF::angles(rig.bend, 0.0, 0.0) * CF::xyz(0.0, 0.6, 0.0);
        let mut put = |m: Mesh, cf: CF, size: Vec3, color: [f32; 3], mat: f32, r: f32, e: [f32; 2]| {
            let mut i = Inst::new(&cf, size, color, mat).round(r).alpha(p.alpha);
            i.extra[1] = e[0];
            i.extra[2] = e[1];
            f.push(m, i);
        };
        let round = Mesh::Round;
        let torso = top * CF::xyz(0.0, 0.4, 0.0);
        let pack = |c: [f32; 3]| {
            let c = lin(c).map(|c| (c.powf(1.0 / 2.2) * 255.0).round() as u32);
            (c[0] | c[1] << 8 | c[2] << 16) as f32
        };
        put(round, torso, vec3(2.0, 2.0, 1.02), a.torso, MAT_SHIRT, 0.13, [a.shirt as f32, pack(a.shirt_color)]);
        // Z kraťasů kouká kůže, ne barva vzoru.
        let pants = [a.pants as f32, pack(if a.pants == SHORTS { a.arms } else { a.pants_color })];
        let head = top * CF::xyz(0.0, 1.42, 0.0) * CF::angles(rig.head.x, rig.head.y, rig.head.z) * CF::xyz(0.0, 0.6, 0.0);
        put(round, top * CF::xyz(0.0, 1.42, 0.0), vec3(0.7, 0.2, 0.6), a.head.map(|c| c * 0.88), MAT_PLASTIC, 0.05, [0.0; 2]);
        put(round, head, vec3(1.26, 1.2, 1.26), a.head, MAT_FACE, 0.32, [a.face as f32, 0.0]);
        for i in 0..2 {
            let x = if i == 0 { -1.0 } else { 1.0 };
            // Paže: kloub v rameni, rukáv v barvě trička.
            let sh = top * CF::xyz(x * 1.5, 1.05, 0.0) * CF::angles(rig.arm[i][0], 0.0, x * rig.arm[i][1]);
            put(round, sh * CF::xyz(0.0, -0.68, 0.0), vec3(0.94, 1.96, 0.94), a.arms, MAT_PLASTIC, 0.14, [0.0; 2]);
            put(round, sh * CF::xyz(0.0, -0.06, 0.0), vec3(1.0, 0.82, 1.0), a.torso, MAT_PLASTIC, 0.14, [0.0; 2]);
            let hip = body * CF::xyz(x * 0.505, -0.6, 0.0) * CF::angles(rig.leg[i][0], 0.0, x * rig.leg[i][1]);
            put(round, hip * CF::xyz(0.0, -0.95, 0.0), vec3(0.97, 1.95, 0.97), a.legs, MAT_PANTS, 0.12, pants);
            put(round, hip * CF::xyz(0.0, -1.78, -0.07), vec3(1.03, 0.42, 1.18), a.legs.map(|c| c * 0.45), MAT_PLASTIC, 0.12, [0.0; 2]);
        }
        // Zvířátko na rameni uhne za záda, když jde levá ruka nahoru.
        let up = ((rig.arm[0][0].abs().max(rig.arm[0][1].abs()) - 0.9) / 0.9).clamp(0.0, 1.0);
        let perch = vec3(mix(-1.38, -0.62, up), mix(1.38, 0.95, up), mix(0.0, 0.78, up));
        for it in a.items.iter().filter_map(|i| item(*i)) {
            let base = match it.slot {
                Slot::Hat => head * CF::xyz(0.0, 0.6, 0.0),
                Slot::Face => head,
                Slot::Back => torso * CF::xyz(0.0, 0.0, 0.5),
                Slot::Neck => top * CF::xyz(0.0, 1.4, 0.0),
                Slot::Shoulder => top * CF::xyz(perch.x, perch.y, perch.z),
            };
            for (m, o, s, r, c, mat) in it.pieces {
                let l = CF::with_euler_deg(Vec3::from(*o), Vec3::from(*r));
                let rr = if *m == Mesh::Round { 0.06 } else { 0.0 };
                put(*m, base * l, Vec3::from(*s), rgb(*c), *mat, rr, [0.0; 2]);
            }
        }
        if !p.tool.is_empty() {
            // Úchop: konec pravé paže; nástroj míří dopředu, jeho +Y vzhůru.
            let sh = top * CF::xyz(1.5, 1.05, 0.0) * CF::angles(rig.arm[1][0], 0.0, 0.0);
            let grip = sh * CF::xyz(0.0, -1.55, 0.0) * CF::angles(-FRAC_PI_2 - 0.35, 0.0, 0.0);
            for (m, l, i) in p.tool {
                let mut i = *i;
                i.place(&(grip * *l));
                i.at[3] *= p.alpha;
                f.push(*m, i);
            }
        }
    }
}
