//! Řízení auta. Počítá ho klient řidiče, takže auto reaguje hned; server hlídá rozumnou rychlost.

use crate::dm::{Class, Dm, Id, Inst, Prop};
use crate::math::CF;
use crate::physics::Physics;
use glam::{Quat, Vec3};
use std::collections::HashSet;

/// Výška obrubníku, který auto přejede.
const CLEAR: f32 = 1.2;
const SNAP: f32 = 0.7;

pub struct Drive {
    pub seat: Id,
    /// Rámec sedačky řidiče, od které se odvíjí celé auto.
    pub cf: CF,
    pub speed: f32,
    pub steer: f32,
    vy: f32,
    yaw: f32,
    pitch: f32,
    roll: f32,
    parts: Vec<(Id, CF)>,
    own: HashSet<Id>,
    lo: Vec3,
    hi: Vec3,
    max: f32,
    torque: f32,
    turn: f32,
    /// Loď pluje po hladině, na souši se sotva hne.
    boat: bool,
}

/// Díly auta: nejbližší model nad sedačkou, pokud v něm je volant. Židle v domě je jen židle, ne celý dům.
pub fn car_parts(dm: &Dm, seat: Id) -> Vec<Id> {
    let wheel = |m: Id| dm.class(seat) == Some(Class::VehicleSeat) || dm.descendants(m).into_iter().any(|d| dm.class(d) == Some(Class::VehicleSeat));
    let Some(m) = dm.ancestor_of_class(seat, Class::Model).filter(|m| wheel(*m)) else { return vec![seat] };
    dm.descendants(m).into_iter().filter(|d| dm.class(*d).is_some_and(|c| c.is_part()) && dm.ancestor_of_class(*d, Class::Tool).is_none()).collect()
}

/// Obal auta v prostoru sedačky.
pub fn extent(dm: &Dm, seat: Id) -> (Vec3, Vec3) {
    let Some(inv) = dm.get(seat).map(|i| i.cf().inverse()) else { return (Vec3::ZERO, Vec3::ZERO) };
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for i in car_parts(dm, seat).into_iter().filter_map(|p| dm.get(p)).filter(|i| i.bool(Prop::CanCollide)) {
        let (c, h) = (inv * i.cf(), i.size() * 0.5);
        let e = (c.r * Vec3::X * h.x).abs() + (c.r * Vec3::Y * h.y).abs() + (c.r * Vec3::Z * h.z).abs();
        lo = lo.min(c.p - e);
        hi = hi.max(c.p + e);
    }
    if lo.is_finite() { (lo, hi) } else { (Vec3::splat(-1.5), Vec3::splat(1.5)) }
}

/// Kde je kořen postavy, která sedí na sedačce.
pub fn sitting(seat: &Inst) -> CF {
    seat.cf() * CF::xyz(0.0, seat.size().y * 0.5 + 1.1, 0.0)
}

fn angles(cf: &CF) -> (f32, f32, f32) {
    let (l, r) = (cf.look(), cf.right());
    ((-l.x).atan2(-l.z), l.y.clamp(-1.0, 1.0).asin(), r.y.clamp(-1.0, 1.0).asin())
}

impl Drive {
    pub fn new(dm: &Dm, seat: Id) -> Option<Drive> {
        let i = dm.get(seat).filter(|i| i.class == Class::VehicleSeat)?;
        let mut d = Drive {
            seat,
            cf: i.cf(),
            speed: 0.0,
            steer: 0.0,
            vy: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            parts: vec![],
            own: HashSet::new(),
            lo: Vec3::ZERO,
            hi: Vec3::ZERO,
            max: 0.0,
            torque: 0.0,
            turn: 0.0,
            boat: false,
        };
        d.refresh(dm);
        d.place(i.cf());
        Some(d)
    }

    /// Znovu načte díly a vlastnosti (auto mohl mezitím změnit skript).
    pub fn refresh(&mut self, dm: &Dm) {
        let Some(i) = dm.get(self.seat) else { return };
        let inv = i.cf().inverse();
        self.parts = car_parts(dm, self.seat).into_iter().filter_map(|p| Some((p, inv * dm.get(p)?.cf()))).collect();
        self.own = self.parts.iter().map(|p| p.0).collect();
        (self.lo, self.hi) = extent(dm, self.seat);
        self.max = i.num(Prop::MaxSpeed).clamp(0.0, 200.0);
        self.torque = i.num(Prop::Torque).clamp(1.0, 300.0);
        self.turn = i.num(Prop::TurnSpeed).clamp(0.1, 6.0);
        self.boat = i.bool(Prop::Floats);
    }
    pub fn owns(&self, part: Id) -> bool {
        self.own.contains(&part)
    }
    /// Polohy všech dílů auta.
    pub fn poses(&self) -> impl Iterator<Item = (Id, CF)> + '_ {
        self.parts.iter().map(|(p, o)| (*p, self.cf * *o))
    }
    /// Auto přesunul server.
    pub fn place(&mut self, cf: CF) {
        self.cf = cf;
        (self.yaw, self.pitch, self.roll) = angles(&cf);
        self.speed = 0.0;
        self.vy = 0.0;
    }
    pub fn velocity(&self) -> Vec3 {
        self.cf.look() * self.speed
    }

    pub fn step(&mut self, dm: &Dm, ph: &Physics, throttle: f32, steer: f32, gravity: f32, dt: f32) {
        let (t, s) = (throttle.clamp(-1.0, 1.0), steer.clamp(-1.0, 1.0));
        // Plyn, brzda a dojezd.
        let v = self.speed;
        let a = if t == 0.0 {
            -v.signum() * (self.torque * 0.45).min(v.abs() / dt)
        } else if t * v < 0.0 {
            t * self.torque * 2.4
        } else {
            t * self.torque * if t > 0.0 { 1.0 } else { 0.7 }
        };
        self.speed = (v + a * dt).clamp(-self.max * 0.4, self.max);
        self.steer += (s - self.steer) * (1.0 - (-9.0 * dt).exp());

        let skip = |id: Id| self.own.contains(&id) || dm.get(id).is_none_or(|i| !i.bool(Prop::Anchored) && i.class != Class::Terrain) || dm.character_of(id).is_some();
        let rot = |yaw: f32, pitch: f32, roll: f32| Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);
        let len = (self.hi.z - self.lo.z).max(2.0);
        let half = (Vec3::new(self.hi.x - self.lo.x, (self.hi.y - self.lo.y - CLEAR).max(0.6), len) * 0.5 - 0.05).max(Vec3::splat(0.2));
        let mid = Vec3::new((self.hi.x + self.lo.x) * 0.5, self.hi.y - half.y, (self.hi.z + self.lo.z) * 0.5);
        let body = |p: Vec3, q: Quat| CF::new(p + q * mid, q);

        let q = rot(self.yaw, self.pitch, self.roll);
        let base = (len * 0.62).max(4.0);
        let rate = (self.speed * (self.steer * 0.6).tan() / base).clamp(-self.turn, self.turn);
        let turned = rot(self.yaw + rate * dt, self.pitch, self.roll);
        let mut now = q;
        if rate != 0.0 && (ph.box_free(&body(self.cf.p, turned), half, &skip) || !ph.box_free(&body(self.cf.p, q), half, &skip)) {
            self.yaw += rate * dt;
            now = turned;
        }

        // Jízda s klouzáním podél překážek.
        let mut p = self.cf.p;
        let mut left = now * Vec3::NEG_Z * self.speed * dt;
        for _ in 0..3 {
            let l = left.length();
            if l < 1e-5 {
                break;
            }
            let dir = left / l;
            let Some((dist, n)) = ph.cast_box(&body(p, now), half, left, &skip) else {
                p += left;
                break;
            };
            p += dir * dist;
            if n.y > 0.6 && !self.boat {
                // Svah: auto po něm vyjede, výšku a náklon doladí kola.
                let rest = dir * (l - dist);
                left = rest - n * rest.dot(n);
                continue;
            }
            let n = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
            let into = dir.dot(n).min(0.0);
            left = dir * (l - dist) - n * into * (l - dist);
            self.speed *= if into < -0.75 { -0.12 } else { 1.0 + into * 0.6 };
            if n == Vec3::ZERO || into < -0.75 {
                break;
            }
        }

        // Kola: čtyři paprsky dolů, z nich výška a náklon.
        let (wx, wz) = ((self.hi.x - self.lo.x) * 0.42, len * 0.36);
        let bottom = Vec3::new(mid.x, self.lo.y, mid.z);
        let wheel = |x: f32, z: f32| {
            let at = p + now * (bottom + Vec3::new(x * wx, 0.0, z * wz));
            let h = ph.raycast(at + Vec3::Y * 2.6, Vec3::NEG_Y, 6.6, true, &|id| skip(id))?;
            (h.dist > 1e-3 && h.normal.y > 0.5 && h.point.y < at.y + CLEAR + 0.4).then_some(h.point.y)
        };
        let w = [wheel(-1.0, -1.0), wheel(1.0, -1.0), wheel(-1.0, 1.0), wheel(1.0, 1.0)];
        let hits: Vec<f32> = w.iter().flatten().copied().collect();
        let want = (hits.len() >= 2).then(|| {
            let low = hits.iter().copied().fold(f32::INFINITY, f32::min) - 0.6;
            let h = w.map(|x| x.unwrap_or(low));
            let (f, b, l, r) = ((h[0] + h[1]) * 0.5, (h[2] + h[3]) * 0.5, (h[0] + h[2]) * 0.5, (h[1] + h[3]) * 0.5);
            ((f + b) * 0.5 - self.lo.y, (f - b).atan2(wz * 2.0), (r - l).atan2(wx * 2.0))
        });
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        if self.boat {
            // Hladina pod přídí, zádí a boky určí výšku i houpání.
            let top = |x: f32, z: f32| ph.surface(dm, p + q * (bottom + Vec3::new(x * wx, 0.0, z * wz)), 60.0, 0.0);
            let s = [top(0.0, -1.0), top(0.0, 1.0), top(-1.0, 0.0), top(1.0, 0.0)];
            let land = hits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if let [Some(f), Some(b), Some(l), Some(r)] = s {
                let y = (f + b + l + r) * 0.25 - self.lo.y - ((self.hi.y - self.lo.y) * 0.3).clamp(0.4, 1.6);
                if y + self.lo.y > land - 0.3 && p.y < y + 3.0 {
                    p.y += (y - p.y) * ease(7.0);
                    self.vy = 0.0;
                    let lift = (self.speed / self.max.max(1.0)).clamp(0.0, 1.0) * 0.05;
                    self.pitch += ((f - b).atan2(wz * 2.0) + lift - self.pitch) * ease(4.0);
                    self.roll += ((r - l).atan2(wx * 2.0) + self.steer * (self.speed / 40.0).clamp(-1.0, 1.0) * 0.12 - self.roll) * ease(4.0);
                    self.cf = CF::new(p, rot(self.yaw, self.pitch, self.roll));
                    return;
                }
            }
            self.speed *= 1.0 - ease(3.0);
        }
        match want {
            Some((y, pitch, roll)) if self.vy <= 0.0 && p.y + self.vy * dt <= y + SNAP => {
                p.y += (y - p.y) * ease(if p.y < y { 26.0 } else { 14.0 });
                self.vy = 0.0;
                self.pitch += (pitch - self.pitch) * ease(12.0);
                self.roll += (roll - self.roll) * ease(12.0);
            }
            _ => {
                self.vy = (self.vy - gravity * dt).clamp(-160.0, 160.0);
                p.y += self.vy * dt;
                self.pitch += (0.0 - self.pitch) * ease(1.5);
                self.roll += (0.0 - self.roll) * ease(1.5);
            }
        }
        self.cf = CF::new(p, rot(self.yaw, self.pitch, self.roll));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dm::Value;

    fn part(dm: &mut Dm, parent: Id, at: Vec3, size: Vec3, class: Class) -> Id {
        let p = dm.create_in(class, "P", parent);
        dm.put(p, Prop::CFrame, Value::CF(CF::at(at)));
        dm.put(p, Prop::Size, Value::V3(size));
        dm.put(p, Prop::Anchored, Value::Bool(true));
        p
    }
    fn world(extra: &[(Vec3, Vec3, f32)]) -> (Dm, Physics, Drive) {
        let mut dm = Dm::new();
        let ws = dm.workspace();
        part(&mut dm, ws, Vec3::new(0.0, -1.0, 0.0), Vec3::new(600.0, 2.0, 600.0), Class::Part);
        for (p, s, tilt) in extra {
            let id = part(&mut dm, ws, *p, *s, Class::Part);
            dm.put(id, Prop::CFrame, Value::CF(CF::at(*p) * CF::angles(*tilt, 0.0, 0.0)));
        }
        let m = dm.create_in(Class::Model, "Auto", ws);
        part(&mut dm, m, Vec3::new(0.0, 1.5, 0.0), Vec3::new(7.0, 2.0, 14.0), Class::Part);
        let seat = part(&mut dm, m, Vec3::new(0.0, 2.8, 0.0), Vec3::new(3.0, 0.6, 3.0), Class::VehicleSeat);
        let mut ph = Physics::new(true);
        let ch = std::mem::take(&mut dm.changes);
        ph.sync(&dm, &ch);
        ph.refresh_queries();
        let d = Drive::new(&dm, seat).unwrap();
        (dm, ph, d)
    }
    fn go(dm: &Dm, ph: &Physics, d: &mut Drive, t: f32, s: f32, secs: f32) {
        for _ in 0..(secs * 60.0) as u32 {
            d.step(dm, ph, t, s, 196.2, 1.0 / 60.0);
        }
    }

    #[test]
    fn drives_brakes_and_turns() {
        let (dm, ph, mut d) = world(&[]);
        go(&dm, &ph, &mut d, 1.0, 0.0, 3.0);
        assert!((d.speed - 50.0).abs() < 0.1 && d.cf.p.z < -90.0 && d.cf.p.x.abs() < 0.01, "{:?}", d.cf.p);
        // Spodek auta (0,5 nad zemí v modelu) dosedne na zem.
        assert!((d.cf.p.y - 2.3).abs() < 0.05, "y={}", d.cf.p.y);
        go(&dm, &ph, &mut d, -1.0, 0.0, 0.7);
        assert!(d.speed.abs() < 6.0, "brzdí {}", d.speed);
        d.place(CF::xyz(0.0, 2.3, 0.0));
        go(&dm, &ph, &mut d, 1.0, 1.0, 1.5);
        assert!(d.cf.look().x < -0.5, "zatáčí doleva: {:?}", d.cf.look());
        go(&dm, &ph, &mut d, 0.0, 0.0, 6.0);
        assert_eq!(d.speed, 0.0);
    }

    #[test]
    fn wall_stops_curb_does_not_and_ramp_tilts() {
        let (dm, ph, mut d) = world(&[(Vec3::new(0.0, 5.0, -60.0), Vec3::new(80.0, 10.0, 2.0), 0.0), (Vec3::new(0.0, 0.3, -25.0), Vec3::new(40.0, 0.6, 10.0), 0.0)]);
        go(&dm, &ph, &mut d, 1.0, 0.0, 4.0);
        assert!(d.cf.p.z > -53.0 && d.cf.p.z < -45.0, "z={} v={}", d.cf.p.z, d.speed);

        let (dm, ph, mut d) = world(&[(Vec3::new(0.0, 0.0, -50.0), Vec3::new(30.0, 1.0, 40.0), 0.25)]);
        let (mut top, mut tilt): (f32, f32) = (0.0, 0.0);
        for _ in 0..240 {
            d.step(&dm, &ph, 1.0, 0.0, 196.2, 1.0 / 60.0);
            (top, tilt) = (top.max(d.cf.p.y), tilt.max(d.cf.look().y));
        }
        assert!(top > 6.0 && tilt > 0.18, "vrchol={top} náklon={tilt}");
        assert!((d.cf.p.y - 2.3).abs() < 0.1 && d.cf.look().y.abs() < 0.02, "dopadlo zpátky na zem: {:?}", d.cf.p);
    }

    #[test]
    fn boat_floats_and_stops_at_the_shore() {
        let (mut dm, mut ph, _) = world(&[(Vec3::new(0.0, 6.0, -160.0), Vec3::new(200.0, 14.0, 40.0), 0.0)]);
        let seat = dm.iter().find(|i| i.class == Class::VehicleSeat).unwrap().id;
        dm.put(seat, Prop::Floats, Value::Bool(true));
        let t = dm.service(Class::Terrain);
        for (p, v) in [(Prop::WaterEnabled, Value::Bool(true)), (Prop::WaterLevel, Value::Num(9.0)), (Prop::WaveSize, Value::Num(0.5))] {
            dm.put(t, p, v);
        }
        let ch = std::mem::take(&mut dm.changes);
        ph.sync(&dm, &ch);
        let mut d = Drive::new(&dm, seat).unwrap();
        d.cf.p.y += 6.0;
        for i in 0..600 {
            ph.time = i as f32 / 60.0;
            d.step(&dm, &ph, 1.0, 0.0, 196.2, 1.0 / 60.0);
        }
        let bottom = d.cf.p.y - 2.3;
        assert!(bottom > 6.5 && bottom < 9.5, "dno lodi {bottom}");
        assert!(d.cf.p.z < -120.0 && d.cf.p.z > -136.0, "stojí u břehu z={}", d.cf.p.z);
    }

    #[test]
    fn car_climbs_a_terrain_hill() {
        let (mut dm, mut ph, mut d) = world(&[]);
        dm.sculpt(|t| t.fill(Vec3::new(-60.0, -8.0, -200.0), Vec3::new(60.0, 40.0, -20.0), Some(0), |p| ((-20.0 - p.z) * 0.35).min(30.0) - p.y));
        let ch = std::mem::take(&mut dm.changes);
        ph.sync(&dm, &ch);
        ph.refresh_queries();
        for _ in 0..240 {
            d.step(&dm, &ph, 1.0, 0.0, 196.2, 1.0 / 60.0);
        }
        let want = ((-20.0 - d.cf.p.z) * 0.35).min(30.0) + 2.8;
        assert!(d.cf.p.z < -80.0 && (d.cf.p.y - want).abs() < 2.5, "{:?}, má být {want}", d.cf.p);
    }
}
