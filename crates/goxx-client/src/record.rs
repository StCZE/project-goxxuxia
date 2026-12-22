//! Snímky obrazovky (PNG) a nahrávání hry do videa (MP4 přes kodér ve Windows).

use eframe::egui::{ColorImage, Context, ScreenshotCallback, ViewportCommand};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Nejdelší záznam; delší by snadno zaplnil disk.
const LIMIT: Duration = Duration::from_secs(30 * 60);
const FPS: u32 = 30;

pub fn dir() -> PathBuf {
    crate::profile::root().join("snimky")
}

fn file(ext: &str) -> PathBuf {
    let base = goxx_core::math::local_now("_", "-");
    (1..)
        .map(|n| dir().join(if n == 1 { format!("goxxuxia_{base}.{ext}") } else { format!("goxxuxia_{base}_{n}.{ext}") }))
        .find(|p| !p.exists())
        .unwrap()
}

pub enum Done {
    Photo(Result<PathBuf, String>),
    Video(Result<PathBuf, String>),
}

struct Video {
    tx: SyncSender<(Duration, Arc<ColorImage>)>,
    began: Instant,
    next: Duration,
}

pub struct Recorder {
    video: Option<Video>,
    /// Snímky k pořízení: kolik snímků obrazovky počkat, než zmizí nabídka.
    photo: Option<u32>,
    done: (Sender<Done>, Receiver<Done>),
    busy: Arc<Mutex<u32>>,
}

impl Recorder {
    pub fn new() -> Self {
        Recorder { video: None, photo: None, done: channel(), busy: Default::default() }
    }
    pub fn photo(&mut self) {
        self.photo = Some(2);
    }
    pub fn running(&self) -> Option<Duration> {
        self.video.as_ref().map(|v| v.began.elapsed())
    }
    /// Spustí, nebo zastaví nahrávání.
    pub fn toggle(&mut self) {
        if self.video.take().is_some() {
            return;
        }
        let (tx, rx) = sync_channel::<(Duration, Arc<ColorImage>)>(4);
        let (out, path) = (self.done.0.clone(), file("mp4"));
        std::thread::spawn(move || {
            let r = write_video(&path, rx);
            if r.is_err() {
                let _ = std::fs::remove_file(&path);
            }
            let _ = out.send(Done::Video(r.map(|_| path)));
        });
        self.video = Some(Video { tx, began: Instant::now(), next: Duration::ZERO });
    }

    /// Volá se jednou za snímek; vrací hotové soubory.
    pub fn update(&mut self, ctx: &Context) -> Vec<Done> {
        if let Some(n) = &mut self.photo {
            if *n > 0 {
                *n -= 1;
            } else {
                self.photo = None;
                let out = self.done.0.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |i| {
                    std::thread::spawn(move || {
                        let _ = out.send(Done::Photo(write_photo(&file("png"), &i)));
                    });
                })));
            }
        }
        if self.video.as_ref().is_some_and(|v| v.began.elapsed() > LIMIT) {
            self.video = None;
        }
        let mut dead = false;
        if let Some(v) = &mut self.video {
            let now = v.began.elapsed();
            // Obraz se čte z grafické karty s krátkým zpožděním, víc než dva požadavky naráz nemají smysl.
            if now >= v.next && *self.busy.lock().unwrap() < 2 {
                v.next = (v.next + Duration::from_secs(1) / FPS).max(now.saturating_sub(Duration::from_millis(50)));
                *self.busy.lock().unwrap() += 1;
                let (tx, busy) = (v.tx.clone(), self.busy.clone());
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |i| {
                    *busy.lock().unwrap() -= 1;
                    let _ = tx.try_send((now, i));
                })));
            }
            // Zapisovací vlákno skončilo s chybou: přestat posílat, důvod přijde přes `done`.
            dead = matches!(v.tx.try_send((Duration::MAX, Arc::new(ColorImage::default()))), Err(TrySendError::Disconnected(_)));
        }
        if dead {
            self.video = None;
        }
        self.done.1.try_iter().collect()
    }
}

fn write_photo(path: &Path, i: &ColorImage) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let px: Vec<u8> = i.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
    let [w, h] = i.resolution();
    image::save_buffer(path, &px, w as u32, h as u32, image::ColorType::Rgb8).map_err(|e| e.to_string())?;
    Ok(path.into())
}

/// Rozměr videa: nejvýš 1920×1080 a sudé strany, jak je vyžaduje H.264.
fn video_size(w: usize, h: usize) -> (usize, usize) {
    let k = (1920.0 / w as f32).min(1080.0 / h as f32).min(1.0);
    let even = |v: usize| ((v as f32 * k) as usize / 2 * 2).max(64);
    (even(w), even(h))
}

/// Převede obraz do BGRA v dané velikosti, řádky odspodu nahoru.
fn to_bgra(i: &ColorImage, w: usize, h: usize, out: &mut Vec<u8>) {
    let [sw, sh] = i.resolution();
    let px = i.pixels();
    out.clear();
    out.reserve(w * h * 4);
    for y in (0..h).rev() {
        let row = (y * sh / h) * sw;
        for x in 0..w {
            let c = px[row + x * sw / w];
            out.extend_from_slice(&[c.b(), c.g(), c.r(), 255]);
        }
    }
}

#[cfg(windows)]
fn write_video(path: &Path, rx: Receiver<(Duration, Arc<ColorImage>)>) -> Result<(), String> {
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let mut enc: Option<(mp4::Writer, usize, usize)> = None;
    let mut buf = vec![];
    let mut last = Duration::ZERO;
    for (t, img) in rx {
        if t == Duration::MAX {
            continue;
        }
        if enc.is_none() {
            let (w, h) = video_size(img.resolution()[0], img.resolution()[1]);
            enc = Some((mp4::Writer::new(path, w as u32, h as u32).map_err(|e| e.message())?, w, h));
        }
        let (e, w, h) = enc.as_mut().unwrap();
        to_bgra(&img, *w, *h, &mut buf);
        let t = if t <= last && last > Duration::ZERO { last + Duration::from_millis(1) } else { t };
        last = t;
        e.frame(&buf, t).map_err(|e| e.message())?;
    }
    match enc {
        Some((e, ..)) => e.finish().map_err(|e| e.message()),
        None => Err(crate::i18n::raw("Video nestihlo nic zachytit.").into()),
    }
}
#[cfg(not(windows))]
fn write_video(_: &Path, _: Receiver<(Duration, Arc<ColorImage>)>) -> Result<(), String> {
    Err(crate::i18n::raw("Nahrávání videa umí jen verze pro Windows.").into())
}

/// Zápis H.264 do MP4 přes Media Foundation, součást Windows.
#[cfg(windows)]
mod mp4 {
    use std::path::Path;
    use std::time::Duration;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::{HSTRING, Result};

    pub struct Writer {
        sink: IMFSinkWriter,
        stream: u32,
    }

    fn pair(a: u32, b: u32) -> u64 {
        (a as u64) << 32 | b as u64
    }

    impl Writer {
        pub fn new(path: &Path, w: u32, h: u32) -> Result<Self> {
            // SAFETY: běžná volání COM; objekty si počítají odkazy samy a zůstávají v tomto vlákně.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
                let sink = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, None)?;
                let kind = |sub: &windows::core::GUID| -> Result<IMFMediaType> {
                    let m = MFCreateMediaType()?;
                    m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                    m.SetGUID(&MF_MT_SUBTYPE, sub)?;
                    m.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                    m.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
                    m.SetUINT64(&MF_MT_FRAME_RATE, pair(super::FPS, 1))?;
                    m.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
                    Ok(m)
                };
                let out = kind(&MFVideoFormat_H264)?;
                // Asi 0,13 bitu na bod: 720p vychází na 3,6 Mb/s, 1080p na 8 Mb/s.
                out.SetUINT32(&MF_MT_AVG_BITRATE, (w * h * super::FPS / 100 * 13).clamp(1_000_000, 12_000_000))?;
                let stream = sink.AddStream(&out)?;
                sink.SetInputMediaType(stream, &kind(&MFVideoFormat_RGB32)?, None)?;
                sink.BeginWriting()?;
                Ok(Writer { sink, stream })
            }
        }

        pub fn frame(&mut self, bgra: &[u8], at: Duration) -> Result<()> {
            // SAFETY: mezi Lock a Unlock je `p` platný na `bgra.len()` bajtů, tolik jsme si vyžádali.
            unsafe {
                let b = MFCreateMemoryBuffer(bgra.len() as u32)?;
                let mut p = std::ptr::null_mut();
                b.Lock(&mut p, None, None)?;
                std::ptr::copy_nonoverlapping(bgra.as_ptr(), p, bgra.len());
                b.Unlock()?;
                b.SetCurrentLength(bgra.len() as u32)?;
                let s = MFCreateSample()?;
                s.AddBuffer(&b)?;
                s.SetSampleTime((at.as_micros() * 10) as i64)?;
                s.SetSampleDuration(10_000_000 / super::FPS as i64)?;
                self.sink.WriteSample(self.stream, &s)
            }
        }

        pub fn finish(self) -> Result<()> {
            // SAFETY: po Finalize se zapisovač už nepoužívá.
            unsafe { self.sink.Finalize() }
        }
    }
}

/// Otevře složku se snímky v Průzkumníku.
pub fn open_dir() {
    let d = dir();
    let _ = std::fs::create_dir_all(&d);
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(&d).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(&d).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test]
    fn sizes_are_even_and_limited() {
        assert_eq!(video_size(1281, 761), (1280, 760));
        assert_eq!(video_size(3840, 2160), (1920, 1080));
        assert_eq!(video_size(10, 10), (64, 64));
    }

    /// Zapíše skutečné video a přečte ho zpátky systémovým přehrávačem.
    #[cfg(windows)]
    #[test]
    fn video_can_be_read_back() {
        use windows::Win32::Media::MediaFoundation::*;
        use windows::core::HSTRING;
        let path = std::env::temp_dir().join(format!("goxx-video-{}.mp4", std::process::id()));
        let (w, h) = (320usize, 200usize);
        let mut enc = mp4::Writer::new(&path, w as u32, h as u32).unwrap();
        let mut buf = vec![];
        for n in 0..45u32 {
            let img = ColorImage::filled([w, h], Color32::from_rgb(200, (n * 5) as u8, 30));
            to_bgra(&img, w, h, &mut buf);
            enc.frame(&buf, Duration::from_millis(n as u64 * 33)).unwrap();
        }
        enc.finish().unwrap();
        // SAFETY: stejné předpoklady jako při zápisu.
        unsafe {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None).unwrap();
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let size = r.GetNativeMediaType(stream, 0).unwrap().GetUINT64(&MF_MT_FRAME_SIZE).unwrap();
            assert_eq!((size >> 32, size & 0xFFFF_FFFF), (w as u64, h as u64));
            let (mut frames, mut end) = (0, 0i64);
            loop {
                let (mut flags, mut time, mut s) = (0u32, 0i64, None);
                r.ReadSample(stream, 0, None, Some(&mut flags), Some(&mut time), Some(&mut s)).unwrap();
                if s.is_some() {
                    frames += 1;
                    end = end.max(time);
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    break;
                }
            }
            assert_eq!(frames, 45);
            assert!((end / 10_000 - 44 * 33).abs() < 40, "{end}");
        }
        let _ = std::fs::remove_file(path);
    }
}
