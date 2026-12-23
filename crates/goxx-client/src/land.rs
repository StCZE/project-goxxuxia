//! Vykreslování terénu, trávy a vody: buffery bloků, textury počítané na grafické kartě a hladina.

use crate::render::{HDR, MSAA, Pipe, VISIBLE, pipelines};
use bytemuck::{Pod, Zeroable};
use eframe::wgpu::{self, util::DeviceExt};
use goxx_core::terrain::{GRASS, LandMesh};
use goxx_core::{Mat4, Vec3};
use std::sync::OnceLock;

const TEX: u32 = 512;
const MIPS: u32 = 10;
/// Osm materiálů a vlnky vody.
const LAYERS: u32 = 9;
/// Kam až roste tráva od kamery (stejné číslo má shader).
const GRASS_FAR: f32 = 112.0;
/// Plocha ve studech čtverečních na jeden trs.
const GRASS_AREA: f32 = 1.35;
const BLADES: u32 = 5;
const SEA_VERTS: u32 = 160 * 160 * 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vert {
    pos: [f32; 3],
    normal: [f32; 3],
    mats: [u8; 8],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Tuft {
    at: [f32; 3],
    rnd: [u8; 4],
    normal: [i8; 4],
}
/// Hladina dílu z vody (bazén, jezero).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Pool {
    /// Střed hladiny, w = 1 kulatá.
    pub at: [f32; 4],
    /// Směr strany X (x, z) a půlrozměry.
    pub side: [f32; 4],
    /// Barva a průhlednost.
    pub color: [f32; 4],
}
/// Moře pro jeden snímek.
#[derive(Clone, Copy)]
pub struct SeaView {
    pub level: f32,
    pub waves: f32,
    pub phase: f32,
    pub color: [f32; 4],
}

struct Gpu {
    verts: wgpu::Buffer,
    idx: wgpu::Buffer,
    n: u32,
}

/// Povrch jednoho bloku; na grafickou kartu se nahraje, až když je poprvé vidět.
pub struct LandChunk {
    mesh: LandMesh,
    lo: Vec3,
    hi: Vec3,
    gpu: OnceLock<Gpu>,
    grass: OnceLock<Option<(wgpu::Buffer, u32)>>,
}

impl LandChunk {
    pub fn new(mesh: LandMesh) -> Self {
        let lo = mesh.pos.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let hi = mesh.pos.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
        LandChunk { mesh, lo, hi, gpu: OnceLock::new(), grass: OnceLock::new() }
    }
    fn dist(&self, p: Vec3) -> f32 {
        p.clamp(self.lo, self.hi).distance(p)
    }
    /// Je kvádr bloku aspoň částečně v záběru?
    fn seen(&self, vp: &Mat4) -> bool {
        let (r, c) = (vp.transpose(), [self.lo, self.hi]);
        [r.w_axis + r.x_axis, r.w_axis - r.x_axis, r.w_axis + r.y_axis, r.w_axis - r.y_axis, r.w_axis - r.z_axis].iter().all(|p| {
            let far = Vec3::new(c[(p.x > 0.0) as usize].x, c[(p.y > 0.0) as usize].y, c[(p.z > 0.0) as usize].z);
            p.truncate().dot(far) + p.w > 0.0
        })
    }
    fn gpu(&self, d: &wgpu::Device) -> &Gpu {
        self.gpu.get_or_init(|| {
            let m = &self.mesh;
            let v: Vec<Vert> = (0..m.pos.len()).map(|i| Vert { pos: m.pos[i].to_array(), normal: m.normal[i].to_array(), mats: m.mats[i] }).collect();
            Gpu { verts: init(d, bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX), idx: init(d, bytemuck::cast_slice(&m.idx), wgpu::BufferUsages::INDEX), n: m.idx.len() as u32 * 3 }
        })
    }
    fn grass(&self, d: &wgpu::Device) -> Option<&(wgpu::Buffer, u32)> {
        self.grass.get_or_init(|| {
            let t = tufts(&self.mesh);
            (!t.is_empty()).then(|| (init(d, bytemuck::cast_slice(&t), wgpu::BufferUsages::VERTEX), t.len() as u32))
        })
        .as_ref()
    }
}

/// Rozmístí trsy po travnatých a ne moc strmých ploškách.
fn tufts(m: &LandMesh) -> Vec<Tuft> {
    let mut out = vec![];
    let mut s = 0x9E37_79B9u32;
    for f in &m.idx {
        let p = f.map(|i| m.pos[i as usize]);
        let green = f.iter().map(|i| m.mats[*i as usize][GRASS as usize] as f32).sum::<f32>() / 765.0;
        let c = (p[1] - p[0]).cross(p[2] - p[0]);
        let area = c.length() * 0.5;
        let n = c.normalize_or(Vec3::Y);
        if green < 0.45 || n.y < 0.74 {
            continue;
        }
        // Semínko z polohy, aby tráva po úpravě vedlejšího místa neposkočila.
        s ^= (p[0].x * 13.0) as i32 as u32 ^ ((p[0].z * 29.0) as i32 as u32).rotate_left(11) | 1;
        let mut r = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s >> 8) as f32 / 16_777_216.0
        };
        let want = area / GRASS_AREA * ((green - 0.45) / 0.3).min(1.0);
        for _ in 0..(want + r()) as u32 {
            let (mut a, mut b) = (r(), r());
            if a + b > 1.0 {
                (a, b) = (1.0 - a, 1.0 - b);
            }
            let at = p[0] + (p[1] - p[0]) * a + (p[2] - p[0]) * b;
            let rnd = [r(), r(), r(), r()].map(|v| (v * 255.0) as u8);
            out.push(Tuft { at: at.to_array(), rnd, normal: [n.x, n.y, n.z, 0.0].map(|v| (v * 127.0) as i8) });
        }
    }
    out
}

fn init(d: &wgpu::Device, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("teren"), contents, usage })
}

const VERT_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vert>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Unorm8x4],
};
const TUFT_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Tuft>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Snorm8x4],
};
const POOL_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Pool>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
};

pub struct LandPipes {
    land: wgpu::RenderPipeline,
    shadow: [wgpu::RenderPipeline; 3],
    /// Jen hloubka z pohledu kamery (pro hladinu v OpenGL).
    flat: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
    sea: wgpu::RenderPipeline,
    pool: wgpu::RenderPipeline,
    bg: wgpu::BindGroup,
    water_layout: wgpu::BindGroupLayout,
    detail: wgpu::TextureView,
    tiled: wgpu::Sampler,
    /// Hladina si hloubku porovnává sama v shaderu (OpenGL).
    pub by_hand: bool,
}

impl LandPipes {
    pub fn new(d: &wgpu::Device, q: &wgpu::Queue, globals: &wgpu::BindGroupLayout, shadow: &wgpu::BindGroupLayout, at_once: bool, by_hand: bool) -> Self {
        use wgpu::{BindingType as T, TextureSampleType as S, TextureViewDimension as D};
        let entry = |b: u32, ty| wgpu::BindGroupLayoutEntry { binding: b, visibility: VISIBLE, ty, count: None };
        let tex = |b, sample_type, view_dimension, multisampled| entry(b, T::Texture { sample_type, view_dimension, multisampled });
        let float = S::Float { filterable: true };
        let smp = T::Sampler(wgpu::SamplerBindingType::Filtering);
        let group = |e: &[wgpu::BindGroupLayoutEntry]| d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("teren"), entries: e });
        let l_land = group(&[tex(0, float, D::D2Array, false), tex(1, float, D::D2Array, false), entry(2, smp)]);
        let water_layout = group(&[tex(0, S::Float { filterable: false }, D::D2, !by_hand), tex(1, float, D::D2, false), entry(2, smp), tex(3, float, D::D2Array, false), entry(4, smp)]);
        let tiled = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let module = |label, src: String| d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let m_land = module("teren", format!("{}{}", include_str!("common.wgsl"), include_str!("land.wgsl")));
        let water_src = format!("{}{}", include_str!("common.wgsl"), include_str!("water.wgsl"));
        let water_src = if by_hand { water_src.replace("BY_HAND = false", "BY_HAND = true").replace("texture_multisampled_2d", "texture_2d") } else { water_src };
        let m_water = module("voda", water_src);
        let layout = |l: &[Option<&wgpu::BindGroupLayout>]| d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: l, immediate_size: 0 });
        let pl_land = layout(&[Some(globals), Some(shadow), Some(&l_land)]);
        let pl_water = layout(&[Some(globals), Some(shadow), Some(&water_layout)]);
        let pl_shadow = layout(&[Some(globals)]);
        let less = wgpu::CompareFunction::Less;
        let none = wgpu::DepthBiasState::default();
        let make = |label, layout, module, vs, fs, buffers, write, cull| {
            Pipe { label, layout, module, vs, fs: Some(fs), buffers, format: HDR, blend: None, depth: Some((write, less, none)), samples: MSAA, cull }
        };
        let water = |label, vs, buffers| {
            let p = make(label, &pl_water, &m_water, vs, "fs_water", buffers, false, false);
            Pipe { depth: p.depth.filter(|_| !by_hand), ..p }
        };
        let bias = wgpu::DepthBiasState { constant: 1, slope_scale: 1.8, clamp: 0.0 };
        let dark = |vs| Pipe { depth: Some((true, less, bias)), samples: 1, fs: None, ..make("stin terenu", &pl_shadow, &m_land, vs, "", &[Some(VERT_LAYOUT)], true, false) };
        let list = [
            make("teren", &pl_land, &m_land, "vs_land", "fs_land", &[Some(VERT_LAYOUT)], true, true),
            make("trava", &pl_land, &m_land, "vs_grass", "fs_grass", &[Some(TUFT_LAYOUT)], true, false),
            water("more", "vs_sea", &[]),
            water("bazen", "vs_pool", &[Some(POOL_LAYOUT)]),
            dark("vs_land_shadow0"),
            dark("vs_land_shadow1"),
            dark("vs_land_shadow2"),
            Pipe { depth: Some((true, less, none)), ..dark("vs_land") },
        ];
        let paint = || bake(d, q);
        let ((color, detail), [land, grass, sea, pool, s0, s1, s2, flat]) = std::thread::scope(|t| {
            let tex = at_once.then(|| t.spawn(paint));
            let pipes = pipelines(d, at_once, list);
            (tex.map_or_else(paint, |x| x.join().unwrap()), pipes)
        });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("teren"),
            layout: &l_land,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&detail) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&tiled) },
            ],
        });
        LandPipes { land, grass, sea, pool, shadow: [s0, s1, s2], flat, bg, water_layout, detail, tiled, by_hand }
    }

    /// Vazba hladiny na hloubku a barvu scény pod ní.
    pub fn water_group(&self, d: &wgpu::Device, depth: &wgpu::TextureView, behind: &wgpu::TextureView, edge: &wgpu::Sampler) -> wgpu::BindGroup {
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("voda"),
            layout: &self.water_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(behind) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(edge) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.detail) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.tiled) },
            ],
        })
    }

    pub fn draw_shadow(&self, d: &wgpu::Device, p: &mut wgpu::RenderPass, cascade: usize, land: &[std::sync::Arc<LandChunk>], eye: Vec3) {
        p.set_pipeline(&self.shadow[cascade]);
        for c in land.iter().filter(|c| c.dist(eye) < [130.0, 330.0, 190.0][cascade]) {
            let g = c.gpu(d);
            p.set_vertex_buffer(0, g.verts.slice(..));
            p.set_index_buffer(g.idx.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..g.n, 0, 0..1);
        }
    }
    pub fn draw_flat(&self, d: &wgpu::Device, p: &mut wgpu::RenderPass, land: &[std::sync::Arc<LandChunk>], vp: &Mat4) {
        p.set_pipeline(&self.flat);
        for c in land.iter().filter(|c| c.seen(vp)) {
            let g = c.gpu(d);
            p.set_vertex_buffer(0, g.verts.slice(..));
            p.set_index_buffer(g.idx.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..g.n, 0, 0..1);
        }
    }
    pub fn draw(&self, d: &wgpu::Device, p: &mut wgpu::RenderPass, land: &[std::sync::Arc<LandChunk>], vp: &Mat4, eye: Vec3, grass: bool) {
        p.set_bind_group(2, &self.bg, &[]);
        p.set_pipeline(&self.land);
        let seen: Vec<_> = land.iter().filter(|c| c.seen(vp)).collect();
        for c in &seen {
            let g = c.gpu(d);
            p.set_vertex_buffer(0, g.verts.slice(..));
            p.set_index_buffer(g.idx.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..g.n, 0, 0..1);
        }
        if !grass {
            return;
        }
        p.set_pipeline(&self.grass);
        for c in &seen {
            let near = c.dist(eye);
            if near > GRASS_FAR {
                continue;
            }
            if let Some((b, n)) = c.grass(d) {
                p.set_vertex_buffer(0, b.slice(..));
                // Dál stačí v trsu méně stébel.
                let blades = if near < 34.0 { BLADES } else if near < 70.0 { 3 } else { 2 };
                p.draw(0..blades * 9, 0..*n);
            }
        }
    }
    pub fn draw_water(&self, d: &wgpu::Device, p: &mut wgpu::RenderPass, group: &wgpu::BindGroup, sea: bool, pools: &[Pool]) {
        p.set_bind_group(2, group, &[]);
        if sea {
            p.set_pipeline(&self.sea);
            p.draw(0..SEA_VERTS, 0..1);
        }
        if !pools.is_empty() {
            let b = init(d, bytemuck::cast_slice(pools), wgpu::BufferUsages::VERTEX);
            p.set_pipeline(&self.pool);
            p.set_vertex_buffer(0, b.slice(..));
            p.draw(0..6, 0..pools.len() as u32);
        }
    }
}

/// Spočítá textury materiálů i s jejich zmenšeninami. Vrací barvu a detail (normála, drsnost, zastínění).
fn bake(d: &wgpu::Device, q: &wgpu::Queue) -> (wgpu::TextureView, wgpu::TextureView) {
    let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("textury terenu"),
        source: wgpu::ShaderSource::Wgsl(include_str!("bake.wgsl").into()),
    });
    let formats = [wgpu::TextureFormat::Rgba8UnormSrgb, wgpu::TextureFormat::Rgba8Unorm];
    let tex = formats.map(|format| {
        d.create_texture(&wgpu::TextureDescriptor {
            label: Some("textury terenu"),
            size: wgpu::Extent3d { width: TEX, height: TEX, depth_or_array_layers: LAYERS },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    });
    let float = |b| wgpu::BindGroupLayoutEntry {
        binding: b,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
        count: None,
    };
    let l_mip = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            float(0),
            float(1),
            wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ],
    });
    let smp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let pipe = |fs, groups: &[Option<&wgpu::BindGroupLayout>]| {
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("textury terenu"),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &formats.map(|format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })),
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let (first, mip) = (pipe("fs_bake", &[]), pipe("fs_mip", &[Some(&l_mip)]));
    let view = |t: usize, layer: u32, level: u32| {
        tex[t].create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: layer,
            array_layer_count: Some(1),
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    };
    // OpenGL neumí číst z jedné vrstvy, proto se váže celé pole a vrstvu vybere shader.
    let whole = |t: usize, level: u32| {
        tex[t].create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    };
    let mut enc = d.create_command_encoder(&Default::default());
    for layer in 0..LAYERS {
        for level in 0..MIPS {
            let views = [view(0, layer, level), view(1, layer, level)];
            let from = (level > 0).then(|| {
                let (a, b) = (whole(0, level - 1), whole(1, level - 1));
                d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &l_mip,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&a) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&b) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&smp) },
                    ],
                })
            });
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("textury terenu"),
                color_attachments: &[0, 1].map(|i: usize| {
                    Some(wgpu::RenderPassColorAttachment {
                        view: &views[i],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })
                }),
                ..Default::default()
            });
            match &from {
                Some(g) => {
                    p.set_pipeline(&mip);
                    p.set_bind_group(0, g, &[]);
                }
                None => p.set_pipeline(&first),
            }
            p.draw(0..3, layer..layer + 1);
        }
    }
    q.submit([enc.finish()]);
    let all = |t: usize| tex[t].create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (all(0), all(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use goxx_core::terrain::{ROCK, Terrain, parallel};

    #[test]
    fn grass_grows_only_on_flat_green_land() {
        let mut t = Terrain::default();
        t.generate(1, 3);
        let keys: Vec<_> = t.surface_keys().into_iter().collect();
        let all: Vec<Tuft> = parallel(&keys, |k| tufts(&t.mesh(k))).into_iter().flatten().collect();
        assert!(all.len() > 60_000, "{}", all.len());
        assert!(all.iter().all(|t| t.normal[1] > 90));
        t.paint(Vec3::ZERO, 400.0, ROCK);
        assert!(keys.iter().all(|k| tufts(&t.mesh(*k)).is_empty()));
    }

    #[test]
    fn chunk_outside_view_is_skipped() {
        let mut t = Terrain::default();
        t.ball(Vec3::new(8.0, 8.0, 8.0), 20.0, Some(ROCK));
        let c = LandChunk::new(t.mesh([0, 0, 0]));
        let cam = |to: Vec3| crate::render::Camera::look(Vec3::new(8.0, 8.0, 120.0), to, 60.0).view_proj(1.5);
        assert!(c.seen(&cam(Vec3::new(8.0, 8.0, 0.0))));
        assert!(!c.seen(&cam(Vec3::new(8.0, 8.0, 300.0))) && !c.seen(&cam(Vec3::new(300.0, 8.0, 120.0))));
    }
}
