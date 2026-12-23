//! Čas a počasí: co musí server i všichni hráči počítat stejně. Vzhled oblohy a deště řeší klient.

use crate::dm::{Class, Dm, Prop, Value};
use crate::math::Rng;
use glam::Vec3;

pub const WEATHERS: &[&str] = &["Clear", "Cloudy", "Rain", "Storm", "Snow", "Fog", "Sandstorm"];
/// Kdo smí obrázek oblohy používat; pořadí se ukládá do hry.
pub const LICENSES: &[&str] = &["Own", "CC0", "CC BY", "CC BY-SA"];

pub const CLEAR: u8 = 0;
pub const CLOUDY: u8 = 1;
pub const RAIN: u8 = 2;
pub const STORM: u8 = 3;
pub const SNOW: u8 = 4;
pub const FOG: u8 = 5;
pub const SAND: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub kind: u8,
    pub power: f32,
    /// Směr a rychlost větru ve studech za sekundu.
    pub wind: Vec3,
}
impl Default for Weather {
    fn default() -> Self {
        Weather { kind: CLEAR, power: 0.0, wind: Vec3::ZERO }
    }
}

impl Weather {
    pub fn of(dm: &Dm) -> Weather {
        dm.get(dm.service(Class::Lighting)).map_or(Weather::default(), |l| Weather {
            kind: l.enumv(Prop::Weather),
            power: l.num(Prop::WeatherPower).clamp(0.0, 1.0),
            wind: l.v3(Prop::Wind).clamp_length_max(80.0),
        })
    }
    /// Kolikrát jsou vlny na moři vyšší než za klidu.
    pub fn roughness(&self) -> f32 {
        1.0 + self.power
            * match self.kind {
                STORM => 1.6,
                RAIN => 0.4,
                SAND => 0.6,
                _ => 0.0,
            }
    }
}

/// O kolik se výška vln přiblíží k cíli za `dt`. Server i klient ji mění stejně rychle, ať lodě sedí na hladině.
pub fn ease(now: f32, target: f32, dt: f32) -> f32 {
    now + (target - now).clamp(-0.12 * dt, 0.12 * dt)
}

/// Kolik hodin ve hře uplyne za `dt` sekund, když celý den trvá `minutes` minut.
pub fn hours(minutes: f64, dt: f64) -> f64 {
    if minutes > 0.0 { dt * 24.0 / (minutes.max(0.05) * 60.0) } else { 0.0 }
}

/// Nejkratší rozdíl dvou časů na ciferníku, −12 až 12 hodin.
pub fn between(from: f64, to: f64) -> f64 {
    (to - from + 12.0).rem_euclid(24.0) - 12.0
}

/// Prošly hodiny cestou dopředu od `from` do `to` hodinou `mark`?
pub fn passed(from: f64, to: f64, mark: f64) -> bool {
    let step = between(from, to);
    step > 0.0 && (mark - from).rem_euclid(24.0) <= step && (mark - from).rem_euclid(24.0) > 0.0
}

/// Posune hodiny světa; do deníku změn se to nezapisuje.
pub fn turn_clock(dm: &mut Dm, dt: f64, fix: f64) {
    let id = dm.service(Class::Lighting);
    let Some(l) = dm.get(id) else { return };
    let (Some(Value::Num(day)), Some(Value::Num(now))) = (l.get(Prop::DayLength), l.get(Prop::ClockTime)) else { return };
    let step = hours(*day, dt) + fix;
    if step != 0.0 {
        let _ = dm.set_quiet(id, Prop::ClockTime, Value::Num((now + step).rem_euclid(24.0)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub time: f32,
    pub at: Vec3,
    pub seed: u32,
}

/// Blesky za bouřky v časovém úseku (od, do]. Počítají se z času serveru, takže je všichni vidí stejně a nic se neposílá.
pub fn strikes(from: f32, to: f32, power: f32) -> Vec<Strike> {
    const SLOT: f32 = 6.0;
    let mut out = vec![];
    if to <= from || to - from > 30.0 {
        return out;
    }
    for n in (from / SLOT).floor() as i64..=(to / SLOT).floor() as i64 {
        let mut r = Rng::new((n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x51AB);
        let time = (n as f32 + r.next_f32() * 0.9) * SLOT;
        if r.next_f32() > 0.25 + 0.65 * power || time <= from || time > to {
            continue;
        }
        let (a, d) = (r.range(0.0, std::f32::consts::TAU), r.range(160.0, 620.0));
        out.push(Strike { time, at: Vec3::new(a.cos() * d, 0.0, a.sin() * d), seed: n as u32 ^ 0xB01D });
    }
    out
}

/// Jaké počasí přijde po tom současném. Sníh a písek se střídají jen v místech, kde už jednou jsou.
pub fn next_weather(now: u8, r: &mut Rng) -> u8 {
    let list: &[(u8, f32)] = match now {
        SNOW => &[(CLEAR, 2.0), (CLOUDY, 2.0), (FOG, 1.0)],
        SAND => &[(CLEAR, 3.0), (CLOUDY, 1.0)],
        RAIN => &[(CLEAR, 2.0), (CLOUDY, 2.0), (STORM, 1.5)],
        STORM => &[(RAIN, 2.0), (CLOUDY, 1.0)],
        CLOUDY => &[(CLEAR, 2.0), (RAIN, 2.0), (FOG, 1.0)],
        _ => &[(CLOUDY, 2.0), (RAIN, 1.5), (FOG, 0.8), (CLEAR, 1.0)],
    };
    let mut k = r.next_f32() * list.iter().map(|x| x.1).sum::<f32>();
    for (w, p) in list {
        k -= p;
        if k <= 0.0 {
            return *w;
        }
    }
    list[0].0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_passes_marks_once_even_over_midnight() {
        assert!(passed(5.99, 6.01, 6.0) && !passed(6.01, 6.03, 6.0));
        assert!(passed(23.9, 0.2, 0.0) && !passed(23.9, 0.2, 6.0));
        // Skok hodin zpátky není východ slunce.
        assert!(!passed(7.0, 5.0, 6.0));
        let mut n = 0;
        let (mut t, day) = (3.0, 1.0);
        for _ in 0..3600 {
            let next = (t + hours(day, 1.0 / 60.0)) % 24.0;
            n += passed(t, next, 6.0) as u32;
            t = next;
        }
        assert_eq!(n, 1);
        assert!((t - 3.0).abs() < 0.01, "za minutu má uplynout celý den, je {t}");
    }

    #[test]
    fn everyone_sees_the_same_lightning() {
        let whole = strikes(100.0, 125.0, 0.8);
        assert!(!whole.is_empty());
        let mut parts = vec![];
        let mut t = 100.0;
        while t < 125.0 {
            parts.extend(strikes(t, (t + 0.21f32).min(125.0), 0.8));
            t += 0.21;
        }
        assert_eq!(whole, parts);
        let n = |p| (0..200).map(|i| strikes(i as f32 * 20.0, (i + 1) as f32 * 20.0, p).len()).sum::<usize>();
        assert!(n(1.0) > n(0.0) && n(0.0) > 50);
    }

    #[test]
    fn weather_always_moves_to_a_known_kind() {
        let mut r = Rng::new(7);
        for now in 0..WEATHERS.len() as u8 {
            for _ in 0..50 {
                assert!((next_weather(now, &mut r) as usize) < WEATHERS.len());
            }
        }
    }
}
