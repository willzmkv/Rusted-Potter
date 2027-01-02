//! Screen-space ambient occlusion (SSAO, HBAO, HBAO+) pass for NV2A color+depth targets.
//! HBAO directional marching, 7-tap bilateral blur, and depth-aware upsample follow the LCS port (`hbao_core.cpp`, `hbao.hlsl`).

use bytemuck::{Pod, Zeroable};
use hp2_config::AoMode;

const UNIFORM_STRIDE: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AoUniforms {
    target_size: [f32; 4],
    flags: [f32; 4],
    params0: [f32; 4],
    params1: [f32; 4],
    blur_rot: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct AoSettings {
    pub mode: AoMode,
    pub strength: f32,
    pub aspect: f32,
    pub tan_half_fov: f32,
}

impl Default for AoSettings {
    fn default() -> Self {
        Self { mode: AoMode::Off, strength: 1.0, aspect: 4.0 / 3.0, tan_half_fov: 0.5205 }
    }
}

pub fn sanitize_proj(aspect: f32, tan_half_fov: f32, view_w: u32, view_h: u32) -> (f32, f32) {
    let a = if aspect.is_finite() && (0.5..=4.5).contains(&aspect) {
        aspect
    } else {
        (view_w as f32 / view_h.max(1) as f32).clamp(0.5, 4.5)
    };
    let thf = if tan_half_fov.is_finite() && (0.1..=2.0).contains(&tan_half_fov) {
        tan_half_fov
    } else {
        0.5205
    };
    (a, thf)
}

#[derive(Clone, Copy, Debug)]
struct AoPreset {
    mode_id: f32,
    downscale: u32,
    dirs: f32,
    steps: f32,
    radius: f32,
    near_radius: f32,
    bias: f32,
    strength_mul: f32,
    power: f32,
    fade_start: f32,
    fade_end: f32,
}

fn preset_for(mode: AoMode) -> Option<AoPreset> {
    match mode {
        AoMode::Off => None,
        AoMode::Ssao => Some(AoPreset {
            mode_id: 1.0,
            downscale: 2,
            dirs: 12.0,
            steps: 1.0,
            radius: 0.65,
            near_radius: 0.0,
            bias: 0.14,
            strength_mul: 1.35,
            power: 1.25,
            fade_start: 28.0,
            fade_end: 85.0,
        }),
        AoMode::Hbao => Some(AoPreset {
            mode_id: 2.0,
            downscale: 2,
            dirs: 6.0,
            steps: 4.0,
            radius: 0.80,
            near_radius: 0.0,
            bias: 0.28,
            strength_mul: 1.05,
            power: 1.25,
            fade_start: 30.0,
            fade_end: 90.0,
        }),
        AoMode::HbaoPlus => Some(AoPreset {
            mode_id: 3.0,
            downscale: 2,
            dirs: 8.0,
            steps: 4.0,
            radius: 1.15,
            near_radius: 0.38,
            bias: 0.26,
            strength_mul: 1.15,
            power: 1.35,
            fade_start: 34.0,
            fade_end: 105.0,
        }),
    }
}

pub fn target_size(view_w: u32, view_h: u32, downscale: u32) -> (u32, u32) {
    let d = downscale.max(1);
    (((view_w + d - 1) / d).max(32), ((view_h + d - 1) / d).max(32))
}

pub struct AoPipelines {
    bgl: wgpu::BindGroupLayout,
    ao_pipe: wgpu::RenderPipeline,
    blur_pipe: wgpu::RenderPipeline,
    apply_pipe: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    dummy_ao: wgpu::TextureView,
}

impl AoPipelines {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hp2-ao-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ao.wgsl").into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hp2-ao-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<AoUniforms>() as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hp2-ao-layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });
        let make_pipe = |label: &'static str, entry: &'static str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_ao"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let mul_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Dst,
                dst_factor: wgpu::BlendFactor::Zero,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let ao_pipe = make_pipe("hp2-ao-gen", "fs_ao", wgpu::TextureFormat::Rg16Float, None);
        let blur_pipe = make_pipe("hp2-ao-blur", "fs_ao_blur", wgpu::TextureFormat::Rg16Float, None);
        let apply_pipe = make_pipe("hp2-ao-apply", "fs_ao_apply", wgpu::TextureFormat::Rgba8Unorm, Some(mul_blend));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hp2-ao-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-ao-dummy"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let dummy_ao = dummy.create_view(&wgpu::TextureViewDescriptor::default());
        Self { bgl, ao_pipe, blur_pipe, apply_pipe, sampler, dummy_ao }
    }
}

pub struct AoTargets {
    size: (u32, u32),
    ao_a: Option<(wgpu::Texture, wgpu::TextureView)>,
    ao_b: Option<(wgpu::Texture, wgpu::TextureView)>,
    ubuf: Option<wgpu::Buffer>,
}

impl Default for AoTargets {
    fn default() -> Self {
        Self { size: (0, 0), ao_a: None, ao_b: None, ubuf: None }
    }
}

impl AoTargets {
    pub fn clear(&mut self) {
        self.size = (0, 0);
        self.ao_a = None;
        self.ao_b = None;
    }

    fn ensure(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self.ubuf.is_none() {
            self.ubuf = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("hp2-ao-ubuf"),
                size: UNIFORM_STRIDE * 4,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if self.size == (w, h) && self.ao_a.is_some() && self.ao_b.is_some() {
            return;
        }
        let make = |label: &'static str| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };
        self.ao_a = Some(make("hp2-ao-a"));
        self.ao_b = Some(make("hp2-ao-b"));
        self.size = (w, h);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipes: &AoPipelines,
        enc: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        view_w: u32,
        view_h: u32,
        rev_z: bool,
        cfg: AoSettings,
    ) {
        let Some(p) = preset_for(cfg.mode) else { return };
        let strength = cfg.strength.clamp(0.0, 1.5);
        if strength <= 0.001 || view_w < 32 || view_h < 32 {
            return;
        }
        let (ao_w, ao_h) = target_size(view_w, view_h, p.downscale);
        self.ensure(device, ao_w, ao_h);

        let (aspect, thf) = sanitize_proj(cfg.aspect, cfg.tan_half_fov, view_w, view_h);
        // Static IGN avoids frame-to-frame shimmer since HP2 has no temporal accumulation pass.
        let rot = 0.0;

        let base = AoUniforms {
            target_size: [ao_w as f32, ao_h as f32, view_w as f32, view_h as f32],
            flags: [if rev_z { 1.0 } else { 0.0 }, p.mode_id, thf, aspect],
            params0: [p.radius, p.bias, p.strength_mul * strength, p.power],
            params1: [p.dirs, p.steps, p.fade_start, p.fade_end],
            blur_rot: [0.0, 0.0, rot, p.near_radius],
        };
        let mut blur_h = base;
        blur_h.blur_rot = [1.0 / ao_w as f32, 0.0, rot, p.near_radius];
        let mut blur_v = base;
        blur_v.blur_rot = [0.0, 1.0 / ao_h as f32, rot, p.near_radius];

        let ubuf = self.ubuf.as_ref().unwrap();
        let mut slab = [0u8; (UNIFORM_STRIDE * 4) as usize];
        let sz = std::mem::size_of::<AoUniforms>();
        slab[0..sz].copy_from_slice(bytemuck::bytes_of(&base));
        slab[UNIFORM_STRIDE as usize..UNIFORM_STRIDE as usize + sz].copy_from_slice(bytemuck::bytes_of(&blur_h));
        slab[(UNIFORM_STRIDE * 2) as usize..(UNIFORM_STRIDE * 2) as usize + sz].copy_from_slice(bytemuck::bytes_of(&blur_v));
        slab[(UNIFORM_STRIDE * 3) as usize..(UNIFORM_STRIDE * 3) as usize + sz].copy_from_slice(bytemuck::bytes_of(&base));
        queue.write_buffer(ubuf, 0, &slab);

        let ao_a_view = &self.ao_a.as_ref().unwrap().1;
        let ao_b_view = &self.ao_b.as_ref().unwrap().1;
        let make_bg = |label: &'static str, src: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &pipes.bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: ubuf,
                            offset: 0,
                            size: wgpu::BufferSize::new(sz as u64),
                        }),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&pipes.sampler) },
                ],
            })
        };
        let bg_gen = make_bg("hp2-ao-bg-gen", &pipes.dummy_ao);
        let bg_a = make_bg("hp2-ao-bg-a", ao_a_view);
        let bg_b = make_bg("hp2-ao-bg-b", ao_b_view);

        let run = |enc: &mut wgpu::CommandEncoder, label: &'static str, pipe: &wgpu::RenderPipeline, dst: &wgpu::TextureView, bg: &wgpu::BindGroup, off: u32, vp: (u32, u32)| {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            pass.set_viewport(0.0, 0.0, vp.0 as f32, vp.1 as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, vp.0, vp.1);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, bg, &[off]);
            pass.draw(0..3, 0..1);
        };
        let s = UNIFORM_STRIDE as u32;
        run(enc, "hp2-ao-gen", &pipes.ao_pipe, ao_a_view, &bg_gen, 0, (ao_w, ao_h));
        run(enc, "hp2-ao-blur-h", &pipes.blur_pipe, ao_b_view, &bg_a, s, (ao_w, ao_h));
        run(enc, "hp2-ao-blur-v", &pipes.blur_pipe, ao_a_view, &bg_b, s * 2, (ao_w, ao_h));
        run(enc, "hp2-ao-apply", &pipes.apply_pipe, color_view, &bg_a, s * 3, (view_w, view_h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ao_target_size_and_presets_stay_bounded() {
        assert_eq!(target_size(1920, 1080, 2), (960, 540));
        assert_eq!(target_size(2560, 1080, 1), (2560, 1080));
        assert_eq!(target_size(10, 10, 2), (32, 32));
        assert!(preset_for(AoMode::Off).is_none());
        assert!(preset_for(AoMode::Ssao).is_some());
        assert!(preset_for(AoMode::Hbao).is_some());
        assert!(preset_for(AoMode::HbaoPlus).is_some());
        assert_eq!(sanitize_proj(2.37, 0.52, 2880, 2160), (2.37, 0.52));
        assert_eq!(sanitize_proj(f32::NAN, -1.0, 1920, 1080), (1920.0 / 1080.0, 0.5205));
    }
}
