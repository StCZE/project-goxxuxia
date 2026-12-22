//! Základní tvary: krychle, zaoblená krychle, koule, válec, klín.

use bytemuck::{Pod, Zeroable};
use goxx_core::{Vec3, vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Mesh {
    Cube,
    Ball,
    Cylinder,
    Wedge,
    Round,
}
pub const MESHES: [Mesh; 5] = [Mesh::Cube, Mesh::Ball, Mesh::Cylinder, Mesh::Wedge, Mesh::Round];

struct B(Vec<Vertex>, Vec<u32>);
impl B {
    fn v(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.0.push(Vertex { pos: p.to_array(), normal: n.to_array() });
        self.0.len() as u32 - 1
    }
    /// Přidá trojúhelník a srovná jeho orientaci podle normály.
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from(self.0[i as usize].pos) + Vec3::from(self.0[i as usize].normal) * 0.01;
        let n = Vec3::from(self.0[a as usize].normal) + Vec3::from(self.0[b as usize].normal) + Vec3::from(self.0[c as usize].normal);
        let ok = (p(b) - p(a)).cross(p(c) - p(a)).dot(n) >= 0.0;
        self.1.extend(if ok { [a, b, c] } else { [a, c, b] });
    }
    /// Rovná stěna. `inside` je bod uvnitř tělesa, podle kterého se pozná, kam stěna kouká.
    fn face(&mut self, pts: &[Vec3], inside: Vec3) {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize();
        let n = if n.dot(pts[0] - inside) < 0.0 { -n } else { n };
        let i: Vec<u32> = pts.iter().map(|p| self.v(*p, n)).collect();
        for k in 1..i.len() - 1 {
            self.tri(i[0], i[k], i[k + 1]);
        }
    }
}

pub fn build(m: Mesh) -> (Vec<Vertex>, Vec<u32>) {
    let mut b = B(vec![], vec![]);
    let axes = [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)];
    match m {
        Mesh::Cube => {
            for (n, u, v) in axes {
                for s in [-0.5, 0.5] {
                    b.face(&[n * s - u * 0.5 - v * 0.5, n * s + u * 0.5 - v * 0.5, n * s + u * 0.5 + v * 0.5, n * s - u * 0.5 + v * 0.5], Vec3::ZERO);
                }
            }
        }
        Mesh::Wedge => {
            // Svah stoupá od -Z (dole) k +Z (nahoře); odpovídá koliznímu tvaru ve fyzice.
            // Svah prochází středem kvádru, takže střed neřekne, která strana je venku.
            let p = |x: f32, y: f32, z: f32| vec3(x, y, z) * 0.5;
            let inside = p(0., -0.5, 0.5);
            b.face(&[p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)], inside);
            b.face(&[p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)], inside);
            b.face(&[p(-1., -1., -1.), p(1., -1., -1.), p(1., 1., 1.), p(-1., 1., 1.)], inside);
            b.face(&[p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.)], inside);
            b.face(&[p(1., -1., -1.), p(1., -1., 1.), p(1., 1., 1.)], inside);
        }
        Mesh::Cylinder => {
            const N: usize = 32;
            let ring = |i: usize| {
                let a = i as f32 / N as f32 * std::f32::consts::TAU;
                vec3(a.cos(), 0.0, a.sin())
            };
            for i in 0..N {
                let (r0, r1) = (ring(i), ring(i + 1));
                let up = Vec3::Y * 0.5;
                let q = [b.v(r0 * 0.5 - up, r0), b.v(r1 * 0.5 - up, r1), b.v(r1 * 0.5 + up, r1), b.v(r0 * 0.5 + up, r0)];
                b.tri(q[0], q[1], q[2]);
                b.tri(q[0], q[2], q[3]);
                for s in [-1.0, 1.0] {
                    let n = Vec3::Y * s;
                    let t = [b.v(n * 0.5, n), b.v(r0 * 0.5 + n * 0.5, n), b.v(r1 * 0.5 + n * 0.5, n)];
                    b.tri(t[0], t[1], t[2]);
                }
            }
        }
        Mesh::Ball => {
            const N: usize = 14;
            for (n, u, v) in axes {
                for s in [-1.0f32, 1.0] {
                    let base = b.0.len() as u32;
                    for i in 0..=N {
                        for j in 0..=N {
                            let t = |k: usize| ((k as f32 / N as f32 * 2.0 - 1.0) * std::f32::consts::FRAC_PI_4).tan();
                            let d = (n * s + u * t(i) + v * t(j)).normalize();
                            b.v(d * 0.5, d);
                        }
                    }
                    grid(&mut b, base, N);
                }
            }
        }
        Mesh::Round => {
            // pos nese jen znaménko rohu, tvar dopočítá vertex shader podle velikosti a zaoblení.
            const H: usize = 3;
            let steps: Vec<(f32, f32)> = (0..=H)
                .map(|k| (-0.5, k as f32 / H as f32 - 1.0))
                .chain((0..=H).map(|k| (0.5, k as f32 / H as f32)))
                .collect();
            let t = |x: f32| (x * std::f32::consts::FRAC_PI_4).tan();
            for (n, u, v) in axes {
                for s in [-1.0f32, 1.0] {
                    let base = b.0.len() as u32;
                    for (su, a) in &steps {
                        for (sv, c) in &steps {
                            b.v(n * s * 0.5 + u * *su + v * *sv, (n * s + u * t(*a) + v * t(*c)).normalize());
                        }
                    }
                    grid(&mut b, base, steps.len() - 1);
                }
            }
        }
    }
    (b.0, b.1)
}

fn grid(b: &mut B, base: u32, n: usize) {
    let w = n as u32 + 1;
    for i in 0..n as u32 {
        for j in 0..n as u32 {
            let k = base + i * w + j;
            b.tri(k, k + 1, k + w + 1);
            b.tri(k, k + w + 1, k + w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Každý trojúhelník musí koukat ven, jinak ho grafika zahodí a do tělesa je vidět.
    #[test]
    fn every_triangle_faces_outwards() {
        for m in MESHES {
            let (v, i) = build(m);
            let inside = if m == Mesh::Wedge { vec3(0.0, -0.25, 0.25) } else { Vec3::ZERO };
            for t in i.chunks_exact(3) {
                let p = t.iter().map(|k| v[*k as usize]).collect::<Vec<_>>();
                let c = p.iter().map(|q| Vec3::from(q.pos)).sum::<Vec3>() / 3.0 - inside;
                for q in &p {
                    assert!(Vec3::from(q.normal).dot(c) > 0.0, "{m:?}: normála {:?} míří dovnitř", q.normal);
                }
                let (a, b, d) = (Vec3::from(p[0].pos), Vec3::from(p[1].pos), Vec3::from(p[2].pos));
                assert!(m == Mesh::Round || (b - a).cross(d - a).dot(c) > 0.0, "{m:?}: trojúhelník je naruby");
            }
        }
    }
}
