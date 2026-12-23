//! Přehrávání: zvuky z programu i soubory vložené do her, s hlasitostí podle vzdálenosti.

use crate::decode::Pcm;
use crate::tones::{RATE, make};
use goxx_core::Vec3;
use goxx_core::dm::SOUNDS;
use goxx_core::sound::RANGE;
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, SampleRate, Source};
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

type Bank = Arc<Vec<OnceLock<Arc<Pcm>>>>;

pub struct Audio {
    out: Option<MixerDeviceSink>,
    rate: SampleRate,
    bank: Bank,
    pub volume: f32,
}

/// Posluchač: kde má oko a kam míří jeho pravá strana.
#[derive(Clone, Copy)]
pub struct Ear {
    pub at: Vec3,
    pub right: Vec3,
}
impl Ear {
    /// Hlasitost vlevo a vpravo pro zvuk na daném místě, který je slyšet do `range` studů.
    pub fn hear(&self, pos: Vec3, range: f32) -> [f32; 2] {
        let d = pos - self.at;
        let k = fade(d.length(), range);
        let pan = d.normalize_or_zero().dot(self.right) * 0.6;
        [k * (1.0 - pan.max(0.0)), k * (1.0 + pan.min(0.0))]
    }
}

/// Jak slábne zvuk se vzdáleností: blízko plně, na kraji dosahu ticho.
pub fn fade(dist: f32, range: f32) -> f32 {
    if !range.is_finite() || range < 1.0 || dist.is_nan() || dist >= range {
        return 0.0;
    }
    let at = |d: f32| 1.0 / (1.0 + (10.0 * d / range).powi(2));
    (at(dist) - at(range)) / (1.0 - at(range))
}

/// Ovládání jednoho hrajícího zvuku; čte ho zvukové vlákno.
struct Knobs {
    left: AtomicU32,
    right: AtomicU32,
    speed: AtomicU32,
    /// Kde zvuk zrovna je, v sekundách od začátku souboru.
    now: AtomicU32,
    stop: AtomicBool,
    done: AtomicBool,
}
fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Relaxed);
}
fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}

#[derive(Clone)]
pub struct Voice(Arc<Knobs>);
impl Voice {
    pub fn set(&self, gain: [f32; 2], speed: f32) {
        put(&self.0.left, gain[0]);
        put(&self.0.right, gain[1]);
        put(&self.0.speed, tempo(speed));
    }
    /// Utiší zvuk během pár tisícin sekundy, aby neluplo.
    pub fn stop(&self) {
        self.0.stop.store(true, Relaxed);
    }
    pub fn done(&self) -> bool {
        self.0.done.load(Relaxed)
    }
    pub fn now(&self) -> f32 {
        get(&self.0.now)
    }
}
pub fn tempo(pitch: f32) -> f32 {
    if pitch.is_finite() { pitch.clamp(0.25, 4.0) } else { 1.0 }
}

/// Co a jak pustit.
pub struct Cue {
    pub pcm: Arc<Pcm>,
    /// Úsek ve vzorcích a kde v něm začít.
    pub span: (usize, usize),
    pub skip: usize,
    pub looped: bool,
    pub gain: [f32; 2],
    pub speed: f32,
}
impl Cue {
    pub fn once(pcm: Arc<Pcm>, gain: [f32; 2], speed: f32) -> Cue {
        Cue { span: (0, pcm.frames()), pcm, skip: 0, looped: false, gain, speed }
    }
}

struct Player {
    pcm: Arc<Pcm>,
    from: usize,
    to: usize,
    looped: bool,
    knobs: Arc<Knobs>,
    /// Kolik vzorků zdroje připadá na jeden vzorek výstupu při běžné rychlosti.
    ratio: f64,
    pos: f64,
    gain: [f32; 2],
    /// Rozdíl po skoku ve zvuku; rychle dozní, takže skok neluskne.
    fix: [f32; 2],
    /// Zvuk už skončil a jen dozní poslední rozdíl.
    over: bool,
    right: Option<f32>,
    rate: SampleRate,
    count: u32,
}

impl Player {
    fn new(c: Cue, rate: SampleRate) -> Option<(Voice, Player)> {
        let (from, to) = (c.span.0, c.span.1.min(c.pcm.frames()));
        if to < from + 2 {
            return None;
        }
        let bits = |v: f32| AtomicU32::new(v.to_bits());
        let knobs = Arc::new(Knobs { left: bits(c.gain[0]), right: bits(c.gain[1]), speed: bits(tempo(c.speed)), now: bits((from + c.skip % (to - from)) as f32 / c.pcm.rate), stop: false.into(), done: false.into() });
        let mut p = Player {
            ratio: c.pcm.rate as f64 / rate.get() as f64,
            pos: (from + c.skip % (to - from)) as f64,
            pcm: c.pcm,
            from,
            to,
            looped: c.looped,
            knobs: knobs.clone(),
            gain: c.gain,
            fix: [0.0; 2],
            over: false,
            right: None,
            rate,
            count: 0,
        };
        p.fix = p.sample().map(|v| -v);
        Some((Voice(knobs), p))
    }
    fn at(&self, i: usize) -> [f32; 2] {
        let (c, d) = (self.pcm.channels, &self.pcm.data);
        [d[i * c], d[i * c + c - 1]].map(|v| v as f32 / 32768.0)
    }
    fn sample(&self) -> [f32; 2] {
        let (i, k) = (self.pos as usize, self.pos.fract() as f32);
        let next = if i + 1 < self.to { i + 1 } else if self.looped { self.from } else { i };
        let (a, b) = (self.at(i), self.at(next));
        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
    }
    fn frame(&mut self) -> Option<[f32; 2]> {
        let stop = self.knobs.stop.load(Relaxed);
        let want = if stop { [0.0; 2] } else { [get(&self.knobs.left), get(&self.knobs.right)] };
        for c in 0..2 {
            self.gain[c] += (want[c] - self.gain[c]) * 0.004;
        }
        let quiet = self.gain[0].abs() + self.gain[1].abs() < 1e-4;
        if (stop && quiet) || (self.over && self.fix[0].abs() + self.fix[1].abs() < 1e-3) {
            self.knobs.done.store(true, Relaxed);
            return None;
        }
        let raw = if self.over { [0.0; 2] } else { self.sample() };
        let out = [raw[0] + self.fix[0], raw[1] + self.fix[1]];
        self.fix = self.fix.map(|v| v * 0.994);
        if !self.over {
            self.pos += self.ratio * get(&self.knobs.speed) as f64;
            if self.pos >= self.to as f64 {
                let next = if self.looped {
                    self.pos = self.from as f64 + (self.pos - self.to as f64) % (self.to - self.from) as f64;
                    self.sample()
                } else {
                    self.over = true;
                    [0.0; 2]
                };
                for c in 0..2 {
                    let step = raw[c] - next[c];
                    // Smyčka, která navazuje, se nesmí měnit.
                    if self.over || step.abs() > 0.02 {
                        self.fix[c] += step;
                    }
                }
            }
        }
        self.count += 1;
        if self.count % 512 == 0 {
            put(&self.knobs.now, self.pos as f32 / self.pcm.rate);
        }
        Some([out[0] * self.gain[0], out[1] * self.gain[1]])
    }
}
impl Iterator for Player {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let [l, r] = self.frame()?;
        self.right = Some(r);
        Some(l)
    }
}
impl Source for Player {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        NonZero::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Audio {
    pub fn new(volume: f32) -> Self {
        let out = DeviceSinkBuilder::open_default_sink().ok().map(|mut s| {
            s.log_on_drop(false);
            s
        });
        let bank: Bank = Arc::new(SOUNDS.iter().map(|_| OnceLock::new()).collect());
        // Zvuky se počítají na pozadí v pořadí seznamu: krátké jsou hotové hned, hudba o chvíli později.
        let fill = bank.clone();
        std::thread::spawn(move || {
            for (slot, name) in fill.iter().zip(SOUNDS) {
                let data = make(name).into_iter().map(|v| (v * 32767.0) as i16).collect();
                let _ = slot.set(Arc::new(Pcm { rate: RATE, channels: 1, data }));
            }
        });
        let rate = out.as_ref().map_or(NonZero::new(RATE as u32).unwrap(), |o| o.config().sample_rate());
        Audio { out, rate, bank, volume }
    }

    /// Zvuk z programu; `None`, dokud se nedopočítá.
    pub fn tone(&self, id: u8) -> Option<Arc<Pcm>> {
        self.bank.get(id as usize)?.get().cloned()
    }

    pub fn start(&self, c: Cue) -> Option<Voice> {
        let (v, p) = Player::new(c, self.rate)?;
        self.out.as_ref()?.mixer().add(p);
        Some(v)
    }

    pub fn play(&self, name: &str) {
        self.play_id(goxx_core::world::sound_id(name), 0.6, 1.0, None);
    }

    /// Krátký zvuk, o který se dál nikdo nestará. `at` = poloha zvuku a posluchač.
    pub fn play_id(&self, id: u8, volume: f32, pitch: f32, at: Option<(Vec3, Ear)>) {
        let k = volume.clamp(0.0, 2.0) * self.volume;
        let gain = at.map_or([1.0; 2], |(pos, ear)| ear.hear(pos, RANGE)).map(|v| v * k);
        if let Some(pcm) = self.tone(id).filter(|_| gain[0].max(gain[1]) > 0.004) {
            self.start(Cue::once(pcm, gain, pitch));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(data: Vec<i16>, looped: bool) -> Cue {
        let pcm = Arc::new(Pcm { rate: 44100.0, channels: 1, data });
        Cue { looped, ..Cue::once(pcm, [1.0; 2], 1.0) }
    }
    fn player(c: Cue) -> (Voice, Player) {
        Player::new(c, NonZero::new(44100).unwrap()).unwrap()
    }
    /// Největší skok mezi sousedními vzorky levého kanálu.
    fn step(v: &[f32]) -> f32 {
        v.chunks(2).collect::<Vec<_>>().windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn distance_matches_older_versions() {
        // Starší verze počítaly 1 / (1 + (d / 28)²); s výchozím dosahem musí vyjít skoro stejně.
        for d in [0.0f32, 5.0, 14.0, 28.0, 60.0, 120.0, 250.0] {
            let old = 1.0 / (1.0 + (d / 28.0).powi(2));
            assert!((fade(d, RANGE) - old).abs() < 0.011, "{d}: {} proti {old}", fade(d, RANGE));
        }
        assert!(fade(280.0, 280.0) == 0.0 && fade(1.0, 0.0) == 0.0 && fade(1.0, f32::NAN) == 0.0 && fade(f32::NAN, 100.0) == 0.0);
        let ear = Ear { at: Vec3::ZERO, right: Vec3::X };
        let [l, r] = ear.hear(Vec3::new(20.0, 0.0, 0.0), 280.0);
        assert!(r > l * 2.0);
        assert_eq!(ear.hear(Vec3::ZERO, 280.0), [1.0, 1.0]);
    }

    #[test]
    fn one_shot_ends_and_starts_without_a_click() {
        // Stálá výchylka je nejhorší případ: začátek i konec jsou čistý skok.
        let (v, p) = player(cue(vec![16000; 4410], false));
        let out: Vec<f32> = p.collect();
        assert!(v.done() && out.len() > 8820 && out.len() < 8820 + 6000, "{}", out.len());
        assert!(step(&out) < 0.02, "{}", step(&out));
        assert!(out[0].abs() < 0.01 && out[out.len() - 2].abs() < 0.01 && out[4000] > 0.4);
    }

    #[test]
    fn loop_goes_on_until_stopped() {
        // Pila má na konci smyčky největší možný skok.
        let (v, mut p) = player(cue((0..1000).map(|i| i * 30).collect(), true));
        let out: Vec<f32> = p.by_ref().take(20_000).collect();
        assert!(out.len() == 20_000 && !v.done() && step(&out) < 0.02, "{}", step(&out));
        // Navazující smyčka projde beze změny.
        let sine: Vec<i16> = (0..441).map(|i| ((i as f32 / 441.0 * std::f32::consts::TAU).sin() * 20000.0) as i16).collect();
        let (_, mut q) = player(cue(sine.clone(), true));
        let out: Vec<f32> = q.by_ref().take(441 * 6).collect();
        assert!((out[441 * 4 + 200] - sine[100] as f32 / 32768.0).abs() < 0.002);
        v.stop();
        let rest = p.count();
        assert!(v.done() && rest < 20_000, "{rest}");
    }

    #[test]
    fn speed_trim_and_volume_follow_the_knobs() {
        let mut c = cue((0..4000).map(|i| i as i16).collect(), false);
        c.span = (1000, 3000);
        c.speed = 2.0;
        let (_, p) = player(c);
        let n = p.count() / 2;
        assert!((1000..1000 + 3000).contains(&n), "{n}");
        let (v, mut p) = player(cue(vec![10000; 44100], true));
        v.set([0.0, 0.5], f32::NAN);
        let out: Vec<f32> = p.by_ref().take(16_000).collect();
        assert!(out[15_998].abs() < 0.001 && (out[15_999] - 0.1526).abs() < 0.01, "{} {}", out[15_998], out[15_999]);
        // Příliš krátký úsek se nepustí.
        let mut c = cue(vec![1; 100], true);
        c.span = (99, 100);
        assert!(Player::new(c, NonZero::new(44100).unwrap()).is_none());
    }
}
