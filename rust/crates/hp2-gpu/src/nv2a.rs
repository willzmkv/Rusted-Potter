//! Hardware-accelerated NV2A renderer backed by `wgpu` (Vulkan on Linux).
//! Mirrors `src/kernel/nv2a_gpu.h` and `src/kernel/nv2a_gpu_d3d11.c`.

use bytemuck::{Pod, Zeroable};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Nv2aTexture {
    pub offset: u32,
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub color: u32,
    pub addr_u: u32,
    pub addr_v: u32,
    pub palette: u32,
    pub levels: u32,
    pub filter: u32,
    pub cube: i32,
    pub valid: i32,
    /// How far a stage that bends its texture by the one before does: 00, 01, 11, 10, as the registers go
    pub bump: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Nv2aCombiner {
    pub color_icw: [u32; 8],
    pub alpha_icw: [u32; 8],
    pub color_ocw: [u32; 8],
    pub alpha_ocw: [u32; 8],
    pub factor0: [u32; 8],
    pub factor1: [u32; 8],
    pub final0: u32,
    pub final1: u32,
    pub final_c0: u32,
    pub final_c1: u32,
    pub control: u32,
    pub stage_program: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Nv2aGpuState {
    pub color_base: u32,
    pub pitch: u32,
    pub bpp: u32,
    pub clip_x: u32,
    pub clip_y: u32,
    pub clip_w: u32,
    pub clip_h: u32,
    pub zeta_base: u32,
    pub zmax: f32,
    pub color_mask: u32,
    pub blend_enable: u32,
    pub blend_sfactor: u32,
    pub blend_dfactor: u32,
    pub blend_equation: u32,
    pub blend_color: u32,
    pub depth_test: u32,
    pub depth_func: u32,
    pub depth_mask: u32,
    pub stencil_test: u32,
    pub stencil_write_mask: u32,
    pub stencil_func: u32,
    pub stencil_ref: u32,
    pub stencil_func_mask: u32,
    pub stencil_fail: u32,
    pub stencil_zfail: u32,
    pub stencil_zpass: u32,
    pub cull_enable: u32,
    pub cull_face: u32,
    pub front_face: u32,
    pub alpha_test: u32,
    pub alpha_func: u32,
    pub alpha_ref: u32,
    pub fog_color: u32,
    pub rc: Nv2aCombiner,
    pub rc_seen: i32,
    pub clip_plane_mode: u32,
    pub tex: [Nv2aTexture; 4],
    pub mesh: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Nv2aGpuVertex {
    pub pos: [f32; 4],
    pub d0: [f32; 4],
    pub d1: [f32; 4],
    pub tex: [[f32; 4]; 4],
    pub fog: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawCB {
    vp: [f32; 4],
    ctl: [u32; 4],
    cw: [[u32; 4]; 8],
    fac0: [[f32; 4]; 8],
    fac1: [[f32; 4]; 8],
    fin_c0: [f32; 4],
    fin_c1: [f32; 4],
    fogc: [f32; 4],
    misc: [u32; 4],
    tsz: [[f32; 4]; 4],
    opts: [f32; 4],
    look: [[f32; 4]; 4],
    bump: [[f32; 4]; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PipeKey {
    blend_enable: bool,
    sf: u32,
    df: u32,
    eq: u32,
    color_mask: u32,
    depth_test: bool,
    depth_func: u32,
    depth_mask: bool,
    stencil_test: bool,
    stencil_func: u32,
    stencil_write_mask: u8,
    stencil_func_mask: u8,
    stencil_fail: u32,
    stencil_zfail: u32,
    stencil_zpass: u32,
    cull_enable: bool,
    cull_face: u32,
    front_face: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct TexKey {
    offset: u32,
    width: u32,
    height: u32,
    color: u32,
    pitch: u32,
    palette: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct SampKey {
    addr_u: u32,
    addr_v: u32,
    filter: u32,
}

fn unpack_argb(c: u32) -> [f32; 4] {
    [
        ((c >> 16) & 0xFF) as f32 / 255.0,
        ((c >> 8) & 0xFF) as f32 / 255.0,
        (c & 0xFF) as f32 / 255.0,
        ((c >> 24) & 0xFF) as f32 / 255.0,
    ]
}

fn unpack_clear(c: u32, bpp: u32) -> [f32; 4] {
    if bpp == 2 {
        // 16-bit R5G6B5 surface clear (e.g. 0x00007BEF = neutral 50% gray lightmap).
        [
            ((c >> 11) & 0x1F) as f32 / 31.0,
            ((c >> 5) & 0x3F) as f32 / 63.0,
            (c & 0x1F) as f32 / 31.0,
            1.0,
        ]
    } else {
        unpack_argb(c)
    }
}

/// Exact mirror of `d3d8_format_is_swizzled` in `src/d3d/d3d8_swizzle.h`.
fn is_swizzled(fmt: u32) -> bool {
    !matches!(
        fmt,
        0x10..=0x18
            | 0x1B..=0x20
            | 0x2E..=0x31
            | 0x35..=0x37
            | 0x3D..=0x41
            | 0x5B..=0x63
            | 0x67..=0x7A
    )
}

fn dxt_block_bytes(fmt: u32) -> u32 {
    match fmt {
        0x0C => 8,
        0x0E | 0x0F => 16,
        _ => 0,
    }
}

fn is_normalised(fmt: u32) -> bool {
    is_swizzled(fmt) || dxt_block_bytes(fmt) != 0
}

fn format_has_no_alpha(fmt: u32) -> bool {
    matches!(
        fmt,
        0x03 | 0x05 | 0x07 | 0x11 | 0x1C | 0x1E // X1R5G5B5, R5G6B5, X8R8G8B8 (swz & lin)
    )
}

fn texel_bytes(fmt: u32) -> u32 {
    match fmt {
        0x00 | 0x01 | 0x0B | 0x13 | 0x19 | 0x1F => 1,
        0x02 | 0x03 | 0x04 | 0x05 | 0x10 | 0x11 | 0x1C | 0x1D | 0x24 | 0x25 => 2,
        _ => 4,
    }
}

fn gl_blend_factor(f: u32, alpha: bool) -> wgpu::BlendFactor {
    match f {
        0x0000 => wgpu::BlendFactor::Zero,
        0x0001 => wgpu::BlendFactor::One,
        0x0300 => if alpha { wgpu::BlendFactor::SrcAlpha } else { wgpu::BlendFactor::Src },
        0x0301 => if alpha { wgpu::BlendFactor::OneMinusSrcAlpha } else { wgpu::BlendFactor::OneMinusSrc },
        0x0302 => wgpu::BlendFactor::SrcAlpha,
        0x0303 => wgpu::BlendFactor::OneMinusSrcAlpha,
        0x0304 => wgpu::BlendFactor::DstAlpha,
        0x0305 => wgpu::BlendFactor::OneMinusDstAlpha,
        0x0306 => if alpha { wgpu::BlendFactor::DstAlpha } else { wgpu::BlendFactor::Dst },
        0x0307 => if alpha { wgpu::BlendFactor::OneMinusDstAlpha } else { wgpu::BlendFactor::OneMinusDst },
        0x0308 => wgpu::BlendFactor::SrcAlphaSaturated,
        0x8001 | 0x8003 => wgpu::BlendFactor::Constant,
        0x8002 | 0x8004 => wgpu::BlendFactor::OneMinusConstant,
        _ => wgpu::BlendFactor::One,
    }
}

fn gl_blend_op(eq: u32) -> wgpu::BlendOperation {
    match eq {
        0x800A => wgpu::BlendOperation::Subtract,
        0x800B => wgpu::BlendOperation::ReverseSubtract,
        0x8007 => wgpu::BlendOperation::Min,
        0x8008 => wgpu::BlendOperation::Max,
        _ => wgpu::BlendOperation::Add,
    }
}

fn gl_cmp(func: u32) -> wgpu::CompareFunction {
    match func {
        0x200 => wgpu::CompareFunction::Never,
        0x201 => wgpu::CompareFunction::Less,
        0x202 => wgpu::CompareFunction::Equal,
        0x203 => wgpu::CompareFunction::LessEqual,
        0x204 => wgpu::CompareFunction::Greater,
        0x205 => wgpu::CompareFunction::NotEqual,
        0x206 => wgpu::CompareFunction::GreaterEqual,
        _ => wgpu::CompareFunction::Always,
    }
}

fn gl_cmp_rev(func: u32) -> wgpu::CompareFunction {
    match func {
        0x200 => wgpu::CompareFunction::Never,
        0x201 => wgpu::CompareFunction::Greater,
        0x202 => wgpu::CompareFunction::Equal,
        0x203 => wgpu::CompareFunction::GreaterEqual,
        0x204 => wgpu::CompareFunction::Less,
        0x205 => wgpu::CompareFunction::NotEqual,
        0x206 => wgpu::CompareFunction::LessEqual,
        _ => wgpu::CompareFunction::Always,
    }
}

fn gl_stencil_op(op: u32) -> wgpu::StencilOperation {
    match op {
        0x0000 => wgpu::StencilOperation::Zero,
        0x1E01 => wgpu::StencilOperation::Replace,
        0x1E02 => wgpu::StencilOperation::IncrementClamp,
        0x1E03 => wgpu::StencilOperation::DecrementClamp,
        0x150A => wgpu::StencilOperation::Invert,
        0x8507 => wgpu::StencilOperation::IncrementWrap,
        0x8508 => wgpu::StencilOperation::DecrementWrap,
        _ => wgpu::StencilOperation::Keep,
    }
}

fn addr_mode(m: u32) -> wgpu::AddressMode {
    match m {
        1 => wgpu::AddressMode::Repeat,
        2 => wgpu::AddressMode::MirrorRepeat,
        _ => wgpu::AddressMode::ClampToEdge,
    }
}

fn hash_bytes(ptr: *const u8, len: usize, mut h: u64) -> u64 {
    // SAFETY: caller validates pointer and length inside guest RAM aperture.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let mut i = 0;
    while i + 8 <= bytes.len() {
        let w = u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        h = (h ^ w).wrapping_mul(0x100_0000_01B3);
        h ^= h >> 29;
        i += 8;
    }
    while i < bytes.len() {
        h = (h ^ bytes[i] as u64).wrapping_mul(0x100_0000_01B3);
        i += 1;
    }
    h
}

fn target_size(st: &Nv2aGpuState) -> (u32, u32) {
    let mut w = if st.bpp != 0 { st.pitch / st.bpp } else { 0 };
    let mut h = st.clip_y.saturating_add(st.clip_h);
    let cw = st.clip_x.saturating_add(st.clip_w);
    if w < cw { w = cw; }
    if w == 0 { w = 640; }
    if h == 0 { h = 480; }
    (w, h)
}

pub type TexelDecoder = fn(&Nv2aTexture, u32, u32, u32) -> Option<u32>;

/// Our own drawing in place of a texture of the game's, by the hash of its bytes: width, height and every level down
/// to one pixel, RGBA with straight alpha. The shape on the screen, its light and its moves stay the game's.
pub type Redraw = fn(u64) -> Option<(u32, u32, &'static [Vec<u8>])>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BgKey {
    views: [u64; 4],
    samps: [SampKey; 4],
}

#[derive(Clone)]
pub struct PublishedFrame {
    pub due: std::time::Instant,
    pub view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

pub type TweenQueue = Arc<std::sync::Mutex<std::collections::VecDeque<PublishedFrame>>>;

#[derive(Clone, Copy)]
enum BatchCmd {
    Clear {
        rt_base: u32,
        zbase: u32,
        clear_color: bool,
        col: [f32; 4],
        clear_z: bool,
        z: f32,
        clear_s: bool,
        s: u32,
    },
    Draw {
        rt_base: u32,
        zbase: u32,
        tw: u32,
        th: u32,
        sx: u32,
        sy: u32,
        sw: u32,
        sh: u32,
        pipe: PipeKey,
        bg: BgKey,
        u_off: u32,
        base_vert: i32,
        vert_count: u32,
        first_idx: u32,
        idx_count: u32,
        mesh: u64,
        bcol: [f32; 4],
        stencil_ref: u32,
    },
}

struct FrameChunk {
    cmds: Vec<BatchCmd>,
    ubuf_cpu: Vec<u8>,
    vb_cpu: Vec<u8>,
    ib_cpu: Vec<u8>,
}

struct SavedDraw {
    info: crate::tween::DrawInfo<u64>,
    pos: Vec<[f32; 4]>,
}

const RING_LEN: usize = 8;

/// A draw's pipeline and bindings as one number: they are long, and looked up several times per draw and frame.
fn state_id(state: &impl std::hash::Hash) -> u64 {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(state)
}

struct TweenState {
    rate: u32,
    epoch: std::time::Instant,
    clock: crate::tween::Clock,
    last_flip: Option<std::time::Instant>,
    cur_chunks: Vec<FrameChunk>,
    /// Some of this frame's draws were forgotten: a picture made of the rest would lack them.
    torn: bool,
    prev_frame: Vec<SavedDraw>,
    priv_color: Option<(u32, u32, CachedRt)>,
    priv_depth: Option<(u32, u32, wgpu::Texture, wgpu::TextureView)>,
    ring: Vec<(wgpu::Texture, wgpu::TextureView)>,
    ring_next: usize,
}

impl TweenState {
    fn new(rate: u32) -> Self {
        Self {
            rate,
            epoch: std::time::Instant::now(),
            clock: crate::tween::Clock::new(rate),
            last_flip: None,
            cur_chunks: Vec::new(),
            torn: false,
            prev_frame: Vec::new(),
            priv_color: None,
            priv_depth: None,
            ring: Vec::new(),
            ring_next: 0,
        }
    }

    fn forget_frames(&mut self) {
        self.torn = true;
        self.cur_chunks.clear();
        self.prev_frame.clear();
    }

    fn drop_targets(&mut self) {
        self.priv_color = None;
        self.priv_depth = None;
        self.ring.clear();
        self.ring_next = 0;
    }
}

fn read_pos(vb: &[u8], base_vert: i32, vi: usize) -> [f32; 4] {
    let off = (base_vert as usize + vi) * std::mem::size_of::<Nv2aGpuVertex>();
    let b = &vb[off..off + 16];
    [
        f32::from_le_bytes(b[0..4].try_into().unwrap()),
        f32::from_le_bytes(b[4..8].try_into().unwrap()),
        f32::from_le_bytes(b[8..12].try_into().unwrap()),
        f32::from_le_bytes(b[12..16].try_into().unwrap()),
    ]
}

fn write_pos(vb: &mut [u8], base_vert: i32, vi: usize, p: [f32; 4]) {
    let off = (base_vert as usize + vi) * std::mem::size_of::<Nv2aGpuVertex>();
    for (k, v) in p.into_iter().enumerate() {
        vb[off + k * 4..off + k * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
}

/// What was drawn between two flushes, with all it is drawn with.
#[derive(Default)]
struct Job {
    cmds: Vec<BatchCmd>,
    ubuf_cpu: Vec<u8>,
    vb_cpu: Vec<u8>,
    ib_cpu: Vec<u8>,
    color_rts: HashMap<u32, CachedRt, Quick>,
    depth_rts: HashMap<u32, (u32, u32, wgpu::Texture, wgpu::TextureView), Quick>,
    pipelines: HashMap<PipeKey, wgpu::RenderPipeline, Quick>,
    bind_groups: HashMap<BgKey, wgpu::BindGroup, Quick>,
    /// Goes before the draws, and after them.
    enc: Option<wgpu::CommandEncoder>,
    after: Option<wgpu::CommandEncoder>,
    publish: Option<PublishedFrame>,
    done: Option<std::sync::mpsc::Sender<()>>,
}

/// Turns the draws into the GPU's commands, on a thread of its own: a heavy frame takes too long to be drawn and
/// recorded one after the other.
struct Recorder {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    ubuf: wgpu::Buffer,
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    belt: wgpu::util::StagingBelt,
    tween_queue: TweenQueue,
    /// Microseconds spent on the passes, and on everything.
    took: Arc<[AtomicU64; 2]>,
}

struct RecorderHandle {
    to: std::sync::mpsc::SyncSender<Job>,
    back: std::sync::mpsc::Receiver<Job>,
    /// The thread has ended, and it has been said.
    lost: bool,
    took: Arc<[AtomicU64; 2]>,
}

impl Recorder {
    fn start(mut self) -> RecorderHandle {
        let (to, jobs) = std::sync::mpsc::sync_channel::<Job>(1);
        let (give, back) = std::sync::mpsc::channel();
        let took = Arc::clone(&self.took);
        std::thread::spawn(move || {
            for mut job in jobs {
                match job.done.take() {
                    Some(done) => drop(done.send(())),
                    None => {
                        self.record(&mut job);
                        let _ = give.send(job);
                    }
                }
            }
        });
        RecorderHandle { to, back, lost: false, took }
    }

    fn record(&mut self, job: &mut Job) {
        let t_sub = std::time::Instant::now();
        // Through buffers used over again: `write_buffer` takes new memory for these megabytes every time
        let mut up = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("hp2-nv2a-upload") });
        for (to, from) in [(&self.ubuf, &job.ubuf_cpu), (&self.vb, &job.vb_cpu), (&self.ib, &job.ib_cpu)] {
            if let Some(size) = wgpu::BufferSize::new(from.len() as u64) {
                self.belt.write_buffer(&mut up, to, 0, size, &self.device).copy_from_slice(from);
            }
        }
        self.belt.finish();
        let t_pass = std::time::Instant::now();
        if !job.cmds.is_empty() {
            let mut enc = job.enc.take().unwrap_or_else(|| {
                self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("hp2-nv2a-frame"),
                })
            });
            let mut i = 0;
            while i < job.cmds.len() {
                match job.cmds[i] {
                    BatchCmd::Clear { rt_base, zbase, clear_color, col, clear_z, z, clear_s, s } => {
                        let rt = &job.color_rts[&rt_base];
                        let (cview, resolve_target) = if let Some(ref mv) = rt.msaa_view {
                            (mv, Some(&rt.view))
                        } else {
                            (&rt.view, None)
                        };
                        let dview = &job.depth_rts[&zbase].3;
                        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hp2-nv2a-pass"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: cview,
                                resolve_target,
                                ops: wgpu::Operations {
                                    load: if clear_color {
                                        wgpu::LoadOp::Clear(wgpu::Color {
                                            r: col[0] as f64, g: col[1] as f64, b: col[2] as f64, a: col[3] as f64,
                                        })
                                    } else {
                                        wgpu::LoadOp::Load
                                    },
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: dview,
                                depth_ops: Some(wgpu::Operations {
                                    load: if clear_z { wgpu::LoadOp::Clear(z) } else { wgpu::LoadOp::Load },
                                    store: wgpu::StoreOp::Store,
                                }),
                                stencil_ops: Some(wgpu::Operations {
                                    load: if clear_s { wgpu::LoadOp::Clear(s) } else { wgpu::LoadOp::Load },
                                    store: wgpu::StoreOp::Store,
                                }),
                            }),
                            occlusion_query_set: None,
                            timestamp_writes: None,
                        });
                        i += 1;
                        // Fold consecutive draws targeting the same (rt_base, zbase) into this pass.
                        while i < job.cmds.len() {
                            if let BatchCmd::Draw {
                                rt_base: drt, zbase: dz, tw, th, sx, sy, sw, sh,
                                pipe, bg, u_off, base_vert, first_idx, idx_count, bcol, stencil_ref, ..
                            } = job.cmds[i] {
                                if drt != rt_base || dz != zbase { break; }
                                pass.set_viewport(0.0, 0.0, tw as f32, th as f32, 0.0, 1.0);
                                pass.set_scissor_rect(sx, sy, sw, sh);
                                pass.set_pipeline(&job.pipelines[&pipe]);
                                pass.set_stencil_reference(stencil_ref);
                                pass.set_blend_constant(wgpu::Color {
                                    r: bcol[0] as f64, g: bcol[1] as f64, b: bcol[2] as f64, a: bcol[3] as f64,
                                });
                                pass.set_bind_group(0, &job.bind_groups[&bg], &[u_off]);
                                pass.set_vertex_buffer(0, self.vb.slice(..));
                                pass.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
                                pass.draw_indexed(first_idx..first_idx + idx_count, base_vert, 0..1);
                                i += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    BatchCmd::Draw { rt_base, zbase, .. } => {
                        let rt = &job.color_rts[&rt_base];
                        let (cview, resolve_target) = if let Some(ref mv) = rt.msaa_view {
                            (mv, Some(&rt.view))
                        } else {
                            (&rt.view, None)
                        };
                        let dview = &job.depth_rts[&zbase].3;
                        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hp2-nv2a-pass"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: cview,
                                resolve_target,
                                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                            })],
                            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                                view: dview,
                                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                                stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                            }),
                            occlusion_query_set: None,
                            timestamp_writes: None,
                        });
                        let mut last_vp = (0u32, 0u32);
                        let mut last_sc = (u32::MAX, u32::MAX, 0u32, 0u32);
                        let mut last_pipe: Option<PipeKey> = None;
                        pass.set_vertex_buffer(0, self.vb.slice(..));
                        pass.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
                        while i < job.cmds.len() {
                            if let BatchCmd::Draw {
                                rt_base: drt, zbase: dz, tw, th, sx, sy, sw, sh,
                                pipe, bg, u_off, base_vert, first_idx, idx_count, bcol, stencil_ref, ..
                            } = job.cmds[i] {
                                if drt != rt_base || dz != zbase { break; }
                                if last_vp != (tw, th) {
                                    pass.set_viewport(0.0, 0.0, tw as f32, th as f32, 0.0, 1.0);
                                    last_vp = (tw, th);
                                }
                                if last_sc != (sx, sy, sw, sh) {
                                    pass.set_scissor_rect(sx, sy, sw, sh);
                                    last_sc = (sx, sy, sw, sh);
                                }
                                if last_pipe != Some(pipe) {
                                    pass.set_pipeline(&job.pipelines[&pipe]);
                                    last_pipe = Some(pipe);
                                }
                                pass.set_stencil_reference(stencil_ref);
                                pass.set_blend_constant(wgpu::Color {
                                    r: bcol[0] as f64, g: bcol[1] as f64, b: bcol[2] as f64, a: bcol[3] as f64,
                                });
                                pass.set_bind_group(0, &job.bind_groups[&bg], &[u_off]);
                                pass.draw_indexed(first_idx..first_idx + idx_count, base_vert, 0..1);
                                i += 1;
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
            job.enc = Some(enc);
            job.cmds.clear();
            job.ubuf_cpu.clear();
            job.vb_cpu.clear();
            job.ib_cpu.clear();
        }
        self.took[0].fetch_add(t_pass.elapsed().as_micros() as u64, Relaxed);
        let encs = [Some(up), job.enc.take(), job.after.take()];
        self.queue.submit(encs.into_iter().flatten().map(wgpu::CommandEncoder::finish));
        if let Some(frame) = job.publish.take() {
            if let Ok(mut q) = self.tween_queue.lock() {
                while q.len() >= 16 {
                    q.pop_front();
                }
                q.push_back(frame);
            }
        }
        self.belt.recall();
        self.took[1].fetch_add(t_sub.elapsed().as_micros() as u64, Relaxed);
    }
}

const UBUF_CAP: usize = 8 * 1024 * 1024;
const VB_CAP: usize = 16 * 1024 * 1024;
const IB_CAP: usize = 4 * 1024 * 1024;

const fn align_up(n: usize, align: usize) -> usize {
    (n + align - 1) & !(align - 1)
}

const CB_STRIDE: usize = align_up(std::mem::size_of::<DrawCB>(), 256);

#[derive(Clone)]
struct CachedRt {
    view_id: u64,
    gw: u32,
    gh: u32,
    tex: wgpu::Texture,
    view: wgpu::TextureView,
    _msaa_tex: Option<wgpu::Texture>,
    msaa_view: Option<wgpu::TextureView>,
}

struct CachedTex {
    view_id: u64,
    hash: u64,
    checked: u32,
    used: u32,
    view: wgpu::TextureView,
    look: [f32; 4],
}

pub struct Nv2aBackend {
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    shader: wgpu::ShaderModule,
    bgl: wgpu::BindGroupLayout,
    pipe_layout: wgpu::PipelineLayout,
    white_view: wgpu::TextureView,
    default_sampler: wgpu::Sampler,
    rt_w: u32,
    rt_h: u32,
    /// The output is of a new size and has no picture yet.
    new_output: bool,
    color_rts: HashMap<u32, CachedRt, Quick>,
    depth_rts: HashMap<u32, (u32, u32, wgpu::Texture, wgpu::TextureView), Quick>,
    textures: HashMap<TexKey, CachedTex, Quick>,
    samplers: HashMap<SampKey, wgpu::Sampler, Quick>,
    bind_groups: HashMap<BgKey, wgpu::BindGroup, Quick>,
    pipelines: HashMap<PipeKey, wgpu::RenderPipeline, Quick>,
    ubuf: wgpu::Buffer,
    ubuf_cpu: Vec<u8>,
    vb_cpu: Vec<u8>,
    ib_cpu: Vec<u8>,
    cmds: Vec<BatchCmd>,
    next_view_id: u64,
    pending_enc: Option<wgpu::CommandEncoder>,
    recorder: RecorderHandle,
    /// Room for a batch taken apart into triangles, kept from one draw to the next.
    apart: (Vec<Nv2aGpuVertex>, Vec<u32>),
    guest_mem_offset: usize,
    frame_id: u32,
    latest_cb: u32,
    pub flips: u64,
    pub draws: u64,
    pub clears: u64,
    pub tweens: u64,
    pub cuts: u64,
    tween: Option<TweenState>,
    tween_queue: TweenQueue,
    rev_z: bool,
    depth_fmt: wgpu::TextureFormat,
    aniso: u16,
    msaa: u32,
    stochastic_strength: f32,
    redraw: Option<Redraw>,
    rims: Rims,
    prof_last_flip: std::time::Instant,
    prof_draws: u64,
    prof_tex_uploads: u64,
    prof_tex_evicts: u64,
    prof_hash_us: u64,
    prof_upload_us: u64,
    prof_buf_us: u64,
    prof_bad_verts: u64,
    prof_enabled: bool,
    spike_prev: (u64, u32, u32, Vec<u8>),
    spike_cur: (u64, u32, u32, Vec<u8>),
    spike_dumps: u32,
    pub output_view: wgpu::TextureView,
    output_tex: wgpu::Texture,
    readback_buf: wgpu::Buffer,
}

/// Whether a batch lays texture stage `t` out over and over, like a floor or a wall: a good part of its triangles run
/// over a whole repeat. The title leaves every texture on "wrap", characters too, whose texture is a sheet of parts
/// used once each: mixing neighbours there puts the jumper's green in the hair.
fn repeats(verts: &[Nv2aGpuVertex], indices: &[u32], t: usize) -> bool {
    let uv = |i: u32, axis: usize| {
        let c = verts.get(i as usize).map_or([0.0; 4], |v| v.tex[t]);
        c[axis] / if c[3] != 0.0 { c[3] } else { 1.0 }
    };
    let wide = |tri: &&[u32]| {
        (0..2).any(|axis| {
            let [a, b, c] = [uv(tri[0], axis), uv(tri[1], axis), uv(tri[2], axis)];
            a.max(b).max(c) - a.min(b).min(c) > 0.99
        })
    };
    // A look at some forty of them is enough.
    let step = (indices.len() / 3 / 40).max(1);
    let (mut seen, mut over) = (0, 0);
    let mut area = 0.0;
    for tri in indices.chunks_exact(3).step_by(step) {
        seen += 1;
        over += usize::from(wide(&tri));
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| [uv(i, 0), uv(i, 1)]);
        area += ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() * 0.5;
    }
    // Or the ground is cut small, and all of it together covers the texture many times: no sheet of parts does, not
    // even with both halves of a body on one
    (over * 4 >= seen && over > 0) || area * step as f32 > 4.0
}

/// Where the surfaces that carry a repeating texture end. Many textures are painted to meet the ones beside them (paving
/// running into weeds), so a texture must be as it was there. A surface comes in many batches, and only when the whole
/// frame has been drawn is it known which edges are shared; so each batch is given what the last frame found for it.
/// The finding out is done on a thread of its own, from whichever frames it has time for.
struct Rims {
    /// This frame's batches.
    batches: Vec<Batch>,
    /// How many times a batch has come in this frame: a thing drawn twice is two.
    times: HashMap<u64, u32, Quick>,
    inside: Inside,
    work: std::sync::mpsc::SyncSender<Vec<Batch>>,
    done: std::sync::mpsc::Receiver<Inside>,
    /// Whether the thread has a frame it has not answered for.
    busy: bool,
}

type Inside = HashMap<u64, Vec<u8>, Quick>;
type Quick = std::hash::BuildHasherDefault<QuickHasher>;

/// For numbers of the game's own, which nobody picks to collide: the standard hasher took a fifth of a frame.
#[derive(Default)]
struct QuickHasher(u64);

impl std::hash::Hasher for QuickHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut words = bytes.chunks_exact(8);
        words.by_ref().for_each(|w| self.write_u64(u64::from_le_bytes(w.try_into().unwrap())));
        let rest = words.remainder();
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.write_u64(u64::from_le_bytes(last));
        }
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}

/// A batch as it was drawn: its number, its texture, and of each vertex the place in the texture and on the screen.
struct Batch {
    id: u64,
    texture: u64,
    corners: Vec<[u32; 5]>,
    indices: Vec<u32>,
}

const SHARED: u64 = u64::MAX;

/// What of each triangle of a frame's batches is inside its surface.
fn insides(batches: &[Batch]) -> Inside {
    use std::hash::BuildHasher;
    // Each edge, and the third corner of its triangle; `SHARED` once triangles on two sides have it
    let mut edges: HashMap<[u64; 2], u64, Quick> = HashMap::default();
    let mut all = vec![];
    for b in batches {
        let keys: Vec<u64> = b.corners.iter().map(|c| Quick::default().hash_one((b.texture, c))).collect();
        let corner = |i: u32| keys.get(i as usize).copied().unwrap_or_default();
        let corners: Vec<_> = b.indices.chunks_exact(3).map(|tri| [corner(tri[0]), corner(tri[1]), corner(tri[2])]).collect();
        for &[a, b, c] in &corners {
            if a == b || b == c || c == a {
                continue;
            }
            for (a, b, third) in [(a, b, c), (b, c, a), (c, a, b)] {
                let known = edges.entry([a.min(b), a.max(b)]).or_insert(third);
                if *known != third {
                    *known = SHARED;
                }
            }
        }
        all.push((b.id, corners));
    }
    let rim: HashSet<u64, Quick> = edges.iter().filter(|e| *e.1 != SHARED).flat_map(|e| *e.0).collect();
    let shared = |a: u64, b: u64| edges.get(&[a.min(b), a.max(b)]) == Some(&SHARED);
    let what = |[a, b, c]: [u64; 3]| {
        let inside = [!rim.contains(&a), !rim.contains(&b), !rim.contains(&c), shared(a, b), shared(b, c), shared(c, a)];
        inside.iter().enumerate().fold(0, |bits, (i, inside)| bits | (*inside as u8) << i)
    };
    all.into_iter().map(|(id, corners)| (id, corners.into_iter().map(what).collect())).collect()
}

impl Default for Rims {
    fn default() -> Self {
        let (work, todo) = std::sync::mpsc::sync_channel::<Vec<Batch>>(1);
        let (tell, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || todo.iter().all(|batches| tell.send(insides(&batches)).is_ok()));
        Self { batches: vec![], times: HashMap::default(), inside: HashMap::default(), work, done, busy: false }
    }
}

impl Rims {
    /// For each triangle of a batch what of it is inside the surface, not on its rim: the three corners, then the sides
    /// from the first to the second, the second to the third, and the third to the first, a bit each. Nothing for a
    /// batch not seen before.
    fn inside(&mut self, verts: &[Nv2aGpuVertex], indices: &[u32], t: usize, texture: u64) -> Vec<u8> {
        use std::hash::{BuildHasher, Hash, Hasher};
        // The camera moves the vertices, but not their places in the texture
        let mut kind = QuickHasher::default();
        (texture, bytemuck::cast_slice::<u32, u8>(indices)).hash(&mut kind);
        verts.iter().for_each(|v| kind.write_u64((v.tex[t][0].to_bits() as u64) << 32 | v.tex[t][1].to_bits() as u64));
        let kind = kind.finish();
        let time = self.times.entry(kind).or_default();
        *time += 1;
        let id = Quick::default().hash_one((kind, *time));
        if !self.busy {
            let corners = verts.iter().map(|v| [v.tex[t][0], v.tex[t][1], v.pos[0], v.pos[1], v.pos[2]].map(f32::to_bits)).collect();
            self.batches.push(Batch { id, texture, corners, indices: indices.to_vec() });
        }
        self.inside.get(&id).cloned().unwrap_or_else(|| vec![0; indices.len() / 3])
    }

    fn next_frame(&mut self) {
        self.times.clear();
        if self.busy {
            if let Ok(inside) = self.done.try_recv() {
                self.inside = inside;
                self.busy = false;
            }
        } else {
            self.busy = self.work.send(std::mem::take(&mut self.batches)).is_ok();
        }
    }
}

/// Bytes of a row of `w` pixels in a buffer a texture is copied to.
fn padded_row(w: u32) -> u32 {
    (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

const MIN_LINES: u32 = 240;
const MAX_LINES: u32 = 2880;

/// A texture's mean colour, and in the fourth place whether it is an even, grainy thing (grass, earth) with no lines
/// of its own, 1, or built of rows and columns (bricks, planks, tiles), 0.
fn look_of(rgba: &[u8], w: u32, h: u32) -> [f32; 4] {
    let (w, h) = (w as usize, h as usize);
    let n = (w * h) as f32;
    let mut mean = [0.0f32; 3];
    let (mut rows, mut cols) = (vec![0.0f32; h], vec![0.0f32; w]);
    let mut square = 0.0f32;
    for (i, p) in rgba.chunks_exact(4).enumerate() {
        let c = [0, 1, 2].map(|k| p[k] as f32 / 255.0);
        let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
        (0..3).for_each(|k| mean[k] += c[k] / n);
        rows[i / w] += l / w as f32;
        cols[i % w] += l / h as f32;
        square += l * l / n;
    }
    let spread = |v: &[f32]| {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32
    };
    let m = rows.iter().sum::<f32>() / h as f32;
    let all = (square - m * m).max(1e-6);
    let lined = spread(&rows).max(spread(&cols)) / all;
    [mean[0], mean[1], mean[2], f32::from(w >= 32 && h >= 32 && lined < 0.16)]
}

impl Nv2aBackend {
    fn px(&self, guest: u32) -> u32 {
        (guest * self.rt_h + 240) / 480
    }

    pub fn new(device: Arc<wgpu::Device>, queue: Arc<wgpu::Queue>, scale: u32) -> Self {
        let scale = scale.clamp(1, 4);
        let rt_w = 640 * scale;
        let rt_h = 480 * scale;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hp2-nv2a-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("nv2a.wgsl").into()),
        });

        let mut entries = vec![wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<DrawCB>() as u64),
            },
            count: None,
        }];
        for b in 1..=4u32 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: b,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
        }
        for b in 5..=8u32 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: b,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            });
        }
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hp2-nv2a-bgl"),
            entries: &entries,
        });
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hp2-nv2a-layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let white_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-nv2a-white"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &white_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        let white_view = white_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let default_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let output_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-nv2a-output"),
            size: wgpu::Extent3d { width: rt_w, height: rt_h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let output_view = output_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let readback_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-readback"),
            size: (padded_row(rt_w) * rt_h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-ubuf"),
            size: UBUF_CAP as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-vb"),
            size: VB_CAP as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-ib"),
            size: IB_CAP as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let tween_queue: TweenQueue = Default::default();
        let recorder = Recorder {
            device: Arc::clone(&device),
            queue: Arc::clone(&queue),
            ubuf: ubuf.clone(),
            vb,
            ib,
            belt: wgpu::util::StagingBelt::new(VB_CAP as u64),
            tween_queue: Arc::clone(&tween_queue),
            took: Default::default(),
        }
        .start();
        let rev_z = device.features().contains(wgpu::Features::DEPTH32FLOAT_STENCIL8);
        let depth_fmt = if rev_z {
            wgpu::TextureFormat::Depth32FloatStencil8
        } else {
            wgpu::TextureFormat::Depth24PlusStencil8
        };
        Self {
            device,
            queue,
            shader,
            bgl,
            pipe_layout,
            white_view,
            default_sampler,
            rt_w,
            rt_h,
            new_output: false,
            rev_z,
            depth_fmt,
            aniso: 1,
            msaa: 1,
            stochastic_strength: 0.0,
            redraw: None,
            rims: Rims::default(),
            color_rts: HashMap::default(),
            depth_rts: HashMap::default(),
            textures: HashMap::default(),
            samplers: HashMap::default(),
            bind_groups: HashMap::default(),
            pipelines: HashMap::default(),
            ubuf,
            ubuf_cpu: Vec::with_capacity(2 * 1024 * 1024),
            vb_cpu: Vec::with_capacity(4 * 1024 * 1024),
            ib_cpu: Vec::with_capacity(1024 * 1024),
            cmds: Vec::with_capacity(2048),
            next_view_id: 1,
            pending_enc: None,
            recorder,
            apart: Default::default(),
            guest_mem_offset: 0,
            frame_id: 1,
            latest_cb: 0,
            flips: 0,
            draws: 0,
            clears: 0,
            tweens: 0,
            cuts: 0,
            tween: None,
            tween_queue,
            prof_last_flip: std::time::Instant::now(),
            prof_draws: 0,
            prof_tex_uploads: 0,
            prof_tex_evicts: 0,
            prof_hash_us: 0,
            prof_upload_us: 0,
            prof_buf_us: 0,
            prof_bad_verts: 0,
            prof_enabled: std::env::var("HP2_PROFILE").ok().as_deref() == Some("1"),
            spike_prev: (0, 0, 0, Vec::new()),
            spike_cur: (0, 0, 0, Vec::new()),
            spike_dumps: 0,
            output_view,
            output_tex,
            readback_buf,
        }
    }

    pub fn new_headless(scale: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| "no suitable headless GPU adapter found".to_string())?;
        log::info!(
            "[NV2A-GPU] headless adapter: {:?} ({:?}) scale={}x",
            adapter.get_info().name,
            adapter.get_info().backend,
            scale.clamp(1, 4)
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
                label: Some("hp2-nv2a-headless"),
                required_features: req_features,
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
            },
            None,
        ))
        .map_err(|e| format!("request_device failed: {e}"))?;
        Ok(Self::new(Arc::new(device), Arc::new(queue), scale))
    }

    pub fn set_guest_mem_offset(&mut self, offset: usize) {
        self.guest_mem_offset = offset;
    }

    pub fn resolution(&self) -> (u32, u32) {
        (self.rt_w, self.rt_h)
    }

    pub fn tween_queue(&self) -> TweenQueue {
        Arc::clone(&self.tween_queue)
    }

    fn clear_tween_queue(&self) {
        if let Ok(mut q) = self.tween_queue.lock() {
            q.clear();
        }
    }

    fn forget_tween_frames(&mut self) {
        if let Some(t) = self.tween.as_mut() {
            t.forget_frames();
        }
    }

    pub fn set_frame_rate(&mut self, rate: u32) {
        if rate <= 60 {
            if self.tween.take().is_some() {
                self.clear_tween_queue();
            }
            return;
        }
        match self.tween.as_mut() {
            Some(t) if t.rate != rate => {
                t.rate = rate;
                t.clock.set_rate(rate);
            }
            Some(_) => {}
            None => self.tween = Some(TweenState::new(rate)),
        }
    }

    pub fn set_aniso(&mut self, aniso: u32) {
        let clamp = match aniso {
            0 | 1 => 1,
            2 => 2,
            3..=4 => 4,
            5..=8 => 8,
            _ => 16,
        };
        if self.aniso != clamp {
            self.flush();
            self.aniso = clamp;
            self.samplers.clear();
            self.bind_groups.clear();
            self.forget_tween_frames();
            log::info!("[NV2A-GPU] anisotropic filtering: {}x", self.aniso);
        }
    }

    pub fn set_msaa(&mut self, msaa: u32) {
        let supports_2x = self
            .device
            .features()
            .contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES);
        let count = match msaa {
            0 | 1 => 1,
            2..=3 => if supports_2x { 2 } else { 4 },
            _ => 4,
        };
        if self.msaa != count {
            self.flush();
            self.msaa = count;
            self.color_rts.clear();
            self.depth_rts.clear();
            self.pipelines.clear();
            self.bind_groups.clear();
            if let Some(t) = self.tween.as_mut() {
                t.drop_targets();
                t.forget_frames();
            }
            log::info!("[NV2A-GPU] MSAA: {}x", self.msaa);
        }
    }

    pub fn set_redraw(&mut self, redraw: Redraw) {
        self.redraw = Some(redraw);
    }

    pub fn set_stochastic(&mut self, enabled: bool, strength_pct: u32) {
        self.stochastic_strength = if enabled {
            (strength_pct.min(100) as f32) / 100.0
        } else {
            0.0
        };
    }

    /// Draws the game's 480 lines as `lines` of them. True when that is a change.
    pub fn set_lines(&mut self, lines: u32) -> bool {
        let lines = lines.clamp(MIN_LINES, MAX_LINES);
        if self.rt_h == lines {
            return false;
        }
        self.flush();
        self.new_output = true;
        self.rt_h = lines;
        self.rt_w = self.px(640);
        self.output_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-nv2a-output"),
            size: wgpu::Extent3d { width: self.rt_w, height: self.rt_h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        self.output_view = self.output_tex.create_view(&wgpu::TextureViewDescriptor::default());
        self.readback_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-readback"),
            size: (padded_row(self.rt_w) * self.rt_h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.color_rts.clear();
        self.depth_rts.clear();
        self.bind_groups.clear();
        if let Some(t) = self.tween.as_mut() {
            t.drop_targets();
            t.forget_frames();
            self.clear_tween_queue();
        }
        log::info!("[NV2A-GPU] drawing at {}x{}", self.rt_w, self.rt_h);
        true
    }

    fn flush(&mut self) {
        self.hand_over(None);
    }

    fn send_job(&mut self, job: Job) {
        if self.recorder.to.send(job).is_err() && !std::mem::replace(&mut self.recorder.lost, true) {
            log::error!("[NV2A-GPU] the thread that records the picture is gone: it stands still from here on");
        }
    }

    /// Gives everything drawn so far to the recorder, and `after` to go behind it.
    fn hand_over(&mut self, after: Option<wgpu::CommandEncoder>) {
        if self.cmds.is_empty() && self.pending_enc.is_none() && after.is_none() {
            return;
        }
        if !self.cmds.is_empty() {
            if let Some(t) = self.tween.as_mut() {
                t.cur_chunks.push(FrameChunk {
                    cmds: self.cmds.clone(),
                    ubuf_cpu: self.ubuf_cpu.clone(),
                    vb_cpu: self.vb_cpu.clone(),
                    ib_cpu: self.ib_cpu.clone(),
                });
            }
        }
        let mut job = self.recorder.back.try_recv().unwrap_or_default();
        std::mem::swap(&mut job.cmds, &mut self.cmds);
        std::mem::swap(&mut job.ubuf_cpu, &mut self.ubuf_cpu);
        std::mem::swap(&mut job.vb_cpu, &mut self.vb_cpu);
        std::mem::swap(&mut job.ib_cpu, &mut self.ib_cpu);
        job.enc = self.pending_enc.take();
        job.after = after;
        job.publish = None;
        job.color_rts.clone_from(&self.color_rts);
        job.depth_rts.clone_from(&self.depth_rts);
        job.pipelines.clone_from(&self.pipelines);
        job.bind_groups.clone_from(&self.bind_groups);
        self.send_job(job);
    }

    fn ensure_tween_targets(&mut self, gw: u32, gh: u32) -> (u32, u32, CachedRt, (u32, u32, wgpu::Texture, wgpu::TextureView)) {
        let tw = self.px(gw);
        let th = self.px(gh);
        let t = self.tween.as_mut().unwrap();
        let need_color = !matches!(t.priv_color, Some((pw, ph, _)) if pw == gw && ph == gh);
        if need_color {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hp2-nv2a-tween-rt"),
                size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let (msaa_tex, msaa_view) = if self.msaa > 1 {
                let mt = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("hp2-nv2a-tween-rt-msaa"),
                    size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: self.msaa,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                let mv = mt.create_view(&wgpu::TextureViewDescriptor::default());
                (Some(mt), Some(mv))
            } else {
                (None, None)
            };
            t.priv_color = Some((gw, gh, CachedRt { view_id: 0, gw, gh, tex, view, _msaa_tex: msaa_tex, msaa_view }));
        }
        let need_depth = !matches!(t.priv_depth, Some((dw, dh, _, _)) if dw == tw && dh == th);
        if need_depth {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hp2-nv2a-tween-depth"),
                size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: self.msaa,
                dimension: wgpu::TextureDimension::D2,
                format: self.depth_fmt,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            t.priv_depth = Some((tw, th, tex, view));
        }
        let color = t.priv_color.as_ref().unwrap().2.clone();
        let depth = t.priv_depth.as_ref().unwrap().clone();
        (tw, th, color, depth)
    }

    fn next_ring_slot(&mut self) -> (wgpu::Texture, wgpu::TextureView) {
        let t = self.tween.as_mut().unwrap();
        if t.ring.len() != RING_LEN {
            t.ring.clear();
            for _ in 0..RING_LEN {
                let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("hp2-nv2a-tween-out"),
                    size: wgpu::Extent3d { width: self.rt_w, height: self.rt_h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_DST
                        | wgpu::TextureUsages::COPY_SRC
                        | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                t.ring.push((tex, view));
            }
            t.ring_next = 0;
        }
        let slot = t.ring[t.ring_next % RING_LEN].clone();
        t.ring_next = t.ring_next.wrapping_add(1);
        slot
    }

    fn send_output_copy(&mut self, due: std::time::Instant) {
        let (ring_tex, ring_view) = self.next_ring_slot();
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hp2-nv2a-tween-copy"),
        });
        enc.copy_texture_to_texture(
            self.output_tex.as_image_copy(),
            ring_tex.as_image_copy(),
            wgpu::Extent3d { width: self.rt_w, height: self.rt_h, depth_or_array_layers: 1 },
        );
        let mut job = self.recorder.back.try_recv().unwrap_or_default();
        job.cmds.clear();
        job.ubuf_cpu.clear();
        job.vb_cpu.clear();
        job.ib_cpu.clear();
        job.color_rts.clear();
        job.depth_rts.clear();
        job.pipelines.clear();
        job.bind_groups.clear();
        job.enc = None;
        job.after = Some(enc);
        job.publish = Some(PublishedFrame { due, view: ring_view, width: self.rt_w, height: self.rt_h });
        self.send_job(job);
    }

    fn flip_tween(&mut self, color_base: u32, rt_size: Option<(u32, u32)>) {
        let Some((cur_chunks, epoch, ticks, skipped, torn)) = self.tween.as_mut().map(|t| {
            let now = std::time::Instant::now();
            let skipped = t
                .last_flip
                .is_some_and(|last| now.duration_since(last).as_secs_f64() > 1.6 * crate::tween::STEP_PERIOD);
            t.last_flip = Some(now);
            let ticks = t.clock.step(now.duration_since(t.epoch).as_secs_f64());
            (std::mem::take(&mut t.cur_chunks), t.epoch, ticks, skipped, std::mem::take(&mut t.torn))
        }) else {
            return;
        };
        let Some((rt_gw, rt_gh)) = rt_size else {
            if let Some(t) = self.tween.as_mut() {
                t.prev_frame.clear();
            }
            return;
        };

        struct ReplayChunk {
            chunk_idx: usize,
            cmds: Vec<BatchCmd>,
            draw_slots: Vec<(usize, usize)>,
            z_bases: Vec<u32>,
        }

        let mut cur_draws: Vec<SavedDraw> = Vec::new();
        let mut replay_chunks: Vec<ReplayChunk> = Vec::new();
        for (chunk_idx, chunk) in cur_chunks.iter().enumerate() {
            let mut cmds = Vec::new();
            let mut draw_slots = Vec::new();
            let mut z_bases = Vec::new();
            for &cmd in &chunk.cmds {
                match cmd {
                    BatchCmd::Clear { rt_base, zbase, .. } if rt_base == color_base => {
                        if !z_bases.contains(&zbase) {
                            z_bases.push(zbase);
                        }
                        cmds.push(cmd);
                    }
                    BatchCmd::Draw { rt_base, zbase, pipe, bg, base_vert, vert_count, idx_count, mesh, .. }
                        if rt_base == color_base
                            && self.pipelines.contains_key(&pipe)
                            && self.bind_groups.contains_key(&bg) =>
                    {
                        let pos: Vec<[f32; 4]> =
                            (0..vert_count as usize).map(|vi| read_pos(&chunk.vb_cpu, base_vert, vi)).collect();
                        let first_pos = pos.first().copied().unwrap_or([0.0; 4]);
                        let is_2d = crate::tween::draw_is_2d(&pos);
                        let draw_idx = cur_draws.len();
                        cur_draws.push(SavedDraw {
                            info: crate::tween::DrawInfo {
                                key: crate::tween::MatchKey { idx_count, vert_count, state: state_id(&(pipe, bg)) },
                                mesh,
                                first_pos,
                                is_2d,
                            },
                            pos,
                        });
                        if !z_bases.contains(&zbase) {
                            z_bases.push(zbase);
                        }
                        draw_slots.push((cmds.len(), draw_idx));
                        cmds.push(cmd);
                    }
                    _ => {}
                }
            }
            if !cmds.is_empty() {
                replay_chunks.push(ReplayChunk { chunk_idx, cmds, draw_slots, z_bases });
            }
        }

        let tick_due = |secs: f64| {
            epoch + std::time::Duration::from_secs_f64(secs.max(0.0)) + std::time::Duration::from_millis(6)
        };
        if skipped {
            self.send_output_copy(std::time::Instant::now());
        } else if !ticks.is_empty() {
            let has_prev = self.tween.as_ref().is_some_and(|t| !t.prev_frame.is_empty());
            if torn || !has_prev || replay_chunks.is_empty() {
                self.send_output_copy(tick_due(ticks[0].0));
            } else {
                let plan = {
                    let prev = &self.tween.as_ref().unwrap().prev_frame;
                    let prev_info: Vec<_> = prev.iter().map(|d| d.info).collect();
                    let prev_pos: Vec<&[[f32; 4]]> = prev.iter().map(|d| d.pos.as_slice()).collect();
                    let cur_info: Vec<_> = cur_draws.iter().map(|d| d.info).collect();
                    let cur_pos: Vec<&[[f32; 4]]> = cur_draws.iter().map(|d| d.pos.as_slice()).collect();
                    crate::tween::plan_frame(&prev_info, &prev_pos, &cur_info, &cur_pos, rt_gw as f32)
                };
                if plan.cut {
                    self.cuts += 1;
                    self.send_output_copy(tick_due(ticks[0].0));
                } else {
                    let (tw, th, priv_color, priv_depth) = self.ensure_tween_targets(rt_gw, rt_gh);
                    let cw = tw.min(self.rt_w);
                    let ch = th.min(self.rt_h);
                    for (tick_secs, blend_t) in ticks {
                        let due = tick_due(tick_secs);
                        let (ring_tex, ring_view) = self.next_ring_slot();
                        for (ri, rc) in replay_chunks.iter().enumerate() {
                            let src = &cur_chunks[rc.chunk_idx];
                            let mut job = self.recorder.back.try_recv().unwrap_or_default();
                            job.cmds.clear();
                            job.cmds.extend_from_slice(&rc.cmds);
                            job.ubuf_cpu.clear();
                            job.ubuf_cpu.extend_from_slice(&src.ubuf_cpu);
                            job.ib_cpu.clear();
                            job.ib_cpu.extend_from_slice(&src.ib_cpu);
                            job.vb_cpu.clear();
                            job.vb_cpu.extend_from_slice(&src.vb_cpu);
                            {
                                let prev = &self.tween.as_ref().unwrap().prev_frame;
                                for &(cmd_idx, draw_idx) in &rc.draw_slots {
                                    let BatchCmd::Draw { base_vert, .. } = job.cmds[cmd_idx] else { continue };
                                    let cur = &cur_draws[draw_idx];
                                    match (plan.matches[draw_idx], plan.camera.as_ref()) {
                                        (Some(pi), _) => {
                                            let from = &prev[pi].pos;
                                            for (vi, &to) in cur.pos.iter().enumerate() {
                                                write_pos(
                                                    &mut job.vb_cpu,
                                                    base_vert,
                                                    vi,
                                                    crate::tween::blend(from[vi], to, blend_t),
                                                );
                                            }
                                        }
                                        (None, Some(m)) if !cur.info.is_2d => {
                                            for (vi, &to) in cur.pos.iter().enumerate() {
                                                write_pos(
                                                    &mut job.vb_cpu,
                                                    base_vert,
                                                    vi,
                                                    crate::tween::blend_camera(m, to, blend_t),
                                                );
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            job.color_rts.clear();
                            job.color_rts.insert(color_base, priv_color.clone());
                            job.depth_rts.clear();
                            for &zb in &rc.z_bases {
                                job.depth_rts.insert(zb, priv_depth.clone());
                            }
                            job.pipelines.clone_from(&self.pipelines);
                            job.bind_groups.clone_from(&self.bind_groups);
                            job.enc = None;
                            if ri + 1 == replay_chunks.len() {
                                let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                    label: Some("hp2-nv2a-tween-blit"),
                                });
                                enc.copy_texture_to_texture(
                                    priv_color.tex.as_image_copy(),
                                    ring_tex.as_image_copy(),
                                    wgpu::Extent3d { width: cw, height: ch, depth_or_array_layers: 1 },
                                );
                                job.after = Some(enc);
                                job.publish = Some(PublishedFrame {
                                    due,
                                    view: ring_view.clone(),
                                    width: self.rt_w,
                                    height: self.rt_h,
                                });
                            } else {
                                job.after = None;
                                job.publish = None;
                            }
                            self.send_job(job);
                        }
                        self.tweens += 1;
                    }
                }
            }
        }

        if let Some(t) = self.tween.as_mut() {
            t.prev_frame = if torn { Vec::new() } else { cur_draws };
        }
    }

    /// Waits until all that was handed over is with the GPU.
    fn settle(&mut self) {
        self.flush();
        let (done, wait) = std::sync::mpsc::channel();
        let _ = self.recorder.to.send(Job { done: Some(done), ..Default::default() });
        let _ = wait.recv();
    }

    fn encoder(&mut self) -> &mut wgpu::CommandEncoder {
        if self.pending_enc.is_none() {
            self.pending_enc = Some(self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hp2-nv2a-frame"),
            }));
        }
        self.pending_enc.as_mut().unwrap()
    }

    fn ensure_color_rt(&mut self, base: u32, gw: u32, gh: u32) -> (u32, u32) {
        if let Some(rt) = self.color_rts.get(&base) {
            if rt.gw >= gw && rt.gh >= gh {
                return (rt.gw, rt.gh);
            }
        }
        let nw = gw.max(640);
        let nh = gh.max(480);
        let tw = self.px(nw);
        let th = self.px(nh);
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-nv2a-rt"),
            size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        if self.color_rts.contains_key(&base) && !self.cmds.is_empty() {
            self.flush();
        }
        let view_id = self.next_view_id;
        self.next_view_id += 1;
        let (msaa_tex, msaa_view) = if self.msaa > 1 {
            let mt = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hp2-nv2a-rt-msaa"),
                size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: self.msaa,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let mv = mt.create_view(&wgpu::TextureViewDescriptor::default());
            (Some(mt), Some(mv))
        } else {
            (None, None)
        };
        let rt_init_view = msaa_view.as_ref().unwrap_or(&view);
        let rt_resolve = if msaa_view.is_some() { Some(&view) } else { None };
        // Preserve previous contents if resizing an existing RT.
        if let Some(old) = self.color_rts.get(&base) {
            let cw = self.px(old.gw).min(tw);
            let ch = self.px(old.gh).min(th);
            let old_tex = old.tex.clone();
            self.encoder().copy_texture_to_texture(
                old_tex.as_image_copy(),
                tex.as_image_copy(),
                wgpu::Extent3d { width: cw, height: ch, depth_or_array_layers: 1 },
            );
            self.bind_groups.clear();
            self.forget_tween_frames();
        } else {
            let _pass = self.encoder().begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hp2-nv2a-rt-init"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: rt_init_view,
                    resolve_target: rt_resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
        }
        self.color_rts.insert(base, CachedRt { view_id, gw: nw, gh: nh, tex, view, _msaa_tex: msaa_tex, msaa_view });
        (nw, nh)
    }

    fn ensure_depth_rt(&mut self, base: u32, tw: u32, th: u32) {
        if let Some((ew, eh, _, _)) = self.depth_rts.get(&base) {
            if *ew == tw && *eh == th {
                return;
            }
        }
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-nv2a-depth"),
            size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: self.msaa,
            dimension: wgpu::TextureDimension::D2,
            format: self.depth_fmt,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let z_init = if self.rev_z { 0.0 } else { 1.0 };
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        {
            let _pass = self.encoder().begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hp2-nv2a-ds-init"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(z_init), store: wgpu::StoreOp::Store }),
                    stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Store }),
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
            });
        }
        self.depth_rts.insert(base, (tw, th, tex, view));
    }

    fn get_sampler(&mut self, t: &Nv2aTexture) -> &wgpu::Sampler {
        let key = SampKey { addr_u: t.addr_u, addr_v: t.addr_v, filter: t.filter };
        let device = &self.device;
        let aniso = self.aniso;
        self.samplers.entry(key).or_insert_with(|| {
            let mag = (t.filter >> 24) & 0xF;
            let min = (t.filter >> 16) & 0xFF;
            let linear_mag = mag != 1 || aniso > 1;
            let linear_min = matches!(min, 0 | 2 | 4 | 6) || aniso > 1;
            let linear_mip = matches!(min, 5 | 6) || aniso > 1;
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: addr_mode(t.addr_u),
                address_mode_v: addr_mode(t.addr_v),
                mag_filter: if linear_mag { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                min_filter: if linear_min { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                mipmap_filter: if linear_mip { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                anisotropy_clamp: aniso,
                ..Default::default()
            })
        })
    }

    fn compute_tex_hash(&self, t: &Nv2aTexture) -> u64 {
        if self.guest_mem_offset == 0 {
            return 0;
        }
        let bb = dxt_block_bytes(t.color);
        let len = if !is_normalised(t.color) {
            (t.pitch as usize).saturating_mul(t.height as usize)
        } else if bb != 0 {
            ((t.width as usize + 3) / 4) * ((t.height as usize + 3) / 4) * bb as usize
        } else {
            (t.width as usize) * (t.height as usize) * texel_bytes(t.color) as usize
        };
        let off = t.offset as usize;
        if len == 0 || len > 16 * 1024 * 1024 {
            return 0;
        }
        let ok = (off >= 0x1000 && off.saturating_add(len) <= 0x0400_0000)
            || (off >= 0x8000_0000 && (off - 0x8000_0000).saturating_add(len) <= 0x0400_0000);
        if !ok {
            return 0;
        }
        let ptr = (self.guest_mem_offset.wrapping_add(off)) as *const u8;
        let mut h = hash_bytes(ptr, len, 0xCBF2_9CE4_8422_2325);
        if t.color == 0x0B && t.palette != 0 {
            let poff = t.palette as usize;
            let pok = (poff >= 0x1000 && poff.saturating_add(1024) <= 0x0400_0000)
                || (poff >= 0x8000_0000 && (poff - 0x8000_0000).saturating_add(1024) <= 0x0400_0000);
            if pok {
                let pptr = (self.guest_mem_offset.wrapping_add(poff)) as *const u8;
                h = hash_bytes(pptr, 1024, h);
            }
        }
        h
    }

    fn upload_texture(&self, t: &Nv2aTexture, hash: u64, decode: TexelDecoder) -> Option<(wgpu::TextureView, [f32; 4])> {
        log::debug!("texture {hash:#018x} {} x {}", t.width, t.height);
        // Their pixels stand at 0..1 whatever the size, only where the texture's own do too
        if let Some(drawing) = self.redraw.filter(|_| hash != 0 && is_normalised(t.color)).and_then(|f| f(hash)) {
            return Some((self.upload_drawing(drawing), [0.0; 4]));
        }
        let bb = dxt_block_bytes(t.color);
        let mut levels = if is_normalised(t.color) && t.levels > 0 { t.levels.min(12) } else { 1 };
        while levels > 1 && (t.width >> (levels - 1)) == 0 && (t.height >> (levels - 1)) == 0 {
            levels -= 1;
        }
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-nv2a-tex"),
            size: wgpu::Extent3d { width: t.width, height: t.height, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut off = 0u32;
        let mut any = false;
        let mut look = [0.0; 4];
        let mut rgba = Vec::new();
        for lv in 0..levels {
            let w = (t.width >> lv).max(1);
            let h = (t.height >> lv).max(1);
            let mut lt = *t;
            lt.offset = t.offset.wrapping_add(off);
            lt.width = w;
            lt.height = h;
            rgba.clear();
            rgba.resize((w * h * 4) as usize, 255u8);
            let mut lv_any = false;
            for y in 0..h {
                for x in 0..w {
                    if let Some(argb) = decode(&lt, 0, x, y) {
                        let i = ((y * w + x) * 4) as usize;
                        rgba[i] = ((argb >> 16) & 0xFF) as u8;
                        rgba[i + 1] = ((argb >> 8) & 0xFF) as u8;
                        rgba[i + 2] = (argb & 0xFF) as u8;
                        rgba[i + 3] = ((argb >> 24) & 0xFF) as u8;
                        lv_any = true;
                    }
                }
            }
            if lv == 0 && !lv_any {
                return None;
            }
            if lv == 0 {
                look = look_of(&rgba, w, h);
            }
            if lv_any {
                any = true;
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &tex,
                        mip_level: lv,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &rgba,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                    wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                );
            }
            off = off.wrapping_add(if bb != 0 {
                ((w + 3) / 4) * ((h + 3) / 4) * bb
            } else {
                w * h * texel_bytes(t.color)
            });
        }
        if !any {
            return None;
        }
        Some((tex.create_view(&wgpu::TextureViewDescriptor::default()), look))
    }

    fn upload_drawing(&self, (width, height, levels): (u32, u32, &[Vec<u8>])) -> wgpu::TextureView {
        let tex = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("hp2-drawing"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::MipMajor,
            &levels.concat(),
        );
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn get_texture_view(
        &mut self,
        t: &Nv2aTexture,
        bound_rt_base: u32,
        decode: TexelDecoder,
    ) -> Option<(u64, wgpu::TextureView, [f32; 2], [f32; 4])> {
        if t.valid == 0 || t.width == 0 || t.height == 0 || t.width > 2048 || t.height > 2048 {
            return None;
        }
        let mut coord = if is_normalised(t.color) {
            [1.0f32, 1.0f32]
        } else {
            [1.0 / t.width.max(1) as f32, 1.0 / t.height.max(1) as f32]
        };
        // Rendered target sampled as texture (avoid self-feedback on active RT).
        if let Some(rt) = self.color_rts.get(&t.offset) {
            if t.offset == bound_rt_base {
                return None;
            }
            // Ours may be larger than the title's: 0 to 1 is the part of it the title's covers
            let (w, h) = if is_normalised(t.color) { (t.width, t.height) } else { (1, 1) };
            coord = [w as f32 / rt.gw.max(1) as f32, h as f32 / rt.gh.max(1) as f32];
            return Some((rt.view_id, rt.view.clone(), coord, [0.0; 4]));
        }

        let key = TexKey {
            offset: t.offset,
            width: t.width,
            height: t.height,
            color: t.color,
            pitch: t.pitch,
            palette: t.palette,
        };
        let fid = self.frame_id;
        if let Some(entry) = self.textures.get(&key) {
            if entry.checked == fid {
                let (vid, view, look) = (entry.view_id, entry.view.clone(), entry.look);
                if let Some(e) = self.textures.get_mut(&key) {
                    e.used = fid;
                }
                return Some((vid, view, coord, look));
            }
            let t_h = if self.prof_enabled { Some(std::time::Instant::now()) } else { None };
            let h = self.compute_tex_hash(t);
            if let Some(t_h) = t_h { self.prof_hash_us += t_h.elapsed().as_micros() as u64; }
            let (old_h, old_vid, old_v, old_look) = (entry.hash, entry.view_id, entry.view.clone(), entry.look);
            if h == 0 || h == old_h {
                if let Some(e) = self.textures.get_mut(&key) {
                    e.checked = fid;
                    e.used = fid;
                }
                return Some((old_vid, old_v, coord, old_look));
            }
            // Guest memory changed: re-upload texture with a fresh view_id.
            let t_u = if self.prof_enabled { Some(std::time::Instant::now()) } else { None };
            let (view, look) = self.upload_texture(t, h, decode)?;
            if let Some(t_u) = t_u { self.prof_upload_us += t_u.elapsed().as_micros() as u64; }
            self.prof_tex_uploads += 1;
            let vid = self.next_view_id;
            self.next_view_id += 1;
            self.textures.insert(key, CachedTex { view_id: vid, hash: h, checked: fid, used: fid, view: view.clone(), look });
            // Flush queued commands before clearing bind_groups so no in-flight Draw references an evicted BgKey.
            if self.bind_groups.len() > 2048 { self.flush(); self.bind_groups.clear(); self.forget_tween_frames(); }
            return Some((vid, view, coord, look));
        }

        if self.textures.len() >= 1024 {
            if let Some(evict_k) = self.textures.iter().min_by_key(|(_, e)| e.used).map(|(k, _)| *k) {
                self.textures.remove(&evict_k);
                self.prof_tex_evicts += 1;
                if self.bind_groups.len() > 2048 { self.flush(); self.bind_groups.clear(); self.forget_tween_frames(); }
            }
        }
        let t_h = if self.prof_enabled { Some(std::time::Instant::now()) } else { None };
        let h = self.compute_tex_hash(t);
        if let Some(t_h) = t_h { self.prof_hash_us += t_h.elapsed().as_micros() as u64; }
        let t_u = if self.prof_enabled { Some(std::time::Instant::now()) } else { None };
        let (view, look) = self.upload_texture(t, h, decode)?;
        if let Some(t_u) = t_u { self.prof_upload_us += t_u.elapsed().as_micros() as u64; }
        self.prof_tex_uploads += 1;
        let vid = self.next_view_id;
        self.next_view_id += 1;
        self.textures.insert(key, CachedTex { view_id: vid, hash: h, checked: fid, used: fid, view: view.clone(), look });
        Some((vid, view, coord, look))
    }

    fn get_pipeline(&mut self, key: PipeKey) -> &wgpu::RenderPipeline {
        let device = &self.device;
        let shader = &self.shader;
        let layout = &self.pipe_layout;
        let msaa = self.msaa;
        let rev_z = self.rev_z;
        let depth_fmt = self.depth_fmt;
        self.pipelines.entry(key).or_insert_with(|| {
            let mut wmask = wgpu::ColorWrites::empty();
            if (key.color_mask & 0x0100_0000) != 0 { wmask |= wgpu::ColorWrites::ALPHA; }
            if (key.color_mask & 0x0001_0000) != 0 { wmask |= wgpu::ColorWrites::RED; }
            if (key.color_mask & 0x0000_0100) != 0 { wmask |= wgpu::ColorWrites::GREEN; }
            if (key.color_mask & 0x0000_0001) != 0 { wmask |= wgpu::ColorWrites::BLUE; }

            let blend = if key.blend_enable {
                let op = gl_blend_op(key.eq);
                let (csf, cdf, asf, adf) = match op {
                    wgpu::BlendOperation::Min | wgpu::BlendOperation::Max => (
                        wgpu::BlendFactor::One,
                        wgpu::BlendFactor::One,
                        wgpu::BlendFactor::One,
                        wgpu::BlendFactor::One,
                    ),
                    _ => (
                        gl_blend_factor(key.sf, false),
                        gl_blend_factor(key.df, false),
                        gl_blend_factor(key.sf, true),
                        gl_blend_factor(key.df, true),
                    ),
                };
                Some(wgpu::BlendState {
                    color: wgpu::BlendComponent { src_factor: csf, dst_factor: cdf, operation: op },
                    alpha: wgpu::BlendComponent { src_factor: asf, dst_factor: adf, operation: op },
                })
            } else {
                None
            };

            let cull_mode = if key.cull_enable {
                match key.cull_face {
                    0x0404 => Some(wgpu::Face::Front),
                    0x0405 => Some(wgpu::Face::Back),
                    _ => None,
                }
            } else {
                None
            };
            // `vs_main` maps guest screen-space Y-down to NDC Y-up, and wgpu's
            // viewport transform maps NDC Y-up back to screen-space Y-down,
            // preserving guest screen-space winding (`0x0900`=CW, `0x0901`=CCW).
            let front_face = if key.front_face == 0x0900 {
                wgpu::FrontFace::Cw
            } else {
                wgpu::FrontFace::Ccw
            };

            let stencil_face = if key.stencil_test {
                wgpu::StencilFaceState {
                    compare: gl_cmp(key.stencil_func),
                    fail_op: gl_stencil_op(key.stencil_fail),
                    depth_fail_op: gl_stencil_op(key.stencil_zfail),
                    pass_op: gl_stencil_op(key.stencil_zpass),
                }
            } else {
                wgpu::StencilFaceState::IGNORE
            };

            let attrs = wgpu::vertex_attr_array![
                0 => Float32x4,
                1 => Float32x4,
                2 => Float32x4,
                3 => Float32x4,
                4 => Float32x4,
                5 => Float32x4,
                6 => Float32x4,
                7 => Float32,
            ];
            let vb_layout = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Nv2aGpuVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attrs,
            };

            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("hp2-nv2a-pipe"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_main"),
                    buffers: &[vb_layout],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend,
                        write_mask: wmask,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode,
                    front_face,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_fmt,
                    depth_write_enabled: key.depth_mask,
                    depth_compare: if key.depth_test {
                        if rev_z { gl_cmp_rev(key.depth_func) } else { gl_cmp(key.depth_func) }
                    } else {
                        wgpu::CompareFunction::Always
                    },
                    stencil: wgpu::StencilState {
                        front: stencil_face,
                        back: stencil_face,
                        read_mask: key.stencil_func_mask as u32,
                        write_mask: key.stencil_write_mask as u32,
                    },
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: msaa,
                    ..Default::default()
                },
                multiview: None,
                cache: None,
            })
        })
    }

    pub fn clear(&mut self, st: &Nv2aGpuState, param: u32, color: u32, zstencil: u32) {
        if st.color_base == 0 {
            return;
        }
        self.clears += 1;
        let (gw, gh) = target_size(st);
        let (rt_gw, rt_gh) = self.ensure_color_rt(st.color_base, gw, gh);
        let tw = self.px(rt_gw);
        let th = self.px(rt_gh);
        let clear_color = (param & 0xF0) != 0;
        let clear_z = (param & 0x01) != 0 && st.zeta_base != 0;
        let clear_s = (param & 0x02) != 0 && st.zeta_base != 0;
        let zbase = if st.zeta_base != 0 { st.zeta_base } else { st.color_base };
        self.ensure_depth_rt(zbase, tw, th);

        let z_clear_lin = if st.zmax <= 65535.0 {
            ((zstencil & 0xFFFF) as f32 / 65535.0).clamp(0.0, 1.0)
        } else {
            ((zstencil >> 8) as f32 / 16_777_215.0).clamp(0.0, 1.0)
        };
        let z_clear = if self.rev_z { 1.0 - z_clear_lin } else { z_clear_lin };
        let s_clear = zstencil & 0xFF;
        let col = unpack_clear(color, st.bpp);
        self.cmds.push(BatchCmd::Clear {
            rt_base: st.color_base,
            zbase,
            clear_color,
            col,
            clear_z,
            z: z_clear,
            clear_s,
            s: s_clear,
        });
    }

    pub fn draw(
        &mut self,
        st: &Nv2aGpuState,
        verts: &[Nv2aGpuVertex],
        indices: &[u32],
        decode: TexelDecoder,
    ) {
        if st.color_base == 0 || verts.is_empty() || indices.len() < 3 {
            return;
        }
        self.draws += 1;
        if self.prof_enabled {
            self.prof_draws += 1;
            for (vi, v) in verts.iter().enumerate() {
                if !v.pos[0].is_finite() || !v.pos[1].is_finite() || !v.pos[2].is_finite() || !v.pos[3].is_finite() || v.pos[3] <= 0.0 || v.pos[0].abs() > 100000.0 || v.pos[1].abs() > 100000.0 {
                    self.prof_bad_verts += 1;
                    if self.prof_draws >= 100 && self.prof_bad_verts <= 5 {
                        log::info!("[BADV] f={} draw={} v={vi} pos={:?} d0={:?}", self.flips, self.prof_draws, v.pos, v.d0);
                    }
                    break;
                }
            }
        }
        let (gw, gh) = target_size(st);
        let (rt_gw, rt_gh) = self.ensure_color_rt(st.color_base, gw, gh);
        let tw = self.px(rt_gw);
        let th = self.px(rt_gh);
        let zbase = if st.zeta_base != 0 { st.zeta_base } else { st.color_base };
        self.ensure_depth_rt(zbase, tw, th);

        let mut cb = DrawCB {
            vp: [
                rt_gw as f32,
                rt_gh as f32,
                if st.zmax > 0.0 { 1.0 / st.zmax } else { 1.0 / 16_777_215.0 },
                0.0,
            ],
            ctl: [st.rc.control, st.rc.stage_program, st.rc.final0, st.rc.final1],
            cw: [[0; 4]; 8],
            fac0: [[0.0; 4]; 8],
            fac1: [[0.0; 4]; 8],
            fin_c0: unpack_argb(st.rc.final_c0),
            fin_c1: unpack_argb(st.rc.final_c1),
            fogc: [
                (st.fog_color & 0xFF) as f32 / 255.0,
                ((st.fog_color >> 8) & 0xFF) as f32 / 255.0,
                ((st.fog_color >> 16) & 0xFF) as f32 / 255.0,
                (st.fog_color >> 24) as f32 / 255.0,
            ],
            misc: [
                if st.rc_seen != 0 { 1 } else { 0 },
                if st.alpha_test != 0 {
                    if st.alpha_func != 0 { st.alpha_func } else { 0x207 }
                } else {
                    0
                },
                st.alpha_ref,
                st.clip_plane_mode
                    | (0..4).fold(0, |bits, t| {
                        let tiles = self.stochastic_strength > 0.0
                            && st.tex[t].addr_u == 1
                            && st.tex[t].addr_v == 1
                            && repeats(verts, indices, t);
                        bits | (tiles as u32) << (16 + t)
                    }),
            ],
            tsz: [[1.0, 1.0, 0.0, 0.0]; 4],
            opts: [-0.5, if self.rev_z { 1.0 } else { 0.0 }, self.stochastic_strength, 0.0],
            look: [[0.0; 4]; 4],
            bump: st.tex.map(|t| t.bump),
        };
        for s in 0..8 {
            cb.cw[s] = [
                st.rc.color_icw[s],
                st.rc.alpha_icw[s],
                st.rc.color_ocw[s],
                st.rc.alpha_ocw[s],
            ];
            cb.fac0[s] = unpack_argb(st.rc.factor0[s]);
            cb.fac1[s] = unpack_argb(st.rc.factor1[s]);
        }

        let mut views = [
            self.white_view.clone(),
            self.white_view.clone(),
            self.white_view.clone(),
            self.white_view.clone(),
        ];
        let mut view_ids = [0u64; 4];
        for i in 0..4 {
            let mode = (st.rc.stage_program >> (i * 5)) & 31;
            let want = matches!(mode, 1..=3 | 6);
            let fallback = st.rc_seen == 0 && i == 0 && st.tex[0].valid != 0;
            if !want && !fallback {
                continue;
            }
            if let Some((vid, v, coord, look)) = self.get_texture_view(&st.tex[i], st.color_base, decode) {
                view_ids[i] = vid;
                views[i] = v;
                let force_a1 = if format_has_no_alpha(st.tex[i].color) { 1.0 } else { 0.0 };
                cb.look[i] = look;
                cb.tsz[i] = [coord[0], coord[1], 1.0, force_a1];
                if fallback && mode == 0 {
                    cb.ctl[1] |= 1;
                }
            }
        }
        for i in 0..4 {
            let _ = self.get_sampler(&st.tex[i]);
        }
        let s_keys = [
            SampKey { addr_u: st.tex[0].addr_u, addr_v: st.tex[0].addr_v, filter: st.tex[0].filter },
            SampKey { addr_u: st.tex[1].addr_u, addr_v: st.tex[1].addr_v, filter: st.tex[1].filter },
            SampKey { addr_u: st.tex[2].addr_u, addr_v: st.tex[2].addr_v, filter: st.tex[2].filter },
            SampKey { addr_u: st.tex[3].addr_u, addr_v: st.tex[3].addr_v, filter: st.tex[3].filter },
        ];

        // Trim the 0.5px left-edge overlap on HP2's tiled 2D backdrop strips
        // (0.5..256.5, 256.0..512.5, 512.0..640.5; see port/src/hle_hud.c) so
        // blended strips meet cleanly at scale > 1x without a 1px vertical seam.
        let mut patched_verts: Vec<Nv2aGpuVertex>;
        let verts_slice = if verts.len() == 4
            && indices.len() == 6
            && (verts[0].pos[3] - 1.0).abs() < 1e-3
            && (verts[0].pos[2] - verts[2].pos[2]).abs() < 1e-2
        {
            let min_x = verts.iter().fold(f32::INFINITY, |a, v| a.min(v.pos[0]));
            let max_x = verts.iter().fold(f32::NEG_INFINITY, |a, v| a.max(v.pos[0]));
            let min_y = verts.iter().fold(f32::INFINITY, |a, v| a.min(v.pos[1]));
            let max_y = verts.iter().fold(f32::NEG_INFINITY, |a, v| a.max(v.pos[1]));
            let is_tile_seam = ((min_x - 256.0).abs() < 0.05 || (min_x - 512.0).abs() < 0.05)
                && (max_x - min_x) >= 64.0
                && (max_y - min_y) >= 64.0;
            if is_tile_seam {
                patched_verts = verts.to_vec();
                for v in &mut patched_verts {
                    if (v.pos[0] - min_x).abs() < 0.05 {
                        v.pos[0] += 0.5;
                    }
                }
                &patched_verts[..]
            } else {
                verts
            }
        } else {
            verts
        };
        let tiles: Vec<_> = (0..4).filter(|t| cb.misc[3] >> (16 + t) & 1 != 0 && view_ids[*t] != 0).collect();
        let (mut apart, mut apart_indices) = std::mem::take(&mut self.apart);
        apart.clear();
        apart_indices.clear();
        let (verts_slice, indices) = if tiles.is_empty() {
            (verts_slice, indices)
        } else {
            // Each triangle with corners of its own, which all say what of it is inside its surface, in the third
            // coordinate: these stages leave that alone
            apart.extend(indices.iter().map(|i| verts_slice.get(*i as usize).copied().unwrap_or(Zeroable::zeroed())));
            apart_indices.extend(0..indices.len() as u32);
            for t in tiles {
                for (tri, inside) in apart.chunks_exact_mut(3).zip(self.rims.inside(verts, indices, t, view_ids[t])) {
                    tri.iter_mut().for_each(|v| v.tex[t][2] = inside as f32);
                }
            }
            (&apart[..], &apart_indices[..])
        };
        let t_buf = if self.prof_enabled { Some(std::time::Instant::now()) } else { None };
        let v_bytes = bytemuck::cast_slice(verts_slice);
        let i_bytes = bytemuck::cast_slice(indices);
        if self.ubuf_cpu.len() + CB_STRIDE > UBUF_CAP
            || self.vb_cpu.len() + v_bytes.len() + 2 * std::mem::size_of::<Nv2aGpuVertex>() > VB_CAP
            || self.ib_cpu.len() + i_bytes.len() > IB_CAP
        {
            self.flush();
        }
        let u_off = self.ubuf_cpu.len() as u32;
        self.ubuf_cpu.extend_from_slice(bytemuck::bytes_of(&cb));
        self.ubuf_cpu.resize(u_off as usize + CB_STRIDE, 0);
        // The shader tells a triangle's corners by the vertex's number
        let vertex = std::mem::size_of::<Nv2aGpuVertex>();
        self.vb_cpu.resize((self.vb_cpu.len() / vertex).next_multiple_of(3) * vertex, 0);
        let base_vert = (self.vb_cpu.len() / std::mem::size_of::<Nv2aGpuVertex>()) as i32;
        self.vb_cpu.extend_from_slice(v_bytes);
        let vert_count = verts_slice.len() as u32;
        let first_idx = (self.ib_cpu.len() / 4) as u32;
        self.ib_cpu.extend_from_slice(i_bytes);
        let idx_count = indices.len() as u32;
        // The lists `indices` may lie in go back for the next draw
        self.apart = (apart, apart_indices);

        let bg_key = BgKey { views: view_ids, samps: s_keys };
        if !self.bind_groups.contains_key(&bg_key) {
            let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.ubuf,
                            offset: 0,
                            size: std::num::NonZeroU64::new(std::mem::size_of::<DrawCB>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[0]) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[1]) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[2]) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&views[3]) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(self.samplers.get(&s_keys[0]).unwrap_or(&self.default_sampler)) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(self.samplers.get(&s_keys[1]).unwrap_or(&self.default_sampler)) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(self.samplers.get(&s_keys[2]).unwrap_or(&self.default_sampler)) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(self.samplers.get(&s_keys[3]).unwrap_or(&self.default_sampler)) },
                ],
            });
            self.bind_groups.insert(bg_key, bg);
        }
        if let Some(t_buf) = t_buf { self.prof_buf_us += t_buf.elapsed().as_micros() as u64; }

        let pk = PipeKey {
            blend_enable: st.blend_enable != 0,
            sf: st.blend_sfactor,
            df: st.blend_dfactor,
            eq: st.blend_equation,
            color_mask: st.color_mask,
            depth_test: st.depth_test != 0,
            depth_func: st.depth_func,
            depth_mask: st.depth_mask != 0,
            stencil_test: st.stencil_test != 0,
            stencil_func: st.stencil_func,
            stencil_write_mask: (st.stencil_write_mask & 0xFF) as u8,
            stencil_func_mask: (st.stencil_func_mask & 0xFF) as u8,
            stencil_fail: st.stencil_fail,
            stencil_zfail: st.stencil_zfail,
            stencil_zpass: st.stencil_zpass,
            cull_enable: st.cull_enable != 0,
            cull_face: st.cull_face,
            front_face: st.front_face,
        };
        let _ = self.get_pipeline(pk);
        let bcol = unpack_argb(st.blend_color);
        let sx = self.px(st.clip_x).min(tw);
        let sy = self.px(st.clip_y).min(th);
        let sw = self.px(st.clip_w.max(1)).min(tw.saturating_sub(sx));
        let sh = self.px(st.clip_h.max(1)).min(th.saturating_sub(sy));
        if sw == 0 || sh == 0 {
            return;
        }
        self.cmds.push(BatchCmd::Draw {
            rt_base: st.color_base,
            zbase,
            tw,
            th,
            sx,
            sy,
            sw,
            sh,
            pipe: pk,
            bg: bg_key,
            u_off,
            base_vert,
            vert_count,
            first_idx,
            idx_count,
            mesh: st.mesh,
            bcol,
            stencil_ref: st.stencil_ref & 0xFF,
        });
    }

    pub fn flip(&mut self, color_base: u32) {
        self.flips += 1;
        self.rims.next_frame();
        self.frame_id = self.frame_id.wrapping_add(1).max(1);
        self.latest_cb = color_base;
        let mut copy = None;
        let rt_size = self.color_rts.get(&color_base).map(|rt| (rt.gw, rt.gh));
        if let Some(rt) = self.color_rts.get(&color_base) {
            let cw = self.px(rt.gw).min(self.rt_w);
            let ch = self.px(rt.gh).min(self.rt_h);
            let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hp2-nv2a-flip"),
            });
            enc.copy_texture_to_texture(
                rt.tex.as_image_copy(),
                self.output_tex.as_image_copy(),
                wgpu::Extent3d { width: cw, height: ch, depth_or_array_layers: 1 },
            );
            copy = Some(enc);
        }
        self.hand_over(copy);
        if self.tween.is_some() {
            self.flip_tween(color_base, rt_size);
        }
        if std::mem::take(&mut self.new_output) {
            self.settle(); // the window goes over to it once it counts this flip: there has to be a picture in it
        }
        if let Ok(bdir) = std::env::var("HP2_BURST_DIR") {
            let start_f: u64 = std::env::var("HP2_BURST_START").ok().and_then(|s| s.parse().ok()).unwrap_or(580);
            let count: u64 = std::env::var("HP2_BURST_COUNT").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
            let step: u64 = std::env::var("HP2_BURST_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
            if self.flips >= start_f && self.flips < start_f + count && (self.flips - start_f) % step == 0 {
                let (w, h, rgba) = self.read_output_rgba();
                let mut ppm = Vec::with_capacity((w * h * 3 + 32) as usize);
                ppm.extend_from_slice(format!("P6\n{w} {h}\n255\n").as_bytes());
                for px in rgba.chunks_exact(4) {
                    ppm.extend_from_slice(&px[..3]);
                }
                let _ = std::fs::write(format!("{bdir}/f_{:04}.ppm", self.flips), &ppm);
            }
        }
        if let Ok(sdir) = std::env::var("HP2_SPIKE_DIR") {
            let start_f: u64 = std::env::var("HP2_SPIKE_START").ok().and_then(|s| s.parse().ok()).unwrap_or(580);
            let count: u64 = std::env::var("HP2_SPIKE_COUNT").ok().and_then(|s| s.parse().ok()).unwrap_or(1000);
            let max_d: u32 = std::env::var("HP2_SPIKE_MAX").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
            let every: u64 = std::env::var("HP2_SPIKE_EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
            if self.flips >= start_f && self.flips < start_f + count {
                let (w, h, rgba) = self.read_output_rgba();
                let mut rgb = Vec::with_capacity((w * h * 3) as usize);
                for px in rgba.chunks_exact(4) { rgb.extend_from_slice(&px[..3]); }
                let save = |path: String, w: u32, h: u32, buf: &[u8]| {
                    let mut ppm = Vec::with_capacity(buf.len() + 32);
                    ppm.extend_from_slice(format!("P6\n{w} {h}\n255\n").as_bytes());
                    ppm.extend_from_slice(buf);
                    let _ = std::fs::write(path, &ppm);
                };
                if every > 0 && (self.flips - start_f) % every == 0 {
                    save(format!("{sdir}/p_{:04}.ppm", self.flips), w, h, &rgb);
                }
                if !self.spike_prev.3.is_empty() && !self.spike_cur.3.is_empty() && self.spike_cur.3.len() == rgb.len() {
                    let diff_pct = |a: &[u8], b: &[u8]| -> (f64, f64) {
                        let (mut sum, mut hi, mut n) = (0u64, 0u64, 0u64);
                        for (pa, pb) in a.chunks_exact(3).zip(b.chunks_exact(3)) {
                            let d = pa[0].abs_diff(pb[0]).max(pa[1].abs_diff(pb[1])).max(pa[2].abs_diff(pb[2])) as u64;
                            sum += d;
                            if d > 28 { hi += 1; }
                            n += 1;
                        }
                        (sum as f64 / n.max(1) as f64, hi as f64 * 100.0 / n.max(1) as f64)
                    };
                    let (mpc, ppc) = diff_pct(&self.spike_prev.3, &self.spike_cur.3);
                    let (mcn, pcn) = diff_pct(&self.spike_cur.3, &rgb);
                    let (mpn, ppn) = diff_pct(&self.spike_prev.3, &rgb);
                    let spike = (ppc > 1.0 && pcn > 1.0 && ppn < ppc.min(pcn) * 0.6)
                        || (mpc > 8.0 && mcn > 8.0 && mpn < mpc.min(mcn) * 0.6);
                    if spike && self.spike_dumps < max_d {
                        self.spike_dumps += 1;
                        log::info!("[SPIKE] f={} pc=({mpc:.2},{ppc:.2}%) cn=({mcn:.2},{pcn:.2}%) pn=({mpn:.2},{ppn:.2}%) draws={} tex_up={}",
                            self.spike_cur.0, self.prof_draws, self.prof_tex_uploads);
                        save(format!("{sdir}/s{}_prev_{:04}.ppm", self.spike_dumps, self.spike_prev.0), w, h, &self.spike_prev.3);
                        save(format!("{sdir}/s{}_cur_{:04}.ppm", self.spike_dumps, self.spike_cur.0), w, h, &self.spike_cur.3);
                        save(format!("{sdir}/s{}_next_{:04}.ppm", self.spike_dumps, self.flips), w, h, &rgb);
                    }
                }
                self.spike_prev = std::mem::replace(&mut self.spike_cur, (self.flips, w, h, rgb));
            }
        }
        if self.prof_enabled {
            let total_ms = self.prof_last_flip.elapsed().as_secs_f64() * 1000.0;
            self.prof_last_flip = std::time::Instant::now();
            if self.flips >= 580 && self.flips % 30 == 0 {
                log::info!(
                    "[PROF] f={} total={total_ms:.1}ms draws={} tex_up={} evict={} bad_v={} | hash={:.1}ms up={:.1}ms buf+bg={:.1}ms pass={:.1}ms sub={:.1}ms | ntex={} npipes={}",
                    self.flips, self.prof_draws, self.prof_tex_uploads, self.prof_tex_evicts, self.prof_bad_verts,
                    self.prof_hash_us as f64 / 1000.0,
                    self.prof_upload_us as f64 / 1000.0,
                    self.prof_buf_us as f64 / 1000.0,
                    self.recorder.took[0].load(Relaxed) as f64 / 1000.0,
                    self.recorder.took[1].load(Relaxed) as f64 / 1000.0,
                    self.textures.len(),
                    self.pipelines.len(),
                );
            }
            self.prof_draws = 0;
            self.prof_tex_uploads = 0;
            self.prof_tex_evicts = 0;
            self.prof_bad_verts = 0;
            self.prof_hash_us = 0;
            self.prof_upload_us = 0;
            self.prof_buf_us = 0;
            self.recorder.took.iter().for_each(|t| t.store(0, Relaxed));
        }
    }

    /// Read back the latest flipped frame as tightly packed RGBA8888 `(w, h, rgba)`.
    pub fn read_output_rgba(&mut self) -> (u32, u32, Vec<u8>) {
        self.settle();
        let w = self.rt_w;
        let h = self.rt_h;
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hp2-nv2a-readback-enc"),
        });
        enc.copy_texture_to_buffer(
            self.output_tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row(w)),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit(std::iter::once(enc.finish()));
        let slice = self.readback_buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::Maintain::Wait);
        let rows = slice.get_mapped_range();
        let data = rows.chunks_exact(padded_row(w) as usize).flat_map(|r| &r[..w as usize * 4]).copied().collect();
        drop(rows);
        self.readback_buf.unmap();
        (w, h, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_decode(_t: &Nv2aTexture, _f: u32, _u: u32, _v: u32) -> Option<u32> {
        Some(0xFF_FF_80_40) // opaque orange-coral
    }

    #[test]
    fn only_textures_laid_out_over_and_over_repeat() {
        let sheet = |uv: [[f32; 2]; 3]| uv.map(|[u, v]| Nv2aGpuVertex { tex: [[u, v, 0.0, 1.0]; 4], ..Zeroable::zeroed() });
        assert!(repeats(&sheet([[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]]), &[0, 1, 2], 0));
        // A character's parts, some of them a few sheets along.
        let mut parts = sheet([[0.1, 0.1], [0.4, 0.1], [0.1, 0.5]]).to_vec();
        parts.extend(sheet([[3.1, 0.1], [3.4, 0.1], [3.1, 0.5]]));
        assert!(!repeats(&parts, &[0, 1, 2, 3, 4, 5], 0));
        // Three by three points, in two batches: only the middle one is not on the rim, once both are known
        let mut grid: Vec<Nv2aGpuVertex> = vec![Zeroable::zeroed(); 9];
        for (i, v) in grid.iter_mut().enumerate() {
            (v.tex[0][0], v.tex[0][1]) = ((i % 3) as f32, (i / 3) as f32);
        }
        let row = |from: u32| [from, from + 1].iter().flat_map(|a| [*a, a + 1, a + 3, a + 1, a + 4, a + 3]).collect::<Vec<_>>();
        let mut rims = Rims::default();
        for frame in 0..2 {
            for part in [0, 3] {
                let index = row(part);
                let inner = rims.inside(&grid, &index, 0, 1);
                let middles = |a: u32, b: u32| ![[0, 1], [1, 2], [0, 3], [3, 6], [2, 5], [5, 8], [6, 7], [7, 8]].contains(&[a.min(b), a.max(b)]);
                for (tri, inside) in index.chunks_exact(3).zip(inner) {
                    let [a, b, c] = [tri[0], tri[1], tri[2]];
                    let all = [a == 4, b == 4, c == 4, middles(a, b), middles(b, c), middles(c, a)];
                    let expected = all.iter().enumerate().fold(0, |bits, (i, x)| bits | (*x as u8) << i);
                    assert_eq!(inside, if frame == 1 { expected } else { 0 }, "frame {frame} {tri:?}");
                }
            }
            rims.next_frame();
            if frame == 0 {
                rims.inside = rims.done.recv().unwrap();
            }
        }
        // Ground in pieces of half a sheet
        let ground: Vec<_> = (0..40)
            .flat_map(|i| {
                let u = i as f32 * 0.5;
                sheet([[u, 0.0], [u + 0.5, 0.0], [u, 0.5]])
            })
            .collect();
        assert!(repeats(&ground, &(0..120).collect::<Vec<_>>(), 0));
    }

    fn base_state() -> Nv2aGpuState {
        Nv2aGpuState {
            color_base: 0x0100_0000,
            pitch: 640 * 4,
            bpp: 4,
            clip_x: 0,
            clip_y: 0,
            clip_w: 640,
            clip_h: 480,
            zeta_base: 0x0200_0000,
            zmax: 16_777_215.0,
            color_mask: 0x0101_0101,
            blend_enable: 0,
            blend_sfactor: 1,
            blend_dfactor: 0,
            blend_equation: 0x8006,
            blend_color: 0,
            depth_test: 0,
            depth_func: 0x207,
            depth_mask: 0,
            stencil_test: 0,
            stencil_write_mask: 0xFF,
            stencil_func: 0x207,
            stencil_ref: 0,
            stencil_func_mask: 0xFF,
            stencil_fail: 0x1E00,
            stencil_zfail: 0x1E00,
            stencil_zpass: 0x1E00,
            cull_enable: 0,
            cull_face: 0x0405,
            front_face: 0x0901,
            alpha_test: 0,
            alpha_func: 0x207,
            alpha_ref: 0,
            fog_color: 0,
            rc: Nv2aCombiner::default(),
            rc_seen: 0,
            clip_plane_mode: 0,
            tex: [Nv2aTexture::default(); 4],
            mesh: 0,
        }
    }

    #[test]
    fn format_classification_matches_d3d8_swizzle() {
        assert!(is_normalised(0x06)); // swizzled A8R8G8B8
        assert!(is_normalised(0x0C)); // DXT1
        assert!(!is_normalised(0x12)); // LIN_A8R8G8B8
        assert!(!is_normalised(0x1E)); // LIN_X8R8G8B8
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter"]
    fn a_stage_bends_its_picture_by_the_one_before() {
        let mut nv = Nv2aBackend::new_headless(1).expect("headless nv2a");
        let quad = |x0: f32, x1: f32, c: [f32; 4]| {
            [(x0, 0.0), (x1, 0.0), (x1, 480.0), (x0, 480.0)].map(|(x, y)| Nv2aGpuVertex {
                pos: [x, y, 0.5, 1.0],
                d0: c,
                d1: [0.0; 4],
                tex: [[x / 640.0, y / 480.0, 0.0, 1.0]; 4],
                fog: 1.0,
            })
        };
        // A picture, red on the left and green on the right, drawn aside as the washing machine's scene is
        let mut aside = base_state();
        aside.color_base = 0x0200_0000;
        aside.zeta_base = 0;
        (aside.pitch, aside.clip_w, aside.clip_h) = (512 * 4, 512, 256);
        nv.draw(&aside, &quad(0.0, 256.0, [1.0, 0.0, 0.0, 1.0]), &[0, 1, 2, 0, 2, 3], dummy_decode);
        nv.draw(&aside, &quad(256.0, 512.0, [0.0, 1.0, 0.0, 1.0]), &[0, 1, 2, 0, 2, 3], dummy_decode);
        // and shown through a stage that takes it 64/127 * 0.6 of its width further on
        let mut st = base_state();
        st.rc_seen = 1;
        st.rc.control = 1;
        st.rc.stage_program = 1 | 6 << 5;
        st.rc.color_icw[0] = (0x09 << 24) | (0x20 << 16);
        st.rc.color_ocw[0] = 0x0C << 4;
        st.rc.alpha_icw[0] = (0x20 << 24) | (0x20 << 16);
        st.rc.alpha_ocw[0] = 0x0C << 4;
        st.tex[0] = Nv2aTexture { offset: 0x0300_0000, width: 4, height: 4, pitch: 16, color: 0x06, valid: 1, ..Default::default() };
        st.tex[1] = Nv2aTexture {
            offset: aside.color_base, width: 512, height: 256, color: 0x06, valid: 1, bump: [0.6, 0.0, 0.0, 0.0],
            ..Default::default()
        };
        nv.draw(&st, &quad(0.0, 640.0, [1.0; 4]), &[0, 1, 2, 0, 2, 3], dummy_decode);
        nv.flip(st.color_base);
        let (w, _, data) = nv.read_output_rgba();
        let px = |x: u32, y: u32| data[((y * w + x) * 4) as usize..][..3].to_vec();
        assert_eq!((px(60, 10), px(200, 470), px(400, 470)), (vec![255, 0, 0], vec![0, 255, 0], vec![0, 255, 0]));
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter"]
    fn nv2a_backend_draws_solid_and_rev_subtract_quad() {
        let mut nv = Nv2aBackend::new_headless(1).expect("headless nv2a");
        let mut st = base_state();
        nv.clear(&st, 0xF1, 0xFF_20_40_60, 0xFFFF_FF00);
        let quad = [
            Nv2aGpuVertex { pos: [100.0, 100.0, 0.5, 1.0], d0: [1.0, 0.5, 0.25, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [540.0, 100.0, 0.5, 1.0], d0: [1.0, 0.5, 0.25, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [540.0, 380.0, 0.5, 1.0], d0: [1.0, 0.5, 0.25, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [100.0, 380.0, 0.5, 1.0], d0: [1.0, 0.5, 0.25, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
        ];
        nv.draw(&st, &quad, &[0, 1, 2, 0, 2, 3], dummy_decode);
        // Draw a small textured REV_SUBTRACT overlay quad in the center (dst - src).
        st.blend_enable = 1;
        st.blend_sfactor = 0x0302; // SRC_ALPHA
        st.blend_dfactor = 0x0001; // ONE
        st.blend_equation = 0x800B; // REV_SUBTRACT
        st.tex[0] = Nv2aTexture { offset: 0x0300_0000, width: 4, height: 4, pitch: 16, color: 0x06, valid: 1, ..Default::default() };
        let sub = [
            Nv2aGpuVertex { pos: [280.0, 200.0, 0.5, 1.0], d0: [0.5, 0.25, 0.0, 1.0], d1: [0.0; 4], tex: [[0.0, 0.0, 0.0, 1.0]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [360.0, 200.0, 0.5, 1.0], d0: [0.5, 0.25, 0.0, 1.0], d1: [0.0; 4], tex: [[1.0, 0.0, 0.0, 1.0]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [360.0, 280.0, 0.5, 1.0], d0: [0.5, 0.25, 0.0, 1.0], d1: [0.0; 4], tex: [[1.0, 1.0, 0.0, 1.0]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [280.0, 280.0, 0.5, 1.0], d0: [0.5, 0.25, 0.0, 1.0], d1: [0.0; 4], tex: [[0.0, 1.0, 0.0, 1.0]; 4], fog: 1.0 },
        ];
        nv.draw(&st, &sub, &[0, 1, 2, 0, 2, 3], dummy_decode);
        nv.flip(st.color_base);
        let (w, _h, data) = nv.read_output_rgba();
        let px = |x: u32, y: u32| -> [u8; 4] {
            let i = ((y * w + x) * 4) as usize;
            [data[i], data[i + 1], data[i + 2], data[i + 3]]
        };
        assert_eq!(px(10, 10), [0x20, 0x40, 0x60, 0xFF]); // clear
        assert_eq!(px(150, 150), [255, 128, 64, 255]); // solid quad
        // Center: dst=(255, 128, 64) - src=(128, 32, 0) = (128, 96, 64, 0)
        // because rc_seen==0 multiplies t[0]=(255,128,64,255) by d0=(0.5,0.25,0.0,1.0).
        let c = px(320, 240);
        assert!(
            (c[0] as i32 - 128).abs() <= 2
                && (c[1] as i32 - 96).abs() <= 2
                && (c[2] as i32 - 64).abs() <= 2,
            "center={c:?}"
        );

        // Now test a real NV2A register combiner stage (rc_seen=1):
        // Stage 0 RGB: R[12] = R[4] (d0) * R[1] (factor0), A: R[12].a = R[1].a.
        st.blend_enable = 0;
        st.rc_seen = 1;
        st.rc.control = 1; // 1 general combiner stage
        st.rc.stage_program = 0;
        st.rc.color_icw[0] = (0x04 << 24) | (0x01 << 16); // d0 * factor0 + 0 * 0
        st.rc.color_ocw[0] = 0x0C << 4; // ab -> R[12]
        st.rc.alpha_icw[0] = (0x11 << 24) | (0x20 << 16); // 0x11=factor0.a, 0x20=1-ZERO=ONE
        st.rc.alpha_ocw[0] = 0x0C << 4; // ab -> R[12].a
        st.rc.factor0[0] = 0xFF_80_FF_40; // (R=0.5, G=1.0, B=0.25, A=1.0)
        let rc_quad = [
            Nv2aGpuVertex { pos: [40.0, 40.0, 0.5, 1.0], d0: [1.0, 0.5, 1.0, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [90.0, 40.0, 0.5, 1.0], d0: [1.0, 0.5, 1.0, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [90.0, 90.0, 0.5, 1.0], d0: [1.0, 0.5, 1.0, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
            Nv2aGpuVertex { pos: [40.0, 90.0, 0.5, 1.0], d0: [1.0, 0.5, 1.0, 1.0], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 },
        ];
        nv.draw(&st, &rc_quad, &[0, 1, 2, 0, 2, 3], dummy_decode);
        nv.flip(st.color_base);
        let (w2, _h2, d2) = nv.read_output_rgba();
        let i = ((65 * w2 + 65) * 4) as usize;
        let rc_px = [d2[i], d2[i + 1], d2[i + 2], d2[i + 3]];
        // Expected: (1.0*0.5, 0.5*1.0, 1.0*0.25, 1.0) = (128, 128, 64, 255)
        assert!(
            (rc_px[0] as i32 - 128).abs() <= 2
                && (rc_px[1] as i32 - 128).abs() <= 2
                && (rc_px[2] as i32 - 64).abs() <= 2
                && rc_px[3] >= 253,
            "rc_px={rc_px:?}"
        );
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter"]
    fn a_fade_reaches_the_sides_and_near_things_stay_in_front() {
        let mut nv = Nv2aBackend::new_headless(1).expect("headless nv2a");
        assert!(nv.set_lines(1920));
        let mut st = base_state();
        let quad = |st: &Nv2aGpuState, nv: &mut Nv2aBackend, [x0, x1]: [f32; 2], z: f32, w: f32, d0: [f32; 4]| {
            let v = |x, y| Nv2aGpuVertex { pos: [x, y, z * 16_777_215.0, w], d0, d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 };
            nv.draw(st, &[v(x0, 0.0), v(x1, 0.0), v(x1, 480.0), v(x0, 480.0)], &[0, 1, 2, 0, 2, 3], dummy_decode);
        };
        nv.clear(&st, 0xF1, 0xFF_FF_FF_FF, 0xFFFF_FF00);
        quad(&st, &mut nv, [0.0, 640.0], 0.0, 1.0, [0.0, 0.0, 0.0, 1.0]);
        nv.flip(st.color_base);
        let (_, _, rgba) = nv.read_output_rgba();
        assert!(rgba.chunks_exact(4).all(|p| p[..3] == [0, 0, 0]), "the scene shows beside a black fade");

        // Seen through a near plane at 0.1: one thing 1.2 away on the left, one 3 away over the whole picture
        (st.depth_test, st.depth_mask, st.depth_func) = (1, 1, 0x203);
        nv.clear(&st, 0xF1, 0xFF_00_00_00, 0xFFFF_FF00);
        quad(&st, &mut nv, [0.0, 320.0], 1.0 - 0.1 / 1.2, 1.2, [1.0, 0.0, 0.0, 1.0]);
        quad(&st, &mut nv, [0.0, 640.0], 1.0 - 0.1 / 3.0, 3.0, [0.0, 1.0, 0.0, 1.0]);
        nv.flip(st.color_base);
        let (w, _, rgba) = nv.read_output_rgba();
        let at = |x: u32| rgba[((960 * w + x) * 4) as usize..][..2].to_vec();
        assert_eq!((at(600), at(2000)), (vec![255, 0], vec![0, 255]));
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter"]
    fn nv2a_supports_all_msaa_aniso_scale_combos() {
        let mut nv = Nv2aBackend::new_headless(1).expect("headless nv2a");
        nv.set_aniso(16);
        for msaa in [1u32, 2, 4] {
            nv.set_msaa(msaa);
            nv.set_stochastic(true, 65);
            let mut st = base_state();
            st.color_base = 0x0100_0000;
            st.zeta_base = 0x0200_0000;
            st.depth_test = 1;
            st.depth_mask = 1;
            st.depth_func = 0x203;
            nv.clear(&st, 0xF3, 0xFF10_2030, 0xFFFF_FF00);
            let v = |x: f32, y: f32| Nv2aGpuVertex {
                pos: [x, y, 8_000_000.0, 100.0],
                d0: [1.0, 0.5, 0.25, 1.0],
                d1: [0.0; 4],
                tex: [[0.0, 0.0, 0.0, 1.0]; 4],
                fog: 0.0,
            };
            let verts = [v(0.0, 0.0), v(640.0, 0.0), v(640.0, 480.0), v(0.0, 480.0)];
            nv.draw(&st, &verts, &[0, 1, 2, 0, 2, 3], dummy_decode);
            nv.flip(st.color_base);
            let (_, _, rgba) = nv.read_output_rgba();
            let mid = ((240 * 640 + 320) * 4) as usize;
            assert!(rgba[mid] > 200, "msaa={msaa} center R={}", rgba[mid]);
        }
        assert!(nv.set_lines(1920));
        nv.set_msaa(2);
        let mut st = base_state();
        st.color_base = 0x0100_0000;
        nv.clear(&st, 0xF0, 0xFF40_80C0, 0);
        nv.flip(st.color_base);
        let (w, h, rgba) = nv.read_output_rgba();
        assert_eq!((w, h), (2560, 1920));
        let mid = ((960 * 2560 + 1280) * 4) as usize;
        assert!(rgba[mid + 2] > 150, "4x msaa=2 B={}", rgba[mid + 2]);
    }
}
