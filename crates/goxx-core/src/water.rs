//! Voda: vlny moře a hustota materiálů. Stejný vzorec vln má shader, takže lodě sedí na hladině, kterou je vidět.

use crate::dm::{Class, Dm, MATERIALS, Prop};
use glam::Vec2;
use std::f32::consts::TAU;

/// Po této době se vlny opakují, aby čas neztrácel přesnost.
const PERIOD: f32 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sea {
    pub level: f32,
    pub size: f32,
    pub speed: f32,
}

impl Sea {
    /// `rough` = kolikrát jsou vlny kvůli počasí vyšší (viz [`crate::weather::Weather::roughness`]).
    pub fn of(dm: &Dm, rough: f32) -> Option<Sea> {
        let t = dm.get(dm.service(Class::Terrain)).filter(|t| t.bool(Prop::WaterEnabled))?;
        Some(Sea { level: t.num(Prop::WaterLevel), size: (t.num(Prop::WaveSize) * rough).clamp(0.0, 10.0), speed: t.num(Prop::WaveSpeed).clamp(0.0, 5.0) })
    }
    /// Výška hladiny v místě a čase (sekundy serveru).
    pub fn height(&self, x: f32, z: f32, time: f32) -> f32 {
        if self.size == 0.0 {
            return self.level;
        }
        self.level + self.size * wave(Vec2::new(x, z), phase(time, self.speed))
    }
}

/// Čas vln, který dostane i shader.
pub fn phase(time: f32, speed: f32) -> f32 {
    (time * speed).rem_euclid(PERIOD)
}

/// Tři vlny různých směrů, dohromady −1 až 1.
fn wave(p: Vec2, t: f32) -> f32 {
    let w = |dx: f32, dz: f32, k: f32, n: f32| ((p.x * dx + p.y * dz) * k + t * TAU * n / PERIOD).sin();
    0.5 * w(0.86, 0.51, 0.125, 55.0) + 0.3 * w(-0.42, 0.91, 0.21, 83.0) + 0.2 * w(0.17, -0.98, 0.37, 120.0)
}

/// Hustota materiálů; voda má 1, takže co je lehčí, plave.
pub fn density(material: u8) -> f32 {
    match MATERIALS.get(material as usize).copied().unwrap_or("") {
        "Wood" => 0.5,
        "Leaves" => 0.25,
        "Snow" => 0.4,
        "Ice" | "Grass" => 0.9,
        "Water" => 1.0,
        "Ground" | "Sand" => 1.6,
        "Brick" => 1.9,
        "Concrete" | "Glass" => 2.4,
        "Slate" | "Rock" | "Lava" => 2.7,
        "Metal" => 5.0,
        _ => 0.7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waves_stay_in_range_and_repeat() {
        let s = Sea { level: 5.0, size: 2.0, speed: 1.0 };
        for i in 0..500 {
            let (x, t) = (i as f32 * 3.7, i as f32 * 0.31);
            let h = s.height(x, -x * 0.4, t);
            assert!((3.0..=7.0).contains(&h));
            assert!((h - s.height(x, -x * 0.4, t + PERIOD)).abs() < 0.02);
        }
    }
    #[test]
    fn every_material_has_density() {
        for m in 0..MATERIALS.len() as u8 {
            assert!(density(m) > 0.0);
        }
        let f = |n: &str| density(MATERIALS.iter().position(|m| *m == n).unwrap() as u8);
        assert!(f("Wood") < 1.0 && f("Plastic") < 1.0 && f("Metal") > 1.0 && f("Rock") > 1.0);
    }
}
