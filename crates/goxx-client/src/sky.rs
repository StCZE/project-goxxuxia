//! Jak vypadá obloha: přechody počasí, vlastní obrázek oblohy a co z nastavení hry dostane vykreslování.

use crate::render::{Env, Frame, Particle, lin};
use goxx_core::math::Rng;
use goxx_core::terrain::{from_text, to_text};
use goxx_core::weather::{self, CLOUDY, FOG, RAIN, SAND, SNOW, STORM, Strike, Weather};
use goxx_core::{Class, Dm, Prop, Vec2, Vec3, vec3};
use std::sync::Arc;

/// Největší obrázek oblohy, který se uloží do hry a přijme od serveru.
pub const PANO: (u32, u32) = (2048, 1024);
pub const PANO_BYTES: usize = 1_500_000;

/// Obrázek celé oblohy, šířka je dvojnásobek výšky.
pub struct Pano {
    pub size: (u32, u32),
    pub rgba: Vec<u8>,
}

/// Přečte obrázek uložený ve hře. Data přišla třeba od cizího serveru, takže se nic nepředpokládá.
pub fn read_pano(text: &str) -> Result<Pano, String> {
    if text.len() > PANO_BYTES * 4 / 3 + 8 {
        return Err("obrázek oblohy je moc velký".into());
    }
    let b = from_text(text).ok_or("obrázek oblohy je poškozený")?;
    let img = decode(&b, PANO.0, PANO.1)?;
    Ok(Pano { size: (img.width(), img.height()), rgba: img.into_raw() })
}

fn decode(b: &[u8], w: u32, h: u32) -> Result<image::RgbaImage, String> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut l = image::Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(w), Some(h), Some(600 << 20));
    r.limits(l);
    r.decode().map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

/// Zmenší obrázek ze souboru a převede ho na text do hry. Údaje o fotoaparátu a místě se tím zahodí.
pub fn make_pano(file: &[u8]) -> Result<String, String> {
    let img = decode(file, 16384, 8192)?;
    let (w, h) = img.dimensions();
    if w < 256 || (w as f32 / h as f32 - 2.0).abs() > 0.06 {
        return Err(crate::i18n::fill(crate::i18n::raw("Obrázek oblohy musí mít šířku dvakrát větší než výšku, tenhle má {} × {}."), &[&w, &h]));
    }
    let (nw, nh) = if w > PANO.0 { PANO } else { (w, w / 2) };
    let small = if (w, h) == (nw, nh) { img } else { image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle) };
    let rgb = image::DynamicImage::ImageRgba8(small).to_rgb8();
    for q in [88, 75, 60, 40] {
        let mut out = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).encode_image(&rgb).map_err(|e| e.to_string())?;
        if out.len() <= PANO_BYTES {
            return Ok(to_text(&out));
        }
    }
    Err("obrázek oblohy je moc velký".into())
}

/// Co je právě ve vzduchu. Mezi dvěma druhy počasí se přechází plynule.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    pub cover: f32,
    pub gloom: f32,
    pub rain: f32,
    pub snow: f32,
    pub sand: f32,
    /// O kolik mlha houstne, 1 / vzdálenost.
    pub haze: f32,
    pub murk: f32,
    pub storm: f32,
    pub wet: f32,
    pub white: f32,
    pub wind: Vec3,
}

impl Mood {
    pub fn of(w: Weather) -> Mood {
        let p = w.power;
        let clear = Mood { wind: w.wind, ..Mood::default() };
        // Když autor vítr nenastavil, bouře si ho udělá sama.
        let gust = |speed: f32| if w.wind.length() > 8.0 { w.wind } else { w.wind + vec3(0.92, 0.0, 0.39) * speed };
        match w.kind {
            CLOUDY => Mood { cover: 0.55 + 0.45 * p, gloom: 0.10 + 0.15 * p, ..clear },
            RAIN => Mood { cover: 0.8 + 0.2 * p, gloom: 0.15 + 0.35 * p, rain: 0.2 + 0.6 * p, wet: 1.0, haze: p / 900.0, ..clear },
            STORM => Mood { cover: 1.0, gloom: 0.55 + 0.35 * p, rain: 0.5 + 0.5 * p, wet: 1.0, haze: p / 650.0, storm: 0.3 + 0.7 * p, wind: gust(14.0 + 16.0 * p), ..clear },
            SNOW => Mood { cover: 0.7 + 0.3 * p, gloom: 0.10, snow: 0.2 + 0.8 * p, white: 0.35 + 0.65 * p, haze: p / 420.0, ..clear },
            FOG => Mood { cover: 0.35 + 0.3 * p, gloom: 0.05, murk: 1.0, haze: 1.0 / (420.0 - 330.0 * p), ..clear },
            SAND => Mood { cover: 0.2, gloom: 0.15 * p, sand: 0.35 + 0.65 * p, haze: 1.0 / (380.0 - 290.0 * p), wind: gust(26.0 + 24.0 * p), ..clear },
            _ => clear,
        }
    }
    /// Přiblíží se k cíli. `fast` zrychlí přechod (náhled ve Studiu).
    fn step(&mut self, to: &Mood, dt: f32, fast: f32) {
        let go = |a: &mut f32, b: f32, up: f32, down: f32| {
            let k = dt * fast;
            *a += (b - *a).clamp(-down * k, up * k);
        };
        go(&mut self.cover, to.cover, 0.12, 0.10);
        go(&mut self.gloom, to.gloom, 0.10, 0.10);
        // Prší až z mraků a mraky odejdou až po dešti.
        let ready = ((self.cover - 0.35) / 0.4).clamp(0.0, 1.0);
        go(&mut self.rain, to.rain * ready, 0.14, 0.16);
        go(&mut self.snow, to.snow * ready, 0.14, 0.16);
        go(&mut self.storm, to.storm * ready, 0.2, 0.2);
        go(&mut self.sand, to.sand, 0.12, 0.12);
        go(&mut self.murk, to.murk, 0.12, 0.12);
        go(&mut self.haze, to.haze, 0.0016, 0.0016);
        go(&mut self.wet, to.wet * (self.rain * 4.0).min(1.0), 0.16, 0.025);
        go(&mut self.white, to.white * (self.snow * 4.0).min(1.0), 0.035, 0.03);
        self.wind += (to.wind - self.wind) * (1.0 - (-0.5 * dt * fast).exp());
    }
}

struct Bolt {
    points: Vec<(Vec3, f32)>,
    age: f32,
    far: f32,
    thunder: bool,
}

/// Obloha jedné scény: počasí, blesky a rozbalený obrázek.
#[derive(Default)]
pub struct Sky {
    mood: Option<Mood>,
    drift: Vec2,
    last: Option<f32>,
    bolts: Vec<Bolt>,
    flash: f32,
    pano: (String, Option<Arc<Pano>>),
    /// Hřmění, které se má právě ozvat: hlasitost a výška.
    pub thunder: Vec<(f32, f32)>,
    /// Studio ukazuje změnu počasí rychleji.
    pub fast: bool,
    /// Bez záblesků pro hráče, kterým blikání vadí.
    pub calm: bool,
}

impl Sky {
    pub fn mood(&self) -> Mood {
        self.mood.unwrap_or_default()
    }

    pub fn update(&mut self, dm: &Dm, eye: Vec3, time: f32, dt: f32, f: &mut Frame) {
        self.thunder.clear();
        let w = Weather::of(dm);
        let to = Mood::of(w);
        let m = self.mood.get_or_insert(to);
        m.step(&to, dt, if self.fast { 6.0 } else { 1.0 });
        self.drift += Vec2::new(0.0040 + m.wind.x * 0.0007, m.wind.z * 0.0007) * dt;
        let storm = m.storm;
        let since = self.last.replace(time).unwrap_or(time);
        if storm > 0.3 && w.kind == STORM {
            for s in weather::strikes(since, time, w.power) {
                self.strike(s, eye);
            }
        }
        self.flash = 0.0;
        let calm = self.calm;
        for b in &mut self.bolts {
            let was = b.age;
            b.age += dt;
            // Dvě rychlá bliknutí a doznění.
            let k = if b.age < 0.07 { 1.0 } else if b.age < 0.12 { 0.25 } else { 0.85 * (-(b.age - 0.12) * 7.0).exp() };
            let near = (1.25 - b.far / 900.0).clamp(0.3, 1.0);
            if !calm {
                self.flash = self.flash.max(k * near);
            }
            let glow = if calm { (0.5 - b.age).max(0.0) } else { k };
            if glow > 0.02 {
                f.particles.extend(b.points.iter().map(|(p, r)| Particle { at: [p.x, p.y, p.z, -r], color: [3.0, 3.4, 5.0, glow] }));
            }
            // Zvuk letí pomaleji než světlo.
            let delay = b.far / 420.0;
            if b.thunder && was <= delay && b.age > delay {
                b.thunder = false;
                self.thunder.push(((1.3 - b.far / 800.0).clamp(0.35, 1.2), 1.15 - b.far / 1600.0));
            }
        }
        self.bolts.retain(|b| b.age < 0.8 || b.thunder);
        let text = dm.get(dm.service(Class::Lighting)).map_or("", |l| l.text(Prop::SkyImage));
        if self.pano.0 != text {
            self.pano = (text.into(), pano_of(text));
        }
    }

    fn strike(&mut self, s: Strike, eye: Vec3) {
        let mut r = Rng::new(s.seed as u64);
        let mut points = vec![];
        let top = s.at + vec3(r.range(-50.0, 50.0), 330.0, r.range(-50.0, 50.0));
        let far = s.at.distance(eye.with_y(0.0));
        // V dálce by tenký blesk zmizel, tak je silnější.
        let width = 0.55 + far * 0.0022;
        let mut arm = |r: &mut Rng, mut at: Vec3, end: Vec3, w: f32| {
            let n = 14;
            let mut joints = vec![at];
            for i in 1..=n {
                let k = i as f32 / n as f32;
                let wobble = if i == n { 0.0 } else { at.distance(end).min(120.0) * 0.10 };
                at = at.lerp(end, 1.0 / (n - i + 1) as f32) + vec3(r.range(-wobble, wobble), 0.0, r.range(-wobble, wobble));
                let from = joints[i - 1];
                let steps = (from.distance(at) / (w * 0.9)).ceil().min(60.0) as i32;
                points.extend((0..steps).map(|j| (from.lerp(at, j as f32 / steps as f32), w * (1.0 - 0.3 * k))));
                joints.push(at);
            }
            joints
        };
        let main = arm(&mut r, top, s.at, width);
        for j in [3, 6, 8] {
            let from = main[j];
            let end = from + vec3(r.range(-90.0, 90.0), -r.range(50.0, 120.0), r.range(-90.0, 90.0));
            arm(&mut r, from, end.with_y(end.y.max(20.0)), width * 0.5);
        }
        self.bolts.push(Bolt { points, age: 0.0, far, thunder: true });
    }

    pub fn env(&self, dm: &Dm) -> Env {
        env(dm, &self.mood(), self.drift, self.flash, self.pano.1.clone())
    }
}

fn pano_of(text: &str) -> Option<Arc<Pano>> {
    if text.is_empty() {
        return None;
    }
    read_pano(text).map(Arc::new).map_err(|e| eprintln!("{e}")).ok()
}

/// Obloha a světlo ustáleného počasí (náhledy).
pub fn env_of(dm: &Dm) -> Env {
    let text = dm.get(dm.service(Class::Lighting)).map_or("", |l| l.text(Prop::SkyImage));
    env(dm, &Mood::of(Weather::of(dm)), Vec2::ZERO, 0.0, pano_of(text))
}

fn env(dm: &Dm, mood: &Mood, drift: Vec2, flash: f32, pano: Option<Arc<Pano>>) -> Env {
    let Some(l) = dm.get(dm.service(Class::Lighting)) else { return Env::default() };
    Env {
        clock: l.num(Prop::ClockTime),
        runs: l.num(Prop::DayLength) > 0.0,
        brightness: l.num(Prop::Brightness).clamp(0.0, 4.0),
        ambient: l.color(Prop::Ambient),
        fog: l.color(Prop::FogColor),
        fog_end: l.num(Prop::FogEnd),
        sky_top: l.color(Prop::SkyTop),
        sky_hor: l.color(Prop::SkyHorizon),
        clouds: l.num(Prop::Clouds).clamp(0.0, 1.0),
        sun: l.num(Prop::SunSize).clamp(0.0, 12.0),
        sun_color: lin(l.color(Prop::SunColor)),
        moon: l.num(Prop::MoonSize).clamp(0.0, 12.0),
        stars: l.num(Prop::Stars).clamp(0.0, 4.0),
        mood: *mood,
        drift,
        flash,
        pano,
        background: None,
    }
}

/// Barvy a síla světla pro jeden okamžik dne.
pub struct Light {
    pub dir: Vec3,
    pub power: f32,
    pub color: [f32; 3],
    /// 0 = den, 1 = noc.
    pub night: f32,
    /// Červánky.
    pub glow: f32,
    pub sun: Vec3,
    pub moon: Vec3,
    pub ambient: [f32; 3],
    pub top: [f32; 3],
    pub hor: [f32; 3],
    pub fog: [f32; 3],
    pub fog_end: f32,
    pub stars: f32,
    /// Jas obrázku oblohy.
    pub pano: f32,
}

fn lum(c: [f32; 3]) -> f32 {
    c[0] * 0.21 + c[1] * 0.72 + c[2] * 0.07
}
fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
/// V noci barva ztmavne a zmodrá, ale jen když není tmavá už sama od autora.
fn at_night(c: [f32; 3], cap: f32, night: f32) -> [f32; 3] {
    let k = cap / lum(c).max(1e-6);
    if k >= 1.0 {
        return c;
    }
    let cold = [0.72, 0.95, 1.5];
    std::array::from_fn(|i| c[i] * (k * cold[i]).min(1.0).powf(night))
}

impl Env {
    pub fn light(&self) -> Light {
        let m = &self.mood;
        let a = (self.clock.rem_euclid(24.0) - 6.0) / 12.0 * std::f32::consts::PI;
        let sun = vec3(a.cos() * 0.8, a.sin(), -0.45).normalize();
        // Měsíc stojí naproti slunci, a tak vychází, když slunce zapadá.
        let moon = vec3(-sun.x, -sun.y, 0.5).normalize();
        let night = 1.0 - ((sun.y + 0.16) / 0.24).clamp(0.0, 1.0);
        let glow = ((0.34 - sun.y.abs()) / 0.30).clamp(0.0, 1.0) * (1.0 - night) * (1.0 - 0.85 * m.cover);
        let warm = (1.0 - sun.y / 0.5).clamp(0.0, 1.0);
        // Slunce i měsíc u obzoru zeslábnou na nulu, takže výměna směru světla není vidět.
        let by_day = sun.y > -0.07;
        let (dir, color, power) = if by_day {
            let c = [1.0, 0.95 - 0.22 * warm, 0.86 - 0.42 * warm];
            (sun.with_y(sun.y.max(0.14)).normalize(), std::array::from_fn(|i| c[i] * self.sun_color[i]), smooth(-0.07, 0.16, sun.y) * (1.0 - 0.25 * glow))
        } else {
            (moon.with_y(moon.y.max(0.30)).normalize(), [0.42, 0.52, 0.78], 0.42 * smooth(0.07, 0.26, moon.y))
        };
        let shade = m.cover * (0.62 + 0.36 * m.gloom.max(m.rain).max(m.snow).max(m.storm).min(1.0)) + m.sand * 0.35 + m.murk * 0.25;
        let dim = 1.0 - 0.55 * m.gloom;
        let mut top = at_night(lin(self.sky_top), 0.010, night);
        let mut hor = at_night(lin(self.sky_hor), 0.060, night);
        let mut fog = at_night(lin(self.fog), 0.035, night);
        // Jak světlo je venku oproti poledni; podle toho se ztlumí i barvy počasí.
        let day = (lum(hor) / lum(lin(self.sky_hor)).max(1e-4)).clamp(0.02, 1.0).max(0.045);
        let grey = |c: f32, k: f32| [c * 0.95 * k, c * k, c * 1.06 * k];
        let g = day * dim;
        let light = lum(lin(self.sky_hor)).max(0.25);
        hor = mix(hor, grey(light * 0.72, g), m.cover * 0.92);
        top = mix(top, grey(light * 0.42, g), m.cover * 0.92);
        fog = mix(fog, grey(light * 0.62, g), m.cover * 0.80);
        let mist = grey(0.62, day);
        let tan = [0.50 * g, 0.31 * g, 0.145 * g];
        for (c, k) in [(&mut fog, 1.0), (&mut hor, 0.95), (&mut top, 0.75)] {
            *c = mix(mix(*c, mist, m.murk * k), tan, m.sand * k);
        }
        let ambient = at_night(lin(self.ambient), 0.13, night).map(|c| c * 2.1 * (1.0 - 0.35 * night) * (1.0 - 0.38 * m.gloom));
        let f = self.flash;
        let ambient = [ambient[0] + 1.1 * f, ambient[1] + 1.2 * f, ambient[2] + 1.6 * f];
        // Odmocnina odpovídá vnímání oka, hvězdy tak mizí po celé svítání.
        let dark = 1.0 - smooth(0.11, 0.42, lum(top).sqrt());
        Light {
            dir,
            power: self.brightness * power * (1.0 - shade).max(0.02),
            color,
            night,
            glow,
            sun,
            moon,
            ambient,
            top,
            hor,
            fog,
            fog_end: 1.0 / (1.0 / self.fog_end.max(10.0) + m.haze),
            // Hvězdy ukáže každá dost tmavá obloha, i ve dne ve vesmíru.
            stars: self.stars * if self.pano.is_some() { 0.0 } else { dark } * (1.0 - m.cover) * (1.0 - m.murk.max(m.sand)),
            pano: if self.pano.is_none() { 0.0 } else if self.runs { (0.06f32).powf(night) } else { 1.0 },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_has_no_jumps() {
        let mut last: Option<Light> = None;
        for i in 0..=2400 {
            let e = Env { clock: i as f32 * 0.01, ..Env::default() };
            let l = e.light();
            if let Some(o) = &last {
                let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() < 0.03, "{what} skočí v {:.2} h: {a} a {b}", e.clock);
                near(o.night, l.night, "noc");
                near(o.stars, l.stars, "hvězdy");
                near(o.power, l.power, "síla světla");
                (0..3).for_each(|k| near(o.hor[k], l.hor[k], "obzor"));
                (0..3).for_each(|k| near(o.ambient[k], l.ambient[k], "okolní světlo"));
                // Směr se smí prohodit jen ve chvíli, kdy světlo nesvítí.
                assert!(o.dir.dot(l.dir) > 0.99 || l.power + o.power < 0.01, "světlo přeskočí v {} h", e.clock);
            }
            last = Some(l);
        }
        let (noon, midnight) = (Env { clock: 12.0, ..Env::default() }.light(), Env { clock: 0.0, ..Env::default() }.light());
        assert!(lum(midnight.top) < 0.02 && lum(noon.top) > 0.1);
        assert!(midnight.stars > 0.9 && noon.stars == 0.0);
    }

    #[test]
    fn dark_sky_of_the_author_stays() {
        let c = [0.004, 0.0085, 0.033];
        assert_eq!(at_night(c, 0.010, 1.0), c);
    }

    #[test]
    fn weather_changes_smoothly_and_settles() {
        let mut m = Mood::default();
        let to = Mood::of(Weather { kind: STORM, power: 1.0, wind: Vec3::ZERO });
        for _ in 0..60 * 40 {
            let old = m;
            m.step(&to, 1.0 / 60.0, 1.0);
            assert!((m.rain - old.rain).abs() < 0.01 && (m.cover - old.cover).abs() < 0.01);
            assert!(m.rain == 0.0 || m.cover > 0.3, "déšť bez mraků");
        }
        assert!((m.rain - to.rain).abs() < 0.01 && (m.wind - to.wind).length() < 0.1 && m.wet > 0.99);
        for _ in 0..60 * 60 {
            m.step(&Mood::default(), 1.0 / 60.0, 1.0);
        }
        assert!(m.rain == 0.0 && m.wet == 0.0 && m.cover == 0.0);
    }

    #[test]
    fn pictures_of_the_sky_are_checked() {
        let png = |w: u32, h: u32| {
            let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 180]));
            let mut b = std::io::Cursor::new(vec![]);
            image::DynamicImage::ImageRgb8(img).write_to(&mut b, image::ImageFormat::Png).unwrap();
            b.into_inner()
        };
        let text = make_pano(&png(4096, 2048)).unwrap();
        let p = read_pano(&text).unwrap();
        assert_eq!(p.size, PANO);
        assert_eq!(p.rgba.len(), 2048 * 1024 * 4);
        assert_eq!(read_pano(&make_pano(&png(512, 256)).unwrap()).unwrap().size, (512, 256));
        assert!(make_pano(&png(512, 512)).is_err(), "čtverec není panorama");
        assert!(make_pano(b"MZ tohle neni obrazek").is_err());
        assert!(read_pano("!!!").is_err() && read_pano(&to_text(b"nic")).is_err());
        // Větší obrázek, než Studio samo vyrobí, se od serveru nepřijme.
        assert!(read_pano(&to_text(&png(4096, 2048))).is_err());
        assert!(read_pano(&"A".repeat(PANO_BYTES * 2)).is_err());
    }
}
