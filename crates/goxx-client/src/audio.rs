//! Zvuky počítané přímo v programu (žádné cizí nahrávky).

use goxx_core::Vec3;
use goxx_core::dm::SOUNDS;
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink};
use std::f32::consts::TAU;
use std::num::NonZero;

const RATE: f32 = 44100.0;

pub struct Audio {
    out: Option<MixerDeviceSink>,
    bank: Vec<Vec<f32>>,
    pub volume: f32,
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

fn make(name: &str) -> Vec<f32> {
    let mut seed = 0x1234_5678u32;
    let mut low = 0.0f32;
    let mut noise = move |cut: f32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let w = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low += (w - low) * cut;
        low
    };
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
        _ => synth(0.3, |t| (sine(880.0 * t) + sine(1320.0 * t) * 0.5) * (-t * 11.0).exp() * 0.35),
    }
}

impl Audio {
    pub fn new(volume: f32) -> Self {
        let out = DeviceSinkBuilder::open_default_sink().ok().map(|mut s| {
            s.log_on_drop(false);
            s
        });
        Audio { out, bank: SOUNDS.iter().map(|s| make(s)).collect(), volume }
    }

    pub fn play(&self, name: &str) {
        self.play_id(goxx_core::world::sound_id(name), 0.6, 1.0, None);
    }

    /// `at` = poloha zvuku a posluchače (oko, směr vpravo) pro hlasitost a stereo.
    pub fn play_id(&self, id: u8, volume: f32, pitch: f32, at: Option<(Vec3, Vec3, Vec3)>) {
        let (Some(out), Some(s)) = (&self.out, self.bank.get(id as usize)) else { return };
        let (mut gain, mut pan) = (volume.clamp(0.0, 2.0) * self.volume, 0.0);
        if let Some((pos, eye, right)) = at {
            let d = pos - eye;
            gain *= 1.0 / (1.0 + (d.length() / 28.0).powi(2));
            pan = d.normalize_or_zero().dot(right) * 0.6;
        }
        if gain < 0.004 {
            return;
        }
        let p = pitch.clamp(0.25, 4.0);
        let n = (s.len() as f32 / p) as usize;
        let data: Vec<f32> = (0..n)
            .flat_map(|i| {
                let x = i as f32 * p;
                let (a, k) = (x as usize, x.fract());
                let v = s[a.min(s.len() - 1)] * (1.0 - k) + s[(a + 1).min(s.len() - 1)] * k;
                [v * gain * (1.0 - pan.max(0.0)), v * gain * (1.0 + pan.min(0.0))]
            })
            .collect();
        out.mixer().add(SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(RATE as u32).unwrap(), data));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_sounds_are_audible_and_clean() {
        for s in SOUNDS {
            let v = make(s);
            let peak = v.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak > 0.1 && peak <= 1.0 && v.iter().all(|x| x.is_finite()), "{s}: {peak}");
        }
    }
}
