pub mod ao;
pub mod geo;
pub mod jumper;
pub mod nv2a;
pub mod portrait;
pub mod restore;
pub mod title;
pub mod tween;

use bytemuck::{Pod, Zeroable};
use hp2_config::{AaMode, AspectMode, ColorBlindMode, Settings, UpscalerMode};
use hp2_ffi::GpuClearParams;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PresentUniforms {
    brightness: f32,
    contrast: f32,
    saturation: f32,
    warmth: f32,
    vignette: f32,
    colorblind_mode: u32,
    colorblind_strength: f32,
    sharpen: f32,
    texel_w: f32,
    texel_h: f32,
    aa_mode: u32,
    upscaler: u32,
    bloom: f32,
    vibrance: f32,
    grain: f32,
    /// Changes with every picture, for the grain.
    tick: f32,
    /// How much of the picture is shown, across and down, about its middle.
    part: [f32; 2],
    _pad: [f32; 2],
}

impl PresentUniforms {
    fn from_settings(s: &Settings) -> Self {
        Self::from_settings_sized(s, 640, 480)
    }

    fn from_settings_sized(s: &Settings, src_w: u32, src_h: u32) -> Self {
        let cb_mode = match s.colorblind {
            ColorBlindMode::Off => 0,
            ColorBlindMode::Protanopia => 1,
            ColorBlindMode::Deuteranopia => 2,
            ColorBlindMode::Tritanopia => 3,
        };
        let aa_mode = match s.aa_mode {
            AaMode::Off => if s.smaa { 2 } else { 0 },
            AaMode::Fxaa => 1,
            AaMode::Smaa => 2,
        };
        let upscaler = match s.upscaler {
            UpscalerMode::Off => 0,
            UpscalerMode::Fsr1 => 1,
        };
        Self {
            brightness: s.brightness as f32 / 100.0,
            contrast: s.contrast as f32 / 100.0,
            saturation: s.saturation as f32 / 100.0,
            warmth: s.warmth as f32 / 100.0,
            vignette: s.vignette as f32 / 100.0,
            colorblind_mode: cb_mode,
            colorblind_strength: s.colorblind_strength as f32 / 100.0,
            sharpen: s.sharpen as f32 / 100.0,
            texel_w: 1.0 / src_w.max(1) as f32,
            texel_h: 1.0 / src_h.max(1) as f32,
            aa_mode,
            upscaler,
            bloom: if s.bloom { s.bloom_strength as f32 / 100.0 } else { 0.0 },
            vibrance: s.vibrance as f32 / 100.0,
            grain: s.grain as f32 / 100.0,
            tick: 0.0,
            part: [1.0; 2],
            _pad: [0.0; 2],
        }
    }
}

/// Core Vulkan/wgpu backend mirroring `port/src/renderer/gpu/backend.h`.
pub struct WgpuRenderer {
    tick: u32,
    pub instance: wgpu::Instance,
    pub surface: wgpu::Surface<'static>,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub config: wgpu::SurfaceConfiguration,
    has_mailbox: bool,
    /// The picture is the opening film, whose own black bars are to stay out of sight.
    film: bool,
    covered: bool,
    fb_texture: wgpu::Texture,
    fb_width: u32,
    fb_height: u32,
    sampler: wgpu::Sampler,
    bgl: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    nv2a_bind_group: Option<wgpu::BindGroup>,
    nv2a_size: (u32, u32),
    present_pipeline: wgpu::RenderPipeline,
    clear_color: wgpu::Color,
    gamma_lut: [u8; 768],
}

impl WgpuRenderer {
    pub fn new(window: Arc<Window>, settings: &Settings) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("create_surface failed: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| "no suitable GPU adapter found".to_string())?;

        log::info!(
            "[GPU] adapter: {:?} ({:?})",
            adapter.get_info().name,
            adapter.get_info().backend
        );

        let mut req_features = wgpu::Features::empty();
        let avail = adapter.features();
        if avail.contains(wgpu::Features::DEPTH32FLOAT_STENCIL8) {
            req_features |= wgpu::Features::DEPTH32FLOAT_STENCIL8;
        }
        if avail.contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES) {
            req_features |= wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("hp2-wgpu-device"),
                required_features: req_features,
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
            },
            None,
        ))
        .map_err(|e| format!("request_device failed: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| *f == wgpu::TextureFormat::Bgra8Unorm || *f == wgpu::TextureFormat::Rgba8Unorm)
            .unwrap_or(caps.formats[0]);
        let alpha_mode = caps
            .alpha_modes
            .iter()
            .copied()
            .find(|m| *m == wgpu::CompositeAlphaMode::Opaque)
            .unwrap_or(caps.alpha_modes[0]);
        let has_mailbox = caps.present_modes.contains(&wgpu::PresentMode::Mailbox);
        let (present_mode, desired_maximum_frame_latency) = present(settings.vsync, has_mailbox);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency,
        };
        surface.configure(&device, &config);

        let fb_width = 640;
        let fb_height = 480;
        let fb_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-guest-fb"),
            size: wgpu::Extent3d {
                width: fb_width,
                height: fb_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let fb_view = fb_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hp2-fb-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniforms = PresentUniforms::from_settings(settings);
        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hp2-present-uniforms"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hp2-present-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hp2-present-bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&fb_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform_buf.as_entire_binding(),
                },
            ],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hp2-present-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hp2-present-layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });
        let present_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hp2-present-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_present"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let mut gamma_lut = [0u8; 768];
        for c in 0..3 {
            for i in 0..256 {
                gamma_lut[c * 256 + i] = i as u8;
            }
        }

        Ok(Self {
            has_mailbox,
            film: false,
            covered: false,
            tick: 0,
            instance,
            surface,
            device: Arc::new(device),
            queue: Arc::new(queue),
            config,
            fb_texture,
            fb_width,
            fb_height,
            sampler,
            bgl,
            uniform_buf,
            bind_group,
            nv2a_bind_group: None,
            nv2a_size: (640, 480),
            present_pipeline,
            clear_color: wgpu::Color {
                r: 0.04,
                g: 0.05,
                b: 0.08,
                a: 1.0,
            },
            gamma_lut,
        })
    }

    /// Attach a hardware NV2A backend output view so `render_frame` can present it directly.
    pub fn set_nv2a_output(&mut self, view: &wgpu::TextureView) {
        self.set_nv2a_output_sized(view, 640, 480);
    }

    pub fn set_nv2a_output_sized(&mut self, view: &wgpu::TextureView, w: u32, h: u32) {
        self.nv2a_size = (w.max(1), h.max(1));
        self.nv2a_bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hp2-nv2a-present-bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniform_buf.as_entire_binding(),
                },
            ],
        }));
    }

    /// Whether showing a picture waits for the screen, so that the window loop needs no clock of its own.
    pub fn waits_for_screen(&self) -> bool {
        self.config.present_mode == wgpu::PresentMode::AutoVsync
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        let (mode, latency) = present(vsync, self.has_mailbox);
        if self.config.present_mode != mode {
            self.config.present_mode = mode;
            self.config.desired_maximum_frame_latency = latency;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn render_frame<F>(
        &mut self,
        settings: &Settings,
        overlay: F,
    ) -> Result<(), wgpu::SurfaceError>
    where
        F: FnOnce(
            &wgpu::Device,
            &wgpu::Queue,
            &mut wgpu::CommandEncoder,
            &wgpu::TextureView,
            wgpu::TextureFormat,
            u32,
            u32,
        ),
    {
        self.render_frame_src(settings, false, overlay)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.config.width == width && self.config.height == height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn reconfigure_surface(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn surface_size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn clear(&mut self, params: GpuClearParams) {
        let a = ((params.color >> 24) & 0xFF) as f64 / 255.0;
        let r = ((params.color >> 16) & 0xFF) as f64 / 255.0;
        let g = ((params.color >> 8) & 0xFF) as f64 / 255.0;
        let b = (params.color & 0xFF) as f64 / 255.0;
        self.clear_color = wgpu::Color { r, g, b, a };
    }

    pub fn set_gamma(&mut self, lut: &[u8; 768]) {
        self.gamma_lut.copy_from_slice(lut);
    }

    pub fn set_film(&mut self, film: bool) {
        self.film = film;
    }

    /// Skip presenting the game framebuffer while an opaque overlay (the title menu) covers the whole screen.
    pub fn set_covered(&mut self, covered: bool) {
        self.covered = covered;
    }

    /// Upload an RGBA8 guest framebuffer snapshot (640x480 by default).
    pub fn upload_framebuffer(&self, rgba: &[u8], width: u32, height: u32) {
        if width != self.fb_width || height != self.fb_height {
            return;
        }
        if rgba.len() < (width * height * 4) as usize {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.fb_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[..(width * height * 4) as usize],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn render_frame_src<F>(
        &mut self,
        settings: &Settings,
        use_nv2a: bool,
        overlay: F,
    ) -> Result<(), wgpu::SurfaceError>
    where
        F: FnOnce(
            &wgpu::Device,
            &wgpu::Queue,
            &mut wgpu::CommandEncoder,
            &wgpu::TextureView,
            wgpu::TextureFormat,
            u32,
            u32,
        ),
    {
        let (src_w, src_h) = if use_nv2a { self.nv2a_size } else { (self.fb_width, self.fb_height) };
        self.tick = (self.tick + 1) % 1024;
        let mut uniforms = PresentUniforms::from_settings_sized(settings, src_w, src_h);
        uniforms.tick = self.tick as f32;
        let film = self.film && !use_nv2a && settings.aspect != AspectMode::Standard;
        if film {
            let (_, _, w, h) = present_viewport(self.config.width, self.config.height, settings.aspect, true);
            uniforms.part = film_part(w as f32 / h.max(1) as f32);
        }
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hp2-frame-encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hp2-present-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            if !self.covered {
                let (vx, vy, vw, vh) = present_viewport(self.config.width, self.config.height, settings.aspect, use_nv2a || film);
                if vw > 0 && vh > 0 {
                    pass.set_viewport(vx as f32, vy as f32, vw as f32, vh as f32, 0.0, 1.0);
                }
                let bg = if use_nv2a {
                    self.nv2a_bind_group.as_ref().unwrap_or(&self.bind_group)
                } else {
                    &self.bind_group
                };
                pass.set_pipeline(&self.present_pipeline);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        overlay(
            &self.device,
            &self.queue,
            &mut encoder,
            &view,
            self.config.format,
            self.config.width,
            self.config.height,
        );

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }
}

/// How pictures reach the screen, and how many may be on their way. While `get_current_texture` waits for a free one it
/// holds a lock that every `submit` needs (wgpu 24): the game itself then waited for the screen, once per submission.
/// Mailbox shows whole pictures like vertical sync, and with images to spare neither it nor no sync has to wait.
fn present(vsync: bool, has_mailbox: bool) -> (wgpu::PresentMode, u32) {
    match (vsync, has_mailbox) {
        (true, true) => (wgpu::PresentMode::Mailbox, 4),
        (true, false) => (wgpu::PresentMode::AutoVsync, 2),
        (false, _) => (wgpu::PresentMode::AutoNoVsync, 4),
    }
}

/// Convert an Xbox XRGB8888/ARGB8888 little-endian guest framebuffer into packed RGBA8888.
/// Returns the number of non-black pixels converted (useful for bring-up and automated tests).
pub fn convert_xrgb_to_rgba(
    src: &[u8],
    pitch: usize,
    width: usize,
    height: usize,
    dst: &mut [u8],
) -> usize {
    let mut non_black = 0usize;
    if dst.len() < width * height * 4 {
        return 0;
    }
    for y in 0..height {
        let row_start = y * pitch;
        if row_start + width * 4 > src.len() {
            break;
        }
        let row = &src[row_start..row_start + width * 4];
        let out_row = &mut dst[y * width * 4..(y + 1) * width * 4];
        for x in 0..width {
            let b = row[x * 4];
            let g = row[x * 4 + 1];
            let r = row[x * 4 + 2];
            out_row[x * 4] = r;
            out_row[x * 4 + 1] = g;
            out_row[x * 4 + 2] = b;
            out_row[x * 4 + 3] = 255;
            if (r | g | b) != 0 {
                non_black += 1;
            }
        }
    }
    non_black
}

/// Compute presentation viewport, pillarboxing native 4:3 XMV movies / fallback frames
/// unless the user explicitly selected `Stretch`.
pub fn present_viewport(win_w: u32, win_h: u32, aspect: AspectMode, use_nv2a: bool) -> (u32, u32, u32, u32) {
    if !use_nv2a && aspect != AspectMode::Stretch {
        return compute_viewport(win_w, win_h, 4.0 / 3.0);
    }
    match aspect {
        AspectMode::Standard => compute_viewport(win_w, win_h, 4.0 / 3.0),
        AspectMode::Wide => compute_viewport(win_w, win_h, 16.0 / 9.0),
        AspectMode::Ultrawide => compute_viewport(win_w, win_h, aspect.ratio(win_w, win_h)),
        AspectMode::SuperWide => compute_viewport(win_w, win_h, 32.0 / 9.0),
        AspectMode::Stretch => (0, 0, win_w, win_h),
    }
}

/// The part of the opening film's 640x480 that fills a view of the shape `aspect`: its picture is the 332 lines in the
/// middle, less what the view cannot hold at the sides or above and below.
fn film_part(aspect: f32) -> [f32; 2] {
    const LINES: f32 = 332.0;
    let film = 640.0 / LINES;
    [(aspect / film).min(1.0), LINES / 480.0 * (film / aspect).min(1.0)]
}

/// Compute aspect-preserving viewport `(x, y, w, h)` for a target ratio inside a window.
pub fn compute_viewport(win_w: u32, win_h: u32, target_aspect: f32) -> (u32, u32, u32, u32) {
    if win_w == 0 || win_h == 0 || target_aspect <= 0.0 {
        return (0, 0, win_w, win_h);
    }
    let win_aspect = win_w as f32 / win_h as f32;
    if win_aspect > target_aspect {
        let w = (win_h as f32 * target_aspect).round() as u32;
        ((win_w.saturating_sub(w)) / 2, 0, w, win_h)
    } else {
        let h = (win_w as f32 / target_aspect).round() as u32;
        (0, (win_h.saturating_sub(h)) / 2, win_w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_pillarboxes_4_3_in_16_9() {
        let (x, y, w, h) = compute_viewport(1920, 1080, 4.0 / 3.0);
        assert_eq!(y, 0);
        assert_eq!(h, 1080);
        assert_eq!(w, 1440);
        assert_eq!(x, 240);
        // Opening XMV movies (!use_nv2a) pillarbox to 4:3 even in Ultrawide mode.
        assert_eq!(present_viewport(2560, 1080, AspectMode::Ultrawide, false), (560, 0, 1440, 1080));
        assert_eq!(present_viewport(2560, 1080, AspectMode::Ultrawide, true), (0, 0, 2560, 1080));
        // The film fills the view, without its bars and without being stretched
        for aspect in [16.0 / 9.0, 64.0 / 27.0, 32.0 / 9.0] {
            let [across, down] = film_part(aspect);
            assert!(across <= 1.0 && down <= 332.0 / 480.0 && (across == 1.0 || down == 332.0 / 480.0));
            assert!((across * 640.0 / (down * 480.0) - aspect).abs() < 1e-3);
        }
    }

    #[test]
    fn uniforms_match_settings() {
        let s = Settings {
            colorblind: ColorBlindMode::Protanopia,
            saturation: 150,
            ..Default::default()
        };
        let u = PresentUniforms::from_settings(&s);
        assert_eq!(u.colorblind_mode, 1);
        assert!((u.saturation - 1.5).abs() < 0.001);
    }

    #[test]
    fn converts_xrgb_to_rgba_and_counts_pixels() {
        let src = [0x11u8, 0x22, 0x33, 0xFF, 0x00, 0x00, 0x00, 0xFF];
        let mut dst = [0u8; 8];
        let non_black = convert_xrgb_to_rgba(&src, 8, 2, 1, &mut dst);
        assert_eq!(non_black, 1);
        assert_eq!(dst, [0x33, 0x22, 0x11, 255, 0, 0, 0, 255]);
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter"]
    fn present_shader_outputs_non_black_pixels_on_gpu() {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .expect("vulkan adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(), None))
            .expect("device");
        let (w, h) = (64u32, 64u32);
        let fb = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test-fb"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let pixels = vec![255u8; (w * h * 4) as usize];
        // Bright warm orange-red pattern (R=240, G=120, B=40, A=255)
        let mut src = pixels;
        for px in src.chunks_exact_mut(4) {
            px[0] = 240; px[1] = 120; px[2] = 40; px[3] = 255;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &fb, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &src,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test-target"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let uniforms = PresentUniforms::from_settings(&Settings::default());
        let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("test-u"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let fb_view = fb.create_view(&wgpu::TextureViewDescriptor::default());
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            ],
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&fb_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: ubuf.as_entire_binding() },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&bgl], push_constant_ranges: &[] });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_fullscreen"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs_present"), targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: Some(wgpu::BlendState::REPLACE), write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let tview = target.create_view(&wgpu::TextureViewDescriptor::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &tview, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..3, 0..1);
        }
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (w * h * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        queue.submit(Some(enc.finish()));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::Maintain::Wait);
        let data = slice.get_mapped_range();
        let center = ((h / 2) * w + w / 2) as usize * 4;
        assert!((data[center] as i32 - 240).abs() <= 2, "R={}", data[center]);
        assert!((data[center + 1] as i32 - 120).abs() <= 2, "G={}", data[center + 1]);
        assert!((data[center + 2] as i32 - 40).abs() <= 2, "B={}", data[center + 2]);
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter and /tmp/hp2_flk3/f_0620.ppm"]
    fn verify_present_modes_on_gpu() {
        let Ok(ppm) = std::fs::read("/tmp/hp2_flk3/f_0620.ppm") else {
            panic!("missing /tmp/hp2_flk3/f_0620.ppm");
        };
        let (mut nl, mut pos, mut header_end, mut dims) = (0usize, 0usize, 0usize, (0u32, 0u32));
        while pos < ppm.len() {
            if ppm[pos] == b'\n' {
                nl += 1;
                if nl == 2 {
                    let s = std::str::from_utf8(&ppm[header_end..pos]).unwrap();
                    let mut it = s.split_whitespace();
                    dims = (it.next().unwrap().parse().unwrap(), it.next().unwrap().parse().unwrap());
                } else if nl == 3 {
                    pos += 1;
                    break;
                }
                header_end = pos + 1;
            }
            pos += 1;
        }
        let (sw, sh) = dims;
        let mut rgba = Vec::with_capacity((sw * sh * 4) as usize);
        for px in ppm[pos..].chunks_exact(3) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .expect("vulkan adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(), None))
            .expect("device");
        let fb = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("verify-fb"),
            size: wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &fb, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(sw * 4), rows_per_image: Some(sh) },
            wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
        );
        let fb_view = fb.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&bgl], push_constant_ranges: &[] });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_fullscreen"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs_present"), targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: Some(wgpu::BlendState::REPLACE), write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let cases = [
            ("off",   1280u32,  960u32, AaMode::Off,  UpscalerMode::Off,  AspectMode::Standard, 0u32),
            ("fxaa",  1280u32,  960u32, AaMode::Fxaa, UpscalerMode::Off,  AspectMode::Standard, 0u32),
            ("smaa",  1280u32,  960u32, AaMode::Smaa, UpscalerMode::Off,  AspectMode::Standard, 0u32),
            ("fsr1",  1920u32, 1440u32, AaMode::Off,  UpscalerMode::Fsr1, AspectMode::Standard, 65u32),
            ("uw21",  2560u32, 1080u32, AaMode::Off,  UpscalerMode::Off,  AspectMode::Ultrawide, 0u32),
            ("suw32", 3840u32, 1080u32, AaMode::Off,  UpscalerMode::Off,  AspectMode::SuperWide, 0u32),
        ];
        std::fs::create_dir_all("/tmp/hp2_tests").ok();
        for (name, ow, oh, aa, up, asp, sharp) in cases {
            let s = Settings { aa_mode: aa, upscaler: up, aspect: asp, sharpen: sharp, ..Default::default() };
            let u = PresentUniforms::from_settings_sized(&s, sw, sh);
            let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::bytes_of(&u),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&fb_view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: ubuf.as_entire_binding() },
                ],
            });
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: ow, height: oh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let tview = target.create_view(&wgpu::TextureViewDescriptor::default());
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &tview,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                });
                let (vx, vy, vw, vh) = compute_viewport(ow, oh, asp.ratio(ow, oh));
                pass.set_viewport(vx as f32, vy as f32, vw as f32, vh as f32, 0.0, 1.0);
                pass.set_pipeline(&pipe);
                pass.set_bind_group(0, &bg, &[]);
                pass.draw(0..3, 0..1);
            }
            let bpr = ((ow * 4 + 255) / 256) * 256;
            let rb = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (bpr * oh) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(oh) } },
                wgpu::Extent3d { width: ow, height: oh, depth_or_array_layers: 1 },
            );
            queue.submit(std::iter::once(enc.finish()));
            let sl = rb.slice(..);
            sl.map_async(wgpu::MapMode::Read, |_| {});
            device.poll(wgpu::Maintain::Wait);
            let data = sl.get_mapped_range();
            let mut out = Vec::with_capacity((ow * oh * 3 + 32) as usize);
            out.extend_from_slice(format!("P6\n{ow} {oh}\n255\n").as_bytes());
            for y in 0..oh {
                let row = &data[(y * bpr) as usize..(y * bpr + ow * 4) as usize];
                for px in row.chunks_exact(4) {
                    out.extend_from_slice(&px[..3]);
                }
            }
            drop(data);
            rb.unmap();
            std::fs::write(format!("/tmp/hp2_tests/{name}.ppm"), out).unwrap();
        }
    }
}
