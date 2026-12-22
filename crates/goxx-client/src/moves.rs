//! Pohyby emotů: natočení kloubů postavy v čase.

use goxx_core::{Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Natočení kloubů. Končetiny mají (dopředu, do strany); do strany je kladné ven od těla. První je levá.
#[derive(Clone, Copy, Default)]
pub struct Rig {
    pub lift: Vec3,
    /// Otočení celého těla (předklon je záporný) v radiánech.
    pub turn: Vec3,
    /// Předklon trupu v pase, nohy zůstávají stát.
    pub bend: f32,
    pub head: Vec3,
    pub arm: [[f32; 2]; 2],
    pub leg: [[f32; 2]; 2],
}

impl Rig {
    pub fn mix(&self, to: &Rig, t: f32) -> Rig {
        let f = |a: f32, b: f32| a + (b - a) * t;
        let pair = |a: [[f32; 2]; 2], b: [[f32; 2]; 2]| [0, 1].map(|i| [0, 1].map(|j| f(a[i][j], b[i][j])));
        Rig { lift: self.lift.lerp(to.lift, t), turn: self.turn.lerp(to.turn, t), bend: f(self.bend, to.bend), head: self.head.lerp(to.head, t), arm: pair(self.arm, to.arm), leg: pair(self.leg, to.leg) }
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Náběh a doběh pohybu dlouhého `len`: 0 → 1 → 0.
fn hump(t: f32, len: f32, ramp: f32) -> f32 {
    ease(t / ramp) * ease((len - t) / ramp)
}
/// Pravidelné střídání −1 a 1 s krátkým přejezdem.
fn snap(x: f32) -> f32 {
    (x.sin() * 3.0).clamp(-1.0, 1.0)
}

/// Poloha těla v čase `t` od začátku emotu; `None` = emote neznám.
pub fn pose(cmd: &str, t: f32) -> Option<Rig> {
    let mut r = Rig::default();
    let both = |f: f32, s: f32| [[f, s], [f, s]];
    match cmd {
        // Houpání do stran s pěstmi střídavě vepředu.
        "dance" => {
            let s = (t * 6.4).sin();
            r.lift = vec3(s * 0.22, s.abs() * 0.16, 0.0);
            r.turn = vec3(0.0, s * 0.28, -s * 0.07);
            r.head = vec3((t * 12.8).cos() * 0.07, -s * 0.15, 0.0);
            r.arm = [[1.45 + s * 0.85, 0.18], [1.45 - s * 0.85, 0.18]];
            r.leg = [[s * 0.28, 0.06], [-s * 0.28, 0.06]];
        }
        // Ruce nad hlavou a jednou za čtyři sekundy otočka.
        "dance2" => {
            let s = (t * 5.6).sin();
            r.lift = vec3(s * 0.18, (t * 5.6).cos().abs() * 0.14, 0.0);
            r.turn = vec3(0.0, TAU * ease((t % 4.0 - 3.0) / 0.9), s * 0.09);
            r.head = vec3(0.12, 0.0, s * 0.12);
            r.arm = [[0.0, 2.7 + s * 0.35], [0.0, 2.7 - s * 0.35]];
            r.leg = [[0.0, 0.1 + s * 0.08], [0.0, 0.1 - s * 0.08]];
        }
        // Disko: pravá ruka šikmo nahoru a dolů, levá v bok.
        "dance3" => {
            let k = snap(t * 5.2) * 0.5 + 0.5;
            r.lift = vec3((k - 0.5) * 0.3, (t * 10.4).sin().abs() * 0.08, 0.0);
            r.turn = vec3(0.0, (0.5 - k) * 0.5, (k - 0.5) * -0.16);
            r.head = vec3(k * 0.16, (0.5 - k) * 0.5, 0.0);
            r.arm = [[-0.35, 0.62], [0.55 + k * 0.25, -0.5 + k * 2.9]];
            r.leg = [[0.0, 0.14], [0.22 * (1.0 - k), 0.18 + k * 0.16]];
        }
        // Skákavý tanec s vykopáváním.
        "dance4" => {
            let s = (t * 6.0).sin();
            r.lift = vec3(0.0, s.abs() * 0.42, 0.0);
            r.turn = vec3(0.1, (t * 1.5).sin() * 0.45, 0.0);
            r.arm = [[0.5 - s * 0.5, 0.95 + s.abs() * 0.3], [0.5 + s * 0.5, 0.95 + s.abs() * 0.3]];
            r.leg = [[s.max(0.0) * 1.05, 0.05], [(-s).max(0.0) * 1.05, 0.05]];
        }
        "wave" => {
            let k = hump(t, 2.6, 0.3);
            r.arm[1] = [0.0, k * (2.65 + (t * 10.0).sin() * 0.28)];
            r.head = vec3(0.03, 0.0, k * -0.09);
        }
        "cheer" => {
            let k = hump(t, 2.6, 0.25);
            r.lift.y = k * (t * 7.0).sin().abs() * 0.75;
            r.arm = both(0.0, k * (2.6 + (t * 14.0).sin() * 0.2));
            r.leg = [[k * 0.15, k * 0.1], [-k * 0.15, k * 0.1]];
            r.head.x = k * 0.2;
        }
        "clap" => {
            let k = hump(t, 2.8, 0.25);
            r.arm = both(k * 1.42, k * (-0.42 + (t * 11.0).sin().abs() * 0.4));
            r.head.x = k * 0.05;
        }
        "laugh" => {
            let k = hump(t, 2.4, 0.25);
            let shake = (t * 19.0).sin();
            r.bend = k * (-0.18 + shake * 0.06);
            r.lift.y = k * shake.abs() * 0.05;
            r.arm = both(k * 0.85, k * -0.36);
            r.head = vec3(k * (0.3 + shake * 0.07), 0.0, 0.0);
        }
        "point" => {
            let k = hump(t, 2.6, 0.22);
            r.arm = [[k * -0.3, k * 0.55], [k * 1.57, 0.0]];
            r.turn.y = k * 0.12;
            r.leg[1][0] = k * 0.12;
        }
        "bow" => {
            let k = hump(t, 2.2, 0.55);
            r.bend = -k * 0.85;
            r.arm = [[-k * 0.6, k * 0.25], [k * 1.0, -k * 0.5]];
            r.head.x = -k * 0.15;
        }
        "salute" => {
            let k = hump(t, 2.2, 0.2);
            r.arm[1] = [k * 2.66, k * -0.7];
            r.head.x = k * 0.06;
        }
        "shrug" => {
            let k = hump(t, 1.8, 0.35);
            r.arm = both(k * 0.45, k * 0.8);
            r.lift.y = k * 0.06;
            r.head = vec3(0.0, 0.0, k * 0.2);
        }
        // Hranaté pohyby po krocích.
        "robot" => {
            let step = t * 2.4;
            let (n, k) = (step.floor() as usize, ease((step.fract() - 0.55) / 0.2));
            let arms = [[[FRAC_PI_2, 0.0], [0.0, 0.0]], [[FRAC_PI_2, 0.0], [FRAC_PI_2, 0.0]], [[0.0, FRAC_PI_2], [FRAC_PI_2, 0.0]], [[0.0, FRAC_PI_2], [0.0, FRAC_PI_2]], [[0.0, 0.0], [2.4, 0.0]], [[0.0, 0.0], [0.0, 0.0]]];
            let side = [0.0, 0.45, 0.45, -0.45, 0.0, -0.3];
            let at = |n: usize| Rig { arm: arms[n % 6], turn: vec3(0.0, side[n % 6], 0.0), head: vec3(0.0, -side[(n + 1) % 6], 0.0), ..Rig::default() };
            r = at(n).mix(&at(n + 1), k);
        }
        "think" => {
            r.arm = [[0.95, -0.62], [2.02, -0.92]];
            r.head = vec3(-0.12 + (t * 1.3).sin() * 0.04, (t * 0.7).sin() * 0.16, -0.08);
            r.lift.x = (t * 0.9).sin() * 0.05;
        }
        "sit" => {
            r.lift.y = -1.52;
            r.leg = [[FRAC_PI_2, 0.16], [FRAC_PI_2, 0.16]];
            r.arm = [[-0.55, 0.22], [-0.55, 0.22]];
            r.turn.x = 0.14;
            r.lift.y -= 0.02;
            r.head = vec3(-0.08 + (t * 1.1).sin() * 0.03, (t * 0.5).sin() * 0.25, 0.0);
        }
        "sleep" => {
            r.lift = vec3(0.0, -2.02, 0.4);
            r.turn.x = FRAC_PI_2;
            r.arm = [[0.12 + (t * 1.6).sin() * 0.04, 0.2], [0.6, -0.42 + (t * 1.6).sin() * 0.03]];
            r.leg = [[0.0, 0.1], [0.0, 0.14]];
            r.head.y = 0.35;
        }
        _ => return None,
    }
    debug_assert!(r.turn.is_finite() && r.arm.iter().chain(&r.leg).flatten().all(|v| v.abs() <= PI + 0.2));
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use goxx_core::emote::EMOTES;

    #[test]
    fn every_emote_moves_and_ends_calmly() {
        for e in EMOTES {
            let size = |r: &Rig| r.lift.length() + r.turn.length() + r.bend.abs() + r.head.length() + r.arm.iter().chain(&r.leg).flatten().map(|v| v.abs()).sum::<f32>();
            let len = if e.len > 0.0 { e.len } else { 8.0 };
            let all: Vec<Rig> = (0..=200).map(|i| pose(e.cmd, len * i as f32 / 200.0).unwrap_or_else(|| panic!("{} nemá pohyb", e.cmd))).collect();
            assert!(all.iter().any(|r| size(r) > 0.5), "{} se nehýbe", e.cmd);
            if e.len > 0.0 {
                assert!(size(&all[0]) < 0.1 && size(&all[200]) < 0.1, "{} začíná nebo končí skokem", e.cmd);
            }
        }
        assert!(pose("nic", 0.0).is_none());
    }
}
