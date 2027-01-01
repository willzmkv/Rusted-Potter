//! The title's picture: the game's own Ford Anglia over the game's own Hogwarts at night, on a flight that never ends.
//!
//! Both come from the player's copy of the game (`FordAng.geo`, `Hogwarts_Night.geo`); nothing of them is kept here.

use crate::geo::{self, Geo, Model};
use bytemuck::{Pod, Zeroable};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use wgpu::util::DeviceExt;

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;

type V3 = [f32; 3];
type Mat = [[f32; 4]; 4];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-6))
}

/// Columns, as WGSL wants them.
fn frame(right: V3, up: V3, forward: V3, at: V3) -> Mat {
    let col = |v: V3, w: f32| [v[0], v[1], v[2], w];
    [col(right, 0.0), col(up, 0.0), col(forward, 0.0), col(at, 1.0)]
}

const SHADOW_SIZE: u32 = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: Mat,
    light_view_proj: Mat,
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    eye: [f32; 4],
    moon: [f32; 4],
    car: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ModelUniform {
    turn: Mat,
    kind: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: V3,
    normal: V3,
    uv: [f32; 2],
    color: [u8; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Ink {
    Solid,
    Blend,
    Glow,
}

struct Draw {
    ink: Ink,
    texture: usize,
    range: std::ops::Range<u32>,
}

/// One set of models with its textures: the grounds, or the car.
struct Set {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    draws: Vec<Draw>,
    textures: Vec<wgpu::BindGroup>,
    model: wgpu::Buffer,
    model_group: wgpu::BindGroup,
}

/// What title_rush.wgsl is told.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RushUniform {
    car: [f32; 4],
    view: [f32; 4],
    much: [f32; 4],
}

/// The pass that extracts and blurs emissive bloom and smears what moves.
struct Rush {
    bloom_h: wgpu::RenderPipeline,
    bloom_v: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// Which way the view went at the last picture.
    last: Option<V3>,
}

impl Rush {
    fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("title_rush.wgsl"));
        let make_pipe = |label, entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        Self {
            bloom_h: make_pipe("hp2-title-bloom-h", "bloom_h"),
            bloom_v: make_pipe("hp2-title-bloom-v", "bloom_v"),
            pipeline: make_pipe("hp2-title-rush", "fs"),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("hp2-title-rush"),
                size: std::mem::size_of::<RushUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            last: None,
        }
    }

    fn told(&mut self, camera: &Camera, aspect: f32, flight: &Flight, dt: f32) -> RushUniform {
        let [right, up, forward] = camera.axes();
        let (wide, tall) = camera.reach(aspect);
        // Where a direction is on the screen
        let on = |v: V3| {
            let ahead = dot(v, forward).max(0.05);
            [dot(v, right) / wide / ahead, dot(v, up) / tall / ahead]
        };
        let way = unit(Flight::curve(flight.along).1);
        let go = mul(way, flight.speed * SHUTTER);
        // How far what lay in the middle of the last picture has moved since
        let turned = on(self.last.replace(forward).unwrap_or(forward))
            .map(|v| if dt > 1e-4 { (v * SHUTTER / dt).clamp(-0.12, 0.12) } else { 0.0 });
        let heading = on(way).map(|v| v.clamp(-0.9, 0.9));
        RushUniform {
            car: [dot(go, right) / wide, dot(go, up) / tall, dot(go, forward), dot(sub(flight.at(), camera.eye), forward)],
            view: [turned[0], turned[1], heading[0], heading[1]],
            much: [flight.jolt, flight.time, aspect, 0.0],
        }
    }
}

struct Target {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    drawn: wgpu::TextureView,
    bloom_a: wgpu::TextureView,
    bloom_b: wgpu::TextureView,
    bloom_h_group: wgpu::BindGroup,
    bloom_v_group: wgpu::BindGroup,
    out: wgpu::TextureView,
    rush: wgpu::BindGroup,
    /// The same, read as sRGB, which is what the menus take.
    shown: wgpu::TextureView,
    #[cfg(test)]
    picture: wgpu::Texture,
}

pub struct TitleScene {
    grounds: Set,
    car: Set,
    globals: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    _shadow_tex: wgpu::Texture,
    light_view_proj: Mat,
    sky: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    rush: Rush,
    target: Option<Target>,
    flight: Flight,
    struck: Option<usize>,
}

/// What a level keeps for the game and not for the eye, and what only its own code can place or move.
fn unseen(name: &str) -> bool {
    ["COLLISION", "ENVIRO", "STONEMARKER", "LENSFLARE", "EFX_LEAF", "EFX_SMOKE", "EFX_FLAME", "EFX_EMBER", "NIGHTSKY", "WWA_MOON", "LOWPOLYWESTSIDE"]
        .iter()
        .any(|n| name.contains(n))
}

/// The light in the castle's windows.
const CANDLES: [u8; 4] = [150, 96, 40, 255];

struct Builder {
    vertices: Vec<Vertex>,
    indices: BTreeMap<(Ink, usize), Vec<u32>>,
}

impl Builder {
    /// Texture 0 is plain white; the file's own follow.
    fn add(&mut self, geo: &Geo, model: &Model, place: impl Fn(V3) -> V3, turn: impl Fn(V3) -> V3) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(model.vertices.iter().map(|v| Vertex {
            pos: place(v.pos),
            normal: turn(v.normal),
            uv: v.uv,
            color: match v.color {
                _ if model.name.contains("_LIT") || model.name.contains("LITWINDOW") => CANDLES,
                [r, g, b, a] => [r, g, b, a.max(1)],
            },
        }));
        // The walls with windows in their picture again, marked for the shader, which lights the panes
        let windowed = |t: Option<usize>| t.is_some_and(|t| geo.textures[t].name.contains("GL_HEX_window"));
        let marked = self.vertices.len() as u32;
        if model.strips.iter().any(|s| windowed(s.texture.filter(|t| *t < geo.textures.len()))) {
            let (from, to) = (base as usize, marked as usize);
            self.vertices.extend_from_within(from..to);
            self.vertices[to..].iter_mut().for_each(|v| v.color[3] = 0);
            // The torches' orange is off these walls, and so off the stone that joins them
            let key = |v: &Vertex| v.pos.map(|x| (x * 100.0).round() as i32);
            let panes = model.strips.iter().filter(|s| windowed(s.texture.filter(|t| *t < geo.textures.len())));
            let edges: BTreeSet<_> =
                panes.flat_map(|s| s.triangles.iter().flatten()).map(|i| key(&self.vertices[from + *i as usize])).collect();
            for v in &mut self.vertices[from..to] {
                if edges.contains(&key(v)) {
                    let [r, g, b, a] = v.color;
                    let least = r.min(b);
                    v.color = [least, g.min(least), least, a];
                }
            }
        }
        for s in &model.strips {
            let texture = s.texture.filter(|t| *t < geo.textures.len());
            let alpha = texture.is_some_and(|t| geo.textures[t].has_alpha);
            let ink = match s.flags {
                f if f & 0x30000 != 0 => Ink::Glow,
                // The darkening the game lays over some corners; it needs a blend of its own and is not missed.
                f if f & 0x40000 != 0 => continue,
                f if f & 0xA00000 != 0 && alpha => Ink::Blend,
                _ => Ink::Solid,
            };
            let ink = if model.name.contains("GLASS") { Ink::Blend } else { ink };
            let list = self.indices.entry((ink, texture.map_or(0, |t| t + 1))).or_default();
            let first = if windowed(texture) { marked } else { base };
            list.extend(s.triangles.iter().flatten().map(|i| i + first));
        }
    }

    /// New normals from the faces, meeting smoothly where they bend little. The car's own turn round at the edges of its
    /// doors and wings, which shows as a seam in moonlight.
    fn smooth(&mut self) {
        let key = |v: V3| v.map(|x| (x * 500.0).round() as i32);
        let mut faces: BTreeMap<[i32; 3], Vec<V3>> = BTreeMap::new();
        let old = std::mem::take(&mut self.vertices);
        let face = |t: &[u32]| {
            let [a, b, c] = [0, 1, 2].map(|i| old[t[i] as usize].pos);
            cross(sub(b, a), sub(c, a))
        };
        for t in self.indices.values().flat_map(|l| l.chunks_exact(3)) {
            for i in t {
                faces.entry(key(old[*i as usize].pos)).or_default().push(face(t));
            }
        }
        for list in self.indices.values_mut() {
            for t in list.chunks_exact_mut(3) {
                let own = unit(face(t));
                for i in t {
                    let mut v = old[*i as usize];
                    let near = faces[&key(v.pos)].iter().filter(|f| dot(unit(**f), own) > 0.7);
                    v.normal = unit(near.fold(mul(own, 1e-6), |sum, f| add(sum, *f)));
                    *i = self.vertices.len() as u32;
                    self.vertices.push(v);
                }
            }
        }
    }

    fn build(self, gpu: &Gpu, geo: &Geo, kind: [f32; 4]) -> Set {
        let device = gpu.device;
        let (mut indices, mut draws) = (Vec::new(), Vec::new());
        for ((ink, texture), list) in self.indices {
            let from = indices.len() as u32;
            indices.extend(list);
            draws.push(Draw { ink, texture, range: from..indices.len() as u32 });
        }
        let buffer = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        let still = ModelUniform { turn: frame([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]), kind };
        let model = buffer(
            "hp2-title-model",
            bytemuck::bytes_of(&still),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let white = geo::Texture { name: String::new(), width: 1, height: 1, pixels: vec![255; 4], has_alpha: false };
        Set {
            vertices: buffer("hp2-title-vertices", bytemuck::cast_slice(&self.vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer("hp2-title-indices", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            draws,
            textures: std::iter::once(&white).chain(&geo.textures).map(|t| gpu.texture(t)).collect(),
            model_group: gpu.uniform_group(&model),
            model,
        }
    }
}

struct Gpu<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    globals_layout: wgpu::BindGroupLayout,
    uniform: wgpu::BindGroupLayout,
    textured: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    shadow_sampler: wgpu::Sampler,
}

impl<'a> Gpu<'a> {
    fn new(device: &'a wgpu::Device, queue: &'a wgpu::Queue) -> Self {
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("hp2-title"), entries })
        };
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let uniform = layout(&[entry(
            0,
            wgpu::ShaderStages::VERTEX_FRAGMENT,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        )]);
        let globals_layout = layout(&[
            entry(
                0,
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(
                1,
                wgpu::ShaderStages::FRAGMENT,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
        ]);
        let textured = layout(&[
            entry(
                0,
                wgpu::ShaderStages::FRAGMENT,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        Self { device, queue, globals_layout, uniform, textured, sampler, shadow_sampler }
    }

    fn globals_group(&self, buffer: &wgpu::Buffer, shadow_view: &wgpu::TextureView) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hp2-title-globals"),
            layout: &self.globals_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.shadow_sampler) },
            ],
        })
    }

    fn uniform_group(&self, buffer: &wgpu::Buffer) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hp2-title"),
            layout: &self.uniform,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        })
    }

    fn texture(&self, t: &geo::Texture) -> wgpu::BindGroup {
        let mips = t.width.max(t.height).ilog2() + 1;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-title-texture"),
            size: wgpu::Extent3d { width: t.width, height: t.height, depth_or_array_layers: 1 },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let (mut w, mut h, mut pixels) = (t.width, t.height, t.pixels.clone());
        for mip_level in 0..mips {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { mip_level, ..texture.as_image_copy() },
                &pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let at = |x: u32, y: u32, c: u32| pixels[((y.min(h - 1) * w + x.min(w - 1)) * 4 + c) as usize] as u32;
            let mut half = Vec::with_capacity((nw * nh * 4) as usize);
            for (y, x) in (0..nh).flat_map(|y| (0..nw).map(move |x| (y * 2, x * 2))) {
                half.extend((0..4).map(|c| ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c)) / 4) as u8));
            }
            (w, h, pixels) = (nw, nh, half);
        }
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hp2-title-texture"),
            layout: &self.textured,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    fn pipeline(&self, shader: &wgpu::ShaderModule, entry: &str, ink: Option<Ink>) -> wgpu::RenderPipeline {
        let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hp2-title"),
            bind_group_layouts: &[&self.globals_layout, &self.uniform, &self.textured],
            push_constant_ranges: &[],
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm8x4];
        let buffers = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        }];
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hp2-title"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(if ink.is_some() { "vs" } else { "sky_vs" }),
                compilation_options: Default::default(),
                buffers: if ink.is_some() { &buffers } else { &[] },
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR,
                    blend: match ink {
                        Some(Ink::Blend) => Some(wgpu::BlendState::ALPHA_BLENDING),
                        Some(Ink::Glow) => Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::OVER,
                        }),
                        _ => None,
                    },
                    // The alpha tells the car from the rest, and is not for what lies over it
                    write_mask: match ink {
                        Some(Ink::Blend | Ink::Glow) => wgpu::ColorWrites::COLOR,
                        _ => wgpu::ColorWrites::ALL,
                    },
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: matches!(ink, Some(Ink::Solid | Ink::Blend)),
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
            multiview: None,
            cache: None,
        })
    }
}

impl TitleScene {
    /// Reads the two files and hands them to the card; takes a moment, so not on the window's thread.
    pub fn load(device: &wgpu::Device, queue: &wgpu::Queue, game: &Path) -> Option<Self> {
        let read = |name: &str| std::fs::read(game.join(name)).ok().and_then(|d| geo::parse(&d));
        let (night, anglia) = (read("Hogwarts_Night.geo")?, read("FordAng.geo")?);
        if night.placements.is_empty() || anglia.models.is_empty() {
            return None;
        }
        let gpu = Gpu::new(device, queue);

        let mut grounds = Builder { vertices: vec![], indices: BTreeMap::new() };
        for p in &night.placements {
            let model = &night.models[p.model];
            if unseen(&model.name) {
                continue;
            }
            let [x, y, z, w] = p.turn;
            let turn = |v: V3| {
                let t = mul(cross([x, y, z], v), 2.0);
                add(add(v, mul(t, w)), cross([x, y, z], t))
            };
            let place = |v: V3| add(turn([v[0] * p.scale[0], v[1] * p.scale[1], v[2] * p.scale[2]]), p.pos);
            grounds.add(&night, model, place, turn);
        }
        let mut car = Builder { vertices: vec![], indices: BTreeMap::new() };
        for model in &anglia.models {
            car.add(&anglia, model, |v| v, |v| v);
        }
        car.smooth();

        let shader = device.create_shader_module(wgpu::include_wgsl!("title.wgsl"));
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-title-globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let grounds = grounds.build(&gpu, &night, [0.0, 1.0, 0.0, 0.0]);
        let car = car.build(&gpu, &anglia, [1.0, 0.4, 0.0, 0.0]);
        let light_view_proj = moon_shadow_matrix();
        let shadow_tex = bake_shadow_map(device, queue, &shader, &grounds, light_view_proj);
        let shadow_view = shadow_tex.create_view(&Default::default());
        Some(Self {
            grounds,
            car,
            globals_group: gpu.globals_group(&globals, &shadow_view),
            globals,
            _shadow_tex: shadow_tex,
            light_view_proj,
            sky: gpu.pipeline(&shader, "sky", None),
            solid: gpu.pipeline(&shader, "solid", Some(Ink::Solid)),
            blend: gpu.pipeline(&shader, "blend", Some(Ink::Blend)),
            glow: gpu.pipeline(&shader, "glow", Some(Ink::Glow)),
            rush: Rush::new(device),
            target: None,
            flight: Flight::default(),
            struck: None,
        })
    }

    /// The car as heard from the camera: how near (0 to 1), on which side (-1 to 1), its engine's pace, which follows its
    /// speed and rises as it comes and falls as it goes, and how nearly it runs the camera over (0 to 1).
    pub fn engine(&self) -> (f32, f32, f32, f32) {
        let (at, way) = (self.flight.at(), unit(Flight::curve(self.flight.along).1));
        let from = sub(at, EYE);
        let far = dot(from, from).sqrt().max(1.0);
        let [right, _, _] = axes(EYE, LOOK);
        let going = dot(way, mul(from, 1.0 / far)) * self.flight.speed;
        let pace = 1.05 + (self.flight.speed / 34.0).min(1.5) * 0.45;
        let rush = self.flight.rush();
        let near = 1.0 / (1.0 + (far / 17.0).powf(1.7));
        (near, dot(from, right) / far, pace / (1.0 + going * (2.0 + 8.0 * rush) / 343.0), rush)
    }

    /// The lightning that has struck since the last call.
    pub fn take_stroke(&mut self) -> Option<Stroke> {
        let (n, since) = stroke(self.flight.time);
        if since < 0.0 || self.struck == Some(n) {
            return None;
        }
        self.struck = Some(n);
        let k = (n % 97) as f32;
        Some(Stroke { n, seen: shader_hash(k, 1.3) >= 0.45, side: shader_hash(k, 3.7) * 1.9 - 1.15 })
    }

    /// The picture as last drawn.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.target.as_ref().map(|t| &t.shown)
    }

    /// Draws the picture `dt` seconds on. True when `view` is a new one, for the size changed.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: (u32, u32),
        dt: f32,
    ) -> bool {
        let size = (size.0.max(1), size.1.max(1));
        let resized = self.target.as_ref().is_none_or(|t| t.size != size);
        if resized {
            self.target = Some(Target::new(device, size, &self.rush));
        }
        let Some(target) = &self.target else { return false };
        self.flight.step(dt.clamp(0.0, 0.1));

        let aspect = size.0 as f32 / size.1 as f32;
        let camera = Camera::at(&self.flight, aspect);
        let told = self.rush.told(&camera, aspect, &self.flight, dt);
        queue.write_buffer(&self.rush.uniform, 0, bytemuck::bytes_of(&told));
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&camera.globals(aspect, &self.flight, self.light_view_proj)));
        let car = ModelUniform { turn: self.flight.pose(), kind: [1.0, 0.4, 0.0, 0.0] };
        queue.write_buffer(&self.car.model, 0, bytemuck::bytes_of(&car));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hp2-title"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.msaa,
                resolve_target: Some(&target.drawn),
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.globals_group, &[]);
        for (ink, pipeline) in [(Ink::Solid, &self.solid), (Ink::Blend, &self.blend), (Ink::Glow, &self.glow)] {
            // Draw the sky after opaque geometry so early-Z skips clouds/mist behind the castle and hills.
            if ink == Ink::Blend {
                pass.set_bind_group(1, &self.grounds.model_group, &[]);
                pass.set_bind_group(2, &self.grounds.textures[0], &[]);
                pass.set_pipeline(&self.sky);
                pass.draw(0..3, 0..1);
            }
            pass.set_pipeline(pipeline);
            for set in [&self.grounds, &self.car] {
                pass.set_bind_group(1, &set.model_group, &[]);
                pass.set_vertex_buffer(0, set.vertices.slice(..));
                pass.set_index_buffer(set.indices.slice(..), wgpu::IndexFormat::Uint32);
                for d in set.draws.iter().filter(|d| d.ink == ink) {
                    pass.set_bind_group(2, &set.textures[d.texture], &[]);
                    pass.draw_indexed(d.range.clone(), 0, 0..1);
                }
            }
        }
        drop(pass);

        // Quarter-res separable emissive bloom so windows, headlamps and lightning halo into the mist.
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hp2-title-bloom-h"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.bloom_a,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.rush.bloom_h);
        pass.set_bind_group(0, &target.bloom_h_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hp2-title-bloom-v"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.bloom_b,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.rush.bloom_v);
        pass.set_bind_group(0, &target.bloom_v_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hp2-title-rush"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.out,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.rush.pipeline);
        pass.set_bind_group(0, &target.rush, &[]);
        pass.draw(0..3, 0..1);
        resized
    }
}

impl Target {
    fn new(device: &wgpu::Device, size: (u32, u32), rush: &Rush) -> Self {
        let texture = |s: (u32, u32), format, sample_count, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hp2-title-target"),
                size: wgpu::Extent3d { width: s.0.max(1), height: s.1.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: if format == COLOR { &[wgpu::TextureFormat::Rgba8UnormSrgb] } else { &[] },
            })
        };
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let quarter = ((size.0 / 4).max(1), (size.1 / 4).max(1));
        let picture = texture(size, COLOR, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
        let drawn = view(&texture(size, COLOR, 1, wgpu::TextureUsages::TEXTURE_BINDING));
        let bloom_a = view(&texture(quarter, COLOR, 1, wgpu::TextureUsages::TEXTURE_BINDING));
        let bloom_b = view(&texture(quarter, COLOR, 1, wgpu::TextureUsages::TEXTURE_BINDING));
        let bloom_group = |pipe: &wgpu::RenderPipeline, src: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hp2-title-bloom"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&rush.sampler) },
                ],
            })
        };
        Self {
            size,
            msaa: view(&texture(size, COLOR, SAMPLES, wgpu::TextureUsages::empty())),
            depth: view(&texture(size, DEPTH, SAMPLES, wgpu::TextureUsages::empty())),
            out: view(&picture),
            bloom_h_group: bloom_group(&rush.bloom_h, &drawn),
            bloom_v_group: bloom_group(&rush.bloom_v, &bloom_a),
            rush: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hp2-title-rush"),
                layout: &rush.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: rush.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&drawn) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&rush.sampler) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&bloom_b) },
                ],
            }),
            drawn,
            bloom_a,
            bloom_b,
            shown: picture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
                usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
                ..Default::default()
            }),
            #[cfg(test)]
            picture,
        }
    }
}

struct Camera {
    eye: V3,
    look: V3,
    /// Tilted to the side by this much, and seeing this much more than it does at rest.
    roll: f32,
    wider: f32,
}

/// How long the title's shutter is open, in seconds.
const SHUTTER: f32 = 1.0 / 60.0;

/// Half the field of view's height, as a slope.
const VIEW: f32 = 0.42;
/// Over the lake, west of the castle: hills and pines to the left, the castle on its cliff to the right.
const EYE: V3 = [-262.0, 60.0, 112.0];
const LOOK: V3 = [0.0, 77.0, 72.0];

/// Right, up and forward of the view from `EYE`, for the car's way.
fn axes(eye: V3, look: V3) -> [V3; 3] {
    let forward = unit(sub(look, eye));
    let right = unit(cross([0.0, 1.0, 0.0], forward));
    [right, cross(forward, right), forward]
}

/// Direction toward the moon key light shared by sky glow, volumetric shafts and castle shadows.
fn moon_dir() -> V3 {
    unit([-0.38, 0.45, -0.81])
}

/// Orthographic projection covering Hogwarts Castle and its cliff from `moon_dir()`.
fn moon_shadow_matrix() -> Mat {
    let center: V3 = [30.0, 75.0, 15.0];
    let to_moon = moon_dir();
    let eye = add(center, mul(to_moon, 420.0));
    let forward = mul(to_moon, -1.0);
    let right = unit(cross([0.0, 1.0, 0.0], forward));
    let up = cross(forward, right);
    let (half, near, far) = (210.0f32, 50.0f32, 900.0f32);
    let depth = 1.0 / (far - near);
    [
        [right[0] / half, up[0] / half, forward[0] * depth, 0.0],
        [right[1] / half, up[1] / half, forward[1] * depth, 0.0],
        [right[2] / half, up[2] / half, forward[2] * depth, 0.0],
        [-dot(right, eye) / half, -dot(up, eye) / half, (-dot(forward, eye) - near) * depth, 1.0],
    ]
}

/// Renders the static castle shadow map once at load time (zero per-frame shadow-pass cost).
fn bake_shadow_map(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    shader: &wgpu::ShaderModule,
    grounds: &Set,
    light_view_proj: Mat,
) -> wgpu::Texture {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hp2-title-shadow"),
        size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let shadow_globals = Globals { view_proj: light_view_proj, ..Zeroable::zeroed() };
    let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("hp2-title-shadow-u"),
        contents: bytemuck::bytes_of(&shadow_globals),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("hp2-title-shadow-bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("hp2-title-shadow-bg"),
        layout: &bgl,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("hp2-title-shadow-layout"),
        bind_group_layouts: &[&bgl],
        push_constant_ranges: &[],
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x3];
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("hp2-title-shadow-pipe"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("shadow_vs"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            }],
        },
        fragment: None,
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: Default::default(),
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
        }),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("hp2-title-shadow-enc") });
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hp2-title-shadow-pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&pipe);
        pass.set_bind_group(0, &bg, &[]);
        pass.set_vertex_buffer(0, grounds.vertices.slice(..));
        pass.set_index_buffer(grounds.indices.slice(..), wgpu::IndexFormat::Uint32);
        for d in grounds.draws.iter().filter(|d| d.ink == Ink::Solid) {
            pass.draw_indexed(d.range.clone(), 0, 0..1);
        }
    }
    queue.submit(std::iter::once(enc.finish()));
    tex
}

impl Camera {
    fn at(flight: &Flight, aspect: f32) -> Self {
        let time = flight.time;
        #[cfg(test)]
        if let Some(c) = tests::camera() {
            return c;
        }
        let sway = |rate: f32, by: f32| (time * rate).sin() * by;
        // A narrow window has no room for the hills: turn to the castle.
        let narrow = (16.0 / 9.0 - aspect).clamp(0.0, 0.5) * -46.0;
        let eye = add(EYE, [0.0, sway(0.23, 0.35), sway(0.11, 1.2)]);
        let look = add(LOOK, [0.0, sway(0.17, 0.8), narrow + sway(0.07, 3.0)]);
        // The car going by shakes it, and it is drawn after the car
        let shake = |a: f32, b: f32| (sway(a, 0.6) + sway(b, 0.4)) * flight.jolt * flight.jolt;
        let [right, up, forward] = axes(eye, look);
        let turn = add(mul(right, flight.drawn + 0.016 * shake(61.0, 97.0)), mul(up, 0.022 * shake(73.0, 113.0)));
        Self {
            eye,
            look: add(eye, mul(add(forward, turn), 260.0)),
            roll: 0.02 * shake(47.0, 83.0) - flight.drawn * 0.35,
            wider: 1.0 + 0.12 * flight.jolt,
        }
    }

    fn axes(&self) -> [V3; 3] {
        let [right, up, forward] = axes(self.eye, self.look);
        let (s, c) = self.roll.sin_cos();
        [add(mul(right, c), mul(up, s)), sub(mul(up, c), mul(right, s)), forward]
    }

    /// Half the width and height of what is seen one metre ahead. A wide window sees more to the sides; a narrow one keeps
    /// the width of 4:3.
    fn reach(&self, aspect: f32) -> (f32, f32) {
        let tall = VIEW * self.wider * (4.0 / 3.0 / aspect).max(1.0);
        (tall * aspect, tall)
    }

    fn globals(&self, aspect: f32, flight: &Flight, light_view_proj: Mat) -> Globals {
        const NEAR: f32 = 0.5;
        const FAR: f32 = 3000.0;
        let [right, up, forward] = self.axes();
        let (wide, tall) = self.reach(aspect);
        let depth = FAR / (FAR - NEAR);
        let mut view_proj = [[0.0; 4]; 4];
        for i in 0..3 {
            view_proj[i] = [right[i] / wide, up[i] / tall, forward[i] * depth, forward[i]];
        }
        let shift = |axis: V3| -dot(axis, self.eye);
        view_proj[3] = [shift(right) / wide, shift(up) / tall, shift(forward) * depth - NEAR * depth, shift(forward)];
        let pad = |v: V3, w: f32| [v[0], v[1], v[2], w];
        Globals {
            view_proj,
            light_view_proj,
            right: pad(mul(right, wide), lightning(flight.time).0),
            up: pad(mul(up, tall), lightning(flight.time).1),
            forward: pad(forward, 0.0),
            eye: pad(self.eye, flight.time),
            moon: pad(moon_dir(), 0.0),
            car: pad(flight.at(), 1.0),
        }
    }
}

/// The stroke of this while, and how long ago it fell; less than nothing before it does.
fn stroke(time: f32) -> (usize, f32) {
    const EVERY: f32 = 6.0;
    let n = (time / EVERY) as usize;
    (n, time - n as f32 * EVERY - 0.5 - 4.0 * chance(n * 2 + 11))
}

/// `hash` of the shader, for what the picture and the sound must agree on.
fn shader_hash(x: f32, y: f32) -> f32 {
    let (x, y) = ((x * 0.1031).fract(), (y * 0.1030).fract());
    let d = x * (y + 33.33) + y * (x + 33.33);
    ((x + y + 2.0 * d) * (x + d)).fract()
}

/// Lightning that has just struck: which, whether its bolt is seen, and on which side, -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub n: usize,
    pub seen: bool,
    pub side: f32,
}

/// The storm: how bright its lightning is, 0 to 1, and which stroke it is. One flickers and dies away every six seconds
/// or so; two flickers at most, for the eyes' sake.
fn lightning(time: f32) -> (f32, f32) {
    let (n, since) = stroke(time);
    let pulse = |at: f32, high: f32, fade: f32| if since < at { 0.0 } else { high * (-(since - at) * fade).exp() };
    (pulse(0.0, 0.7, 9.0).max(pulse(0.36, 1.0, 4.0)), (n % 97) as f32)
}

/// The car's way: a curve through points that go on being made, lap after lap, no two laps the same.
struct Flight {
    time: f32,
    /// How far along: the whole part counts points.
    along: f32,
    speed: f32,
    bank: f32,
    /// What is left of its nearly hitting the camera, 0 to 1, and how far that has drawn the view to the side.
    jolt: f32,
    drawn: f32,
}

/// How fast the car may turn, in radians a second.
const SWING: f32 = 1.0;
/// How far to the side the picture reaches at one metre ahead, on a 21:9 screen.
const WIDEST: f32 = 1.0;

/// The laps: metres ahead of the eye, to its right and above it.
const LAPS: [&[V3]; 6] = [
    // Behind the great tower, and back between it and the others
    &[
        [172.0, -50.0, 18.0],
        [202.0, -22.0, 30.0],
        [206.0, 30.0, 42.0],
        [208.0, 82.0, 54.0],
        [226.0, 140.0, 64.0],
        [258.0, 200.0, 72.0],
        [310.0, 226.0, 78.0],
        [362.0, 208.0, 80.0],
        [380.0, 165.0, 78.0],
        [358.0, 126.0, 70.0],
        [305.0, 122.0, 66.0],
        [255.0, 117.0, 60.0],
        [212.0, 100.0, 38.0],
        [176.0, 64.0, 20.0],
        [150.0, -10.0, 12.0],
    ],
    // Round behind the whole castle
    &[
        [165.0, -62.0, 17.0],
        [202.0, -70.0, 24.0],
        [250.0, -66.0, 36.0],
        [305.0, -56.0, 44.0],
        [355.0, -26.0, 52.0],
        [388.0, 20.0, 58.0],
        [402.0, 75.0, 62.0],
        [398.0, 130.0, 62.0],
        [378.0, 185.0, 62.0],
        [345.0, 226.0, 56.0],
        [295.0, 236.0, 46.0],
        [245.0, 216.0, 32.0],
        [205.0, 165.0, 20.0],
        [172.0, 105.0, 10.0],
        [156.0, 48.0, 9.0],
        [150.0, -10.0, 12.0],
    ],
    // Back at the camera, close by it, and round behind it
    &[
        [125.0, -48.0, 9.0],
        [88.0, -40.0, 6.0],
        [50.0, -14.0, 3.0],
        [16.0, 3.4, 0.9],
        [-14.0, 4.0, 1.2],
        [-36.0, -10.0, 1.0],
        [-34.0, -34.0, 0.0],
        [-6.0, -46.0, -1.0],
        [32.0, -42.0, 0.0],
        [72.0, -30.0, 4.0],
        [112.0, -32.0, 10.0],
    ],
    // Through the court between the towers and out before the great one
    &[
        [165.0, -62.0, 17.0],
        [202.0, -70.0, 24.0],
        [245.0, -64.0, 36.0],
        [288.0, -46.0, 42.0],
        [313.0, -8.0, 44.0],
        [318.0, 38.0, 44.0],
        [318.0, 82.0, 48.0],
        [306.0, 114.0, 60.0],
        [270.0, 122.0, 62.0],
        [230.0, 118.0, 50.0],
        [196.0, 92.0, 30.0],
        [168.0, 50.0, 17.0],
        [150.0, -10.0, 12.0],
    ],
    // Up round the great tower and down over the roofs
    &[
        [172.0, -50.0, 18.0],
        [204.0, -20.0, 30.0],
        [208.0, 32.0, 44.0],
        [218.0, 84.0, 56.0],
        [255.0, 118.0, 66.0],
        [305.0, 120.0, 76.0],
        [352.0, 126.0, 88.0],
        [382.0, 168.0, 98.0],
        [362.0, 216.0, 104.0],
        [312.0, 232.0, 108.0],
        [264.0, 206.0, 106.0],
        [238.0, 158.0, 94.0],
        [214.0, 108.0, 70.0],
        [188.0, 62.0, 42.0],
        [160.0, 18.0, 20.0],
        [146.0, -24.0, 12.0],
    ],
    // Across before the camera
    &[
        [122.0, -54.0, 8.0],
        [84.0, -64.0, 8.0],
        [48.0, -54.0, 9.0],
        [20.0, -28.0, 6.5],
        [11.0, 4.0, -2.5],
        [24.0, 29.0, 0.0],
        [58.0, 36.0, 4.0],
        [94.0, 14.0, 8.0],
        [130.0, -26.0, 13.0],
    ],
];
/// Which lap follows which, over and over: one about the castle, one by the camera (2 or 5), two about the castle, one by
/// the camera. The four about the castle take turns.
const ORDER: [usize; 20] = [0, 2, 1, 3, 5, 4, 2, 0, 1, 5, 3, 2, 4, 0, 5, 1, 2, 3, 4, 5];
/// The way in, before the first lap, as the laps are given: from behind on the right, close by the camera as if one flew
/// beside it, down over the lake with the nose to the castle, then round to the left to where a lap begins.
const ENTRY: [V3; 9] = [
    [-26.0, 8.5, 1.6],
    [-14.0, 4.4, 0.8],
    [-4.0, 1.9, 0.1],
    [6.0, 1.5, -0.3],
    [18.0, 4.0, -1.4],
    [44.0, 9.0, -4.4],
    [82.0, 8.0, -2.0],
    [116.0, -14.0, 5.0],
    [145.0, -40.0, 12.0],
];

/// The same number for the same `n`, 0 to 1.
fn chance(n: usize) -> f32 {
    let x = (n as u32).wrapping_mul(0x9E37_79B9) ^ 0x5BD1_E995;
    let x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    ((x ^ (x >> 13)) & 0xFFFF) as f32 / 65535.0
}

impl Default for Flight {
    fn default() -> Self {
        Self { time: 0.0, along: 0.0, speed: 15.0, bank: 0.0, jolt: 0.0, drawn: 0.0 }
    }
}

impl Flight {
    /// The curve's points, without end: one lap after another, each a little off its plan.
    fn point(n: usize) -> V3 {
        let [right, _, forward] = axes(EYE, [LOOK[0], EYE[1], LOOK[2]]);
        let place = |ahead, side, high| add(add(EYE, add(mul(forward, ahead), mul(right, side))), [0.0, high, 0.0]);
        let Some(n) = n.checked_sub(ENTRY.len()) else {
            let [ahead, side, high] = ENTRY[n];
            return place(ahead, side, high);
        };
        let laps = || ORDER.iter().flat_map(|l| LAPS[*l]);
        let [ahead, side, high] = *laps().nth(n % laps().count()).unwrap();
        let off = |k: usize| (chance(n * 3 + k) - 0.5) * 2.0;
        // There is no room for more between the towers
        let loose = if ahead.abs() < 40.0 { 0.4 } else { 3.0 };
        place(ahead + off(0) * loose, side + off(1) * loose, high + off(2) * loose * 0.4)
    }

    /// How far ahead of the eye, and how far out of the picture: 0 in it, 1 well outside.
    fn seen(at: V3) -> (f32, f32) {
        let from = sub(at, EYE);
        let [right, _, forward] = axes(EYE, [LOOK[0], EYE[1], LOOK[2]]);
        let (ahead, side) = (dot(from, forward).max(0.0), dot(from, right).abs());
        (ahead, ((side - ahead * WIDEST - 2.0) / 10.0).clamp(0.0, 1.0))
    }

    /// The nearer the camera the faster it goes, and it hurries where it is small or out of the picture.
    fn speed(at: V3, along: f32) -> f32 {
        // It comes in beside the camera, then dives for the castle
        if along < 4.0 {
            return 15.0 + 2.5 * along;
        }
        let (ahead, out) = Self::seen(at);
        let from = sub(at, EYE);
        15.0 + 16.0 / (1.0 + dot(from, from) / 18.0f32.powi(2)) + (ahead * 0.08).min(15.0) + out * 25.0
    }

    /// Where the curve is at `along`, and which way it goes there. It passes near its points, not through them, and so
    /// never bends all of a sudden (a uniform cubic B-spline).
    fn curve(along: f32) -> (V3, V3) {
        let n = along as usize;
        let t = along - n as f32;
        let p = [0, 1, 2, 3].map(|i| Self::point(n + i));
        let (mut at, mut way) = ([0.0; 3], [0.0; 3]);
        for i in 0..3 {
            let [a, b, c, d] = p.map(|v| v[i]);
            let (k1, k2, k3) = ((c - a) / 2.0, (a + c) / 2.0 - b, (d - a) / 6.0 + (b - c) / 2.0);
            at[i] = (a + 4.0 * b + c) / 6.0 + t * (k1 + t * (k2 + t * k3));
            way[i] = k1 + t * (2.0 * k2 + t * 3.0 * k3);
        }
        (at, way)
    }

    fn step(&mut self, dt: f32) {
        self.time += dt;
        let (at, way) = Self::curve(self.along);
        let pace = dot(way, way).sqrt().max(1.0);
        // No faster than the turns within the next second allow, which nobody sees outside the picture
        let gentle = (0..6).map(|i| {
            let along = self.along + i as f32 * self.speed * 0.2 / pace;
            let ((at, a), (_, b)) = (Self::curve(along), Self::curve(along + 0.02));
            let turned = cross(unit(a), unit(b));
            let bend = dot(turned, turned).sqrt() / (0.02 * dot(a, a).sqrt().max(1.0));
            SWING * (1.0 + 2.0 * Self::seen(at).1) / bend.max(1e-3)
        });
        let wanted = gentle.fold(Self::speed(at, self.along), f32::min);
        self.speed += (wanted - self.speed) * (1.0 - (-dt * 2.2).exp());
        self.along += self.speed * dt / pace;
        // Leaning into the turn ahead
        let (now, next) = (unit(way), unit(Self::curve(self.along + 14.0 / pace).1));
        let turning = now[2] * next[0] - now[0] * next[2];
        self.bank += ((turning * 1.6).clamp(-0.7, 0.7) - self.bank) * (1.0 - (-dt * 2.0).exp());

        // The camera feels it once it is in the picture, not while it is still behind
        let (from, [right, _, forward]) = (sub(self.at(), EYE), axes(EYE, LOOK));
        let inside = (dot(from, forward) - dot(from, right).abs() * WIDEST + 2.0) / 3.0;
        let rush = self.rush() * inside.clamp(0.0, 1.0);
        self.jolt = (self.jolt * (-dt * 2.4).exp()).max(rush);
        let side = dot(from, right) / dot(from, from).sqrt().max(1.0);
        self.drawn += (side * rush * 0.13 - self.drawn) * (1.0 - (-dt * 7.0).exp());
    }

    /// How nearly it runs the camera over: 1 within a metre or two, a quarter at 12 metres, next to nothing beyond 30.
    fn rush(&self) -> f32 {
        let from = sub(self.at(), EYE);
        1.0 / (1.0 + (dot(from, from).sqrt() / 8.0).powf(2.6))
    }

    fn at(&self) -> V3 {
        let bob = (self.time * 1.3).sin() * 0.25 + (self.time * 2.1).sin() * 0.1;
        add(Self::curve(self.along).0, [0.0, bob, 0.0])
    }

    /// The model's nose points down its -z.
    fn pose(&self) -> Mat {
        let ahead = unit(Self::curve(self.along).1);
        let back = mul(ahead, -1.0);
        let level = unit(cross([0.0, 1.0, 0.0], back));
        let up = cross(back, level);
        let (s, c) = self.bank.sin_cos();
        let right = add(mul(level, c), mul(up, s));
        frame(right, cross(back, right), back, self.at())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(var: &str) -> Option<Vec<f32>> {
        std::env::var(var).ok().map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
    }

    #[test]
    fn the_lightning_comes_and_goes() {
        let bright: Vec<bool> = (0..6000).map(|i| lightning(i as f32 / 100.0).0 > 0.3).collect();
        let strokes = bright.windows(2).filter(|w| !w[0] && w[1]).count();
        assert!((16..=22).contains(&strokes), "{strokes} in a minute");
        // Two flickers to a stroke
        assert!(bright.iter().filter(|b| **b).count() < 600);
    }

    /// The castle's towers and roofs, roughly: metres ahead of the eye, to its right, and the height of their tops.
    const TOWERS: [(std::ops::Range<f32>, std::ops::Range<f32>, f32); 6] = [
        (236.0..288.0, 0.0..52.0, 52.0),
        (264.0..301.0, 58.0..95.0, 52.0),
        (334.0..374.0, 46.0..84.0, 54.0),
        (324.0..374.0, -14.0..12.0, 26.0),
        (240.0..325.0, 108.0..190.0, 46.0),
        (300.0..346.0, 154.0..192.0, 125.0),
    ];

    #[test]
    fn the_flight_goes_on_and_stays_clear_of_the_castle() {
        let mut f = Flight::default();
        let (mut near, mut far) = (f32::MAX, 0.0f32);
        let mut close = 0;
        let mut slowest = f32::MAX;
        let (mut gone, mut longest, mut gaps) = (0.0f32, 0.0f32, Vec::new());
        let [right, _, forward] = axes(EYE, LOOK);
        for _ in 0..60 * 600 {
            f.step(1.0 / 60.0);
            let at = f.at();
            assert!(at.iter().chain(f.pose().iter().flatten()).all(|v| v.is_finite()));
            let from = sub(at, EYE);
            near = near.min(dot(from, from).sqrt());
            far = far.max(dot(from, from).sqrt());
            let seen = dot(from, forward) > 1.0 && dot(from, right).abs() < dot(from, forward) * VIEW * 16.0 / 9.0;
            if seen && dot(from, from) < 30.0 * 30.0 {
                slowest = slowest.min(f.speed);
            }
            close += usize::from(seen && dot(from, from) < 45.0 * 45.0);
            if seen && gone > 0.0 {
                gaps.push((f.time - gone, gone, f.along));
            }
            gone = if seen { 0.0 } else { gone + 1.0 / 60.0 };
            longest = longest.max(gone);
            let [right, _, forward] = axes(EYE, [LOOK[0], EYE[1], LOOK[2]]);
            let (ahead, side, high) = (dot(from, forward), dot(from, right), from[1]);
            for (a, s, top) in TOWERS {
                assert!(!(a.contains(&ahead) && s.contains(&side) && high < top + 2.0), "{ahead} {side} {high}");
            }
        }
        println!("{gaps:.1?}");
        println!("slowest close by: {slowest:.1}, nearest {near:.1}");
        assert!(slowest > 14.0, "{slowest} m/s close by");
        println!("close {:.0} % of the time", close as f32 / 360.0);
        assert!(close > 60 * 600 / 60, "close by for {close} of 36000 pictures");
        assert!(longest < 9.0, "out of the picture for {longest} s");
        assert!(f.along > 40.0 && near > 1.4 && far > 300.0, "{} {near} {far}", f.along);
    }

    /// How fast the nose swings, in radians a second, and how suddenly that changes.
    #[test]
    fn the_car_turns_gently() {
        let mut f = Flight::default();
        let nose = |f: &Flight| mul(f.pose()[2][..3].try_into().unwrap(), -1.0);
        let (dt, mut last, mut rate) = (1.0 / 60.0, nose(&f), None::<V3>);
        let (mut swing, mut jerk) = (Vec::new(), Vec::new());
        for _ in 0..60 * 600 {
            f.step(dt);
            let now = nose(&f);
            let turn = mul(cross(last, now), 1.0 / dt);
            let seen = Flight::seen(f.at()).1 == 0.0;
            if seen {
                swing.push(dot(turn, turn).sqrt());
            }
            if let Some(before) = rate.replace(turn) {
                let change = mul(sub(turn, before), 1.0 / dt);
                if seen {
                    jerk.push(dot(change, change).sqrt());
                }
            }
            last = now;
        }
        for v in [&mut swing, &mut jerk] {
            v.sort_by(f32::total_cmp);
            println!("half {:.2}, 99 % {:.2}, most {:.2}", v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1]);
        }
        assert!(swing[swing.len() - 1] < 1.2 && jerk[jerk.len() - 1] < 4.0);
    }

    /// `HP2_TITLE_CAMERA=x,y,z,x,y,z`: another eye and point looked at, to find a view.
    pub fn camera() -> Option<Camera> {
        let n = numbers("HP2_TITLE_CAMERA").filter(|n| n.len() == 6)?;
        Some(Camera { eye: [n[0], n[1], n[2]], look: [n[3], n[4], n[5]], roll: 0.0, wider: 1.0 })
    }

    /// Draws the title to `HP2_TITLE_SHOTS`/`HP2_TITLE_NAME`_N.ppm, one for each second in `HP2_TITLE_AT`, at
    /// `HP2_TITLE_SIZE`.
    #[test]
    #[ignore = "needs a graphics card and the game's files"]
    fn draw_title() {
        let Ok(dir) = std::env::var("HP2_TITLE_SHOTS") else { return };
        let name = std::env::var("HP2_TITLE_NAME").unwrap_or("title".into());
        let size = numbers("HP2_TITLE_SIZE").map_or((1920, 1080), |n| (n[0] as u32, n[1] as u32));
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game");
        let mut scene = TitleScene::load(&device, &queue, &game).unwrap();
        let stride = (size.0 * 4).div_ceil(256) * 256;
        for (i, at) in numbers("HP2_TITLE_AT").unwrap_or(vec![0.0]).into_iter().enumerate() {
            while scene.flight.time + 0.03 < at {
                scene.flight.step(0.01);
            }
            let mut encoder = device.create_command_encoder(&Default::default());
            // Two, for what has moved in between
            scene.render(&device, &queue, &mut encoder, size, 0.0);
            queue.submit([std::mem::replace(&mut encoder, device.create_command_encoder(&Default::default())).finish()]);
            scene.render(&device, &queue, &mut encoder, size, 1.0 / 60.0);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (stride * size.1) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                scene.target.as_ref().unwrap().picture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
                },
                wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            );
            queue.submit([encoder.finish()]);
            buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::Maintain::Wait);
            let mut ppm = format!("P6\n{} {}\n255\n", size.0, size.1).into_bytes();
            for row in buffer.slice(..).get_mapped_range().chunks(stride as usize) {
                ppm.extend(row[..size.0 as usize * 4].chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
            }
            std::fs::write(Path::new(&dir).join(format!("{name}_{i:02}.ppm")), ppm).unwrap();
        }
    }
}
