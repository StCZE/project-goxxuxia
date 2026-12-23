//! Vykreslování přes wgpu do textury, kterou pak UI zobrazí jako obrázek.

use crate::land::{LandChunk, LandPipes, Pool, SeaView};
use crate::mesh::{MESHES, Mesh, Vertex, build};
use crate::sky::{Mood, Pano};
use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu::{self, util::DeviceExt};
use goxx_core::{CF, Mat4, Vec2, Vec3, vec3};
use std::sync::Arc;

pub const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_SIZE: u32 = 2048;
pub const MSAA: u32 = 4;
pub const MAX_LIGHTS: usize = 32;
const BLOOM_LEVELS: usize = 4;
const NEAR: f32 = 0.15;
const FAR: f32 = 3000.0;
pub const VISIBLE: wgpu::ShaderStages = wgpu::ShaderStages::VERTEX_FRAGMENT;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Inst {
    pub quat: [f32; 4],
    pub at: [f32; 4],
    pub size: [f32; 4],
    pub color: [f32; 4],
    pub extra: [f32; 4],
}

pub fn lin(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) })
}

impl Inst {
    pub fn new(cf: &CF, size: Vec3, color: [f32; 3], material: f32) -> Self {
        let c = lin(color);
        Inst {
            quat: cf.r.to_array(),
            at: [cf.p.x, cf.p.y, cf.p.z, 1.0],
            size: [size.x, size.y, size.z, 0.0],
            color: [c[0], c[1], c[2], material],
            extra: [0.0; 4],
        }
    }
    pub fn place(&mut self, cf: &CF) {
        self.quat = cf.r.to_array();
        self.at[..3].copy_from_slice(&cf.p.to_array());
    }
    pub fn round(mut self, r: f32) -> Self {
        self.extra[0] = r;
        self
    }
    pub fn alpha(mut self, a: f32) -> Self {
        self.at[3] = a;
        self
    }
    pub fn pos(&self) -> Vec3 {
        Vec3::new(self.at[0], self.at[1], self.at[2])
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Particle {
    /// Záporný poloměr = přisvětlující částice (oheň, jiskry).
    pub at: [f32; 4],
    pub color: [f32; 4],
}

/// Vrchol nápisu na stěně; `uv` je v texelech atlasu písma.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TextVertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Clone, Copy)]
pub struct PointLight {
    pub pos: Vec3,
    pub range: f32,
    pub color: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub cf: CF,
    pub fov: f32,
}
impl Camera {
    pub fn look(from: Vec3, to: Vec3, fov_deg: f32) -> Self {
        Camera { cf: CF::look_at(from, to), fov: fov_deg.to_radians() }
    }
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        goxx_core::glam::camera::rh::proj::directx::perspective(self.fov, aspect, NEAR, FAR) * self.cf.inverse().mat4(Vec3::ONE)
    }
}

/// Osvětlení a obloha.
#[derive(Clone)]
pub struct Env {
    pub clock: f32,
    /// Běží ve hře den? Podle toho se v noci stmívá i obrázek oblohy.
    pub runs: bool,
    pub brightness: f32,
    pub ambient: [f32; 3],
    pub fog: [f32; 3],
    pub fog_end: f32,
    pub sky_top: [f32; 3],
    pub sky_hor: [f32; 3],
    pub clouds: f32,
    /// Velikost kotouče slunce a měsíce (1 = běžná) a barva slunce.
    pub sun: f32,
    pub sun_color: [f32; 3],
    pub moon: f32,
    pub stars: f32,
    pub mood: Mood,
    /// Kam vítr odnesl mraky.
    pub drift: Vec2,
    /// Záblesk blesku 0..1.
    pub flash: f32,
    pub pano: Option<Arc<Pano>>,
    /// Jednobarevné pozadí (portréty postav).
    pub background: Option<[f32; 3]>,
}
impl Default for Env {
    fn default() -> Self {
        Env {
            clock: 14.0,
            runs: false,
            brightness: 1.0,
            ambient: [0.5, 0.53, 0.56],
            fog: [0.77, 0.86, 0.94],
            fog_end: 900.0,
            sky_top: [0.23, 0.47, 0.78],
            sky_hor: [0.75, 0.87, 0.95],
            clouds: 0.5,
            sun: 1.0,
            sun_color: [1.0; 3],
            moon: 1.0,
            stars: 1.0,
            mood: Mood::default(),
            drift: Vec2::ZERO,
            flash: 0.0,
            pano: None,
            background: None,
        }
    }
}

#[derive(Default)]
pub struct Frame {
    pub opaque: [Vec<Inst>; MESHES.len()],
    pub clear: Vec<(Mesh, Inst)>,
    /// Neprůhledné díly, které nevrhají stín.
    pub no_shadow: [Vec<Inst>; MESHES.len()],
    pub particles: Vec<Particle>,
    pub lights: Vec<PointLight>,
    /// Trojúhelníky písmen na cedulích.
    pub text: Vec<TextVertex>,
    pub land: Vec<Arc<LandChunk>>,
    pub grass: bool,
    pub sea: Option<SeaView>,
    pub pools: Vec<Pool>,
    /// Barva a hustota vody, ve které je kamera.
    pub under: Option<[f32; 4]>,
}
impl Frame {
    pub fn reset(&mut self) {
        self.opaque.iter_mut().chain(self.no_shadow.iter_mut()).for_each(|v| v.clear());
        self.clear.clear();
        self.particles.clear();
        self.text.clear();
        self.lights.clear();
        self.land.clear();
        self.pools.clear();
        (self.sea, self.under, self.grass) = (None, None, false);
    }
    pub fn push(&mut self, m: Mesh, i: Inst) {
        if i.at[3] >= 0.995 {
            self.opaque[m as usize].push(i);
        } else if i.at[3] > 0.01 {
            self.clear.push((m, i));
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    vp: [[f32; 4]; 4],
    inv_vp: [[f32; 4]; 4],
    light_vp: [[[f32; 4]; 4]; 3],
    cam: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    ambient: [f32; 4],
    sky_top: [f32; 4],
    sky_hor: [f32; 4],
    fog: [f32; 4],
    bg: [f32; 4],
    params: [f32; 4],
    sea: [f32; 4],
    sea_color: [f32; 4],
    under: [f32; 4],
    view: [f32; 4],
    sun_at: [f32; 4],
    moon_at: [f32; 4],
    sun_tint: [f32; 4],
    weather: [f32; 4],
    wind: [f32; 4],
    pano: [f32; 4],
    drops: [[f32; 4]; 3],
    lights: [[[f32; 4]; 2]; MAX_LIGHTS],
}

/// Cílová textura s vlastními pomocnými buffery.
pub struct Target {
    pub size: (u32, u32),
    pub out: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub egui_id: Option<eframe::egui::TextureId>,
    color: wgpu::TextureView,
    resolve: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// Hloubka bez vyhlazení, ze které čte hladina v OpenGL.
    flat: Option<wgpu::TextureView>,
    /// Hotová scéna bez vody; hladina přes ni láme dno a zrcadlí okolí.
    behind: wgpu::TextureView,
    water: wgpu::BindGroup,
    /// (cíl, vazba pro čtení předchozí úrovně, vazba pro čtení této úrovně)
    bloom: Vec<(wgpu::TextureView, wgpu::BindGroup, wgpu::BindGroup)>,
    tone: wgpu::BindGroup,
}

pub struct Renderer {
    pub rs: RenderState,
    globals: wgpu::Buffer,
    bg_globals: wgpu::BindGroup,
    bg_shadow: wgpu::BindGroup,
    shadow_views: [wgpu::TextureView; 3],
    l_shadow: wgpu::BindGroupLayout,
    shadow_all: wgpu::TextureView,
    smp_shadow: wgpu::Sampler,
    smp_pano: wgpu::Sampler,
    pano: Option<Arc<Pano>>,
    drop: wgpu::RenderPipeline,
    part: wgpu::RenderPipeline,
    part_clear: wgpu::RenderPipeline,
    shadow: [wgpu::RenderPipeline; 3],
    flat: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    particle: wgpu::RenderPipeline,
    text: wgpu::RenderPipeline,
    text_layout: wgpu::BindGroupLayout,
    land: LandPipes,
    post_layout: wgpu::BindGroupLayout,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    tone: wgpu::RenderPipeline,
    smp: wgpu::Sampler,
    black: wgpu::TextureView,
    meshes: Vec<(wgpu::Buffer, wgpu::Buffer, u32)>,
    inst: wgpu::Buffer,
    inst_cap: u64,
    parts: wgpu::Buffer,
    parts_cap: u64,
    glyphs: wgpu::Buffer,
    glyphs_cap: u64,
    pub shadows: bool,
    pub grass: bool,
    /// Kolik kapek a vloček kreslit: 0 žádné, 1 méně, 2 všechny.
    pub effects: u8,
    start: std::time::Instant,
}

const VERTEX_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
};
const INST_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Inst>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4],
};
const PARTICLE_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<Particle>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
};

const TEXT_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<TextVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4],
};

pub struct Pipe<'a> {
    pub label: &'a str,
    pub layout: &'a wgpu::PipelineLayout,
    pub module: &'a wgpu::ShaderModule,
    pub vs: &'a str,
    pub fs: Option<&'a str>,
    pub buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub format: wgpu::TextureFormat,
    pub blend: Option<wgpu::BlendState>,
    pub depth: Option<(bool, wgpu::CompareFunction, wgpu::DepthBiasState)>,
    pub samples: u32,
    pub cull: bool,
}

pub fn pipeline(d: &wgpu::Device, p: Pipe) -> wgpu::RenderPipeline {
    let targets = [Some(wgpu::ColorTargetState { format: p.format, blend: p.blend, write_mask: wgpu::ColorWrites::ALL })];
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(p.label),
        layout: Some(p.layout),
        vertex: wgpu::VertexState { module: p.module, entry_point: Some(p.vs), compilation_options: Default::default(), buffers: p.buffers },
        primitive: wgpu::PrimitiveState { cull_mode: p.cull.then_some(wgpu::Face::Back), ..Default::default() },
        depth_stencil: p.depth.map(|(write, cmp, bias)| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(cmp),
            stencil: Default::default(),
            bias,
        }),
        multisample: wgpu::MultisampleState { count: p.samples, ..Default::default() },
        fragment: p.fs.map(|fs| wgpu::FragmentState {
            module: p.module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Přeloží víc shaderů najednou, na DirectX jinak trvá start dlouho. OpenGL umí jen jedno vlákno.
pub fn pipelines<const N: usize>(d: &wgpu::Device, at_once: bool, list: [Pipe; N]) -> [wgpu::RenderPipeline; N] {
    if !at_once {
        return list.map(|p| pipeline(d, p));
    }
    std::thread::scope(|s| list.map(|p| s.spawn(move || pipeline(d, p))).map(|t| t.join().unwrap()))
}

impl Renderer {
    pub fn new(rs: RenderState) -> Self {
        let d = &rs.device;
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scena"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("common.wgsl"), include_str!("shader.wgsl")).into()),
        });
        let post = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });
        let globals = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let l_globals = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let tex = |b: u32, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false },
            count: None,
        };
        let smp_entry = |b: u32, t| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(t),
            count: None,
        };
        let l_shadow = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry { visibility: VISIBLE, ..tex(0, wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2Array) },
                wgpu::BindGroupLayoutEntry { visibility: VISIBLE, ..smp_entry(1, wgpu::SamplerBindingType::Comparison) },
                tex(2, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2),
                smp_entry(3, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let post_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                tex(0, float, wgpu::TextureViewDimension::D2),
                smp_entry(1, wgpu::SamplerBindingType::Filtering),
                tex(2, float, wgpu::TextureViewDimension::D2),
            ],
        });
        let shadow_tex = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("stiny"),
            size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 3 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_views = [0, 1, 2].map(|l| {
            shadow_tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: l,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let shadow_all = shadow_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let linear = |compare| {
            d.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                compare,
                ..Default::default()
            })
        };
        let smp = linear(None);
        let smp_shadow = linear(Some(wgpu::CompareFunction::LessEqual));
        let bg_globals = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &l_globals,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let smp_pano = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let none_pano = texture(d, 1, 1, wgpu::TextureFormat::Rgba8UnormSrgb, 1, wgpu::TextureUsages::TEXTURE_BINDING).1;
        let bg_shadow = shadow_group(d, &l_shadow, &shadow_all, &smp_shadow, &none_pano, &smp_pano);
        let layout = |l: &[Option<&wgpu::BindGroupLayout>]| {
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: l, immediate_size: 0 })
        };
        let pl_main = layout(&[Some(&l_globals), Some(&l_shadow)]);
        let pl_shadow = layout(&[Some(&l_globals)]);
        let pl_post = layout(&[Some(&post_layout)]);
        let geo = [Some(VERTEX_LAYOUT), Some(INST_LAYOUT)];
        let less = wgpu::CompareFunction::Less;
        let base = |label, vs, fs, buffers, blend, depth, cull| Pipe {
            label,
            layout: &pl_main,
            module: &module,
            vs,
            fs,
            buffers,
            format: HDR,
            blend,
            depth,
            samples: MSAA,
            cull,
        };
        let none = wgpu::DepthBiasState::default();
        let text_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[tex(0, float, wgpu::TextureViewDimension::D2), smp_entry(1, wgpu::SamplerBindingType::Filtering)],
        });
        let pl_text = layout(&[Some(&l_globals), Some(&text_layout)]);
        let glyph = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("napisy"),
            source: wgpu::ShaderSource::Wgsl(include_str!("text.wgsl").into()),
        });
        let alpha = Some(wgpu::BlendState::ALPHA_BLENDING);
        let list = [
            base("dily", "vs_part", Some("fs_part"), &geo, None, Some((true, less, none)), true),
            base("pruhledne", "vs_part", Some("fs_part"), &geo, alpha, Some((false, less, none)), true),
            base("obloha", "vs_sky", Some("fs_sky"), &[], None, Some((false, wgpu::CompareFunction::LessEqual, none)), false),
            base("castice", "vs_particle", Some("fs_particle"), &[Some(PARTICLE_LAYOUT)], Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), Some((false, less, none)), false),
            base("dest", "vs_drop", Some("fs_drop"), &[], Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), Some((false, less, none)), false),
            Pipe { layout: &pl_text, module: &glyph, ..base("napisy", "vs_text", Some("fs_text"), &[Some(TEXT_LAYOUT)], alpha, Some((false, less, none)), false) },
        ];
        let at_once = rs.adapter.get_info().backend != wgpu::Backend::Gl;
        let by_hand = !rs.adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::READ_ONLY_DEPTH_STENCIL);
        let make_land = || LandPipes::new(d, &rs.queue, &l_globals, &l_shadow, at_once, by_hand);
        let (land, [part, part_clear, sky, particle, drop, text]) = std::thread::scope(|t| {
            let land = at_once.then(|| t.spawn(make_land));
            let pipes = pipelines(d, at_once, list);
            (land.map_or_else(make_land, |l| l.join().unwrap()), pipes)
        });
        let bias = wgpu::DepthBiasState { constant: 1, slope_scale: 1.5, clamp: 0.0 };
        let dark = |vs, bias| Pipe { layout: &pl_shadow, samples: 1, ..base("stin", vs, None, &geo, None, Some((true, less, bias)), false) };
        let [s0, s1, s2, flat] = pipelines(d, at_once, [dark("vs_shadow0", bias), dark("vs_shadow1", bias), dark("vs_shadow2", bias), dark("vs_part", none)]);
        let pp = |label, fs, format, blend| {
            pipeline(
                d,
                Pipe {
                    label,
                    layout: &pl_post,
                    module: &post,
                    vs: "vs",
                    fs: Some(fs),
                    buffers: &[],
                    format,
                    blend,
                    depth: None,
                    samples: 1,
                    cull: false,
                },
            )
        };
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let bright = pp("jas", "fs_bright", HDR, None);
        let down = pp("dolu", "fs_down", HDR, None);
        let up = pp("nahoru", "fs_up", HDR, Some(wgpu::BlendState { color: add, alpha: add }));
        let tone = pp("ton", "fs_tone", LDR, None);
        let meshes = MESHES
            .iter()
            .map(|m| {
                let (v, i) = build(*m);
                let vb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: bytemuck::cast_slice(&v),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let ib = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: bytemuck::cast_slice(&i),
                    usage: wgpu::BufferUsages::INDEX,
                });
                (vb, ib, i.len() as u32)
            })
            .collect();
        let black = texture(d, 1, 1, HDR, 1, wgpu::TextureUsages::TEXTURE_BINDING).1;
        let (inst_cap, parts_cap) = (1 << 20, 1 << 16);
        let (inst, parts, glyphs) = (vbuf(d, inst_cap), vbuf(d, parts_cap), vbuf(d, parts_cap));
        Renderer {
            globals,
            bg_globals,
            bg_shadow,
            shadow_views,
            l_shadow,
            shadow_all,
            smp_shadow,
            smp_pano,
            pano: None,
            drop,
            part,
            part_clear,
            shadow: [s0, s1, s2],
            flat,
            sky,
            particle,
            text,
            text_layout,
            land,
            post_layout,
            bright,
            down,
            up,
            tone,
            smp,
            black,
            meshes,
            inst,
            inst_cap,
            parts,
            parts_cap,
            glyphs,
            glyphs_cap: parts_cap,
            shadows: true,
            grass: true,
            effects: 2,
            start: std::time::Instant::now(),
            rs,
        }
    }

    pub fn target(&self, w: u32, h: u32) -> Target {
        let d = &self.rs.device;
        let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
        use wgpu::TextureUsages as U;
        let (out, view) = texture(d, w, h, LDR, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING);
        let color = texture(d, w, h, HDR, MSAA, U::RENDER_ATTACHMENT).1;
        let by_hand = self.land.by_hand;
        let depth = texture(d, w, h, DEPTH, MSAA, if by_hand { U::RENDER_ATTACHMENT } else { U::RENDER_ATTACHMENT | U::TEXTURE_BINDING }).1;
        let flat = by_hand.then(|| texture(d, w, h, DEPTH, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING).1);
        let behind = texture(d, w, h, HDR, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING).1;
        let water = self.land.water_group(d, flat.as_ref().unwrap_or(&depth), &behind, &self.smp);
        let resolve = texture(d, w, h, HDR, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING).1;
        let bind = |a: &wgpu::TextureView, b: &wgpu::TextureView| {
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.post_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.smp) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(b) },
                ],
            })
        };
        let mut bloom: Vec<(wgpu::TextureView, wgpu::BindGroup, wgpu::BindGroup)> = vec![];
        for l in 0..BLOOM_LEVELS {
            let v = texture(d, (w >> (l + 1)).max(1), (h >> (l + 1)).max(1), HDR, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING).1;
            let from = bind(bloom.last().map(|b| &b.0).unwrap_or(&resolve), &self.black);
            let own = bind(&v, &self.black);
            bloom.push((v, from, own));
        }
        let tone = bind(&resolve, &bloom[0].0);
        Target { size: (w, h), out, view, egui_id: None, color, resolve, depth, flat, behind, water, bloom, tone }
    }

    /// Zpřístupní cíl v egui (a při změně velikosti vymění texturu pod stejným ID).
    pub fn register(&self, t: &mut Target, old: Option<eframe::egui::TextureId>) {
        let mut r = self.rs.renderer.write();
        let id = match old {
            Some(id) => {
                r.update_egui_texture_from_wgpu_texture(&self.rs.device, &t.view, wgpu::FilterMode::Linear, id);
                id
            }
            None => r.register_native_texture(&self.rs.device, &t.view, wgpu::FilterMode::Linear),
        };
        t.egui_id = Some(id);
    }

    fn upload(&self, p: &Pano) -> wgpu::TextureView {
        use wgpu::TextureUsages as U;
        let (w, h) = p.size;
        let (t, v) = texture(&self.rs.device, w, h, wgpu::TextureFormat::Rgba8UnormSrgb, 1, U::TEXTURE_BINDING | U::COPY_DST);
        self.rs.queue.write_texture(
            t.as_image_copy(),
            &p.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        v
    }

    pub fn draw(&mut self, t: &Target, cam: &Camera, env: &Env, f: &mut Frame) {
        let (d, q) = (self.rs.device.clone(), self.rs.queue.clone());
        let aspect = t.size.0 as f32 / t.size.1 as f32;
        let vp = cam.view_proj(aspect);
        let eye = cam.cf.p;

        let l = env.light();
        let mood = &env.mood;
        let (dir, power, sc, night) = (l.dir, l.power, l.color, l.night);

        f.lights.sort_by(|a, b| (a.pos.distance_squared(eye) - a.range * a.range).total_cmp(&(b.pos.distance_squared(eye) - b.range * b.range)));
        f.lights.truncate(MAX_LIGHTS);
        let mut lights = [[[0.0; 4]; 2]; MAX_LIGHTS];
        for (s, l) in lights.iter_mut().zip(&f.lights) {
            *s = [[l.pos.x, l.pos.y, l.pos.z, l.range], [l.color[0], l.color[1], l.color[2], 0.0]];
        }
        let v4 = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        // Přichycení na mřížku texelů, aby se stíny při pohybu kamery netřepaly.
        let from = |dir: Vec3, c: Vec3, r: f32| {
            let view = CF::look_at(dir * 400.0, Vec3::ZERO).inverse();
            let texel = 2.0 * r / SHADOW_SIZE as f32;
            let p = view.point(c);
            let (x, y) = ((p.x / texel).round() * texel, (p.y / texel).round() * texel);
            goxx_core::glam::camera::rh::proj::directx::orthographic(x - r, x + r, y - r, y + r, -p.z - 500.0, -p.z + 500.0) * view.mat4(Vec3::ONE)
        };
        // Déšť padá šikmo podle větru. Mapa se dívá stejným směrem, aby pod střechou nepršelo ani nebylo mokro.
        let wind = mood.wind.with_y(0.0);
        let blown = |fall: f32, push: f32| (wind * push).clamp_length_max(fall * 0.9) - Vec3::Y * fall;
        let (rain, snow) = (blown(64.0, 1.0), blown(9.5, 0.6));
        let effects = [0.0, 0.4, 1.0][self.effects.min(2) as usize];
        let drops = [(rain, mood.rain), (snow, mood.snow), (vec3(wind.x, -2.5, wind.z) * 1.4, mood.sand)];
        let covered = env.background.is_none() && (mood.rain.max(mood.snow) > 0.0 || mood.wet.max(mood.white) > 0.01);
        let light_vp = [
            from(dir, eye + cam.cf.look() * 22.0, 42.0),
            from(dir, eye + cam.cf.look() * 90.0, 190.0),
            from(-if mood.snow > mood.rain || mood.white > mood.wet { snow } else { rain }.normalize(), eye + cam.cf.look().with_y(0.0) * 55.0, 115.0),
        ];
        // Obrázek oblohy se nahraje, jen když se změnil.
        if let Some(p) = env.pano.as_ref().filter(|p| self.pano.as_ref().is_none_or(|o| !Arc::ptr_eq(o, p))) {
            self.pano = Some(p.clone());
            let v = self.upload(p);
            self.bg_shadow = shadow_group(&d, &self.l_shadow, &self.shadow_all, &self.smp_shadow, &v, &self.smp_pano);
        }
        let g = Globals {
            vp: vp.to_cols_array_2d(),
            inv_vp: vp.inverse().to_cols_array_2d(),
            light_vp: light_vp.map(|m| m.to_cols_array_2d()),
            cam: v4(eye.to_array(), self.start.elapsed().as_secs_f32()),
            right: v4(cam.cf.right().to_array(), 0.0),
            up: v4(cam.cf.up().to_array(), 0.0),
            sun_dir: v4(dir.to_array(), power),
            sun_color: v4(sc, night),
            ambient: v4(l.ambient, 0.0),
            sky_top: v4(l.top, 0.0),
            // Na obrázku oblohy už mraky jsou, další přidá jen počasí.
            sky_hor: v4(l.hor, if env.pano.is_some() { -0.6 } else { env.clouds }),
            fog: v4(l.fog, l.fog_end),
            bg: env.background.map(|b| v4(lin(b), 1.0)).unwrap_or([0.0; 4]),
            params: [f.lights.len() as f32, self.shadows as u8 as f32, l.glow, covered as u8 as f32],
            sea: f.sea.map_or([-1e9, 0.0, 0.0, 0.0], |s| [s.level, s.waves, s.phase, 1.0]),
            sea_color: f.sea.map_or([0.0; 4], |s| s.color),
            under: f.under.map_or([0.0; 4], |u| {
                // Voda svítí jen tak, jak ji osvětlí obloha a slunce.
                let k = power * dir.y.max(0.2) * 0.62 + 0.18 * (1.0 - night);
                [u[0] * k * sc[0], u[1] * k * sc[1], u[2] * k * sc[2], u[3]]
            }),
            view: [t.size.0 as f32, t.size.1 as f32, NEAR, FAR],
            sun_at: v4(l.sun.to_array(), env.sun),
            moon_at: v4(l.moon.to_array(), env.moon),
            sun_tint: v4(env.sun_color, l.stars),
            weather: [mood.cover, mood.wet, mood.white, env.flash],
            wind: [wind.x, wind.z, env.drift.x, env.drift.y],
            pano: [l.pano, mood.sand, 0.0, 0.0],
            drops: drops.map(|(v, n)| v4(v.to_array(), n)),
            lights,
        };
        q.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));

        // Jeden buffer: neprůhledné, bez stínu, průhledné odzadu dopředu.
        let mut all: Vec<Inst> = vec![];
        let mut ranges = vec![];
        for (set, shadow) in [(&f.opaque, true), (&f.no_shadow, false)] {
            for (m, v) in set.iter().enumerate() {
                if !v.is_empty() {
                    ranges.push((m, all.len() as u32..(all.len() + v.len()) as u32, shadow));
                    all.extend_from_slice(v);
                }
            }
        }
        f.clear.sort_by(|a, b| b.1.pos().distance_squared(eye).total_cmp(&a.1.pos().distance_squared(eye)));
        let mut clear: Vec<(usize, std::ops::Range<u32>)> = vec![];
        for (m, i) in &f.clear {
            let n = all.len() as u32;
            match clear.last_mut() {
                Some(l) if l.0 == *m as usize => l.1.end = n + 1,
                _ => clear.push((*m as usize, n..n + 1)),
            }
            all.push(*i);
        }
        // Mokro a sníh drží i na průhledné střeše a na hladině bazénu, pod nimi už ne.
        let roofs = all.len() as u32;
        let mut lids = vec![];
        if covered {
            for (m, i) in f.clear.iter().filter(|c| c.1.at[3] > 0.25) {
                lids.push((*m as usize, all.len() as u32));
                all.push(*i);
            }
            for p in &f.pools {
                let cf = CF::yaw(Vec3::new(p.at[0], p.at[1], p.at[2]), (-p.side[1]).atan2(p.side[0]));
                lids.push((if p.at[3] > 0.5 { Mesh::Cylinder } else { Mesh::Cube } as usize, all.len() as u32));
                all.push(Inst::new(&cf, vec3(p.side[2] * 2.0, 0.1, p.side[3] * 2.0), [0.0; 3], 0.0));
            }
        }
        debug_assert!(lids.len() as u32 == all.len() as u32 - roofs);
        let bytes: &[u8] = bytemuck::cast_slice(&all);
        if bytes.len() as u64 > self.inst_cap {
            self.inst_cap = (bytes.len() as u64).next_power_of_two();
            self.inst = vbuf(&d, self.inst_cap);
        }
        q.write_buffer(&self.inst, 0, bytes);
        f.particles.sort_by(|a, b| {
            let k = |p: &Particle| Vec3::new(p.at[0], p.at[1], p.at[2]).distance_squared(eye);
            k(b).total_cmp(&k(a))
        });
        let pbytes: &[u8] = bytemuck::cast_slice(&f.particles);
        if pbytes.len() as u64 > self.parts_cap {
            self.parts_cap = (pbytes.len() as u64).next_power_of_two();
            self.parts = vbuf(&d, self.parts_cap);
        }
        q.write_buffer(&self.parts, 0, pbytes);
        // Písmena si půjčují atlas, který už pro rozhraní drží egui.
        let atlas = if f.text.is_empty() {
            None
        } else {
            let r = self.rs.renderer.read();
            r.texture(&eframe::egui::TextureId::default()).and_then(|t| t.texture.as_ref()).map(|t| {
                d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &self.text_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&t.create_view(&Default::default())) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.smp) },
                    ],
                })
            })
        };
        let tbytes: &[u8] = bytemuck::cast_slice(&f.text);
        if tbytes.len() as u64 > self.glyphs_cap {
            self.glyphs_cap = (tbytes.len() as u64).next_power_of_two();
            self.glyphs = vbuf(&d, self.glyphs_cap);
        }
        q.write_buffer(&self.glyphs, 0, tbytes);

        let mut enc = d.create_command_encoder(&Default::default());
        let draw = |p: &mut wgpu::RenderPass, m: usize, r: std::ops::Range<u32>| {
            let (vb, ib, n) = &self.meshes[m];
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..*n, 0, r);
        };
        {
            for l in (0..3).filter(|l| if *l == 2 { covered } else { self.shadows }) {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("stiny"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.shadow_views[l],
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                p.set_pipeline(&self.shadow[l]);
                p.set_bind_group(0, &self.bg_globals, &[]);
                p.set_vertex_buffer(1, self.inst.slice(..));
                for (m, r, s) in &ranges {
                    if *s || l == 2 {
                        draw(&mut p, *m, r.clone());
                    }
                }
                if l == 2 {
                    for (m, i) in &lids {
                        draw(&mut p, *m, *i..*i + 1);
                    }
                }
                self.land.draw_shadow(&d, &mut p, l, &f.land, eye);
            }
        }
        // Bez vody stačí jeden průchod. S vodou se nejdřív dokreslí všechno neprůhledné, hladina pak čte jeho barvu a hloubku.
        let water = f.sea.is_some() || !f.pools.is_empty();
        let rest = |p: &mut wgpu::RenderPass| {
            p.set_vertex_buffer(1, self.inst.slice(..));
            p.set_pipeline(&self.part_clear);
            for (m, r) in &clear {
                draw(p, *m, r.clone());
            }
            if !f.particles.is_empty() {
                p.set_pipeline(&self.particle);
                p.set_vertex_buffer(0, self.parts.slice(..));
                p.draw(0..6, 0..f.particles.len() as u32);
            }
            if env.background.is_none() && effects > 0.0 && f.under.is_none() {
                for (k, (_, amount)) in drops.iter().enumerate().filter(|(_, d)| d.1 > 0.01) {
                    let n = (amount * effects * [16000.0, 8000.0, 5000.0][k]) as u32;
                    p.set_pipeline(&self.drop);
                    p.draw(0..6, k as u32 * 20000..k as u32 * 20000 + n);
                }
            }
        };
        let keep = if water { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard };
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scena"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.color,
                    depth_slice: None,
                    resolve_target: Some(if water { &t.behind } else { &t.resolve }),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: keep },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: keep }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.bg_globals, &[]);
            p.set_bind_group(1, &self.bg_shadow, &[]);
            p.set_vertex_buffer(1, self.inst.slice(..));
            p.set_pipeline(&self.part);
            for (m, r, _) in &ranges {
                draw(&mut p, *m, r.clone());
            }
            if !f.land.is_empty() {
                self.land.draw(&d, &mut p, &f.land, &vp, eye, self.grass && f.grass);
            }
            p.set_pipeline(&self.sky);
            p.draw(0..3, 0..1);
            if let Some(a) = &atlas {
                p.set_pipeline(&self.text);
                p.set_bind_group(1, a, &[]);
                p.set_vertex_buffer(0, self.glyphs.slice(..));
                p.draw(0..f.text.len() as u32, 0..1);
                p.set_bind_group(1, &self.bg_shadow, &[]);
            }
            if !water {
                rest(&mut p);
            }
        }
        if let Some(view) = t.flat.as_ref().filter(|_| water) {
            {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("hloubka"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                p.set_bind_group(0, &self.bg_globals, &[]);
                p.set_vertex_buffer(1, self.inst.slice(..));
                p.set_pipeline(&self.flat);
                for (m, r, _) in &ranges {
                    draw(&mut p, *m, r.clone());
                }
                self.land.draw_flat(&d, &mut p, &f.land, &vp);
            }
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hladina"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            p.set_bind_group(0, &self.bg_globals, &[]);
            p.set_bind_group(1, &self.bg_shadow, &[]);
            self.land.draw_water(&d, &mut p, &t.water, f.sea.is_some(), &f.pools);
        }
        if water {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("voda"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.color,
                    depth_slice: None,
                    resolve_target: Some(&t.resolve),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard },
                })],
                // Jen pro čtení, aby šla hloubka zároveň číst v shaderu hladiny.
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: None, stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.bg_globals, &[]);
            p.set_bind_group(1, &self.bg_shadow, &[]);
            if !self.land.by_hand {
                self.land.draw_water(&d, &mut p, &t.water, f.sea.is_some(), &f.pools);
            }
            rest(&mut p);
        }
        let mut post = |view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, load| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        };
        let wipe = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        for (i, (v, from, _)) in t.bloom.iter().enumerate() {
            post(v, if i == 0 { &self.bright } else { &self.down }, from, wipe);
        }
        for i in (0..BLOOM_LEVELS - 1).rev() {
            post(&t.bloom[i].0, &self.up, &t.bloom[i + 1].2, wgpu::LoadOp::Load);
        }
        post(&t.view, &self.tone, &t.tone, wipe);
        q.submit([enc.finish()]);
    }

}

fn shadow_group(d: &wgpu::Device, layout: &wgpu::BindGroupLayout, map: &wgpu::TextureView, smp: &wgpu::Sampler, pano: &wgpu::TextureView, tiled: &wgpu::Sampler) -> wgpu::BindGroup {
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("stiny a obloha"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(map) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(smp) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(pano) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(tiled) },
        ],
    })
}

fn vbuf(d: &wgpu::Device, size: u64) -> wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn texture(
    d: &wgpu::Device,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    samples: u32,
    usage: wgpu::TextureUsages,
) -> (wgpu::Texture, wgpu::TextureView) {
    let t = d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    });
    let v = t.create_view(&Default::default());
    (t, v)
}
