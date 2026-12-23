//! Zvuky a hudba počítané přímo v programu (žádné cizí nahrávky, žádné převzaté melodie).

use std::f32::consts::TAU;

pub const RATE: f32 = 44100.0;

/// Šum; `cut` říká, jak rychle se smí měnit, tedy jak je jasný.
fn hiss(mut seed: u32) -> impl FnMut(f32) -> f32 {
    let mut low = 0.0f32;
    move |cut| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        low += (seed as f32 / u32::MAX as f32 * 2.0 - 1.0 - low) * cut;
        low
    }
}

/// Skládání zvuku: `f(t)` vrací vzorek v čase t.
fn synth(len: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    let n = (len * RATE) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE;
            // Krátké náběhy a doběhy brání lupání.
            let edge = (t * 400.0).min(1.0) * ((len - t) * 120.0).min(1.0);
            (f(t) * edge).clamp(-1.0, 1.0)
        })
        .collect()
}
fn sine(p: f32) -> f32 {
    (p * TAU).sin()
}
fn square(p: f32) -> f32 {
    // Zaoblený obdélník: méně ostrý než čistý square.
    (sine(p) * 3.0).tanh()
}

/// Spočítá zvuk podle jména. Jména, která tu nejsou, zazní jako krátké cinknutí.
pub fn make(name: &str) -> Vec<f32> {
    if let Some(v) = bed(name) {
        return v;
    }
    let mut noise = hiss(0x1234_5678);
    // Klouzavý tón potřebuje integrovat frekvenci.
    let mut ph = 0.0f32;
    let mut glide = move |hz: f32| {
        ph += hz / RATE;
        ph
    };
    let notes = |t: f32, seq: &[f32], step: f32| {
        let i = ((t / step) as usize).min(seq.len() - 1);
        let k = t - i as f32 * step;
        (square(seq[i] * t) * 0.5 + sine(seq[i] * 2.0 * t) * 0.3) * (-k * 7.0).exp()
    };
    match name {
        "click" => synth(0.05, |t| sine(1400.0 * t) * (-t * 90.0).exp() * 0.5),
        "coin" => synth(0.42, |t| {
            let f = if t < 0.07 { 988.0 } else { 1319.0 };
            (square(f * t) * 0.3 + sine(f * 2.0 * t) * 0.2) * (-(t - 0.07).max(0.0) * 9.0).exp()
        }),
        "jump" => synth(0.16, |t| sine(glide(300.0 + 1500.0 * t)) * (-t * 14.0).exp() * 0.35),
        "land" => synth(0.12, |t| (sine(glide(130.0 - 500.0 * t)) * 0.6 + noise(0.2) * 0.9) * (-t * 32.0).exp() * 0.6),
        "hit" => synth(0.18, |t| (noise(0.5) * 1.4 + sine(glide(220.0 - 700.0 * t)) * 0.6) * (-t * 24.0).exp() * 0.8),
        "boom" => synth(1.3, |t| {
            ((noise(0.03 + 0.4 * (-t * 9.0).exp()) * 3.0).tanh() + sine(glide(70.0 - 30.0 * t)) * 0.7) * (-t * 3.4).exp() * 0.9
        }),
        "win" => synth(1.0, |t| notes(t, &[523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0], 0.11) * 0.55),
        "lose" => synth(1.0, |t| notes(t, &[392.0, 370.0, 330.0, 247.0], 0.2) * 0.5),
        "swing" => synth(0.2, |t| noise(0.08 + 0.5 * (t * 5.0 * std::f32::consts::PI).sin().max(0.0)) * (t * 5.0 * std::f32::consts::PI).sin() * 0.8),
        "pop" => synth(0.12, |t| sine(glide(700.0 - 4200.0 * t)) * (-t * 26.0).exp() * 0.7),
        "buy" => synth(0.5, |t| {
            let k = (t - 0.09).max(0.0);
            (noise(0.9) * (-t * 60.0).exp() + (sine(1760.0 * t) + sine(2217.0 * t)) * 0.3 * if t > 0.09 { (-k * 8.0).exp() } else { 0.0 }) * 0.6
        }),
        "checkpoint" => synth(0.5, |t| notes(t, &[659.0, 988.0], 0.12) * 0.6),
        "spring" => synth(0.45, |t| sine(glide(170.0 + 420.0 * t + 40.0 * sine(24.0 * t))) * (-t * 6.0).exp() * 0.6),
        "alarm" => synth(1.1, |t| square(glide(if (t * 4.0) as i32 % 2 == 0 { 620.0 } else { 470.0 })) * 0.28),
        // Zrnko motoru s plynulým náběhem i doběhem; hraje se dokola přes sebe.
        "engine" => synth(0.3, |t| {
            let w = 0.5 - 0.5 * (t / 0.3 * TAU).cos();
            ((sine(60.0 * t) + sine(120.0 * t) * 0.6 + sine(180.0 * t) * 0.35 + noise(0.05) * 1.2) * 1.3).tanh() * w * 0.5
        }),
        "horn" => synth(0.45, |t| (square(392.0 * t) + square(494.0 * t)) * 0.22 * (1.0 - (t - 0.3).max(0.0) * 6.0)),
        "sizzle" => synth(1.2, |t| (noise(0.9) - noise(0.3)) * (0.55 + 0.45 * sine(17.0 * t) * sine(5.3 * t)) * (-t * 1.6).exp() * 0.7),
        "splash" => synth(0.9, |t| {
            let body = noise(0.10 + 0.45 * (-t * 7.0).exp()) * (-t * 5.0).exp() * 1.8;
            (body + sine(glide(260.0 + 240.0 * sine(t * 11.0))) * 0.18 * (-(t - 0.18).abs() * 9.0).exp()) * 0.75
        }),
        "dig" => synth(0.28, |t| (noise(0.35) * (1.0 + 0.8 * sine(t * 46.0)) + noise(0.08)) * (-t * 13.0).exp() * 0.9),
        // Zrnka deště a větru s plynulým náběhem i doběhem; hrají se přes sebe, takže není slyšet začátek.
        "rain" => synth(2.4, |t| noise(0.42) * (0.5 - 0.5 * (t / 2.4 * TAU).cos()) * (0.86 + 0.14 * sine(t * 2.3))),
        "wind" => synth(4.0, |t| (noise(0.013 + 0.007 * sine(t * 0.5)) * 6.5).tanh() * (0.5 - 0.5 * (t / 4.0 * TAU).cos()) * (0.8 + 0.2 * sine(t * 0.75))),
        "thunder" => synth(4.2, |t| {
            let crack = noise(0.015 + 0.42 * (-t * 7.0).exp()) * (7.0 - 4.5 * (-t * 7.0).exp());
            (crack * (0.72 + 0.28 * sine(t * 1.9 + 0.2 * sine(t * 3.1)))).tanh() * (t * 30.0).min(1.0) * (-t * 0.95).exp() * 0.95
        }),
        "bell" => synth(0.9, |t| (sine(1568.0 * t) + sine(3136.0 * t) * 0.4 + sine(4390.0 * t) * 0.2) * (-t * 5.5).exp() * 0.4),
        "death" => synth(0.5, |t| (square(glide(330.0 * (-t * 3.4).exp())) * 0.4 + noise(0.12) * 0.7 * (-t * 14.0).exp()) * (-t * 4.0).exp()),
        "growl" => synth(1.3, |t| {
            let throat = (sine(glide(92.0 + 26.0 * sine(t * 0.8) - 22.0 * t + 5.0 * sine(t * 27.0))) * 2.6).tanh();
            (throat * (0.62 + 0.38 * sine(t * 27.0)) + noise(0.12) * 0.9) * (t * 7.0).min(1.0) * (1.0 - t / 1.3).powf(0.7) * 0.6
        }),
        _ => synth(0.3, |t| (sine(880.0 * t) + sine(1320.0 * t) * 0.5) * (-t * 11.0).exp() * 0.35),
    }
}

// ── Zvuky dokola ────────────────────────────────────────────────────────────

/// Kruh vzorků: co přesáhne konec, dozní na začátku, takže smyčka nemá šev.
struct Ring(Vec<f32>);
impl Ring {
    fn new(len: f32) -> Ring {
        Ring(vec![0.0; (len * RATE) as usize])
    }
    /// Přičte zvuk dlouhý `len` sekund od času `at`.
    fn add(&mut self, at: f32, len: f32, mut f: impl FnMut(f32) -> f32) {
        let (from, n) = ((at * RATE) as usize, self.0.len());
        for i in 0..(len * RATE) as usize {
            let t = i as f32 / RATE;
            self.0[(from + i) % n] += f(t) * ((len - t) * 200.0).min(1.0);
        }
    }
    /// Plynulý podklad: konec se přelne do začátku.
    fn flow(&mut self, mut f: impl FnMut(f32) -> f32) {
        let (n, x) = (self.0.len(), (RATE * 0.6) as usize);
        for i in 0..n + x {
            let k = if i < x { i as f32 / x as f32 } else if i >= n { 1.0 - (i - n) as f32 / x as f32 } else { 1.0 };
            self.0[i % n] += f(i as f32 / RATE) * k.sqrt();
        }
    }
    /// Srovná hlasitost, aby nejsilnější místo mělo danou výšku.
    fn level(mut self, peak: f32) -> Vec<f32> {
        let k = peak / self.0.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
        self.0.iter_mut().for_each(|v| *v *= k);
        self.0
    }
}

/// Náhodné číslo 0 až 1 podle pořadí, pokaždé stejné.
fn pick(i: usize, k: f32) -> f32 {
    ((i as f32 + 1.0) * k).sin().abs() * 437.585 % 1.0
}

/// Zvuky, které navazují samy na sebe.
pub fn is_loop(name: &str) -> bool {
    name.starts_with("music_") || ["waves", "birds", "crickets", "fountain", "fire", "machine", "rumble"].contains(&name)
}

/// Prostředí a hudba, které hrají dokola.
fn bed(name: &str) -> Option<Vec<f32>> {
    let mut noise = hiss(0x0BAD_5EED);
    Some(match name {
        // Vlna přijde, rozlije se a stáhne zpátky; tři různě silné za sebou.
        "waves" => {
            let mut r = Ring::new(15.0);
            r.flow(|_| noise(0.02) * 0.5);
            for (i, k) in [1.0, 0.7, 0.85].into_iter().enumerate() {
                let mut wash = hiss(77 + i as u32);
                r.add(i as f32 * 5.0, 6.5, |t| {
                    let rise = (t / 2.2).min(1.0).powi(2) * (-(t - 2.2).max(0.0) * 0.85).exp();
                    wash(0.05 + 0.33 * rise) * rise * k * 1.5
                });
            }
            r.level(0.75)
        }
        "birds" => {
            let mut r = Ring::new(14.0);
            // Čtyři ptáci, každý má svůj nápěv a místo v čase.
            for (at, hz, tones, step) in [(0.4, 3300.0, 5, 0.11), (3.1, 2500.0, 3, 0.2), (5.2, 4100.0, 8, 0.07), (8.0, 2900.0, 4, 0.16), (10.6, 3700.0, 6, 0.09), (12.4, 2450.0, 2, 0.26)] {
                for i in 0..tones {
                    let (up, mut ph) = (pick(i, hz * 0.013) - 0.4, 0.0);
                    r.add(at + i as f32 * step, step * 0.8, |t| {
                        let k = t / (step * 0.8);
                        ph += hz * (1.0 + 0.16 * up * k + 0.05 * (k * 9.0).sin()) / RATE;
                        sine(ph) * (k * std::f32::consts::PI).sin() * (0.35 + 0.65 * pick(i, 7.7))
                    });
                }
            }
            r.level(0.4)
        }
        "crickets" => {
            let mut r = Ring::new(6.0);
            for (n, hz, step, loud) in [(0, 4350.0, 0.75, 1.0), (1, 4720.0, 1.0, 0.55), (2, 3980.0, 1.5, 0.4)] {
                for i in 0..(6.0 / step) as usize {
                    for k in 0..4 {
                        r.add(i as f32 * step + n as f32 * 0.19 + k as f32 * 0.045, 0.034, |t| sine(hz * t) * (t / 0.034 * std::f32::consts::PI).sin() * loud);
                    }
                }
            }
            r.level(0.3)
        }
        "fountain" => {
            let mut r = Ring::new(7.0);
            let mut deep = hiss(9);
            r.flow(|t| noise(0.5) * 0.30 + deep(0.09) * (1.0 + 0.2 * sine(t * 0.7)));
            for i in 0..90 {
                let (hz, mut ph) = (500.0 + 1100.0 * pick(i, 3.3), 0.0);
                r.add(7.0 * pick(i, 12.9898), 0.07, |t| {
                    ph += hz * (1.0 + 5.0 * t) / RATE;
                    sine(ph) * (-t * 55.0).exp() * 0.32 * (t * 300.0).min(1.0)
                });
            }
            r.level(0.55)
        }
        "fire" => {
            let mut r = Ring::new(8.0);
            r.flow(|t| noise(0.03) * (0.8 + 0.2 * sine(t * 0.9)) * 1.6);
            for i in 0..110 {
                let (mut crack, loud) = (hiss(i as u32 + 40), pick(i, 5.1).powi(3));
                r.add(8.0 * pick(i, 78.233), 0.05, |t| crack(0.85) * (-t * 130.0).exp() * (0.2 + 1.5 * loud));
            }
            r.level(0.6)
        }
        // Lis, převody a pára ve stálém rytmu.
        "machine" => {
            let mut r = Ring::new(4.0);
            // Do čtyř sekund se vejde celý počet kmitů, hučení proto navazuje i bez prolnutí.
            for (i, v) in r.0.iter_mut().enumerate() {
                let t = i as f32 / RATE;
                *v = (sine(55.0 * t) + sine(110.0 * t) * 0.5 + sine(165.0 * t) * 0.2) * 0.2;
            }
            for i in 0..8 {
                let at = i as f32 * 0.5;
                let mut hit = hiss(i as u32 + 5);
                r.add(at, 0.22, |t| (hit(0.35) * 0.9 + sine(150.0 * t) * 0.6) * (-t * 26.0).exp());
                r.add(at + 0.25, 0.1, |t| (sine(1180.0 * t) + sine(1870.0 * t) * 0.6) * (-t * 60.0).exp() * 0.22);
            }
            let mut steam = hiss(3);
            r.add(2.85, 0.7, |t| steam(0.8) * (t / 0.7 * std::f32::consts::PI).sin() * 0.28);
            r.level(0.6)
        }
        "rumble" => {
            let mut r = Ring::new(5.0);
            let mut shake = hiss(21);
            r.flow(|t| (noise(0.010) * 9.0).tanh() * (0.75 + 0.25 * sine(t * 3.0)) + shake(0.05) * 0.5);
            r.level(0.85)
        }
        "music_town" => town(),
        "music_climb" => climb(),
        "music_cafe" => cafe(),
        "music_night" => night(),
        _ => return None,
    })
}

// ── Hudba ───────────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Voice {
    /// Drnknutí na strunu.
    Pluck,
    /// Měkký dlouhý tón v pozadí.
    Pad,
    Bass,
    Bell,
}
use Voice::*;

struct Song {
    r: Ring,
    /// Délka jedné doby v sekundách.
    beat: f32,
}
impl Song {
    fn new(bpm: f32, beats: f32) -> Song {
        Song { r: Ring::new(beats * 60.0 / bpm), beat: 60.0 / bpm }
    }
    /// Zahraje tón: od které doby, kolik dob, výška podle MIDI, nástroj a hlasitost.
    fn note(&mut self, at: f32, len: f32, midi: i32, v: Voice, loud: f32) {
        let hz = 440.0 * 2f32.powf((midi - 69) as f32 / 12.0);
        let d = len * self.beat;
        let s = |k: f32, t: f32| sine(hz * k * t);
        match v {
            Pluck => self.r.add(at * self.beat, d.max(0.5) + 0.7, |t| (s(1.0, t) + s(2.0, t) * 0.42 * (-t * 5.0).exp() + s(3.0, t) * 0.2 * (-t * 9.0).exp()) * (t * 300.0).min(1.0) * (-t * 3.2).exp() * loud),
            Pad => self.r.add(at * self.beat, d + 0.5, |t| (s(1.0, t) + s(1.004, t) + s(2.0, t) * 0.18) * 0.5 * (t * 2.6).min(1.0) * ((d + 0.5 - t) * 2.0).min(1.0) * loud),
            Bass => self.r.add(at * self.beat, d + 0.12, |t| (s(1.0, t) + s(2.0, t) * 0.35 + s(3.0, t) * 0.12) * (t * 160.0).min(1.0) * ((d + 0.12 - t) * 9.0).min(1.0) * (-t * 1.4).exp() * loud),
            Bell => self.r.add(at * self.beat, 2.8, |t| (s(1.0, t) + s(2.76, t) * 0.34 * (-t * 3.0).exp() + s(5.4, t) * 0.12 * (-t * 8.0).exp()) * (t * 400.0).min(1.0) * (-t * 1.7).exp() * loud),
        }
    }
    fn chord(&mut self, at: f32, len: f32, tones: &[i32], v: Voice, loud: f32) {
        tones.iter().for_each(|m| self.note(at, len, *m, v, loud));
    }
    fn melody(&mut self, notes: &[(f32, f32, i32)], v: Voice, loud: f32) {
        notes.iter().for_each(|n| self.note(n.0, n.1, n.2, v, loud));
    }
    fn drum(&mut self, at: f32, loud: f32) {
        let mut ph = 0.0;
        self.r.add(at * self.beat, 0.22, |t| {
            ph += (48.0 + 90.0 * (-t * 38.0).exp()) / RATE;
            sine(ph) * (-t * 17.0).exp() * loud
        });
    }
    fn hat(&mut self, at: f32, loud: f32) {
        let mut n = hiss((at * 64.0) as u32 + 11);
        let mut last = 0.0;
        self.r.add(at * self.beat, 0.07, |t| {
            let x = n(0.95);
            let out = x - last;
            last = x;
            out * (-t * 75.0).exp() * loud
        });
    }
}

/// Klidné odpoledne na náměstí.
fn town() -> Vec<f32> {
    let mut s = Song::new(84.0, 32.0);
    let bars: [(i32, [i32; 4]); 8] = [(48, [60, 64, 67, 71]), (45, [57, 60, 64, 67]), (41, [57, 60, 64, 65]), (43, [55, 59, 62, 67]), (40, [55, 59, 62, 64]), (45, [57, 60, 64, 67]), (38, [57, 60, 62, 65]), (43, [55, 59, 62, 65])];
    for (i, (bass, tones)) in bars.into_iter().enumerate() {
        let at = i as f32 * 4.0;
        s.chord(at, 4.0, &tones, Pad, 0.07);
        s.note(at, 1.8, bass, Bass, 0.3);
        s.note(at + 2.5, 1.2, bass + 7, Bass, 0.2);
        for (k, n) in [0, 1, 2, 3, 2, 1, 2, 1].into_iter().enumerate() {
            s.note(at + k as f32 * 0.5, 0.5, tones[n], Pluck, 0.12);
        }
    }
    s.melody(&[(0.0, 1.5, 76), (1.5, 0.5, 79), (2.0, 2.0, 74), (4.0, 1.0, 72), (5.0, 1.0, 71), (6.0, 2.0, 67), (8.0, 1.5, 69), (9.5, 0.5, 72), (10.0, 1.0, 76), (11.0, 1.0, 74), (12.0, 3.0, 71)], Bell, 0.17);
    s.melody(&[(16.0, 1.5, 79), (17.5, 0.5, 76), (18.0, 2.0, 71), (20.0, 1.0, 72), (21.0, 1.0, 74), (22.0, 2.0, 76), (24.0, 1.0, 77), (25.0, 1.0, 76), (26.0, 1.0, 74), (27.0, 1.0, 69), (28.0, 2.0, 71), (30.5, 1.0, 74)], Bell, 0.17);
    s.r.level(0.62)
}

/// Svižné šplhání nahoru.
fn climb() -> Vec<f32> {
    let mut s = Song::new(126.0, 64.0);
    let (d, a, b, g, f) = ((38, [62, 66, 69]), (45, [61, 64, 69]), (35, [59, 62, 66]), (43, [59, 62, 67]), (42, [57, 61, 66]));
    for (i, (bass, tones)) in [d, a, b, g, d, a, g, a, g, a, f, b, g, a, d, a].into_iter().enumerate() {
        let at = i as f32 * 4.0;
        s.chord(at, 4.0, &tones, Pad, 0.05);
        for k in 0..8 {
            let t = at + k as f32 * 0.5;
            s.note(t, 0.4, if k % 4 == 3 { bass + 12 } else { bass }, Bass, 0.26);
            s.note(t, 0.3, tones[[0, 1, 2, 1, 2, 0, 1, 2][k]] + 12, Pluck, 0.1);
            s.hat(t, if k % 2 == 1 { 0.16 } else { 0.07 });
        }
        for k in 0..4 {
            s.drum(at + k as f32, 0.5);
        }
    }
    let up = [(0.0, 0.5, 74), (0.5, 0.5, 76), (1.0, 1.0, 78), (2.0, 0.5, 81), (2.5, 1.5, 78), (4.0, 0.5, 76), (4.5, 0.5, 78), (5.0, 1.0, 76), (6.0, 2.0, 73), (8.0, 0.5, 74), (8.5, 0.5, 73), (9.0, 1.0, 74), (10.0, 1.0, 78), (11.0, 1.0, 76), (12.0, 1.5, 74), (13.5, 0.5, 71), (14.0, 1.5, 74)];
    let high = [(0.0, 1.0, 83), (1.0, 0.5, 81), (1.5, 0.5, 79), (2.0, 2.0, 78), (4.0, 1.0, 81), (5.0, 0.5, 79), (5.5, 0.5, 78), (6.0, 2.0, 76), (8.0, 1.0, 78), (9.0, 1.0, 81), (10.0, 1.5, 85), (12.0, 0.5, 83), (12.5, 0.5, 81), (13.0, 1.0, 78), (14.0, 1.5, 74)];
    for (from, tune) in [(0.0, &up[..]), (16.0, &up[..14]), (32.0, &high[..]), (48.0, &up[..9])] {
        tune.iter().for_each(|n| s.note(from + n.0, n.1, n.2, Pluck, 0.26));
    }
    s.melody(&[(28.0, 1.0, 79), (29.0, 1.0, 81), (56.0, 1.5, 78), (57.5, 0.5, 76), (58.0, 2.0, 74), (60.0, 1.0, 73), (61.0, 1.0, 76), (62.0, 1.5, 81)], Pluck, 0.26);
    s.r.level(0.62)
}

/// Rádio v kuchyni: lehký tanec s houpavým doprovodem.
fn cafe() -> Vec<f32> {
    let mut s = Song::new(116.0, 64.0);
    let (f, gm, c, dm, bb, am) = ((41, [57, 60, 64, 67]), (43, [58, 62, 65, 69]), (36, [58, 62, 64, 69]), (38, [57, 60, 65, 69]), (46, [57, 62, 65, 69]), (45, [55, 60, 64, 67]));
    for (i, (bass, tones)) in [f, f, gm, c, f, dm, gm, c, bb, bb, am, dm, gm, c, f, c].into_iter().enumerate() {
        let at = i as f32 * 4.0;
        let stabs: &[f32] = if i % 2 == 0 { &[0.0, 1.5, 3.0] } else { &[0.5, 2.0, 3.5] };
        for t in stabs {
            s.chord(at + t, 0.5, &tones, Pluck, 0.085);
        }
        for (t, n) in [(0.0, bass), (1.5, bass + 7), (2.0, bass + 7), (3.5, bass)] {
            s.note(at + t, if t == 0.0 { 1.2 } else { 0.4 }, n, Bass, 0.27);
        }
        for k in 0..8 {
            s.hat(at + k as f32 * 0.5, if k % 2 == 0 { 0.06 } else { 0.11 });
        }
        s.drum(at, 0.3);
        s.drum(at + 2.0, 0.24);
    }
    s.melody(&[(0.5, 0.5, 72), (1.0, 1.0, 76), (2.0, 0.5, 74), (2.5, 1.5, 72), (5.0, 0.5, 69), (5.5, 0.5, 72), (6.0, 1.5, 67), (8.5, 0.5, 70), (9.0, 1.0, 74), (10.0, 0.5, 72), (10.5, 1.5, 70), (13.0, 0.5, 67), (13.5, 0.5, 70), (14.0, 1.5, 76)], Bell, 0.17);
    s.melody(&[(16.0, 1.5, 77), (17.5, 0.5, 76), (18.0, 1.5, 72), (20.5, 0.5, 74), (21.0, 1.0, 77), (22.0, 1.5, 81), (24.0, 1.0, 79), (25.0, 0.5, 77), (25.5, 1.5, 74), (28.0, 0.5, 72), (28.5, 0.5, 74), (29.0, 0.5, 76), (29.5, 2.0, 79)], Bell, 0.17);
    s.melody(&[(32.0, 2.0, 81), (34.0, 0.5, 79), (34.5, 1.5, 77), (37.0, 0.5, 74), (37.5, 0.5, 77), (38.0, 1.5, 79), (40.0, 1.5, 76), (41.5, 0.5, 74), (42.0, 1.5, 72), (44.0, 1.0, 74), (45.0, 1.0, 72), (46.0, 1.5, 69)], Bell, 0.17);
    s.melody(&[(48.5, 0.5, 70), (49.0, 0.5, 72), (49.5, 1.0, 74), (50.5, 1.0, 77), (52.0, 1.0, 76), (53.0, 0.5, 74), (53.5, 1.5, 70), (56.0, 1.0, 69), (57.0, 0.5, 72), (57.5, 2.0, 77), (61.0, 0.5, 72), (61.5, 0.5, 74), (62.0, 1.5, 76)], Bell, 0.17);
    s.r.level(0.62)
}

/// Napětí ve tmě: hluboký tón, tlukot a osamělé zvonky.
fn night() -> Vec<f32> {
    let mut s = Song::new(60.0, 32.0);
    for (i, tones) in [[57, 60, 64], [57, 60, 65], [57, 62, 65], [56, 59, 64]].into_iter().enumerate() {
        let at = i as f32 * 8.0;
        s.chord(at, 8.0, &tones, Pad, 0.09);
        s.chord(at, 8.0, &[33, 40], Pad, 0.22);
    }
    for i in 0..16 {
        s.drum(i as f32 * 2.0, 0.55);
        s.drum(i as f32 * 2.0 + 0.32, 0.36);
    }
    s.melody(&[(1.0, 2.0, 76), (4.5, 2.0, 72), (9.0, 2.0, 77), (13.0, 2.0, 71), (17.0, 2.0, 74), (19.5, 1.0, 77), (21.0, 2.0, 69), (25.0, 2.0, 76), (28.5, 2.0, 68)], Bell, 0.12);
    s.r.level(0.62)
}

#[cfg(test)]
mod tests {
    use super::*;
    use goxx_core::dm::SOUNDS;

    #[test]
    fn all_sounds_are_audible_and_clean() {
        for s in SOUNDS {
            let v = make(s);
            let peak = v.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak > 0.1 && peak <= 1.0 && v.iter().all(|x| x.is_finite()), "{s}: {peak}");
        }
    }

    #[test]
    fn loops_have_no_seam() {
        let mut n = 0;
        for s in SOUNDS {
            let v = bed(s);
            assert_eq!(v.is_some(), is_loop(s), "{s}");
            let Some(v) = v else { continue };
            n += 1;
            // Skok z posledního vzorku na první nesmí být větší než běžné skoky uvnitř.
            let step = v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
            let seam = (v[0] - v[v.len() - 1]).abs();
            assert!(seam <= step, "{s}: {seam} proti {step}");
            // Ani hlasitost kolem švu se nesmí propadnout do ticha u zvuků, které znějí pořád.
            if !["birds", "crickets", "machine"].contains(s) {
                let loud = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
                let near: Vec<f32> = v[v.len() - 4000..].iter().chain(&v[..4000]).copied().collect();
                assert!(loud(&near) > loud(&v) * 0.12, "{s}: ticho na švu");
            }
        }
        assert_eq!(n, 11);
    }
}
