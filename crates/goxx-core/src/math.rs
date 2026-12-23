use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::ops::Mul;

/// Souřadnicový rámec: pozice a natočení (obdoba „CFrame“).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CF {
    pub p: Vec3,
    pub r: Quat,
}

impl Default for CF {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl CF {
    pub const IDENTITY: CF = CF { p: Vec3::ZERO, r: Quat::IDENTITY };

    pub fn new(p: Vec3, r: Quat) -> Self {
        CF { p, r }
    }
    pub fn at(p: Vec3) -> Self {
        CF { p, r: Quat::IDENTITY }
    }
    pub fn xyz(x: f32, y: f32, z: f32) -> Self {
        Self::at(Vec3::new(x, y, z))
    }
    pub fn yaw(p: Vec3, yaw: f32) -> Self {
        CF { p, r: Quat::from_rotation_y(yaw) }
    }
    pub fn angles(x: f32, y: f32, z: f32) -> Self {
        CF { p: Vec3::ZERO, r: Quat::from_euler(EulerRot::XYZ, x, y, z) }
    }
    /// Eulerovy úhly ve stupních (pro panel vlastností).
    pub fn euler_deg(&self) -> Vec3 {
        let (x, y, z) = self.r.to_euler(EulerRot::XYZ);
        Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
    }
    pub fn with_euler_deg(p: Vec3, e: Vec3) -> Self {
        let a = CF::angles(e.x.to_radians(), e.y.to_radians(), e.z.to_radians());
        CF { p, r: a.r }
    }
    /// Rámec v bodě `eye`, jehož -Z osa míří na `target`.
    pub fn look_at(eye: Vec3, target: Vec3) -> Self {
        let f = (target - eye).normalize_or(Vec3::NEG_Z);
        let up = if f.y.abs() > 0.999 { Vec3::X } else { Vec3::Y };
        let right = f.cross(up).normalize();
        let u = right.cross(f);
        CF { p: eye, r: Quat::from_mat3(&Mat3::from_cols(right, u, -f)).normalize() }
    }
    pub fn look(&self) -> Vec3 {
        self.r * Vec3::NEG_Z
    }
    pub fn right(&self) -> Vec3 {
        self.r * Vec3::X
    }
    pub fn up(&self) -> Vec3 {
        self.r * Vec3::Y
    }
    pub fn inverse(&self) -> CF {
        let r = self.r.conjugate();
        CF { p: r * -self.p, r }
    }
    pub fn point(&self, v: Vec3) -> Vec3 {
        self.p + self.r * v
    }
    pub fn lerp(&self, o: &CF, t: f32) -> CF {
        CF { p: self.p.lerp(o.p, t), r: self.r.slerp(o.r, t) }
    }
    pub fn mat4(&self, scale: Vec3) -> Mat4 {
        Mat4::from_scale_rotation_translation(scale, self.r, self.p)
    }
    pub fn is_finite(&self) -> bool {
        self.p.is_finite() && self.r.is_finite() && self.r.length_squared() > 0.5
    }
    pub fn close_to(&self, o: &CF) -> bool {
        self.p.distance_squared(o.p) < 1e-6 && self.r.dot(o.r).abs() > 0.99999
    }
}

impl Mul for CF {
    type Output = CF;
    fn mul(self, o: CF) -> CF {
        CF { p: self.p + self.r * o.p, r: (self.r * o.r).normalize() }
    }
}

/// Převod sRGB hex barvy na trojici 0..1.
pub const fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
    ]
}

/// Malý deterministický generátor náhody (xorshift).
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    /// Stejné semínko dá pokaždé stejná čísla. Semínko se promíchá, aby i sousední čísla dala jiný začátek.
    pub fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) | 1)
    }
    pub fn from_time() -> Self {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        Rng(n | 1)
    }
    pub fn next_f32(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next_f32()
    }
}
/// Místní datum a čas pro jména souborů a záznamy; mimo Windows v UTC.
pub fn local_now(gap: &str, colon: &str) -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            /// Naplní strukturu SYSTEMTIME: osm čísel u16 (rok, měsíc, den v týdnu, den, hodina, minuta, sekunda, ms).
            fn GetLocalTime(out: *mut [u16; 8]);
        }
        let mut t = [0u16; 8];
        // SAFETY: SYSTEMTIME má přesně osm polí u16 a ukazatel míří na platné místo na zásobníku.
        unsafe { GetLocalTime(&mut t) };
        format!("{:04}-{:02}-{:02}{gap}{:02}{colon}{:02}{colon}{:02}", t[0], t[1], t[3], t[4], t[5], t[6])
    }
    #[cfg(not(windows))]
    {
        utc(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), gap, colon)
    }
}
/// Datum a čas v UTC, např. „2016-07-04 18:30:05“; oddělovače jdou změnit kvůli jménům souborů.
pub fn utc(secs: u64, gap: &str, colon: &str) -> String {
    let (days, t) = ((secs / 86400) as i64, secs % 86400);
    // Převod dne na datum v gregoriánském kalendáři, rok začíná březnem.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02}{gap}{:02}{colon}{:02}{colon}{:02}", t / 3600, t / 60 % 60, t % 60)
}

