//! Hladký terén z voxelů. Každý voxel drží zaplnění a materiál, povrch se z nich dopočítá.
//!
//! Terén se ukládá po blocích 16×16×16 voxelů. Bloky jsou sdílené (`Arc`), takže kopie světa
//! pro krok zpět ve Studiu nestojí skoro nic.

use crate::math::CF;
use glam::{IVec3, Vec3};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Strana voxelu ve studech.
pub const VOXEL: f32 = 4.0;
/// Počet voxelů na stranu bloku.
pub const SIDE: i32 = 16;
const N: usize = (SIDE * SIDE * SIDE) as usize;
/// Hranice světa ve voxelech (vodorovně ±, svisle od, do).
const REACH: i32 = 768;
const LOW: i32 = -192;
const HIGH: i32 = 320;
/// Kolik bloků se vejde do jednoho světa (64 MB dat).
const MAX_CHUNKS: usize = 8192;

/// Materiály terénu; pořadí určuje, co se ukládá do voxelů.
pub const MATERIALS: [&str; 8] = ["Grass", "Rock", "Ground", "Sand", "Snow", "Ice", "Concrete", "Lava"];
pub const GRASS: u8 = 0;
pub const ROCK: u8 = 1;
pub const GROUND: u8 = 2;
pub const SAND: u8 = 3;
pub const SNOW: u8 = 4;

pub type Key = [i16; 3];

pub fn material(name: &str) -> Option<u8> {
    MATERIALS.iter().position(|m| *m == name).map(|i| i as u8)
}

#[derive(Clone, PartialEq)]
pub struct Chunk {
    occ: [u8; N],
    mat: [u8; N],
}

fn at(x: i32, y: i32, z: i32) -> usize {
    (x + z * SIDE + y * SIDE * SIDE) as usize
}
fn split(v: IVec3) -> (Key, usize) {
    let (k, r) = (v.div_euclid(IVec3::splat(SIDE)), v.rem_euclid(IVec3::splat(SIDE)));
    ([k.x as i16, k.y as i16, k.z as i16], at(r.x, r.y, r.z))
}
fn base(k: Key) -> IVec3 {
    IVec3::new(k[0] as i32, k[1] as i32, k[2] as i32) * SIDE
}
/// Voxel, ve kterém leží bod.
fn voxel(p: Vec3) -> IVec3 {
    (p / VOXEL).floor().as_ivec3()
}
fn center(v: IVec3) -> Vec3 {
    (v.as_vec3() + 0.5) * VOXEL
}

/// Povrch jednoho bloku.
#[derive(Default, Clone)]
pub struct LandMesh {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// Podíly materiálů ve vrcholu, v součtu zhruba 255.
    pub mats: Vec<[u8; 8]>,
    pub idx: Vec<[u32; 3]>,
}

/// Co se úpravou změnilo: bloky s novými daty a bloky, kterým se změnil povrch.
#[derive(Default)]
pub struct Touched {
    pub data: Vec<Key>,
    pub mesh: BTreeSet<Key>,
}

#[derive(Clone, Default)]
pub struct Terrain {
    chunks: HashMap<Key, Arc<Chunk>>,
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}
fn unit(h: u32) -> f32 {
    (h & 0xFFFF) as f32 / 65535.0
}

/// Plynulý šum 0 až 1.
pub fn noise(p: Vec3, seed: i32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let i = i.as_ivec3();
    let h = |x: i32, y: i32, z: i32| unit(hash(i.x + x + seed * 131, i.y + y, i.z + z - seed * 57));
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |z: i32| l(l(h(0, 0, z), h(1, 0, z), u.x), l(h(0, 1, z), h(1, 1, z), u.x), u.y);
    l(plane(0), plane(1), u.z)
}
fn noise2(x: f32, z: f32, seed: i32) -> f32 {
    noise(Vec3::new(x, 0.5, z), seed)
}
/// Šum složený z několika měřítek, 0 až 1.
fn fbm(x: f32, z: f32, seed: i32, octaves: i32) -> f32 {
    let (mut s, mut a, mut k, mut t) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..octaves {
        s += noise2(x * k, z * k, seed + o * 7) * a;
        t += a;
        a *= 0.5;
        k *= 2.03;
    }
    s / t
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Rozdělí práci na bloky mezi jádra procesoru.
pub fn parallel<K: Copy + Sync + Send, T: Send>(keys: &[K], f: impl Fn(K) -> T + Sync) -> Vec<T> {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    if keys.len() < 12 || n < 2 {
        return keys.iter().map(|k| f(*k)).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, T)> = std::thread::scope(|s| {
        let run = || {
            let mut mine = vec![];
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                match keys.get(i) {
                    Some(k) => mine.push((i, f(*k))),
                    None => return mine,
                }
            }
        };
        let hs: Vec<_> = (0..n).map(|_| s.spawn(run)).collect();
        hs.into_iter().flat_map(|h| h.join().expect("vlákno terénu")).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

/// Tvary krajiny pro Studio a skripty.
pub const LANDS: [&str; 5] = ["Meadow", "Hills", "Mountains", "Island", "Archipelago"];

struct Gen {
    kind: usize,
    seed: i32,
    islands: Vec<(f32, f32, f32)>,
}

impl Gen {
    fn new(kind: usize, seed: i32) -> Gen {
        let r = |i: i32| unit(hash(seed, i, 77));
        let islands = match kind {
            3 => vec![(0.0, 0.0, 190.0)],
            4 => {
                let mut v = vec![(0.0, 0.0, 210.0)];
                for i in 0..6 {
                    let a = (i as f32 + r(i) * 0.5) / 6.0 * std::f32::consts::TAU;
                    let d = 345.0 + 70.0 * r(i + 20);
                    v.push((a.cos() * d, a.sin() * d, 58.0 + 62.0 * r(i + 40)));
                }
                v
            }
            _ => vec![],
        };
        Gen { kind, seed, islands }
    }
    /// Polovina strany krajiny ve studech.
    fn half(&self) -> f32 {
        [256.0, 256.0, 320.0, 320.0, 576.0][self.kind]
    }
    fn floor(&self) -> f32 {
        if self.kind >= 3 { -64.0 } else { -16.0 }
    }
    fn height(&self, x: f32, z: f32) -> f32 {
        let s = self.seed;
        match self.kind {
            0 => 1.5 + fbm(x * 0.012, z * 0.012, s, 4) * 9.0,
            1 => 1.0 + fbm(x * 0.0085, z * 0.0085, s, 5).powf(1.35) * 74.0,
            2 => {
                let f = fbm(x * 0.0055, z * 0.0055, s, 3);
                let ridge = 1.0 - (fbm(x * 0.0072, z * 0.0072, s + 40, 5) * 2.0 - 1.0).abs();
                2.0 + step(0.32, 0.75, f) * ridge.powf(2.2) * 190.0 + fbm(x * 0.03, z * 0.03, s + 9, 3) * 9.0
            }
            _ => self.coast(x, z),
        }
    }
    /// Ostrovy: střídají se pláže a útesy, uvnitř jsou kopce.
    fn coast(&self, x: f32, z: f32) -> f32 {
        let s = self.seed;
        let (wx, wz) = (fbm(x * 0.011, z * 0.011, s + 3, 4) - 0.5, fbm(x * 0.011, z * 0.011, s + 5, 4) - 0.5);
        let mut m = -1.0f32;
        for (cx, cz, r) in &self.islands {
            let k = r * 0.75;
            let d = Vec3::new(x - cx + wx * k, 0.0, z - cz + wz * k).length();
            // Vzdálenost od břehu ve studech, kladná na souši.
            m = m.max((r - d) / 100.0);
        }
        let m = m * 100.0;
        if m < 0.0 {
            let shelf = step(-6.0, -70.0, m);
            return -1.2 + m * 0.10 - shelf * 34.0 + (fbm(x * 0.03, z * 0.03, s + 8, 3) - 0.5) * 7.0 * step(0.0, -30.0, m);
        }
        let cliff = step(0.44, 0.60, fbm(x * 0.0075, z * 0.0075, s + 17, 2));
        let beach = -1.2 + m * 0.10 + step(8.0, 60.0, m) * 5.0;
        let wall = step(0.0, 9.0 + 5.0 * noise2(x * 0.05, z * 0.05, s), m) * (13.0 + 9.0 * noise2(x * 0.012, z * 0.012, s + 2)) - 1.2;
        let hills = step(14.0, 130.0, m) * fbm(x * 0.0095, z * 0.0095, s + 21, 5).powf(1.5) * 118.0;
        beach + (wall - beach) * cliff + hills
    }
    fn paint(&self, p: Vec3, h: f32, slope: f32) -> u8 {
        let n = noise(p * 0.045, self.seed + 60);
        let rocky = slope + (n - 0.5) * 0.45;
        if self.kind == 2 && h > 92.0 + n * 26.0 && rocky < 1.5 {
            return SNOW;
        }
        if rocky > 0.92 {
            return ROCK;
        }
        if self.kind >= 3 && p.y < 2.6 + n * 2.2 {
            return if h < -14.0 && n > 0.62 { ROCK } else { SAND };
        }
        if h - p.y > 7.0 {
            return if n > 0.5 { ROCK } else { GROUND };
        }
        if rocky > 0.66 || noise(p * 0.019, self.seed + 90) > 0.80 { GROUND } else { GRASS }
    }
    fn chunk(&self, k: Key) -> Option<Chunk> {
        let b = base(k);
        let mut c = Chunk { occ: [0; N], mat: [0; N] };
        let mut any = false;
        for z in 0..SIDE {
            for x in 0..SIDE {
                let p = center(b + IVec3::new(x, 0, z));
                if p.x.abs() > self.half() || p.z.abs() > self.half() {
                    continue;
                }
                let h = self.height(p.x, p.z);
                let g = |dx: f32, dz: f32| (self.height(p.x + dx, p.z + dz) - self.height(p.x - dx, p.z - dz)) / 6.0;
                let slope = Vec3::new(g(3.0, 0.0), 0.0, g(0.0, 3.0)).length();
                let cos = 1.0 / (1.0 + slope * slope).sqrt();
                let crag = step(0.7, 1.6, slope);
                for y in 0..SIDE {
                    let q = center(b + IVec3::new(x, y, z));
                    if q.y < self.floor() {
                        continue;
                    }
                    let mut d = (h - q.y) * cos;
                    if crag > 0.0 && d.abs() < 12.0 {
                        d += (noise(q * 0.09, self.seed + 30) - 0.5) * 9.0 * crag;
                    }
                    let o = ((d / VOXEL + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                    if o > 0 {
                        any = true;
                        let i = at(x, y, z);
                        c.occ[i] = o;
                        c.mat[i] = self.paint(q, h, slope);
                    }
                }
            }
        }
        any.then_some(c)
    }
}

impl Terrain {
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }
    pub fn len(&self) -> usize {
        self.chunks.len()
    }
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.chunks.keys().copied()
    }
    /// Bloky, které mohou mít povrch.
    pub fn surface_keys(&self) -> BTreeSet<Key> {
        let mut out = BTreeSet::new();
        for k in self.chunks.keys() {
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        out.insert([k[0] + x, k[1] + y, k[2] + z]);
                    }
                }
            }
        }
        out
    }
    /// Rozdíl proti jiné verzi terénu (krok zpět ve Studiu).
    pub fn diff(&self, old: &Terrain) -> Touched {
        let mut t = Touched::default();
        let all: BTreeSet<Key> = self.keys().chain(old.keys()).collect();
        for k in all {
            let (a, b) = (self.chunks.get(&k), old.chunks.get(&k));
            match (a, b) {
                (Some(a), Some(b)) if Arc::ptr_eq(a, b) => continue,
                _ => {}
            }
            if let Some((lo, hi)) = changed(a.map(|c| &**c), b.map(|c| &**c)) {
                t.data.push(k);
                spread(&mut t.mesh, base(k) + lo, base(k) + hi);
            }
        }
        t
    }

    fn get(&self, v: IVec3) -> (u8, u8) {
        let (k, i) = split(v);
        self.chunks.get(&k).map_or((0, 0), |c| (c.occ[i], c.mat[i]))
    }
    /// Materiál terénu v bodě; `None` je vzduch. Zaplnění se mezi voxely prolíná
    /// stejně jako u povrchu, takže těsně pod viditelným povrchem je vždy terén.
    pub fn material_at(&self, p: Vec3) -> Option<u8> {
        if !p.is_finite() {
            return None;
        }
        let q = p / VOXEL - 0.5;
        let (v, f) = (q.floor(), q - q.floor());
        let (mut fill, mut best) = (0.0, (0.0, 0));
        for i in 0..8 {
            let d = IVec3::new(i & 1, i >> 1 & 1, i >> 2 & 1);
            let w = (0..3).map(|a| if d[a] == 1 { f[a] } else { 1.0 - f[a] }).product::<f32>();
            let (o, m) = self.get(v.as_ivec3() + d);
            fill += w * o as f32;
            if o >= 128 && w * o as f32 > best.0 {
                best = (w * o as f32, m);
            }
        }
        (fill >= 127.5).then_some(best.1)
    }
    /// Leží bod hluboko pod povrchem?
    pub fn buried(&self, p: Vec3) -> bool {
        if self.chunks.is_empty() {
            return false;
        }
        let v = voxel(p);
        [IVec3::ZERO, IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z].iter().all(|d| self.get(v + *d).0 == 255)
    }
    /// Nejbližší místo nad bodem, které už není zasypané.
    pub fn surface_above(&self, mut p: Vec3) -> Vec3 {
        while self.get(voxel(p)).0 >= 128 && p.y < HIGH as f32 * VOXEL {
            p.y += VOXEL * 0.5;
        }
        p
    }

    /// Projde voxely v kvádru a každému smí změnit zaplnění (0 až 1) a materiál.
    pub fn edit(&mut self, lo: Vec3, hi: Vec3, mut f: impl FnMut(Vec3, f32, u8) -> (f32, u8)) -> Touched {
        let mut t = Touched::default();
        if !lo.is_finite() || !hi.is_finite() {
            return t;
        }
        let edge = (IVec3::new(-REACH, LOW, -REACH), IVec3::new(REACH - 1, HIGH - 1, REACH - 1));
        let lo = voxel(lo.max(Vec3::splat(-1e6))).clamp(edge.0, edge.1);
        let hi = voxel(hi.min(Vec3::splat(1e6))).clamp(edge.0, edge.1);
        if lo.cmpgt(hi).any() {
            return t;
        }
        let (a, b) = (lo.div_euclid(IVec3::splat(SIDE)), hi.div_euclid(IVec3::splat(SIDE)));
        for cy in a.y..=b.y {
            for cz in a.z..=b.z {
                for cx in a.x..=b.x {
                    let k = [cx as i16, cy as i16, cz as i16];
                    let o = base(k);
                    let from = (lo - o).max(IVec3::ZERO);
                    let to = (hi - o).min(IVec3::splat(SIDE - 1));
                    let old = self.chunks.get(&k);
                    if old.is_none() && self.chunks.len() >= MAX_CHUNKS {
                        continue;
                    }
                    let mut c = old.map_or(Chunk { occ: [0; N], mat: [0; N] }, |c| (**c).clone());
                    let (mut l, mut h) = (IVec3::MAX, IVec3::MIN);
                    for y in from.y..=to.y {
                        for z in from.z..=to.z {
                            for x in from.x..=to.x {
                                let (v, i) = (IVec3::new(x, y, z), at(x, y, z));
                                let was = (c.occ[i], c.mat[i]);
                                let (occ, mat) = f(center(o + v), was.0 as f32 / 255.0, was.1);
                                let occ = (occ.clamp(0.0, 1.0) * 255.0).round() as u8;
                                let now = (occ, if occ == 0 { 0 } else { mat.min(MATERIALS.len() as u8 - 1) });
                                if now != was {
                                    (c.occ[i], c.mat[i]) = now;
                                    (l, h) = (l.min(v), h.max(v));
                                }
                            }
                        }
                    }
                    if l.x == i32::MAX {
                        continue;
                    }
                    if c.occ.iter().all(|o| *o == 0) {
                        self.chunks.remove(&k);
                    } else {
                        self.chunks.insert(k, Arc::new(c));
                    }
                    t.data.push(k);
                    spread(&mut t.mesh, o + l, o + h);
                }
            }
        }
        t
    }

    /// Vyplní tvar popsaný vzdáleností od povrchu (kladná uvnitř). `None` místo materiálu tvar vyhloubí.
    pub fn fill(&mut self, lo: Vec3, hi: Vec3, mat: Option<u8>, inside: impl Fn(Vec3) -> f32) -> Touched {
        let pad = Vec3::splat(VOXEL);
        self.edit(lo - pad, hi + pad, |p, o, m| {
            let n = (inside(p) / VOXEL + 0.5).clamp(0.0, 1.0);
            match mat {
                None => (o.min(1.0 - n), m),
                Some(k) => (o.max(n), if n >= 0.5 || (n > 0.0 && o < 0.5) { k } else { m }),
            }
        })
    }
    pub fn ball(&mut self, c: Vec3, r: f32, mat: Option<u8>) -> Touched {
        self.fill(c - r, c + r, mat, |p| r - p.distance(c))
    }
    pub fn block(&mut self, cf: CF, size: Vec3, mat: Option<u8>) -> Touched {
        let h = size * 0.5;
        let e = (cf.r * Vec3::X * h.x).abs() + (cf.r * Vec3::Y * h.y).abs() + (cf.r * Vec3::Z * h.z).abs();
        let inv = cf.inverse();
        self.fill(cf.p - e, cf.p + e, mat, |p| (h - inv.point(p).abs()).min_element())
    }
    /// Válec stojící na ose Y rámce.
    pub fn cylinder(&mut self, cf: CF, height: f32, r: f32, mat: Option<u8>) -> Touched {
        let e = Vec3::splat(r.max(height * 0.5) * 1.5);
        let inv = cf.inverse();
        self.fill(cf.p - e, cf.p + e, mat, |p| {
            let q = inv.point(p);
            (r - Vec3::new(q.x, 0.0, q.z).length()).min(height * 0.5 - q.y.abs())
        })
    }
    pub fn paint(&mut self, c: Vec3, r: f32, mat: u8) -> Touched {
        self.edit(c - r, c + r, |p, o, m| if o > 0.0 && p.distance(c) <= r { (o, mat) } else { (o, m) })
    }
    /// Srovná okolí bodu do jeho výšky: co je výš, zmizí, co je níž, se dosype.
    pub fn flatten(&mut self, c: Vec3, r: f32, power: f32, mat: Option<u8>) -> Touched {
        let deep = Vec3::new(r, r.max(12.0), r);
        // Nahoru dosáhne dál, aby po seříznutí kopce nezůstal viset jeho vršek.
        self.edit(c - deep, c + Vec3::new(r, (r * 3.0).max(40.0), r), |p, o, m| {
            let d = Vec3::new(p.x - c.x, 0.0, p.z - c.z).length();
            let k = (step(r, r * 0.6, d) * power).clamp(0.0, 1.0);
            if k == 0.0 {
                return (o, m);
            }
            let want = ((c.y - p.y) / VOXEL + 0.5).clamp(0.0, 1.0);
            let n = o + (want - o) * k;
            (n, if o < 0.5 || k > 0.9 { mat.unwrap_or(m) } else { m })
        })
    }
    /// Nechá povrch narůst (kladná síla) nebo ubýt (záporná).
    pub fn grow(&mut self, c: Vec3, r: f32, power: f32, mat: Option<u8>) -> Touched {
        let old = self.clone();
        let near = |p: Vec3, want: bool| {
            let v = voxel(p);
            [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z]
                .iter()
                .map(|d| old.get(v + *d))
                .find(|(o, _)| if want { *o >= 128 } else { *o < 128 })
        };
        self.edit(c - r, c + r, |p, o, m| {
            let d = p.distance(c) / r;
            if d >= 1.0 {
                return (o, m);
            }
            let k = (1.0 - d * d) * power;
            // Hýbe se jen vrstva u povrchu, jinak by se plnil i vzduch uprostřed štětce.
            match near(p, power > 0.0) {
                Some((_, side)) => ((o + k).clamp(0.0, 1.0), if power > 0.0 && o < 0.5 { mat.unwrap_or(if o > 0.0 { m } else { side }) } else { m }),
                None => (o, m),
            }
        })
    }
    pub fn smooth(&mut self, c: Vec3, r: f32, power: f32) -> Touched {
        let old = self.clone();
        self.edit(c - r, c + r, |p, o, m| {
            let d = p.distance(c) / r;
            if d >= 1.0 {
                return (o, m);
            }
            let v = voxel(p);
            let (mut sum, mut n, mut mat) = (0.0, 0.0, None);
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        let (o, m) = old.get(v + IVec3::new(x, y, z));
                        sum += o as f32 / 255.0;
                        n += 1.0;
                        if o >= 128 {
                            mat = Some(m);
                        }
                    }
                }
            }
            let k = ((1.0 - d * d) * power).clamp(0.0, 1.0);
            (o + (sum / n - o) * k, if o > 0.0 { m } else { mat.unwrap_or(m) })
        })
    }
    /// Vrátí kouli do podoby, jakou má v `from`.
    pub fn restore(&mut self, from: &Terrain, c: Vec3, r: f32) -> Touched {
        self.edit(c - r, c + r, |p, o, m| {
            if p.distance(c) > r {
                return (o, m);
            }
            let (o, m) = from.get(voxel(p));
            (o as f32 / 255.0, m)
        })
    }
    pub fn clear(&mut self) -> Touched {
        let empty = Terrain::default();
        let old = std::mem::take(self);
        empty.diff(&old)
    }
    /// Nahradí terén novou krajinou.
    pub fn generate(&mut self, kind: usize, seed: i32) -> Touched {
        let old = std::mem::take(self);
        let g = Gen::new(kind.min(LANDS.len() - 1), seed);
        let r = (g.half() / VOXEL / SIDE as f32).ceil() as i16;
        let (lo, hi) = ((g.floor() / VOXEL / SIDE as f32).floor() as i16, 4);
        let keys: Vec<Key> = (lo..hi).flat_map(|y| (-r..r).flat_map(move |z| (-r..r).map(move |x| [x, y, z]))).collect();
        let made = parallel(&keys, |k| g.chunk(k));
        self.chunks = keys.into_iter().zip(made).filter_map(|(k, c)| Some((k, Arc::new(c?)))).collect();
        self.diff(&old)
    }

    // ── Ukládání a síť ──────────────────────────────────────────────────

    /// Zabalený blok; prázdný seznam znamená vzduch.
    pub fn pack(&self, k: Key) -> Vec<u8> {
        let mut out = vec![];
        let Some(c) = self.chunks.get(&k) else { return out };
        for a in [&c.occ, &c.mat] {
            let mut i = 0;
            while i < N {
                let v = a[i];
                let n = a[i..].iter().take(256).take_while(|x| **x == v).count();
                out.extend([(n - 1) as u8, v]);
                i += n;
            }
        }
        out
    }
    /// Přijme blok zabalený funkcí `pack`. Vadná data odmítne a terén nechá být.
    pub fn unpack(&mut self, k: Key, data: &[u8]) -> Option<Touched> {
        let new = if data.is_empty() {
            None
        } else {
            let mut all = Vec::with_capacity(N * 2);
            for p in data.chunks(2) {
                let [n, v] = p else { return None };
                all.extend(std::iter::repeat_n(*v, *n as usize + 1));
                if all.len() > N * 2 {
                    return None;
                }
            }
            if all.len() != N * 2 || all[N..].iter().any(|m| *m as usize >= MATERIALS.len()) {
                return None;
            }
            if self.chunks.len() >= MAX_CHUNKS && !self.chunks.contains_key(&k) {
                return None;
            }
            Some(Chunk { occ: all[..N].try_into().ok()?, mat: all[N..].try_into().ok()? })
        };
        let old = self.chunks.get(&k);
        let mut t = Touched::default();
        if let Some((lo, hi)) = changed(new.as_ref(), old.map(|c| &**c)) {
            t.data.push(k);
            spread(&mut t.mesh, base(k) + lo, base(k) + hi);
            match new {
                Some(c) => self.chunks.insert(k, Arc::new(c)),
                None => self.chunks.remove(&k),
            };
        }
        Some(t)
    }

    // ── Povrch ──────────────────────────────────────────────────────────

    /// Spočítá povrch bloku. Sousední bloky na sebe navazují beze švů.
    pub fn mesh(&self, k: Key) -> LandMesh {
        // Voxely -2..=17 a buňky mezi nimi -2..=16.
        const P: i32 = 20;
        const C: i32 = 19;
        let mut out = LandMesh::default();
        let mut near = [[[None; 3]; 3]; 3];
        for (x, a) in near.iter_mut().enumerate() {
            for (y, b) in a.iter_mut().enumerate() {
                for (z, c) in b.iter_mut().enumerate() {
                    *c = self.chunks.get(&[k[0] + x as i16 - 1, k[1] + y as i16 - 1, k[2] + z as i16 - 1]);
                }
            }
        }
        let pi = |x: i32, y: i32, z: i32| (x + z * P + y * P * P) as usize;
        let mut occ = [0u8; (P * P * P) as usize];
        let mut mat = [0u8; (P * P * P) as usize];
        let (mut any, mut all) = (false, true);
        for y in 0..P {
            for z in 0..P {
                for x in 0..P {
                    let v = IVec3::new(x, y, z) - 2;
                    let (n, r) = (v.div_euclid(IVec3::splat(SIDE)) + 1, v.rem_euclid(IVec3::splat(SIDE)));
                    if let Some(c) = near[n.x as usize][n.y as usize][n.z as usize] {
                        let i = at(r.x, r.y, r.z);
                        occ[pi(x, y, z)] = c.occ[i];
                        mat[pi(x, y, z)] = c.mat[i];
                    }
                    let solid = occ[pi(x, y, z)] >= 128;
                    any |= solid;
                    all &= solid;
                }
            }
        }
        if !any || all {
            return out;
        }

        let org = base(k) - 2;
        let ci = |x: i32, y: i32, z: i32| (x + z * C + y * C * C) as usize;
        let mut vert = vec![u32::MAX; (C * C * C) as usize];
        let (mut pos, mut mats): (Vec<Vec3>, Vec<[u8; 8]>) = (vec![], vec![]);
        for y in 0..C {
            for z in 0..C {
                for x in 0..C {
                    let corner = |i: i32| (x + (i & 1), y + (i >> 1 & 1), z + (i >> 2 & 1));
                    let mut o = [0.0f32; 8];
                    let mut mask = 0u32;
                    for (i, o) in o.iter_mut().enumerate() {
                        let (a, b, c) = corner(i as i32);
                        let v = occ[pi(a, b, c)];
                        *o = v as f32 - 127.5;
                        mask |= ((v >= 128) as u32) << i;
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                    for i in 0..8usize {
                        for a in 0..3 {
                            let j = i | 1 << a;
                            if j != i && (mask >> i & 1) != (mask >> j & 1) {
                                let mut p = Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32);
                                p[a] = o[i] / (o[i] - o[j]);
                                sum += p;
                                n += 1.0;
                            }
                        }
                    }
                    let mut w = [0.0f32; 8];
                    let mut total = 0.0;
                    for (i, o) in o.iter().enumerate() {
                        if *o > 0.0 {
                            let (a, b, c) = corner(i as i32);
                            // Vrchní vrstva má větší slovo, ať pod trávou neprosvítá hlína.
                            let k = o * if i >> 1 & 1 == 1 { 3.0 } else { 1.0 };
                            w[mat[pi(a, b, c)] as usize] += k;
                            total += k;
                        }
                    }
                    let cell = org + IVec3::new(x, y, z);
                    let mut p = (cell.as_vec3() + 0.5 + sum / n) * VOXEL;
                    // Skála je hranatá: vrcholy se rozhodí, na všech blocích stejně.
                    let rock = w[ROCK as usize] / total;
                    if rock > 0.0 {
                        let h = |s: i32| unit(hash(cell.x + s * 977, cell.y, cell.z)) - 0.5;
                        p += Vec3::new(h(1), h(2) * 0.7, h(3)) * 2.6 * rock;
                    }
                    vert[ci(x, y, z)] = pos.len() as u32;
                    pos.push(p);
                    mats.push(w.map(|w| (w / total * 255.0).round() as u8));
                }
            }
        }

        let mut normal = vec![Vec3::ZERO; pos.len()];
        let mut faces: Vec<[u32; 3]> = vec![];
        for y in 1..C {
            for z in 1..C {
                for x in 1..C {
                    let here = occ[pi(x, y, z)] >= 128;
                    for a in 0..3 {
                        let d = [IVec3::X, IVec3::Y, IVec3::Z];
                        let n = IVec3::new(x, y, z) + d[a];
                        if here == (occ[pi(n.x, n.y, n.z)] >= 128) {
                            continue;
                        }
                        let (u, v) = (d[(a + 1) % 3], d[(a + 2) % 3]);
                        let c = IVec3::new(x, y, z);
                        let q = [c - u - v, c - v, c, c - u].map(|c| vert[ci(c.x, c.y, c.z)]);
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        let q = if here { q } else { [q[3], q[2], q[1], q[0]] };
                        let p = q.map(|i| pos[i as usize]);
                        let t = if p[0].distance_squared(p[2]) <= p[1].distance_squared(p[3]) {
                            [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]
                        } else {
                            [[q[1], q[2], q[3]], [q[1], q[3], q[0]]]
                        };
                        let own = [x, y, z].iter().all(|v| (2..2 + SIDE).contains(v));
                        for t in t {
                            let [a, b, c] = t.map(|i| pos[i as usize]);
                            let n = (b - a).cross(c - a);
                            for i in t {
                                normal[i as usize] += n;
                            }
                            if own {
                                faces.push(t);
                            }
                        }
                    }
                }
            }
        }
        let mut map = vec![u32::MAX; pos.len()];
        for f in &mut faces {
            for i in f.iter_mut() {
                let o = *i as usize;
                if map[o] == u32::MAX {
                    map[o] = out.pos.len() as u32;
                    out.pos.push(pos[o]);
                    out.normal.push(normal[o].normalize_or(Vec3::Y));
                    out.mats.push(mats[o]);
                }
                *i = map[o];
            }
        }
        out.idx = faces;
        out
    }
}

/// Rozsah voxelů, ve kterých se dva bloky liší.
fn changed(a: Option<&Chunk>, b: Option<&Chunk>) -> Option<(IVec3, IVec3)> {
    let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
    for y in 0..SIDE {
        for z in 0..SIDE {
            for x in 0..SIDE {
                let i = at(x, y, z);
                let g = |c: Option<&Chunk>| c.map_or((0, 0), |c| (c.occ[i], c.mat[i]));
                if g(a) != g(b) {
                    let v = IVec3::new(x, y, z);
                    (lo, hi) = (lo.min(v), hi.max(v));
                }
            }
        }
    }
    (lo.x != i32::MAX).then_some((lo, hi))
}

/// Bloky, jejichž povrch závisí na voxelech v daném rozsahu.
fn spread(out: &mut BTreeSet<Key>, lo: IVec3, hi: IVec3) {
    let s = IVec3::splat(SIDE);
    let (a, b) = ((lo - 17).div_euclid(s), (hi + 2).div_euclid(s));
    for x in a.x..=b.x {
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                out.insert([x as i16, y as i16, z as i16]);
            }
        }
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn to_text(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            s.push(B64[(v >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}
pub fn from_text(s: &str) -> Option<Vec<u8>> {
    // Tabulka místo hledání: vložené zvuky mívají miliony znaků.
    let mut back = [255u8; 256];
    B64.iter().enumerate().for_each(|(i, b)| back[*b as usize] = i as u8);
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.as_bytes().chunks(4) {
        let mut v = 0u32;
        for i in 0..4 {
            let x = c.get(i).map_or(0, |x| back[*x as usize]);
            if x > 63 {
                return None;
            }
            v = v << 6 | x as u32;
        }
        out.extend(&v.to_be_bytes()[1..c.len().max(1)]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(t: &Terrain) -> (f32, Vec<(Vec3, Vec3)>) {
        let (mut sum, mut tris) = (0.0, vec![]);
        for k in t.surface_keys() {
            let m = t.mesh(k);
            for f in &m.idx {
                let [a, b, c] = f.map(|i| m.pos[i as usize]);
                let n = (b - a).cross(c - a) * 0.5;
                sum += n.length();
                tris.push(((a + b + c) / 3.0, n));
            }
        }
        (sum, tris)
    }

    #[test]
    fn ball_is_closed_round_and_faces_out() {
        let mut t = Terrain::default();
        // Koule leží přes hranice osmi bloků.
        let c = Vec3::new(1.0, 2.0, -1.0);
        let e = t.ball(c, 30.0, Some(GRASS));
        assert!(e.data.len() >= 8 && e.mesh.len() >= 8);
        let (a, tris) = area(&t);
        let want = 4.0 * std::f32::consts::PI * 900.0;
        assert!((a - want).abs() < want * 0.05, "obsah {a}, má být {want}");
        // Uzavřený povrch má nulový součet normál.
        assert!(tris.iter().map(|t| t.1).sum::<Vec3>().length() < 1.0, "povrch má díru");
        assert!(tris.iter().all(|(p, n)| (*p - c).dot(*n) > 0.0));
        assert!(tris.iter().all(|(p, _)| (p.distance(c) - 30.0).abs() < 1.2));
    }

    #[test]
    fn digging_pack_and_diff() {
        let mut t = Terrain::default();
        t.block(CF::xyz(0.0, -10.0, 0.0), Vec3::new(120.0, 20.0, 120.0), Some(SAND));
        assert_eq!(t.material_at(Vec3::new(0.0, -10.0, 0.0)), Some(SAND));
        assert!(t.buried(Vec3::new(0.0, -10.0, 0.0)) && !t.buried(Vec3::new(0.0, 6.0, 0.0)));
        let old = t.clone();
        let e = t.ball(Vec3::new(20.0, 0.0, 20.0), 9.0, None);
        assert_eq!(t.material_at(Vec3::new(20.0, -4.0, 20.0)), None);
        assert_eq!(t.diff(&old).data.len(), e.data.len());
        // Přenos změněných bloků dá stejný terén i stejný povrch k přepočtu.
        let mut far = old.clone();
        for k in &e.data {
            far.unpack(*k, &from_text(&to_text(&t.pack(*k))).unwrap()).unwrap();
        }
        assert!(far.diff(&t).data.is_empty());
        assert!(far.unpack([0, 0, 0], &[1, 2, 3]).is_none() && far.unpack([0, 0, 0], &[255, 1]).is_none());
        t.restore(&old, Vec3::new(20.0, 0.0, 20.0), 14.0);
        assert!(t.diff(&old).data.is_empty());
        t.clear();
        assert!(t.is_empty());
    }

    #[test]
    fn material_matches_the_visible_surface() {
        let mut t = Terrain::default();
        t.generate(3, 1);
        t.ball(Vec3::new(0.0, 20.0, 0.0), 30.0, None);
        let (mut n, mut bad) = (0, 0);
        for k in t.surface_keys() {
            let m = t.mesh(k);
            for (p, d) in m.idx.iter().step_by(7).map(|i| {
                let [a, b, c] = i.map(|i| m.pos[i as usize]);
                ((a + b + c) / 3.0, (b - a).cross(c - a).normalize_or_zero())
            }) {
                n += 1;
                bad += (t.material_at(p - d * 1.8).is_none() || t.material_at(p + d * 1.8).is_some()) as i32;
            }
        }
        // Hranatá skála a ostré hrany smí mít ojedinělé výjimky.
        assert!(n > 3000 && bad * 100 < n, "{bad} z {n} míst nesedí s povrchem");
    }

    #[test]
    fn text_form_of_bytes() {
        for n in 0..9u8 {
            let b: Vec<u8> = (0..n).map(|i| i.wrapping_mul(73).wrapping_add(200)).collect();
            assert_eq!(from_text(&to_text(&b)).unwrap(), b);
        }
        assert!(from_text("ab*d").is_none());
    }

    #[test]
    fn brushes_grow_erode_and_flatten() {
        let mut t = Terrain::default();
        t.block(CF::xyz(0.0, -10.0, 0.0), Vec3::new(120.0, 20.0, 120.0), Some(GRASS));
        let top = |t: &Terrain| t.surface_above(Vec3::new(2.0, -2.0, 2.0)).y;
        let h = top(&t);
        for _ in 0..12 {
            t.grow(Vec3::new(2.0, top(&t), 2.0), 14.0, 0.5, None);
        }
        assert!(top(&t) > h + 8.0, "{} {h}", top(&t));
        t.flatten(Vec3::new(2.0, 0.0, 2.0), 40.0, 1.0, None);
        assert!((top(&t) - h).abs() < 2.1);
        for _ in 0..12 {
            t.grow(Vec3::new(2.0, top(&t).max(-14.0), 2.0), 14.0, -0.5, None);
        }
        assert!(t.material_at(Vec3::new(2.0, -6.0, 2.0)).is_none());
    }

    #[test]
    fn lands_are_made_and_islands_have_sea() {
        for kind in 0..LANDS.len() {
            let mut t = Terrain::default();
            t.generate(kind, 5);
            let tri: usize = parallel(&t.surface_keys().into_iter().collect::<Vec<_>>(), |k| t.mesh(k).idx.len()).iter().sum();
            let bytes: usize = t.keys().map(|k| t.pack(k).len()).sum();
            assert!(tri > 20_000 && bytes < 3_000_000, "{}: {} bloků, {tri} trojúhelníků, {bytes} B", LANDS[kind], t.len());
            if kind >= 3 {
                assert!(t.material_at(Vec3::new(0.0, 1.0, 0.0)).is_some(), "střed ostrova je souš");
                assert!(t.material_at(Vec3::new(300.0, 1.0, 300.0)).is_none(), "v rohu je moře");
            }
        }
    }
}
