//! Zvuky ve hře: co hraje dokola, co zaznělo jednou, odkud a jak hlasitě.

use crate::audio::{Audio, Cue, Ear, Voice, tempo};
use crate::decode::{self, Bad, Pcm};
use crate::profile::Settings;
use goxx_core::dm::Change;
use goxx_core::sound::Tone;
use goxx_core::{Class, Dm, Id, Prop, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

/// Kolik zvuků smí znít najednou. Víc by jen šumělo a zatěžovalo počítač.
const MOST_LOOPS: usize = 32;
const MOST_ONCE: usize = 48;
/// Pod touhle hlasitostí se zvuk ani nepouští.
const SILENCE: f32 = 0.0015;
/// Jak dlouho smí jednorázový zvuk čekat, než se soubor rozbalí.
const LATE: f32 = 2.0;

/// Jeden zvuk, který má zaznít jednou.
pub struct Shot {
    pub tone: Tone,
    pub pos: Option<Vec3>,
    pub volume: f32,
    pub pitch: f32,
    pub range: f32,
    pub of: Option<Id>,
}

struct Once {
    shot: Shot,
    asked: Instant,
    voice: Option<Voice>,
}

struct Loop {
    tone: Tone,
    since: Instant,
    voice: Option<Voice>,
}

type Unpacked = (u16, Result<Pcm, Bad>);

pub struct Sounds {
    files: HashMap<u16, Arc<Pcm>>,
    todo: Sender<(u16, Arc<Vec<u8>>)>,
    done: Receiver<Unpacked>,
    /// Objekty Sound, které jsou ve světě.
    known: HashSet<Id>,
    loops: HashMap<Id, Loop>,
    /// Objekty se zapnutým Playing, které nehrají dokola; zazní jednou po zapnutí.
    rung: HashSet<Id>,
    once: Vec<Once>,
}

impl Drop for Sounds {
    fn drop(&mut self) {
        self.loops.values().filter_map(|l| l.voice.as_ref()).chain(self.once.iter().filter_map(|o| o.voice.as_ref())).for_each(Voice::stop);
    }
}

/// Díl, ze kterého zvuk vychází. Zvuk mimo díl je slyšet všude stejně.
fn place(dm: &Dm, id: Id) -> Option<Vec3> {
    dm.get(dm.parent(id)?).filter(|p| p.class.is_part()).map(|p| p.cf().p)
}

impl Sounds {
    pub fn of(dm: &Dm) -> Self {
        let (todo, work) = channel::<(u16, Arc<Vec<u8>>)>();
        let (tell, done) = channel();
        // Rozbalování má vlastní vlákno, aby se obraz nezasekl. Skončí se hrou.
        std::thread::spawn(move || {
            for (n, data) in work {
                if tell.send((n, decode::decode(&data))).is_err() {
                    break;
                }
            }
        });
        let ws = dm.workspace();
        let known = dm.descendants(ws).into_iter().filter(|i| dm.class(*i) == Some(Class::Sound)).collect();
        Sounds { files: HashMap::new(), todo, done, known, loops: HashMap::new(), rung: HashSet::new(), once: vec![] }
    }

    /// Soubor dorazil celý, může se rozbalit.
    pub fn arrived(&self, dm: &Dm, n: u16) {
        if let Some(c) = dm.sounds.get(n as usize) {
            let _ = self.todo.send((n, c.data.clone()));
        }
    }

    pub fn ring(&mut self, shot: Shot) {
        if self.once.len() < MOST_ONCE {
            self.once.push(Once { shot, asked: Instant::now(), voice: None });
        }
    }

    pub fn stop(&mut self, id: Id) {
        self.once.retain(|o| {
            let hit = o.shot.of == Some(id);
            if let Some(v) = o.voice.as_ref().filter(|_| hit) {
                v.stop();
            }
            !hit
        });
    }

    fn pcm(&self, audio: &Audio, t: Tone) -> Option<Arc<Pcm>> {
        match t {
            Tone::Built(id) => audio.tone(id),
            Tone::File(n) => self.files.get(&n).cloned(),
        }
    }

    /// Projde změny světa, srovná hlasitosti a vrátí názvy souborů, které se nedaly přehrát.
    pub fn sync(&mut self, dm: &Dm, changes: &[Change], ear: Ear, audio: &Audio, set: &Settings) -> Vec<String> {
        let ws = dm.workspace();
        for c in changes {
            match *c {
                Change::Parent(id) => {
                    for d in dm.subtree(id).into_iter().filter(|d| dm.class(*d) == Some(Class::Sound)) {
                        if dm.is_descendant(d, ws) {
                            self.known.insert(d);
                        } else {
                            self.known.remove(&d);
                        }
                    }
                }
                Change::Removed(id) => {
                    self.known.remove(&id);
                }
                _ => {}
            }
        }
        let mut bad = vec![];
        for (n, r) in self.done.try_iter() {
            match r {
                Ok(p) => {
                    self.files.insert(n, Arc::new(p));
                }
                Err(_) => bad.extend(dm.sounds.get(n as usize).map(|c| c.info.name.clone())),
            }
        }

        // Hlasitost podle Nastavení: soubory z her a hudba mají vlastní posuvníky.
        let level = |t: Tone, v: f32, music: bool| {
            let (clip, k) = match t {
                Tone::Built(_) => (1.0, 1.0),
                Tone::File(n) => (dm.sounds.get(n as usize).map_or(0.0, |c| c.info.volume), set.files),
            };
            let v = if v.is_finite() { v.clamp(0.0, 2.0) } else { 0.0 };
            v * clip * k * if music { set.music } else { 1.0 } * audio.volume
        };
        let heard = |pos: Option<Vec3>, range: f32| pos.map_or([1.0; 2], |p| ear.hear(p, range));

        // Zvuky dokola. Které hrají, říká vlastnost Playing, takže je slyší i hráč, který přišel později.
        let mut want: Vec<(Id, Tone, [f32; 2], f32)> = vec![];
        let mut on = HashSet::new();
        for id in &self.known {
            let Some(s) = dm.get(*id).filter(|s| s.bool(Prop::Playing)) else { continue };
            let Some(tone) = dm.tone(*id) else { continue };
            let pos = place(dm, *id);
            if !s.bool(Prop::Looped) {
                on.insert(*id);
                if self.rung.insert(*id) && self.once.len() < MOST_ONCE {
                    let shot = Shot { tone, pos, volume: s.num(Prop::Volume), pitch: s.num(Prop::Pitch), range: s.num(Prop::MaxDistance), of: Some(*id) };
                    self.once.push(Once { shot, asked: Instant::now(), voice: None });
                }
                continue;
            }
            let k = level(tone, s.num(Prop::Volume), pos.is_none());
            want.push((*id, tone, heard(pos, s.num(Prop::MaxDistance)).map(|v| v * k), s.num(Prop::Pitch)));
        }
        self.rung.retain(|i| on.contains(i));
        want.sort_by(|a, b| (b.2[0] + b.2[1]).total_cmp(&(a.2[0] + a.2[1])));
        let playing: HashMap<Id, Tone> = want.iter().map(|w| (w.0, w.1)).collect();
        self.loops.retain(|id, l| {
            let keep = playing.get(id) == Some(&l.tone);
            if let Some(v) = l.voice.as_ref().filter(|_| !keep) {
                v.stop();
            }
            keep
        });
        for (n, (id, tone, gain, pitch)) in want.into_iter().enumerate() {
            let pcm = self.pcm(audio, tone);
            let l = self.loops.entry(id).or_insert_with(|| Loop { tone, since: Instant::now(), voice: None });
            if n >= MOST_LOOPS || gain[0].max(gain[1]) < SILENCE {
                if let Some(v) = l.voice.take() {
                    v.stop();
                }
            } else if let Some(v) = &l.voice {
                v.set(gain, pitch);
            } else if let Some(pcm) = pcm {
                let span = span(dm, tone, &pcm);
                // Zvuk, od kterého hráč odešel a vrátil se, pokračuje, jako by hrál celou dobu.
                let skip = (l.since.elapsed().as_secs_f64() * pcm.rate as f64 * tempo(pitch) as f64) as usize;
                l.voice = audio.start(Cue { pcm, span, skip, looped: true, gain, speed: pitch });
            }
        }

        // Jednorázové zvuky.
        for mut o in std::mem::take(&mut self.once) {
            // Zvuk objektu se drží dílu, ze kterého vychází.
            if let Some(p) = o.shot.of.filter(|_| o.shot.pos.is_some()).and_then(|i| place(dm, i)) {
                o.shot.pos = Some(p);
            }
            let s = &o.shot;
            let k = level(s.tone, s.volume, false);
            let gain = heard(s.pos, s.range).map(|v| v * k);
            match &o.voice {
                Some(v) if v.done() => continue,
                Some(v) => v.set(gain, s.pitch),
                None if gain[0].max(gain[1]) < SILENCE || o.asked.elapsed().as_secs_f32() > LATE => continue,
                None => {
                    if let Some(pcm) = self.pcm(audio, s.tone) {
                        let span = span(dm, s.tone, &pcm);
                        o.voice = audio.start(Cue { pcm, span, skip: 0, looped: false, gain, speed: s.pitch });
                        if o.voice.is_none() {
                            continue;
                        }
                    }
                }
            }
            self.once.push(o);
        }
        bad
    }
}

/// Která část zvuku se má přehrát.
fn span(dm: &Dm, t: Tone, pcm: &Pcm) -> (usize, usize) {
    match t {
        Tone::File(n) => dm.sounds.get(n as usize).map_or((0, pcm.frames()), |c| pcm.span(c.info.start, c.info.end)),
        Tone::Built(_) => (0, pcm.frames()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use goxx_core::Value;
    use goxx_core::sound::{Clip, ClipInfo};

    fn ear() -> Ear {
        Ear { at: Vec3::ZERO, right: Vec3::X }
    }
    fn world() -> (Dm, Id, Id) {
        let mut dm = Dm::new();
        let (ws, clip) = (dm.workspace(), include_bytes!("../../testdata/ton.ogg").to_vec());
        dm.sounds = vec![
            Clip { info: ClipInfo { name: "Tón".into(), seconds: 1.5, start: 0.5, end: 1.0, size: clip.len() as u32, ..Default::default() }, data: clip.into() },
            Clip { info: ClipInfo { name: "Vadný".into(), ..Default::default() }, data: b"OggS nic dalsiho".to_vec().into() },
        ];
        let part = dm.create_in(Class::Part, "Rádio", ws);
        dm.set(part, Prop::CFrame, Value::CF(goxx_core::CF::at(Vec3::new(30.0, 0.0, 0.0)))).unwrap();
        let s = dm.create_in(Class::Sound, "Zvuk", part);
        dm.set(s, Prop::SoundFile, Value::Str("Tón".into())).unwrap();
        dm.set(s, Prop::Looped, Value::Bool(true)).unwrap();
        (dm, part, s)
    }

    #[test]
    fn loops_follow_the_world() {
        let (mut dm, part, s) = world();
        let (audio, set) = (Audio::new(0.5), Settings::default());
        let mut a = Sounds::of(&dm);
        assert!(a.known.contains(&s));
        assert!(a.sync(&dm, &[], ear(), &audio, &set).is_empty() && a.loops.is_empty(), "bez Playing je ticho");
        dm.set(s, Prop::Playing, Value::Bool(true)).unwrap();
        a.sync(&dm, &[], ear(), &audio, &set);
        assert!(a.loops.contains_key(&s) && place(&dm, s).unwrap().x == 30.0);
        // Zničení dílu smyčku ukončí.
        dm.changes.clear();
        dm.destroy(part);
        let ch = std::mem::take(&mut dm.changes);
        a.sync(&dm, &ch, ear(), &audio, &set);
        assert!(a.loops.is_empty() && a.known.is_empty());
    }

    #[test]
    fn files_unpack_and_bad_ones_are_reported() {
        let (dm, ..) = world();
        let (audio, set) = (Audio::new(0.5), Settings::default());
        let mut a = Sounds::of(&dm);
        a.arrived(&dm, 0);
        a.arrived(&dm, 1);
        a.arrived(&dm, 9);
        let mut bad = vec![];
        let end = Instant::now();
        while (a.files.is_empty() || bad.is_empty()) && end.elapsed().as_secs() < 20 {
            bad.extend(a.sync(&dm, &[], ear(), &audio, &set));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(bad, ["Vadný"]);
        let p = &a.files[&0];
        let (from, to) = span(&dm, Tone::File(0), p);
        assert!(((to - from) as f32 / p.rate - 0.5).abs() < 0.01, "hraje jen vybraný úsek");
    }

    #[test]
    fn once_rings_once_and_can_be_silenced() {
        let (mut dm, _, s) = world();
        let (audio, set) = (Audio::new(0.5), Settings::default());
        dm.set(s, Prop::Looped, Value::Bool(false)).unwrap();
        dm.set(s, Prop::Playing, Value::Bool(true)).unwrap();
        let mut a = Sounds::of(&dm);
        a.sync(&dm, &[], ear(), &audio, &set);
        a.sync(&dm, &[], ear(), &audio, &set);
        assert_eq!(a.once.len(), 1, "čeká na soubor a podruhé už nezazní");
        a.stop(s);
        a.sync(&dm, &[], ear(), &audio, &set);
        assert!(a.once.is_empty());
        // Vypnuté cizí zvuky se zahodí hned.
        let quiet = Settings { files: 0.0, ..Settings::default() };
        a.ring(Shot { tone: Tone::File(0), pos: None, volume: 1.0, pitch: 1.0, range: 280.0, of: None });
        a.sync(&dm, &[], ear(), &audio, &quiet);
        assert!(a.once.is_empty());
        for _ in 0..200 {
            a.ring(Shot { tone: Tone::File(0), pos: None, volume: 1.0, pitch: 1.0, range: 280.0, of: None });
        }
        assert_eq!(a.once.len(), MOST_ONCE);
    }
}
