//! Rozbalení zvukových souborů WAV, OGG a MP3. Soubor může být z cizí hry, proto se tu nevěří ničemu.

use goxx_core::sound::{self, MAX_SECONDS};
use std::io::Cursor;
use std::sync::Arc;
use std::time::{Duration, Instant};
use symphonia::core::errors::Error;
use symphonia::core::formats::TrackType;
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;

/// Rozbalený zvuk, připravený k přehrání.
pub struct Pcm {
    pub rate: f32,
    /// Jeden nebo dva kanály, vzorky se střídají.
    pub channels: usize,
    pub data: Vec<i16>,
}
impl Pcm {
    pub fn frames(&self) -> usize {
        self.data.len() / self.channels
    }
    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.rate
    }
    /// Úsek od–do v sekundách převedený na vzorky; nesmyslný úsek znamená celý zvuk.
    pub fn span(&self, start: f32, end: f32) -> (usize, usize) {
        let n = self.frames();
        let (a, b) = ((start.max(0.0) * self.rate) as usize, ((end.max(0.0) * self.rate).round() as usize).min(n));
        if b < a + (self.rate * 0.02) as usize { (0, n) } else { (a, b) }
    }
    /// Nejvyšší výchylka v `n` stejně dlouhých úsecích, pro obrázek průběhu.
    pub fn peaks(&self, n: usize) -> Vec<f32> {
        let all = self.data.len();
        (0..n).map(|i| self.data[all * i / n..(all * (i + 1) / n).max(all * i / n + 1).min(all)].iter().fold(0, |m, v| m.max(v.unsigned_abs())) as f32 / 32768.0).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bad {
    Kind,
    Broken,
    Long,
    Big,
}
impl Bad {
    #[cfg(test)]
    pub const ALL: [Bad; 4] = [Bad::Kind, Bad::Broken, Bad::Long, Bad::Big];
    pub fn text(self) -> &'static str {
        match self {
            Bad::Kind => "Tohle není zvuk WAV, OGG ani MP3.",
            Bad::Broken => "Soubor se zvukem je poškozený.",
            Bad::Long => "Zvuk je delší než 5 minut.",
            Bad::Big => "Soubor je větší než 8 MB. Hudbu ulož jako OGG nebo MP3.",
        }
    }
}

/// Rozbalí soubor. Ani pád knihovny na poškozených datech nesmí shodit hru.
pub fn decode(b: &Arc<Vec<u8>>) -> Result<Pcm, Bad> {
    if b.len() > sound::MAX_FILE {
        return Err(Bad::Big);
    }
    let b = b.clone();
    std::panic::catch_unwind(move || unpack(&b)).unwrap_or(Err(Bad::Broken))
}

/// Přeskočí popisky ID3 na začátku MP3 (obrázek alba a podobně).
fn without_tags(mut b: &[u8]) -> &[u8] {
    while let [b'I', b'D', b'3', _, _, flags, s @ ..] = b {
        let Some(s) = s.first_chunk::<4>() else { break };
        let size = s.iter().fold(0usize, |n, x| n << 7 | (*x & 127) as usize) + 10 + if flags & 16 > 0 { 10 } else { 0 };
        b = b.get(size..).unwrap_or(&[]);
    }
    b
}

fn unpack(b: &[u8]) -> Result<Pcm, Bad> {
    let kind = sound::format(b).ok_or(Bad::Kind)?;
    let stream = MediaSourceStream::new(Box::new(Cursor::new(without_tags(b).to_vec())), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(kind);
    let mut format = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default()).map_err(|_| Bad::Broken)?;
    let track = format.default_track(TrackType::Audio).ok_or(Bad::Broken)?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or(Bad::Broken)?;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(params, &Default::default()).map_err(|_| Bad::Broken)?;

    let end = Instant::now() + Duration::from_secs(20);
    // Tvar zvuku (vzorků za sekundu, kanálů) určí první kousek a pak se už nesmí změnit.
    let mut shape = None;
    let mut out: Vec<i16> = vec![];
    let mut part: Vec<i16> = vec![];
    let (mut good, mut wrong) = (0u32, 0u32);
    loop {
        if Instant::now() > end || wrong > 20 + good / 20 {
            return Err(Bad::Broken);
        }
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) | Err(Error::IoError(_) | Error::ResetRequired) => break,
            Err(_) => {
                wrong += 1;
                continue;
            }
        };
        if packet.track_id != id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(Error::DecodeError(_) | Error::IoError(_)) => {
                wrong += 1;
                continue;
            }
            Err(_) => break,
        };
        good += 1;
        let now = (buf.spec().rate(), buf.spec().channels().count());
        if *shape.get_or_insert(now) != now || !(4000..=400_000).contains(&now.0) || !(1..=8).contains(&now.1) {
            return Err(Bad::Broken);
        }
        buf.copy_to_vec_interleaved(&mut part);
        // Víc kanálů se složí do dvou: liché vlevo, sudé vpravo.
        if now.1 > 2 {
            let half = now.1.div_ceil(2) as i32;
            for f in part.chunks_exact(now.1) {
                for side in 0..2 {
                    out.push((f.iter().skip(side).step_by(2).map(|v| *v as i32).sum::<i32>() / half) as i16);
                }
            }
        } else {
            out.extend_from_slice(&part);
        }
        if out.len() as f32 / now.1.min(2) as f32 > (MAX_SECONDS + 0.5) * now.0 as f32 {
            return Err(Bad::Long);
        }
    }
    let (rate, ch) = shape.ok_or(Bad::Broken)?;
    let channels = ch.min(2);
    // Nahrávky s velmi jemným vzorkováním by zbytečně zabíraly paměť.
    let k = rate.div_ceil(48_000) as usize;
    if k > 1 {
        let n = out.len() / channels / k;
        for i in 0..n {
            for c in 0..channels {
                let sum: i32 = (0..k).map(|j| out[(i * k + j) * channels + c] as i32).sum();
                out[i * channels + c] = (sum / k as i32) as i16;
            }
        }
        out.truncate(n * channels);
    }
    let pcm = Pcm { rate: rate as f32 / k as f32, channels, data: out };
    if pcm.seconds() < 0.02 { Err(Bad::Broken) } else { Ok(pcm) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAV: &[u8] = include_bytes!("../testdata/ton.wav");
    const OGG: &[u8] = include_bytes!("../testdata/ton.ogg");
    const MP3: &[u8] = include_bytes!("../testdata/ton.mp3");

    fn of(b: &[u8]) -> Result<Pcm, Bad> {
        decode(&Arc::new(b.to_vec()))
    }
    /// Výška tónu podle počtu průchodů nulou uprostřed zvuku.
    fn hz(p: &Pcm, c: usize) -> f32 {
        let (a, b) = p.span(0.4, 1.2);
        let v: Vec<i16> = (a..b).map(|i| p.data[i * p.channels + c]).collect();
        v.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count() as f32 / 2.0 / 0.8
    }

    #[test]
    fn all_three_formats_sound_right() {
        for (b, name, ch) in [(WAV, "wav", 1), (OGG, "ogg", 2), (MP3, "mp3", 2)] {
            let p = of(b).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(p.channels, ch, "{name}");
            assert!((p.seconds() - 1.5).abs() < 0.08, "{name}: {}", p.seconds());
            assert!((hz(&p, 0) - 440.0).abs() < 4.0, "{name}: {}", hz(&p, 0));
            assert!(ch == 1 || (hz(&p, 1) - 660.0).abs() < 4.0, "{name}: {}", hz(&p, 1));
            let peak = p.peaks(10);
            assert!(peak.len() == 10 && peak[2..8].iter().all(|v| (v - 0.5).abs() < 0.08), "{name}: {peak:?}");
        }
    }

    #[test]
    fn tags_with_album_pictures_are_skipped() {
        let mut b = b"ID3\x04\0\0\0\0\x20\0".to_vec();
        b.extend(vec![0xFF; 32 << 7]);
        b.extend(MP3);
        assert!((of(&b).unwrap().seconds() - 1.5).abs() < 0.08);
        // Lživá délka popisku přeskočí celý soubor.
        assert_eq!(of(b"ID3\x04\0\0\x7F\x7F\x7F\x7Fabc").err(), Some(Bad::Broken));
        assert_eq!(of(b"ID3\x04").err(), Some(Bad::Broken));
    }

    #[test]
    fn foreign_and_damaged_files_are_refused() {
        assert_eq!(of(b"").err(), Some(Bad::Kind));
        assert_eq!(of(b"MZ this is a program").err(), Some(Bad::Kind));
        assert_eq!(of(&vec![0; sound::MAX_FILE + 1]).err(), Some(Bad::Big));
        for b in [WAV, OGG, MP3] {
            assert!(of(&b[..14]).is_err());
        }
        // Náhodně rozbité soubory: výsledek je chyba nebo krátký zvuk, nikdy pád ani zaseknutí.
        let mut seed = 7u32;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as usize % n
        };
        let quiet = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let start = Instant::now();
        for i in 0..240 {
            let mut b = [WAV, OGG, MP3][i % 3].to_vec();
            for _ in 0..1 + rnd(40) {
                let at = if rnd(2) == 0 { rnd(64) } else { rnd(b.len()) };
                b[at] = rnd(256) as u8;
            }
            let n = b.len();
            b.truncate(n / 2 + rnd(n / 2));
            if let Ok(p) = of(&b) {
                assert!(p.seconds() <= MAX_SECONDS + 1.0 && p.rate >= 4000.0);
            }
        }
        std::panic::set_hook(quiet);
        assert!(start.elapsed() < Duration::from_secs(40));
    }

    #[test]
    fn long_and_very_fine_recordings_are_limited() {
        let wav = |rate: u32, ch: u16, frames: usize| {
            let n = (frames * ch as usize * 2) as u32;
            let mut b = b"RIFF".to_vec();
            b.extend((36 + n).to_le_bytes());
            b.extend(b"WAVEfmt \x10\0\0\0\x01\0");
            b.extend(ch.to_le_bytes());
            b.extend(rate.to_le_bytes());
            b.extend((rate * ch as u32 * 2).to_le_bytes());
            b.extend((ch * 2).to_le_bytes());
            b.extend(b"\x10\0data");
            b.extend(n.to_le_bytes());
            b.extend((0..frames).flat_map(|_| (0..ch).flat_map(|c| (1000 * (c as i16 + 1)).to_le_bytes())));
            b
        };
        assert_eq!(of(&wav(8000, 1, 8000 * 302)).err(), Some(Bad::Long));
        let p = of(&wav(192_000, 2, 192_000)).unwrap();
        assert!(p.rate == 48_000.0 && (p.seconds() - 1.0).abs() < 0.01 && p.data[..2] == [1000, 2000]);
        let p = of(&wav(48_000, 6, 4800)).unwrap();
        assert!(p.channels == 2 && p.data[..2] == [3000, 4000], "{:?}", &p.data[..2]);
        assert_eq!(of(&wav(10, 1, 4000)).err(), Some(Bad::Broken));
        assert_eq!(p.span(5.0, 1.0), (0, p.frames()));
        assert_eq!(p.span(f32::NAN, f32::NAN), (0, p.frames()));
    }
}
