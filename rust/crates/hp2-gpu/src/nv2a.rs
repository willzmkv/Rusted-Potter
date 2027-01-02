//! Hardware-accelerated NV2A renderer backed by `wgpu` (Vulkan on Linux).
//! Mirrors `src/kernel/nv2a_gpu.h` and `src/kernel/nv2a_gpu_d3d11.c`.

use crate::ao::{AoPipelines, AoSettings, AoTargets};
use bytemuck::{Pod, Zeroable};
use hp2_config::AoMode;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Relaxed, SeqCst}};
use std::sync::{Arc, Condvar, Mutex};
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

/// Non-position vertex attributes stored in vertex buffer slot 1 so tween only copies/blends positions.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct VertRest {
    d0: [f32; 4],
    d1: [f32; 4],
    tex: [[f32; 4]; 4],
    fog: f32,
}
const _: () = assert!(std::mem::size_of::<VertRest>() == 100);
const _: () = assert!(std::mem::size_of::<[f32; 4]>() == 16);

#[derive(Default)]
struct ChunkData {
    cmds: Vec<BatchCmd>,
    ubuf_cpu: Vec<u8>,
    pos_cpu: Vec<[f32; 4]>,
    rest_cpu: Vec<VertRest>,
    ib_cpu: Vec<u8>,
}

impl ChunkData {
    fn clear(&mut self) {
        self.cmds.clear();
        self.ubuf_cpu.clear();
        self.pos_cpu.clear();
        self.rest_cpu.clear();
        self.ib_cpu.clear();
    }
}

#[derive(Default)]
struct ChunkPool(Mutex<Vec<ChunkData>>);

impl ChunkPool {
    fn take(&self) -> ChunkData {
        let mut c = self.0.lock().ok().and_then(|mut v| v.pop()).unwrap_or_default();
        c.clear();
        c
    }
}

struct PooledChunk {
    inner: Option<ChunkData>,
    pool: Arc<ChunkPool>,
}

impl std::ops::Deref for PooledChunk {
    type Target = ChunkData;
    fn deref(&self) -> &ChunkData {
        self.inner.as_ref().unwrap()
    }
}

impl Drop for PooledChunk {
    fn drop(&mut self) {
        if let Some(c) = self.inner.take() {
            if let Ok(mut v) = self.pool.0.lock() {
                v.push(c);
            }
        }
    }
}

struct FrameChunk {
    data: Arc<PooledChunk>,
    job_seq: u64,
}

struct SharedChunkGpu {
    rest_buf: Arc<wgpu::Buffer>,
    ib_buf: Arc<wgpu::Buffer>,
}

#[derive(Default)]
struct SavedFrame {
    step_id: u64,
    /// Shared CPU chunks keeping `pos_cpu` alive with no copy.
    chunks: Vec<FrameChunk>,
    info: Vec<crate::tween::DrawInfo<u64>>,
    /// `(chunk_vec_idx, vert_start, vert_end)` for each draw.
    ranges: Vec<(u32, u32, u32)>,
}

impl SavedFrame {
    fn clear(&mut self) {
        self.step_id = 0;
        self.chunks.clear();
        self.info.clear();
        self.ranges.clear();
    }

    fn active_id(&self) -> Option<u64> {
        (!self.info.is_empty()).then_some(self.step_id)
    }
}

struct ReplayCmd {
    chunk_ri: u32,
    cmd: BatchCmd,
    pipe_idx: u32,
    bg_idx: u32,
}

struct ReplayDraw {
    chunk_ri: u32,
    v_start: u32,
    v_end: u32,
    draw_idx: u32,
}

struct ChunkLayout {
    chunk_idx: usize,
    job_seq: u64,
    /// Offset and length in vertices inside the tick's position buffer.
    v_off: usize,
    v_len: usize,
    u_off: usize,
    gpu: Option<SharedChunkGpu>,
}

const RING_LEN: usize = 8;
const LATE_RING_LEN: usize = 4;
/// Headroom added to each tick's target time so pictures finished off the drawer thread still land on time.
const TICK_DUE_LEAD: std::time::Duration = std::time::Duration::from_millis(10);
const TWEEN_UBUF_CAP: usize = 2 * UBUF_CAP;

/// Signals the tween thread when the Recorder has submitted a given job sequence number,
/// handing over the shared GPU buffers for `rest` and indices.
#[derive(Default)]
struct SubmitSignal {
    state: Mutex<(u64, bool, Vec<(u64, SharedChunkGpu)>)>,
    cv: Condvar,
}

impl SubmitSignal {
    fn mark(&self, seq: u64, gpu: Option<SharedChunkGpu>) {
        if let Ok(mut st) = self.state.lock() {
            if let Some(g) = gpu {
                st.2.push((seq, g));
            }
            if seq > st.0 {
                st.0 = seq;
                self.cv.notify_all();
            }
        }
    }

    fn close(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.1 = true;
            st.2.clear();
            self.cv.notify_all();
        }
    }

    fn clear_bufs(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.2.clear();
        }
    }

    /// Waits until `seq >= target` (or Recorder exits) and drains all shared GPU buffers with `seq <= target`.
    fn wait_take(&self, target: u64) -> Option<Vec<(u64, SharedChunkGpu)>> {
        let Ok(mut st) = self.state.lock() else { return None };
        while st.0 < target && !st.1 {
            st = match self.cv.wait(st) {
                Ok(g) => g,
                Err(_) => return None,
            };
        }
        if st.0 < target {
            return None;
        }
        let mut taken = Vec::new();
        let mut i = 0;
        while i < st.2.len() {
            if st.2[i].0 <= target {
                taken.push(st.2.swap_remove(i));
            } else {
                i += 1;
            }
        }
        Some(taken)
    }
}

#[derive(Default)]
struct TweenShared {
    tweens: AtomicU64,
    cuts: AtomicU64,
    gen: AtomicU64,
    /// Cumulative microseconds spent in `TweenWorker::process` (and step count) for profiling/tests.
    #[cfg(test)]
    took_us: AtomicU64,
    #[cfg(test)]
    steps: AtomicU64,
    submitted: SubmitSignal,
}

fn publish_frame(queue: &TweenQueue, gen_atom: &AtomicU64, gen: u64, frame: PublishedFrame) {
    if let Ok(mut q) = queue.lock() {
        if gen == gen_atom.load(SeqCst) {
            while q.len() >= 16 {
                q.pop_front();
            }
            q.push_back(frame);
        }
    }
}

fn scale_px(guest: u32, rt_h: u32) -> u32 {
    (guest * rt_h + 240) / 480
}

fn make_ring_slot(device: &wgpu::Device, w: u32, h: u32, label: &'static str) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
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
    (tex, view)
}

/// A draw's pipeline and bindings as one number: they are long, and looked up several times per draw and frame.
fn state_id(state: &impl std::hash::Hash) -> u64 {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(state)
}

struct TweenStep {
    step_id: u64,
    gen: u64,
    wait_seq: u64,
    now: std::time::Instant,
    rate: u32,
    skipped: bool,
    torn: bool,
    color_base: u32,
    rt_size: Option<(u32, u32)>,
    rt_w: u32,
    rt_h: u32,
    msaa: u32,
    output_tex: wgpu::Texture,
    chunks: Vec<FrameChunk>,
    pipes_reset: bool,
    bgs_reset: bool,
    new_pipes: Vec<(PipeKey, wgpu::RenderPipeline)>,
    new_bgs: Vec<(BgKey, wgpu::BindGroup)>,
}

struct TickSlot {
    pos_buf: wgpu::Buffer,
    belt: wgpu::util::StagingBelt,
    ao: AoTargets,
}

impl TickSlot {
    fn new(device: &wgpu::Device, need_bytes: usize) -> Self {
        let cap = need_bytes.next_power_of_two().max(POS_INIT);
        let pos_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-tween-pos"),
            size: cap as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pos_buf,
            belt: wgpu::util::StagingBelt::new(2 * 1024 * 1024),
            ao: AoTargets::default(),
        }
    }

    fn ensure_pos(&mut self, device: &wgpu::Device, need_bytes: usize) {
        if need_bytes > self.pos_buf.size() as usize {
            let cap = need_bytes.next_power_of_two().max(POS_INIT);
            self.pos_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("hp2-nv2a-tween-pos"),
                size: cap as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
    }
}

#[derive(Default)]
struct TweenTargets {
    priv_color: Option<(u32, u32, u32, CachedRt)>,
    priv_depth: Option<(u32, u32, u32, wgpu::Texture, wgpu::TextureView, Option<wgpu::TextureView>)>,
    ring: Vec<(wgpu::Texture, wgpu::TextureView)>,
    ring_size: (u32, u32),
    ring_next: usize,
}

impl TweenTargets {
    fn clear(&mut self) {
        self.priv_color = None;
        self.priv_depth = None;
        self.ring.clear();
        self.ring_size = (0, 0);
        self.ring_next = 0;
    }

    fn ensure_ring(&mut self, device: &wgpu::Device, rt_w: u32, rt_h: u32) {
        if self.ring.len() != RING_LEN || self.ring_size != (rt_w, rt_h) {
            self.ring.clear();
            for _ in 0..RING_LEN {
                self.ring.push(make_ring_slot(device, rt_w, rt_h, "hp2-nv2a-tween-out"));
            }
            self.ring_size = (rt_w, rt_h);
            self.ring_next = 0;
        }
    }

    fn next_ring_slot(&mut self, device: &wgpu::Device, rt_w: u32, rt_h: u32) -> (wgpu::Texture, wgpu::TextureView) {
        self.ensure_ring(device, rt_w, rt_h);
        let slot = self.ring[self.ring_next % RING_LEN].clone();
        self.ring_next = self.ring_next.wrapping_add(1);
        slot
    }

    fn ensure(
        &mut self,
        device: &wgpu::Device,
        depth_fmt: wgpu::TextureFormat,
        gw: u32,
        gh: u32,
        msaa: u32,
        rt_w: u32,
        rt_h: u32,
    ) -> (u32, u32, CachedRt, wgpu::TextureView, Option<wgpu::TextureView>) {
        let tw = scale_px(gw, rt_h);
        let th = scale_px(gh, rt_h);
        if !matches!(self.priv_color, Some((pw, ph, pm, _)) if pw == gw && ph == gh && pm == msaa) {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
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
            let (msaa_tex, msaa_view) = if msaa > 1 {
                let mt = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("hp2-nv2a-tween-rt-msaa"),
                    size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: msaa,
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
            self.priv_color = Some((gw, gh, msaa, CachedRt { view_id: 0, gw, gh, tex, view, _msaa_tex: msaa_tex, msaa_view }));
        }
        if !matches!(self.priv_depth, Some((dw, dh, dm, _, _, _)) if dw == tw && dh == th && dm == msaa) {
            let usage = if msaa == 1 {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            };
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hp2-nv2a-tween-depth"),
                size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: msaa,
                dimension: wgpu::TextureDimension::D2,
                format: depth_fmt,
                usage,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let depth_only = (msaa == 1).then(|| {
                tex.create_view(&wgpu::TextureViewDescriptor {
                    aspect: wgpu::TextureAspect::DepthOnly,
                    ..Default::default()
                })
            });
            self.priv_depth = Some((tw, th, msaa, tex, view, depth_only));
        }
        self.ensure_ring(device, rt_w, rt_h);
        let d = self.priv_depth.as_ref().unwrap();
        (tw, th, self.priv_color.as_ref().unwrap().3.clone(), d.4.clone(), d.5.clone())
    }
}

struct TweenWorker {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    depth_fmt: wgpu::TextureFormat,
    rev_z: bool,
    ao_pipes: Arc<AoPipelines>,
    ao_cfg: Arc<AtomicU64>,
    ao_proj: Arc<AtomicU64>,
    tween_queue: TweenQueue,
    shared: Arc<TweenShared>,
    epoch: std::time::Instant,
    clock: crate::tween::Clock,
    last_gen: u64,
    prev: SavedFrame,
    cur: SavedFrame,
    pipes: HashMap<PipeKey, wgpu::RenderPipeline, Quick>,
    bgs: HashMap<BgKey, wgpu::BindGroup, Quick>,
    ubuf: wgpu::Buffer,
    shared_belt: wgpu::util::StagingBelt,
    targets: TweenTargets,
    tick_slots: Vec<TickSlot>,
}

impl TweenWorker {
    fn run(mut self, work: std::sync::mpsc::Receiver<TweenStep>) {
        for step in work {
            #[cfg(test)]
            let t0 = std::time::Instant::now();
            self.process(step);
            #[cfg(test)]
            {
                self.shared.took_us.fetch_add(t0.elapsed().as_micros() as u64, Relaxed);
                self.shared.steps.fetch_add(1, Relaxed);
            }
        }
    }

    fn publish_output_copy(&mut self, step: &TweenStep, due: std::time::Instant) {
        if self.shared.submitted.wait_take(step.wait_seq).is_none() {
            return;
        }
        if step.gen != self.shared.gen.load(Acquire) {
            return;
        }
        let (ring_tex, ring_view) = self.targets.next_ring_slot(&self.device, step.rt_w, step.rt_h);
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hp2-nv2a-tween-copy"),
        });
        enc.copy_texture_to_texture(
            step.output_tex.as_image_copy(),
            ring_tex.as_image_copy(),
            wgpu::Extent3d { width: step.rt_w, height: step.rt_h, depth_or_array_layers: 1 },
        );
        self.queue.submit(std::iter::once(enc.finish()));
        publish_frame(
            &self.tween_queue,
            &self.shared.gen,
            step.gen,
            PublishedFrame { due, view: ring_view, width: step.rt_w, height: step.rt_h },
        );
    }

    fn process(&mut self, mut step: TweenStep) {
        let chunks = std::mem::take(&mut step.chunks);
        // Apply pipeline/bg deltas even if this step is stale, so caches stay aligned with the drawer.
        if step.pipes_reset {
            self.pipes.clear();
        }
        for (k, p) in step.new_pipes.drain(..) {
            self.pipes.insert(k, p);
        }
        if step.bgs_reset {
            self.bgs.clear();
        }
        for (k, b) in step.new_bgs.drain(..) {
            self.bgs.insert(k, b);
        }

        if step.gen != self.shared.gen.load(Acquire) {
            self.prev.clear();
            let _ = self.shared.submitted.wait_take(step.wait_seq);
            return;
        }
        if step.gen != self.last_gen {
            self.prev.clear();
            self.targets.clear();
            self.last_gen = step.gen;
        }

        self.clock.set_rate(step.rate);
        let ticks = self.clock.step(step.now.duration_since(self.epoch).as_secs_f64());
        let Some((rt_gw, rt_gh)) = step.rt_size else {
            self.prev.clear();
            let _ = self.shared.submitted.wait_take(step.wait_seq);
            return;
        };

        let mut layouts: Vec<ChunkLayout> = Vec::with_capacity(chunks.len());
        let mut replay_cmds: Vec<ReplayCmd> = Vec::new();
        let mut replay_draws: Vec<ReplayDraw> = Vec::new();
        let mut step_pipes: Vec<&wgpu::RenderPipeline> = Vec::new();
        let mut step_bgs: Vec<&wgpu::BindGroup> = Vec::new();
        let mut pipe_idx_map: HashMap<PipeKey, u32, Quick> = HashMap::default();
        let mut bg_idx_map: HashMap<BgKey, u32, Quick> = HashMap::default();
        let mut last_pipe: Option<(PipeKey, u32)> = None;
        let mut last_bg: Option<(BgKey, u32)> = None;
        let (mut total_u, mut total_v) = (0usize, 0usize);

        self.cur.clear();
        self.cur.step_id = step.step_id;

        for (chunk_idx, chunk) in chunks.iter().enumerate() {
            let data = &chunk.data;
            let chunk_start = replay_cmds.len();
            let chunk_ri = layouts.len() as u32;
            let u_base = total_u;
            for &cmd in &data.cmds {
                match cmd {
                    BatchCmd::Clear { rt_base, .. } if rt_base == step.color_base => {
                        replay_cmds.push(ReplayCmd { chunk_ri, cmd, pipe_idx: 0, bg_idx: 0 });
                    }
                    BatchCmd::Draw { rt_base, pipe, bg, base_vert, vert_count, idx_count, mesh, u_off, .. }
                        if rt_base == step.color_base =>
                    {
                        let pipe_idx = if let Some((_, li)) = last_pipe.filter(|&(lk, _)| lk == pipe) {
                            li
                        } else if let Some(&idx) = pipe_idx_map.get(&pipe) {
                            last_pipe = Some((pipe, idx));
                            idx
                        } else if let Some(p) = self.pipes.get(&pipe) {
                            let idx = step_pipes.len() as u32;
                            step_pipes.push(p);
                            pipe_idx_map.insert(pipe, idx);
                            last_pipe = Some((pipe, idx));
                            idx
                        } else {
                            continue;
                        };
                        let bg_idx = if let Some((_, li)) = last_bg.filter(|&(lk, _)| lk == bg) {
                            li
                        } else if let Some(&idx) = bg_idx_map.get(&bg) {
                            last_bg = Some((bg, idx));
                            idx
                        } else if let Some(b) = self.bgs.get(&bg) {
                            let idx = step_bgs.len() as u32;
                            step_bgs.push(b);
                            bg_idx_map.insert(bg, idx);
                            last_bg = Some((bg, idx));
                            idx
                        } else {
                            continue;
                        };
                        let v_start = base_vert as usize;
                        let v_end = v_start + vert_count as usize;
                        let pos_slice = &data.pos_cpu[v_start..v_end];
                        let first_pos = pos_slice.first().copied().unwrap_or([0.0; 4]);
                        let is_2d = crate::tween::draw_is_2d(pos_slice);
                        let draw_idx = self.cur.info.len() as u32;
                        self.cur.ranges.push((chunk_idx as u32, v_start as u32, v_end as u32));
                        self.cur.info.push(crate::tween::DrawInfo {
                            key: crate::tween::MatchKey { idx_count, vert_count, state: state_id(&(pipe, bg)) },
                            mesh,
                            first_pos,
                            is_2d,
                        });
                        replay_draws.push(ReplayDraw { chunk_ri, v_start: v_start as u32, v_end: v_end as u32, draw_idx });
                        let mut adjusted = cmd;
                        if let BatchCmd::Draw { u_off: ref mut off, .. } = adjusted {
                            *off = u_off + u_base as u32;
                        }
                        replay_cmds.push(ReplayCmd { chunk_ri, cmd: adjusted, pipe_idx, bg_idx });
                    }
                    _ => {}
                }
            }
            if replay_cmds.len() > chunk_start {
                let u_len = data.ubuf_cpu.len();
                let v_len = data.pos_cpu.len();
                layouts.push(ChunkLayout { chunk_idx, job_seq: chunk.job_seq, v_off: total_v, v_len, u_off: u_base, gpu: None });
                total_u = align_up(total_u + u_len, 256);
                total_v += v_len;
            }
        }

        let tick_due = |secs: f64| self.epoch + std::time::Duration::from_secs_f64(secs.max(0.0)) + TICK_DUE_LEAD;
        let action = crate::tween::step_action(
            self.prev.active_id(),
            step.step_id,
            step.torn,
            true,
            step.skipped,
            !layouts.is_empty(),
            !ticks.is_empty(),
        );
        match action {
            crate::tween::StepAction::Drop => {
                let _ = self.shared.submitted.wait_take(step.wait_seq);
            }
            crate::tween::StepAction::OutputCopy => {
                let due = if step.skipped || ticks.is_empty() {
                    std::time::Instant::now()
                } else {
                    tick_due(ticks[0].0)
                };
                self.publish_output_copy(&step, due);
            }
            crate::tween::StepAction::Plan => {
                let plan = {
                    let prev_pos: Vec<&[[f32; 4]]> = self
                        .prev
                        .ranges
                        .iter()
                        .map(|&(ci, s, e)| &self.prev.chunks[ci as usize].data.pos_cpu[s as usize..e as usize])
                        .collect();
                    let cur_pos: Vec<&[[f32; 4]]> = self
                        .cur
                        .ranges
                        .iter()
                        .map(|&(ci, s, e)| &chunks[ci as usize].data.pos_cpu[s as usize..e as usize])
                        .collect();
                    crate::tween::plan_frame(&self.prev.info, &prev_pos, &self.cur.info, &cur_pos, rt_gw as f32)
                };
                if plan.cut {
                    self.shared.cuts.fetch_add(1, Relaxed);
                    self.publish_output_copy(&step, tick_due(ticks[0].0));
                } else if total_u > self.ubuf.size() as usize {
                    log::warn!("[NV2A-GPU] tween uniform buffer full ({total_u} > {}); skipping step", self.ubuf.size());
                    self.publish_output_copy(&step, tick_due(ticks[0].0));
                    self.prev.clear();
                    return;
                } else {
                    let (tw, th, priv_color, priv_depth, priv_depth_only) =
                        self.targets.ensure(&self.device, self.depth_fmt, rt_gw, rt_gh, step.msaa, step.rt_w, step.rt_h);
                    let cw = tw.min(step.rt_w);
                    let ch = th.min(step.rt_h);
                    let total_v_bytes = total_v * std::mem::size_of::<[f32; 4]>();
                    let tick_targets: Vec<(std::time::Instant, f32, wgpu::Texture, wgpu::TextureView)> = ticks
                        .iter()
                        .map(|&(secs, t)| {
                            let (tex, view) = self.targets.next_ring_slot(&self.device, step.rt_w, step.rt_h);
                            (tick_due(secs), t, tex, view)
                        })
                        .collect();
                    while self.tick_slots.len() < tick_targets.len() {
                        self.tick_slots.push(TickSlot::new(&self.device, total_v_bytes));
                    }
                    for slot in &mut self.tick_slots[..tick_targets.len()] {
                        slot.ensure_pos(&self.device, total_v_bytes);
                    }

                    // Upload uniform data once per step; `rest` and indices reuse the Recorder's GPU buffers.
                    let mut shared_up = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("hp2-nv2a-tween-shared"),
                    });
                    for cl in &layouts {
                        let ubuf_cpu = &chunks[cl.chunk_idx].data.ubuf_cpu;
                        if let Some(size) = wgpu::BufferSize::new(ubuf_cpu.len() as u64) {
                            self.shared_belt
                                .write_buffer(&mut shared_up, &self.ubuf, cl.u_off as u64, size, &self.device)
                                .copy_from_slice(ubuf_cpu);
                        }
                    }
                    self.shared_belt.finish();
                    let shared_cb = shared_up.finish();

                    let drained = self.shared.submitted.wait_take(step.wait_seq);
                    let Some(mut gpu_list) = drained else {
                        drop(shared_cb);
                        self.shared_belt.recall();
                        self.prev.clear();
                        return;
                    };
                    if step.gen != self.shared.gen.load(Acquire) {
                        drop(shared_cb);
                        self.shared_belt.recall();
                        self.prev.clear();
                        return;
                    }
                    for cl in &mut layouts {
                        if let Some(pos) = gpu_list.iter().position(|(seq, _)| *seq == cl.job_seq) {
                            cl.gpu = Some(gpu_list.swap_remove(pos).1);
                        }
                    }
                    if layouts.iter().any(|cl| cl.gpu.is_none()) {
                        drop(shared_cb);
                        self.shared_belt.recall();
                        self.prev.clear();
                        return;
                    }
                    drop(gpu_list);

                    let ctx = TickCtx {
                        device: &self.device,
                        queue: &self.queue,
                        rev_z: self.rev_z,
                        ao_pipes: &self.ao_pipes,
                        ao_cfg: unpack_ao(self.ao_cfg.load(Relaxed), self.ao_proj.load(Relaxed)),
                        priv_color: &priv_color,
                        priv_depth: &priv_depth,
                        priv_depth_only: priv_depth_only.as_ref(),
                        cw,
                        ch,
                        chunks: &chunks,
                        layouts: &layouts,
                        replay_cmds: &replay_cmds,
                        replay_draws: &replay_draws,
                        total_v_bytes,
                        step_pipes: &step_pipes,
                        step_bgs: &step_bgs,
                        prev: &self.prev,
                        cur: &self.cur,
                        plan: &plan,
                    };
                    let encoded: Vec<(std::time::Instant, wgpu::TextureView, [wgpu::CommandBuffer; 3])> =
                        if tick_targets.len() == 1 {
                            let (due, blend_t, ref ring_tex, ref ring_view) = tick_targets[0];
                            let cbs = encode_tick(&ctx, &mut self.tick_slots[0], blend_t, ring_tex);
                            vec![(due, ring_view.clone(), cbs)]
                        } else {
                            let (first_slot, rest_slots) = self.tick_slots[..tick_targets.len()].split_at_mut(1);
                            let (first_t, rest_t) = tick_targets.split_at(1);
                            std::thread::scope(|s| {
                                let handles: Vec<_> = rest_slots
                                    .iter_mut()
                                    .zip(rest_t)
                                    .map(|(slot, &(due, blend_t, ref ring_tex, ref ring_view))| {
                                        let ctx = &ctx;
                                        s.spawn(move || {
                                            let cbs = encode_tick(ctx, slot, blend_t, ring_tex);
                                            (due, ring_view.clone(), cbs)
                                        })
                                    })
                                    .collect();
                                let (due, blend_t, ref ring_tex, ref ring_view) = first_t[0];
                                let mut out = Vec::with_capacity(tick_targets.len());
                                out.push((due, ring_view.clone(), encode_tick(&ctx, &mut first_slot[0], blend_t, ring_tex)));
                                for h in handles {
                                    out.push(h.join().expect("tween tick worker panicked"));
                                }
                                out
                            })
                        };

                    if step.gen == self.shared.gen.load(Acquire) {
                        let mut shared_cb = Some(shared_cb);
                        for (due, view, [up_cb, pass_cb, copy_cb]) in encoded {
                            if let Some(scb) = shared_cb.take() {
                                self.queue.submit([scb, up_cb, pass_cb, copy_cb]);
                            } else {
                                self.queue.submit([up_cb, pass_cb, copy_cb]);
                            }
                            publish_frame(
                                &self.tween_queue,
                                &self.shared.gen,
                                step.gen,
                                PublishedFrame { due, view, width: step.rt_w, height: step.rt_h },
                            );
                            self.shared.tweens.fetch_add(1, Relaxed);
                        }
                    } else {
                        drop(shared_cb);
                        drop(encoded);
                    }
                    self.shared_belt.recall();
                    for slot in &mut self.tick_slots[..tick_targets.len()] {
                        slot.belt.recall();
                    }
                }
            }
        }

        if crate::tween::next_prev_id(step.step_id, step.torn, true, !self.cur.info.is_empty()).is_some() {
            self.cur.chunks = chunks;
            std::mem::swap(&mut self.prev, &mut self.cur);
            self.cur.clear();
        } else {
            self.prev.clear();
        }
    }
}

struct TickCtx<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    rev_z: bool,
    ao_pipes: &'a AoPipelines,
    ao_cfg: AoSettings,
    priv_color: &'a CachedRt,
    priv_depth: &'a wgpu::TextureView,
    priv_depth_only: Option<&'a wgpu::TextureView>,
    cw: u32,
    ch: u32,
    chunks: &'a [FrameChunk],
    layouts: &'a [ChunkLayout],
    replay_cmds: &'a [ReplayCmd],
    replay_draws: &'a [ReplayDraw],
    total_v_bytes: usize,
    step_pipes: &'a [&'a wgpu::RenderPipeline],
    step_bgs: &'a [&'a wgpu::BindGroup],
    prev: &'a SavedFrame,
    cur: &'a SavedFrame,
    plan: &'a crate::tween::FramePlan,
}

fn encode_tick(ctx: &TickCtx<'_>, slot: &mut TickSlot, blend_t: f32, ring_tex: &wgpu::Texture) -> [wgpu::CommandBuffer; 3] {
    let mut up_enc = ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("hp2-nv2a-tween-up"),
    });
    if let Some(size) = wgpu::BufferSize::new(ctx.total_v_bytes as u64) {
        // Write blended positions straight into mapped staging memory, in order, with no readback.
        let mut mapped = slot.belt.write_buffer(&mut up_enc, &slot.pos_buf, 0, size, ctx.device);
        let dst: &mut [[f32; 4]] = bytemuck::cast_slice_mut(&mut mapped);
        let mut cursor = 0usize;
        let mut rd_idx = 0usize;
        for (ci, cl) in ctx.layouts.iter().enumerate() {
            let src_pos = &ctx.chunks[cl.chunk_idx].data.pos_cpu;
            let mut local_cursor = 0usize;
            while rd_idx < ctx.replay_draws.len() && ctx.replay_draws[rd_idx].chunk_ri as usize == ci {
                let rd = &ctx.replay_draws[rd_idx];
                let (ls, le) = (rd.v_start as usize, rd.v_end as usize);
                if ls > local_cursor {
                    let gap = ls - local_cursor;
                    dst[cursor..cursor + gap].copy_from_slice(&src_pos[local_cursor..ls]);
                    cursor += gap;
                }
                let di = rd.draw_idx as usize;
                let count = le - ls;
                let out_slice = &mut dst[cursor..cursor + count];
                let to = &src_pos[ls..le];
                match (ctx.plan.matches[di], ctx.plan.camera.as_ref()) {
                    (Some(pi), _) => {
                        let (pci, ps, pe) = ctx.prev.ranges[pi];
                        let from = &ctx.prev.chunks[pci as usize].data.pos_cpu[ps as usize..pe as usize];
                        if ctx.prev.info[pi].is_2d && ctx.cur.info[di].is_2d {
                            crate::tween::blend_2d_slice(from, to, out_slice, blend_t);
                        } else {
                            crate::tween::blend_3d_slice(from, to, out_slice, blend_t);
                        }
                    }
                    (None, Some(m)) if !ctx.cur.info[di].is_2d => {
                        crate::tween::blend_camera_slice(m, to, out_slice, blend_t);
                    }
                    _ => out_slice.copy_from_slice(to),
                }
                cursor += count;
                local_cursor = le;
                rd_idx += 1;
            }
            if local_cursor < src_pos.len() {
                let tail = src_pos.len() - local_cursor;
                dst[cursor..cursor + tail].copy_from_slice(&src_pos[local_cursor..]);
                cursor += tail;
            }
        }
        debug_assert_eq!(cursor * std::mem::size_of::<[f32; 4]>(), ctx.total_v_bytes);
    }
    slot.belt.finish();

    let mut pass_enc = ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("hp2-nv2a-tween-pass"),
    });
    let (cview, resolve_target) = if let Some(ref mv) = ctx.priv_color.msaa_view {
        (mv, Some(&ctx.priv_color.view))
    } else {
        (&ctx.priv_color.view, None)
    };
    let mut i = 0;
    while i < ctx.replay_cmds.len() {
        let first = &ctx.replay_cmds[i];
        let (rt_base, zbase, c_ops, d_ops, s_ops) = match first.cmd {
            BatchCmd::Clear { rt_base, zbase, clear_color, col, clear_z, z, clear_s, s } => {
                i += 1;
                (
                    rt_base,
                    zbase,
                    wgpu::Operations {
                        load: if clear_color {
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: col[0] as f64, g: col[1] as f64, b: col[2] as f64, a: col[3] as f64,
                            })
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                    wgpu::Operations { load: if clear_z { wgpu::LoadOp::Clear(z) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
                    wgpu::Operations { load: if clear_s { wgpu::LoadOp::Clear(s) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
                )
            }
            BatchCmd::Draw { rt_base, zbase, .. } => (
                rt_base,
                zbase,
                wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            ),
        };
        let mut pass = pass_enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hp2-nv2a-tween"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: cview, resolve_target, ops: c_ops })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: ctx.priv_depth,
                depth_ops: Some(d_ops),
                stencil_ops: Some(s_ops),
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
        });
        let mut last_vp = (0u32, 0u32);
        let mut last_sc = (u32::MAX, u32::MAX, 0u32, 0u32);
        let mut last_pipe: Option<u32> = None;
        let mut last_chunk: Option<u32> = None;
        while i < ctx.replay_cmds.len() {
            let rc = &ctx.replay_cmds[i];
            if let BatchCmd::Draw {
                rt_base: drt, zbase: dz, tw, th, sx, sy, sw, sh,
                u_off, base_vert, first_idx, idx_count, bcol, stencil_ref, ..
            } = rc.cmd {
                if drt != rt_base || dz != zbase { break; }
                if last_chunk != Some(rc.chunk_ri) {
                    let cl = &ctx.layouts[rc.chunk_ri as usize];
                    let gpu = cl.gpu.as_ref().unwrap();
                    let p_start = (cl.v_off * 16) as u64;
                    let p_end = ((cl.v_off + cl.v_len) * 16) as u64;
                    pass.set_vertex_buffer(0, slot.pos_buf.slice(p_start..p_end));
                    pass.set_vertex_buffer(1, gpu.rest_buf.slice(..));
                    pass.set_index_buffer(gpu.ib_buf.slice(..), wgpu::IndexFormat::Uint32);
                    last_chunk = Some(rc.chunk_ri);
                }
                if last_vp != (tw, th) {
                    pass.set_viewport(0.0, 0.0, tw as f32, th as f32, 0.0, 1.0);
                    last_vp = (tw, th);
                }
                if last_sc != (sx, sy, sw, sh) {
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    last_sc = (sx, sy, sw, sh);
                }
                if last_pipe != Some(rc.pipe_idx) {
                    pass.set_pipeline(ctx.step_pipes[rc.pipe_idx as usize]);
                    last_pipe = Some(rc.pipe_idx);
                }
                pass.set_stencil_reference(stencil_ref);
                pass.set_blend_constant(wgpu::Color {
                    r: bcol[0] as f64, g: bcol[1] as f64, b: bcol[2] as f64, a: bcol[3] as f64,
                });
                pass.set_bind_group(0, ctx.step_bgs[rc.bg_idx as usize], &[u_off]);
                pass.draw_indexed(first_idx..first_idx + idx_count, base_vert, 0..1);
                i += 1;
            } else {
                break;
            }
        }
    }

    if ctx.ao_cfg.mode != AoMode::Off {
        if let Some(dview) = ctx.priv_depth_only {
            slot.ao.encode(
                ctx.device,
                ctx.queue,
                ctx.ao_pipes,
                &mut pass_enc,
                &ctx.priv_color.view,
                dview,
                ctx.cw,
                ctx.ch,
                ctx.rev_z,
                ctx.ao_cfg,
            );
        }
    }

    let mut copy_enc = ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("hp2-nv2a-tween-blit"),
    });
    copy_enc.copy_texture_to_texture(
        ctx.priv_color.tex.as_image_copy(),
        ring_tex.as_image_copy(),
        wgpu::Extent3d { width: ctx.cw, height: ctx.ch, depth_or_array_layers: 1 },
    );
    [up_enc.finish(), pass_enc.finish(), copy_enc.finish()]
}

struct TweenState {
    rate: u32,
    step_id: u64,
    last_flip: Option<std::time::Instant>,
    ubuf: wgpu::Buffer,
    cur_chunks: Vec<FrameChunk>,
    pipes_reset: bool,
    bgs_reset: bool,
    pending_pipes: Vec<(PipeKey, wgpu::RenderPipeline)>,
    pending_bgs: Vec<(BgKey, wgpu::BindGroup)>,
    /// Some of this frame's draws were forgotten: a picture made of the rest would lack them.
    torn: bool,
    late_ring: Vec<(wgpu::Texture, wgpu::TextureView)>,
    late_ring_size: (u32, u32),
    late_ring_next: usize,
    to: std::sync::mpsc::SyncSender<TweenStep>,
}

impl TweenState {
    #[allow(clippy::too_many_arguments)]
    fn new(
        rate: u32,
        device: Arc<wgpu::Device>,
        queue: Arc<wgpu::Queue>,
        depth_fmt: wgpu::TextureFormat,
        rev_z: bool,
        ao_pipes: Arc<AoPipelines>,
        ao_cfg: Arc<AtomicU64>,
        ao_proj: Arc<AtomicU64>,
        tween_queue: TweenQueue,
        shared: Arc<TweenShared>,
        initial_pipes: Vec<(PipeKey, wgpu::RenderPipeline)>,
    ) -> Self {
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-tween-ubuf"),
            size: TWEEN_UBUF_CAP as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (to, work) = std::sync::mpsc::sync_channel::<TweenStep>(1);
        let last_gen = shared.gen.load(Acquire);
        let worker = TweenWorker {
            device,
            queue,
            depth_fmt,
            rev_z,
            ao_pipes,
            ao_cfg,
            ao_proj,
            tween_queue,
            shared,
            epoch: std::time::Instant::now(),
            clock: crate::tween::Clock::new(rate),
            last_gen,
            prev: SavedFrame::default(),
            cur: SavedFrame::default(),
            pipes: HashMap::default(),
            bgs: HashMap::default(),
            ubuf: ubuf.clone(),
            shared_belt: wgpu::util::StagingBelt::new(2 * 1024 * 1024),
            targets: TweenTargets::default(),
            tick_slots: Vec::new(),
        };
        let _ = std::thread::Builder::new().name("tween".into()).spawn(move || worker.run(work));
        Self {
            rate,
            step_id: 0,
            last_flip: None,
            ubuf,
            cur_chunks: Vec::new(),
            pipes_reset: true,
            bgs_reset: true,
            pending_pipes: initial_pipes,
            pending_bgs: Vec::new(),
            torn: true,
            late_ring: Vec::new(),
            late_ring_size: (0, 0),
            late_ring_next: 0,
            to,
        }
    }

    fn reset_bgs(&mut self) {
        self.bgs_reset = true;
        self.pending_bgs.clear();
    }

    fn reset_pipes(&mut self) {
        self.pipes_reset = true;
        self.pending_pipes.clear();
    }

    fn forget_frames(&mut self) {
        self.torn = true;
        self.cur_chunks.clear();
    }

    fn drop_targets(&mut self) {
        self.late_ring.clear();
        self.late_ring_size = (0, 0);
        self.late_ring_next = 0;
    }

    fn next_late_slot(&mut self, device: &wgpu::Device, w: u32, h: u32) -> (wgpu::Texture, wgpu::TextureView) {
        if self.late_ring.len() != LATE_RING_LEN || self.late_ring_size != (w, h) {
            self.late_ring.clear();
            for _ in 0..LATE_RING_LEN {
                self.late_ring.push(make_ring_slot(device, w, h, "hp2-nv2a-late-out"));
            }
            self.late_ring_size = (w, h);
            self.late_ring_next = 0;
        }
        let slot = self.late_ring[self.late_ring_next % LATE_RING_LEN].clone();
        self.late_ring_next = self.late_ring_next.wrapping_add(1);
        slot
    }
}

fn pack_ao(mode: AoMode, strength_pct: u32) -> u64 {
    let m = match mode {
        AoMode::Off => 0u64,
        AoMode::Ssao => 1,
        AoMode::Hbao => 2,
        AoMode::HbaoPlus => 3,
    };
    m | ((strength_pct.min(100) as u64) << 32)
}

fn pack_ao_proj(aspect: f32, tan_half_fov: f32) -> u64 {
    (aspect.to_bits() as u64) | ((tan_half_fov.to_bits() as u64) << 32)
}

fn unpack_ao(v: u64, proj: u64) -> AoSettings {
    let mode = match v & 0xFFFF_FFFF {
        1 => AoMode::Ssao,
        2 => AoMode::Hbao,
        3 => AoMode::HbaoPlus,
        _ => AoMode::Off,
    };
    let (aspect, tan_half_fov) = if proj == 0 {
        (4.0 / 3.0, 0.5205)
    } else {
        (f32::from_bits(proj as u32), f32::from_bits((proj >> 32) as u32))
    };
    AoSettings { mode, strength: ((v >> 32) as u32).min(100) as f32 / 100.0, aspect, tan_half_fov }
}

struct AoJob {
    zbase: u32,
    out_view: wgpu::TextureView,
    color_w: u32,
    color_h: u32,
    depth_w: u32,
    depth_h: u32,
    cfg: AoSettings,
}

type DepthRt = (u32, u32, wgpu::Texture, wgpu::TextureView, Option<wgpu::TextureView>);

/// What was drawn between two flushes, with all it is drawn with.
#[derive(Default)]
struct Job {
    data: Option<Arc<PooledChunk>>,
    color_rts: HashMap<u32, CachedRt, Quick>,
    depth_rts: HashMap<u32, DepthRt, Quick>,
    pipelines: HashMap<PipeKey, wgpu::RenderPipeline, Quick>,
    bind_groups: HashMap<BgKey, wgpu::BindGroup, Quick>,
    /// Goes before the draws, and after them.
    enc: Option<wgpu::CommandEncoder>,
    after: Option<wgpu::CommandEncoder>,
    ao: Option<AoJob>,
    publish: Option<(u64, PublishedFrame)>,
    signal_seq: Option<u64>,
    done: Option<std::sync::mpsc::Sender<()>>,
}

fn take_shared_buf(
    pool: &mut Vec<Arc<wgpu::Buffer>>,
    device: &wgpu::Device,
    need: usize,
    init: usize,
    usage: wgpu::BufferUsages,
    label: &'static str,
) -> Arc<wgpu::Buffer> {
    // Free = only the pool holds it; queue submission order makes overwriting safe.
    if let Some(idx) = pool.iter().position(|b| Arc::strong_count(b) == 1 && b.size() as usize >= need) {
        return Arc::clone(&pool[idx]);
    }
    let cap = need.next_power_of_two().max(init);
    let buf = Arc::new(device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: cap as u64,
        usage,
        mapped_at_creation: false,
    }));
    if let Some(idx) = pool.iter().position(|b| Arc::strong_count(b) == 1) {
        pool[idx] = Arc::clone(&buf);
    } else {
        pool.push(Arc::clone(&buf));
    }
    buf
}

/// Turns the draws into the GPU's commands, on a thread of its own: a heavy frame takes too long to be drawn and
/// recorded one after the other.
struct Recorder {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    ubuf: wgpu::Buffer,
    pos_buf: wgpu::Buffer,
    rest_pool: Vec<Arc<wgpu::Buffer>>,
    ib_pool: Vec<Arc<wgpu::Buffer>>,
    belt: wgpu::util::StagingBelt,
    rev_z: bool,
    ao_pipes: Arc<AoPipelines>,
    ao_targets: AoTargets,
    tween_queue: TweenQueue,
    tween_shared: Arc<TweenShared>,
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

struct CloseOnDrop(Arc<TweenShared>);

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        self.0.submitted.close();
    }
}

impl Recorder {
    fn start(mut self) -> RecorderHandle {
        let (to, jobs) = std::sync::mpsc::sync_channel::<Job>(1);
        let (give, back) = std::sync::mpsc::channel();
        let took = Arc::clone(&self.took);
        std::thread::spawn(move || {
            let _close = CloseOnDrop(Arc::clone(&self.tween_shared));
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
        let data = job.data.take();
        let mut gpu_out: Option<SharedChunkGpu> = None;
        if let Some(ref d) = data {
            let pos_bytes = bytemuck::cast_slice::<[f32; 4], u8>(&d.pos_cpu);
            let rest_bytes = bytemuck::cast_slice::<VertRest, u8>(&d.rest_cpu);
            if pos_bytes.len() > self.pos_buf.size() as usize {
                let cap = pos_bytes.len().next_power_of_two().max(POS_INIT);
                self.pos_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("hp2-nv2a-pos"),
                    size: cap as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            let rest_buf = take_shared_buf(
                &mut self.rest_pool,
                &self.device,
                rest_bytes.len(),
                REST_INIT,
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                "hp2-nv2a-rest",
            );
            let ib_buf = take_shared_buf(
                &mut self.ib_pool,
                &self.device,
                d.ib_cpu.len(),
                IB_INIT,
                wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                "hp2-nv2a-ib",
            );
            for (to, from) in [
                (&self.ubuf, d.ubuf_cpu.as_slice()),
                (&self.pos_buf, pos_bytes),
                (&*rest_buf, rest_bytes),
                (&*ib_buf, d.ib_cpu.as_slice()),
            ] {
                if let Some(size) = wgpu::BufferSize::new(from.len() as u64) {
                    self.belt.write_buffer(&mut up, to, 0, size, &self.device).copy_from_slice(from);
                }
            }
            if !d.cmds.is_empty() {
                gpu_out = Some(SharedChunkGpu { rest_buf, ib_buf });
            }
        }
        self.belt.finish();
        let t_pass = std::time::Instant::now();
        if let (Some(ref d), Some(ref gpu)) = (&data, &gpu_out) {
            let mut enc = job.enc.take().unwrap_or_else(|| {
                self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("hp2-nv2a-frame"),
                })
            });
            let mut i = 0;
            while i < d.cmds.len() {
                match d.cmds[i] {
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
                        let mut last_vp = (0u32, 0u32);
                        let mut last_sc = (u32::MAX, u32::MAX, 0u32, 0u32);
                        let mut last_pipe: Option<PipeKey> = None;
                        pass.set_vertex_buffer(0, self.pos_buf.slice(..));
                        pass.set_vertex_buffer(1, gpu.rest_buf.slice(..));
                        pass.set_index_buffer(gpu.ib_buf.slice(..), wgpu::IndexFormat::Uint32);
                        // Fold consecutive draws targeting the same (rt_base, zbase) into this pass.
                        while i < d.cmds.len() {
                            if let BatchCmd::Draw {
                                rt_base: drt, zbase: dz, tw, th, sx, sy, sw, sh,
                                pipe, bg, u_off, base_vert, first_idx, idx_count, bcol, stencil_ref, ..
                            } = d.cmds[i] {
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
                        pass.set_vertex_buffer(0, self.pos_buf.slice(..));
                        pass.set_vertex_buffer(1, gpu.rest_buf.slice(..));
                        pass.set_index_buffer(gpu.ib_buf.slice(..), wgpu::IndexFormat::Uint32);
                        while i < d.cmds.len() {
                            if let BatchCmd::Draw {
                                rt_base: drt, zbase: dz, tw, th, sx, sy, sw, sh,
                                pipe, bg, u_off, base_vert, first_idx, idx_count, bcol, stencil_ref, ..
                            } = d.cmds[i] {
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
        }
        self.took[0].fetch_add(t_pass.elapsed().as_micros() as u64, Relaxed);
        let mut ao_enc = None;
        if let Some(ao_job) = job.ao.take() {
            if let Some((_, _, _, _, Some(ref dview))) = job.depth_rts.get(&ao_job.zbase) {
                let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("hp2-nv2a-ao"),
                });
                self.ao_targets.encode(
                    &self.device,
                    &self.queue,
                    &self.ao_pipes,
                    &mut enc,
                    &ao_job.out_view,
                    dview,
                    ao_job.color_w.min(ao_job.depth_w),
                    ao_job.color_h.min(ao_job.depth_h),
                    self.rev_z,
                    ao_job.cfg,
                );
                ao_enc = Some(enc);
            }
        }
        let encs = [Some(up), job.enc.take(), job.after.take(), ao_enc];
        self.queue.submit(encs.into_iter().flatten().map(wgpu::CommandEncoder::finish));
        if let Some(seq) = job.signal_seq.take() {
            self.tween_shared.submitted.mark(seq, gpu_out);
        }
        if let Some((gen, frame)) = job.publish.take() {
            publish_frame(&self.tween_queue, &self.tween_shared.gen, gen, frame);
        }
        drop(data);
        self.belt.recall();
        self.took[1].fetch_add(t_sub.elapsed().as_micros() as u64, Relaxed);
    }
}

const UBUF_CAP: usize = 8 * 1024 * 1024;
const MAX_VERTS: usize = 400_000;
const IB_CAP: usize = 4 * 1024 * 1024;
const POS_INIT: usize = 1024 * 1024;
const REST_INIT: usize = 4 * 1024 * 1024;
const IB_INIT: usize = 1024 * 1024;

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
    depth_rts: HashMap<u32, DepthRt, Quick>,
    last_zbase_by_cb: HashMap<u32, u32, Quick>,
    textures: HashMap<TexKey, CachedTex, Quick>,
    samplers: HashMap<SampKey, wgpu::Sampler, Quick>,
    bind_groups: HashMap<BgKey, wgpu::BindGroup, Quick>,
    pipelines: HashMap<PipeKey, wgpu::RenderPipeline, Quick>,
    ubuf: wgpu::Buffer,
    cur_chunk: ChunkData,
    chunk_pool: Arc<ChunkPool>,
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
    pub late: u64,
    last_job_seq: u64,
    tween: Option<TweenState>,
    tween_queue: TweenQueue,
    tween_shared: Arc<TweenShared>,
    #[cfg(test)]
    hand_over_us: AtomicU64,
    rev_z: bool,
    depth_fmt: wgpu::TextureFormat,
    ao_pipes: Arc<AoPipelines>,
    ao_cfg: Arc<AtomicU64>,
    ao_proj: Arc<AtomicU64>,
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
    dark_rts: HashSet<u32>,
    pub output_view: wgpu::TextureView,
    output_tex: wgpu::Texture,
    readback_buf: wgpu::Buffer,
}

/// True for a bright daytime blue skybox drawn behind a dark indoor room (e.g. `B_Burkes.geo`'s `PIEBLUESKY`),
/// which otherwise lights up mesh seams in bright cyan-blue instead of the room's dark clear color.
fn is_day_sky_in_dark_room(rt_dark: bool, fogc: [f32; 4], look0: [f32; 4], verts: &[Nv2aGpuVertex]) -> bool {
    rt_dark
        && fogc[0].max(fogc[1]).max(fogc[2]) < 0.12
        && look0[2] > look0[0] + 0.12
        && look0[2] > 0.35
        && verts.iter().any(|v| v.pos[3].abs() > 100_000.0)
}

/// Only opaque wrapped textures get stochastic tiling; shadows (ReverseSubtract), decals, and cutouts stay exact.
fn allows_stochastic(strength: f32, st: &Nv2aGpuState, stage: usize) -> bool {
    strength > 0.0
        && st.blend_enable == 0
        && st.alpha_test == 0
        && st.tex[stage].addr_u == 1
        && st.tex[stage].addr_v == 1
}

/// Tiny depth bias for coplanar blended shadows/decals drawn with Equal/LessEqual so 1/w rounding cannot Z-fight.
fn should_bias_overlay(key: &PipeKey) -> bool {
    key.blend_enable && key.depth_test && !key.depth_mask && matches!(key.depth_func, 0x202 | 0x203)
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
use crate::tween::{Quick, QuickHasher};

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
        scale_px(guest, self.rt_h)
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
        let pos_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hp2-nv2a-pos"),
            size: POS_INIT as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let rev_z = device.features().contains(wgpu::Features::DEPTH32FLOAT_STENCIL8);
        let depth_fmt = if rev_z {
            wgpu::TextureFormat::Depth32FloatStencil8
        } else {
            wgpu::TextureFormat::Depth24PlusStencil8
        };
        let ao_pipes = Arc::new(AoPipelines::new(&device));
        let ao_cfg = Arc::new(AtomicU64::new(0));
        let ao_proj = Arc::new(AtomicU64::new(0));
        let tween_queue: TweenQueue = Default::default();
        let tween_shared: Arc<TweenShared> = Default::default();
        let recorder = Recorder {
            device: Arc::clone(&device),
            queue: Arc::clone(&queue),
            ubuf: ubuf.clone(),
            pos_buf,
            rest_pool: Vec::new(),
            ib_pool: Vec::new(),
            belt: wgpu::util::StagingBelt::new(2 * 1024 * 1024),
            rev_z,
            ao_pipes: Arc::clone(&ao_pipes),
            ao_targets: AoTargets::default(),
            tween_queue: Arc::clone(&tween_queue),
            tween_shared: Arc::clone(&tween_shared),
            took: Default::default(),
        }
        .start();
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
            ao_pipes,
            ao_cfg,
            ao_proj,
            aniso: 1,
            msaa: 1,
            stochastic_strength: 0.0,
            redraw: None,
            rims: Rims::default(),
            color_rts: HashMap::default(),
            depth_rts: HashMap::default(),
            last_zbase_by_cb: HashMap::default(),
            textures: HashMap::default(),
            samplers: HashMap::default(),
            bind_groups: HashMap::default(),
            pipelines: HashMap::default(),
            ubuf,
            cur_chunk: ChunkData::default(),
            chunk_pool: Arc::new(ChunkPool::default()),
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
            late: 0,
            last_job_seq: 0,
            tween: None,
            tween_queue,
            tween_shared,
            #[cfg(test)]
            hand_over_us: AtomicU64::new(0),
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
            dark_rts: HashSet::new(),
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
            self.tween_shared.gen.fetch_add(1, SeqCst);
            q.clear();
        }
    }

    fn forget_tween_frames(&mut self) {
        if let Some(t) = self.tween.as_mut() {
            t.forget_frames();
        }
    }

    fn clear_bind_groups(&mut self) {
        self.bind_groups.clear();
        if let Some(t) = self.tween.as_mut() {
            t.reset_bgs();
        }
    }

    pub fn set_frame_rate(&mut self, rate: u32) {
        if rate <= 60 {
            if self.tween.take().is_some() {
                self.tween_shared.submitted.clear_bufs();
                self.clear_tween_queue();
            }
            return;
        }
        match self.tween.as_mut() {
            Some(t) if t.rate != rate => t.rate = rate,
            Some(_) => {}
            None => {
                // Existing bind groups point to `self.ubuf`; rebuild them alongside tween's buffer.
                self.flush();
                self.bind_groups.clear();
                let pipes = self.pipelines.iter().map(|(&k, p)| (k, p.clone())).collect();
                self.tween = Some(TweenState::new(
                    rate,
                    Arc::clone(&self.device),
                    Arc::clone(&self.queue),
                    self.depth_fmt,
                    self.rev_z,
                    Arc::clone(&self.ao_pipes),
                    Arc::clone(&self.ao_cfg),
                    Arc::clone(&self.ao_proj),
                    Arc::clone(&self.tween_queue),
                    Arc::clone(&self.tween_shared),
                    pipes,
                ));
            }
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
            self.clear_bind_groups();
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
            self.last_zbase_by_cb.clear();
            self.pipelines.clear();
            self.clear_bind_groups();
            if let Some(t) = self.tween.as_mut() {
                t.reset_pipes();
                t.drop_targets();
                t.forget_frames();
                self.clear_tween_queue();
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

    pub fn set_ao(&mut self, mode: AoMode, strength_pct: u32) {
        let next = pack_ao(mode, strength_pct);
        if self.ao_cfg.swap(next, Relaxed) != next {
            log::info!("[NV2A-GPU] ambient occlusion: {mode:?} ({strength_pct}%)");
        }
    }

    pub fn set_ao_proj(&mut self, aspect: f32, tan_half_fov: f32) {
        if aspect.is_finite()
            && tan_half_fov.is_finite()
            && (0.5..=4.5).contains(&aspect)
            && (0.1..=2.0).contains(&tan_half_fov)
        {
            self.ao_proj.store(pack_ao_proj(aspect, tan_half_fov), Relaxed);
        }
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
        self.last_zbase_by_cb.clear();
        self.clear_bind_groups();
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
        self.hand_over_with_ao(after, None);
    }

    fn hand_over_with_ao(&mut self, after: Option<wgpu::CommandEncoder>, ao: Option<AoJob>) {
        #[cfg(test)]
        let t_ho = std::time::Instant::now();
        if self.cur_chunk.cmds.is_empty() && self.pending_enc.is_none() && after.is_none() && ao.is_none() {
            return;
        }
        let has_cmds = !self.cur_chunk.cmds.is_empty();
        let data = has_cmds.then(|| {
            let next = self.chunk_pool.take();
            let filled = std::mem::replace(&mut self.cur_chunk, next);
            Arc::new(PooledChunk { inner: Some(filled), pool: Arc::clone(&self.chunk_pool) })
        });
        let signal_seq = if self.tween.is_some() {
            self.last_job_seq += 1;
            Some(self.last_job_seq)
        } else {
            None
        };
        if let (Some(t), Some(d), Some(seq)) = (self.tween.as_mut(), data.as_ref(), signal_seq) {
            t.cur_chunks.push(FrameChunk { data: Arc::clone(d), job_seq: seq });
        }
        let mut job = self.recorder.back.try_recv().unwrap_or_default();
        job.data = data;
        job.enc = self.pending_enc.take();
        job.after = after;
        job.ao = ao;
        job.publish = None;
        job.signal_seq = signal_seq;
        job.color_rts.clone_from(&self.color_rts);
        job.depth_rts.clone_from(&self.depth_rts);
        job.pipelines.clone_from(&self.pipelines);
        job.bind_groups.clone_from(&self.bind_groups);
        self.send_job(job);
        #[cfg(test)]
        self.hand_over_us.fetch_add(t_ho.elapsed().as_micros() as u64, Relaxed);
    }

    fn send_late_output_copy(&mut self, due: std::time::Instant) {
        let Some(t) = self.tween.as_mut() else { return };
        let (ring_tex, ring_view) = t.next_late_slot(&self.device, self.rt_w, self.rt_h);
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hp2-nv2a-late-copy"),
        });
        enc.copy_texture_to_texture(
            self.output_tex.as_image_copy(),
            ring_tex.as_image_copy(),
            wgpu::Extent3d { width: self.rt_w, height: self.rt_h, depth_or_array_layers: 1 },
        );
        let mut job = self.recorder.back.try_recv().unwrap_or_default();
        job.data = None;
        job.color_rts.clear();
        job.depth_rts.clear();
        job.pipelines.clear();
        job.bind_groups.clear();
        job.enc = None;
        job.after = Some(enc);
        job.signal_seq = None;
        let gen = self.tween_shared.gen.load(Relaxed);
        job.publish = Some((gen, PublishedFrame { due, view: ring_view, width: self.rt_w, height: self.rt_h }));
        self.send_job(job);
    }

    fn flip_tween(&mut self, color_base: u32, rt_size: Option<(u32, u32)>) {
        let now = std::time::Instant::now();
        let res = {
            let t = self.tween.as_mut().unwrap();
            t.step_id += 1;
            let skipped = t
                .last_flip
                .is_some_and(|last| now.duration_since(last).as_secs_f64() > 1.6 * crate::tween::STEP_PERIOD);
            t.last_flip = Some(now);
            let step = TweenStep {
                step_id: t.step_id,
                gen: self.tween_shared.gen.load(Relaxed),
                wait_seq: self.last_job_seq,
                now,
                rate: t.rate,
                skipped,
                torn: std::mem::take(&mut t.torn),
                color_base,
                rt_size,
                rt_w: self.rt_w,
                rt_h: self.rt_h,
                msaa: self.msaa,
                output_tex: self.output_tex.clone(),
                chunks: std::mem::take(&mut t.cur_chunks),
                pipes_reset: std::mem::take(&mut t.pipes_reset),
                bgs_reset: std::mem::take(&mut t.bgs_reset),
                new_pipes: std::mem::take(&mut t.pending_pipes),
                new_bgs: std::mem::take(&mut t.pending_bgs),
            };
            t.to.try_send(step)
        };
        match res {
            Ok(()) => {}
            Err(std::sync::mpsc::TrySendError::Full(s)) => {
                self.late += 1;
                if let Some(t) = self.tween.as_mut() {
                    t.pipes_reset |= s.pipes_reset;
                    t.bgs_reset |= s.bgs_reset;
                    t.pending_pipes = s.new_pipes;
                    t.pending_bgs = s.new_bgs;
                }
                if rt_size.is_some() {
                    self.send_late_output_copy(now);
                }
            }
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                if rt_size.is_some() {
                    self.send_late_output_copy(now);
                }
            }
        }
        self.tweens = self.tween_shared.tweens.load(Relaxed);
        self.cuts = self.tween_shared.cuts.load(Relaxed);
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
        if self.color_rts.contains_key(&base) && !self.cur_chunk.cmds.is_empty() {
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
            self.clear_bind_groups();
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
        if let Some((ew, eh, _, _, _)) = self.depth_rts.get(&base) {
            if *ew == tw && *eh == th {
                return;
            }
        }
        let usage = if self.msaa == 1 {
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        };
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hp2-nv2a-depth"),
            size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: self.msaa,
            dimension: wgpu::TextureDimension::D2,
            format: self.depth_fmt,
            usage,
            view_formats: &[],
        });
        let z_init = if self.rev_z { 0.0 } else { 1.0 };
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_only = (self.msaa == 1).then(|| {
            tex.create_view(&wgpu::TextureViewDescriptor {
                aspect: wgpu::TextureAspect::DepthOnly,
                ..Default::default()
            })
        });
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
        self.depth_rts.insert(base, (tw, th, tex, view, depth_only));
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
            if self.bind_groups.len() > 2048 { self.flush(); self.clear_bind_groups(); self.forget_tween_frames(); }
            return Some((vid, view, coord, look));
        }

        if self.textures.len() >= 1024 {
            if let Some(evict_k) = self.textures.iter().min_by_key(|(_, e)| e.used).map(|(k, _)| *k) {
                self.textures.remove(&evict_k);
                self.prof_tex_evicts += 1;
                if self.bind_groups.len() > 2048 { self.flush(); self.clear_bind_groups(); self.forget_tween_frames(); }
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

    fn get_pipeline(&mut self, key: PipeKey) -> Option<wgpu::RenderPipeline> {
        let device = &self.device;
        let shader = &self.shader;
        let layout = &self.pipe_layout;
        let msaa = self.msaa;
        let rev_z = self.rev_z;
        let depth_fmt = self.depth_fmt;
        let mut created = false;
        let pipe = self.pipelines.entry(key).or_insert_with(|| {
            created = true;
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

            let pos_attrs = wgpu::vertex_attr_array![0 => Float32x4];
            let pos_layout = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<[f32; 4]>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &pos_attrs,
            };
            let rest_attrs = wgpu::vertex_attr_array![
                1 => Float32x4,
                2 => Float32x4,
                3 => Float32x4,
                4 => Float32x4,
                5 => Float32x4,
                6 => Float32x4,
                7 => Float32,
            ];
            let rest_layout = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<VertRest>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &rest_attrs,
            };

            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("hp2-nv2a-pipe"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_main"),
                    buffers: &[pos_layout, rest_layout],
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
                    bias: if should_bias_overlay(&key) {
                        wgpu::DepthBiasState {
                            constant: if rev_z { 2 } else { -2 },
                            slope_scale: if rev_z { 1.0 } else { -1.0 },
                            clamp: 0.0,
                        }
                    } else {
                        wgpu::DepthBiasState::default()
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: msaa,
                    ..Default::default()
                },
                multiview: None,
                cache: None,
            })
        });
        created.then(|| pipe.clone())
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
        if st.zeta_base != 0 {
            self.last_zbase_by_cb.insert(st.color_base, zbase);
        }

        let z_clear_lin = if st.zmax <= 65535.0 {
            ((zstencil & 0xFFFF) as f32 / 65535.0).clamp(0.0, 1.0)
        } else {
            ((zstencil >> 8) as f32 / 16_777_215.0).clamp(0.0, 1.0)
        };
        let z_clear = if self.rev_z { 1.0 - z_clear_lin } else { z_clear_lin };
        let s_clear = zstencil & 0xFF;
        let col = unpack_clear(color, st.bpp);
        if clear_color {
            if col[0].max(col[1]).max(col[2]) < 0.12 {
                self.dark_rts.insert(st.color_base);
            } else {
                self.dark_rts.remove(&st.color_base);
            }
        }
        self.cur_chunk.cmds.push(BatchCmd::Clear {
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
        if st.zeta_base != 0 {
            self.last_zbase_by_cb.insert(st.color_base, zbase);
        }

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
                        let tiles = allows_stochastic(self.stochastic_strength, st, t)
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
        // Skip misplaced daytime skybox cubes behind dark indoor levels so mesh seams blend into the dark clear.
        if st.depth_test != 0
            && is_day_sky_in_dark_room(self.dark_rts.contains(&st.color_base), cb.fogc, cb.look[0], verts)
        {
            return;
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
        let i_bytes = bytemuck::cast_slice(indices);
        if self.cur_chunk.ubuf_cpu.len() + CB_STRIDE > UBUF_CAP
            || self.cur_chunk.pos_cpu.len() + verts_slice.len() + 2 > MAX_VERTS
            || self.cur_chunk.ib_cpu.len() + i_bytes.len() > IB_CAP
        {
            self.flush();
        }
        let u_off = self.cur_chunk.ubuf_cpu.len() as u32;
        self.cur_chunk.ubuf_cpu.extend_from_slice(bytemuck::bytes_of(&cb));
        self.cur_chunk.ubuf_cpu.resize(u_off as usize + CB_STRIDE, 0);
        // The shader tells a triangle's corners by the vertex's number.
        let padded = self.cur_chunk.pos_cpu.len().next_multiple_of(3);
        self.cur_chunk.pos_cpu.resize(padded, [0.0; 4]);
        self.cur_chunk.rest_cpu.resize(padded, Zeroable::zeroed());
        let base_vert = padded as i32;
        self.cur_chunk.pos_cpu.reserve(verts_slice.len());
        self.cur_chunk.rest_cpu.reserve(verts_slice.len());
        for v in verts_slice {
            self.cur_chunk.pos_cpu.push(v.pos);
            self.cur_chunk.rest_cpu.push(VertRest { d0: v.d0, d1: v.d1, tex: v.tex, fog: v.fog });
        }
        let vert_count = verts_slice.len() as u32;
        let first_idx = (self.cur_chunk.ib_cpu.len() / 4) as u32;
        self.cur_chunk.ib_cpu.extend_from_slice(i_bytes);
        let idx_count = indices.len() as u32;
        // The lists `indices` may lie in go back for the next draw
        self.apart = (apart, apart_indices);

        let bg_key = BgKey { views: view_ids, samps: s_keys };
        if !self.bind_groups.contains_key(&bg_key) {
            let make_bg = |buf: &wgpu::Buffer| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &self.bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: buf,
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
                })
            };
            self.bind_groups.insert(bg_key, make_bg(&self.ubuf));
            if let Some(t) = self.tween.as_mut() {
                t.pending_bgs.push((bg_key, make_bg(&t.ubuf)));
            }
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
        if let Some(p) = self.get_pipeline(pk) {
            if let Some(t) = self.tween.as_mut() {
                t.pending_pipes.push((pk, p));
            }
        }
        let bcol = unpack_argb(st.blend_color);
        let sx = self.px(st.clip_x).min(tw);
        let sy = self.px(st.clip_y).min(th);
        let sw = self.px(st.clip_w.max(1)).min(tw.saturating_sub(sx));
        let sh = self.px(st.clip_h.max(1)).min(th.saturating_sub(sy));
        if sw == 0 || sh == 0 {
            return;
        }
        self.cur_chunk.cmds.push(BatchCmd::Draw {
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
        let mut ao_job = None;
        let ao_cfg = unpack_ao(self.ao_cfg.load(Relaxed), self.ao_proj.load(Relaxed));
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
            if ao_cfg.mode != AoMode::Off && self.msaa == 1 {
                if let Some(&zbase) = self.last_zbase_by_cb.get(&color_base) {
                    if let Some((dw, dh, _, _, Some(_))) = self.depth_rts.get(&zbase) {
                        ao_job = Some(AoJob {
                            zbase,
                            out_view: self.output_view.clone(),
                            color_w: cw,
                            color_h: ch,
                            depth_w: *dw,
                            depth_h: *dh,
                            cfg: ao_cfg,
                        });
                    }
                }
            }
            copy = Some(enc);
        }
        self.hand_over_with_ao(copy, ao_job);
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
    fn dark_room_skips_only_distant_daytime_skybox() {
        let v = |w: f32| Nv2aGpuVertex { pos: [0.0, 0.0, 0.0, w], d0: [0.5; 4], d1: [0.0; 4], tex: [[0.0; 4]; 4], fog: 1.0 };
        let dark = [0.05, 0.05, 0.06, 0.0];
        let day_sky = [0.35, 0.55, 0.85, 0.0];
        let night_sky = [0.05, 0.08, 0.18, 0.0];
        assert!(is_day_sky_in_dark_room(true, dark, day_sky, &[v(360_000.0)]));
        assert!(!is_day_sky_in_dark_room(false, dark, day_sky, &[v(360_000.0)]));
        assert!(!is_day_sky_in_dark_room(true, [0.4, 0.5, 0.7, 0.0], day_sky, &[v(360_000.0)]));
        assert!(!is_day_sky_in_dark_room(true, dark, night_sky, &[v(360_000.0)]));
        assert!(!is_day_sky_in_dark_room(true, dark, day_sky, &[v(40_000.0)]));
    }

    #[test]
    fn stochastic_skips_blended_and_shadow_bias_targets_coplanar_overlays() {
        let mut st = base_state();
        st.tex[0].addr_u = 1;
        st.tex[0].addr_v = 1;
        assert!(allows_stochastic(0.65, &st, 0));
        st.blend_enable = 1;
        assert!(!allows_stochastic(0.65, &st, 0));
        st.blend_enable = 0;
        st.alpha_test = 1;
        assert!(!allows_stochastic(0.65, &st, 0));

        let mut pk = PipeKey {
            blend_enable: true, sf: 0x302, df: 1, eq: 0x800B, color_mask: 0x0101_0101,
            depth_test: true, depth_func: 0x203, depth_mask: false,
            stencil_test: false, stencil_func: 0, stencil_write_mask: 0, stencil_func_mask: 0,
            stencil_fail: 0, stencil_zfail: 0, stencil_zpass: 0,
            cull_enable: false, cull_face: 0, front_face: 0x0901,
        };
        assert!(should_bias_overlay(&pk));
        pk.depth_mask = true;
        assert!(!should_bias_overlay(&pk));
        pk.depth_mask = false;
        pk.blend_enable = false;
        assert!(!should_bias_overlay(&pk));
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

    #[test]
    #[ignore = "requires live Vulkan GPU adapter"]
    fn tween_thread_produces_frames_and_respects_resets() {
        let mut nv = Nv2aBackend::new_headless(1).expect("headless nv2a");
        let queue = nv.tween_queue();
        let mut st = base_state();
        st.color_base = 0x0100_0000;
        st.zeta_base = 0x0200_0000;
        let draw_quad = |nv: &mut Nv2aBackend, x: f32, mesh: u64, c: [f32; 4]| {
            let v = |px: f32, py: f32| Nv2aGpuVertex {
                pos: [px, py, 0.5, 1.0],
                d0: c,
                d1: [0.0; 4],
                tex: [[0.0, 0.0, 0.0, 1.0]; 4],
                fog: 1.0,
            };
            let mut sm = st;
            sm.mesh = mesh;
            nv.draw(&sm, &[v(x, 100.0), v(x + 80.0, 100.0), v(x + 80.0, 180.0), v(x, 180.0)], &[0, 1, 2, 0, 2, 3], dummy_decode);
        };

        // At 60 Hz, tween must stay completely inactive.
        nv.set_frame_rate(60);
        nv.clear(&st, 0xF1, 0xFF_00_00_00, 0);
        draw_quad(&mut nv, 50.0, 1, [1.0, 0.0, 0.0, 1.0]);
        nv.flip(st.color_base);
        assert!(nv.tween.is_none());
        assert!(queue.lock().unwrap().is_empty());

        // Turn on 144 Hz (2-3 ticks per step -> exercises parallel std::thread::scope encoding).
        nv.set_frame_rate(144);
        for f in 0..5u32 {
            nv.clear(&st, 0xF1, 0xFF_10_10_20, 0);
            // Force a second chunk mid-step once to exercise multi-chunk offsets.
            draw_quad(&mut nv, 100.0 + f as f32 * 4.0, 10, [1.0, 0.2, 0.2, 1.0]);
            if f == 3 {
                nv.flush();
            }
            draw_quad(&mut nv, 240.0 + f as f32 * 3.0, 11, [0.2, 1.0, 0.2, 1.0]);
            nv.flip(st.color_base);
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        // Let the tween thread finish the last queued step.
        std::thread::sleep(std::time::Duration::from_millis(100));
        nv.flip(st.color_base);
        assert!(nv.tweens > 0, "expected blended frames from tween thread, got tweens={} late={}", nv.tweens, nv.late);
        {
            let q = queue.lock().unwrap();
            assert!(!q.is_empty());
            for frame in q.iter() {
                assert_eq!((frame.width, frame.height), (640, 480));
            }
        }

        // Resolution change clears queue and prevents stale-size frames from landing later.
        assert!(nv.set_lines(960));
        assert!(queue.lock().unwrap().is_empty());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(queue.lock().unwrap().iter().all(|f| (f.width, f.height) == (1280, 960)));

        // MSAA change and round-trip back to 60 and up to 100 must keep working cleanly.
        nv.set_msaa(4);
        nv.clear(&st, 0xF1, 0xFF_20_20_40, 0);
        draw_quad(&mut nv, 120.0, 20, [0.3, 0.6, 1.0, 1.0]);
        nv.flip(st.color_base);
        nv.set_frame_rate(60);
        assert!(nv.tween.is_none());
        assert!(queue.lock().unwrap().is_empty());
        nv.set_frame_rate(100);
        for f in 0..3u32 {
            nv.clear(&st, 0xF1, 0xFF_20_20_40, 0);
            draw_quad(&mut nv, 120.0 + f as f32 * 4.0, 20, [0.3, 0.6, 1.0, 1.0]);
            nv.flip(st.color_base);
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
        assert!(queue.lock().unwrap().iter().all(|f| (f.width, f.height) == (1280, 960)));

        // Measure drawer-side flip() time at 1500 draws.
        let before = nv.late;
        for _ in 0..3 {
            nv.clear(&st, 0xF1, 0xFF_10_10_10, 0);
            for d in 0..1500u64 {
                draw_quad(&mut nv, (d % 40) as f32 * 12.0, 100 + d, [0.5, 0.5, 0.5, 1.0]);
            }
            let t0 = std::time::Instant::now();
            nv.flip(st.color_base);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            eprintln!("flip(1500 draws) on drawer took {ms:.3} ms (late={})", nv.late - before);
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter"]
    fn bench_tween_1500_draws_200k_verts() {
        let mut nv = Nv2aBackend::new_headless(1).expect("headless nv2a");
        nv.set_frame_rate(100);
        let mut st = base_state();
        st.color_base = 0x0100_0000;
        st.zeta_base = 0x0200_0000;
        // 1500 draws totaling ~200,000 vertices (132 verts/draw = 44 triangles/draw).
        const DRAWS: usize = 1500;
        const VERTS_PER_DRAW: usize = 132;
        let idx: Vec<u32> = (0..VERTS_PER_DRAW as u32).collect();
        let make_verts = |step: f32, d: usize| -> Vec<Nv2aGpuVertex> {
            let bx = (d % 30) as f32 * 20.0 + step * 2.0;
            let by = ((d / 30) % 20) as f32 * 20.0;
            (0..VERTS_PER_DRAW)
                .map(|vi| Nv2aGpuVertex {
                    pos: [bx + (vi % 3) as f32 * 4.0, by + (vi / 3) as f32 * 0.2, 8_000_000.0, 10.0],
                    d0: [0.5, 0.5, 0.5, 1.0],
                    d1: [0.0; 4],
                    tex: [[0.0, 0.0, 0.0, 1.0]; 4],
                    fog: 1.0,
                })
                .collect()
        };
        let draws: Vec<Vec<Nv2aGpuVertex>> = (0..DRAWS).map(|d| make_verts(0.0, d)).collect();
        let mut measured = 0u32;
        let steps = 12u32;
        let mut t_steps0 = 0u64;
        let mut t_us0 = 0u64;
        for f in 0..steps {
            // Reset counters after warmup.
            if f == 2 {
                nv.recorder.took[1].store(0, Relaxed);
                nv.hand_over_us.store(0, Relaxed);
                t_steps0 = nv.tween_shared.steps.load(Relaxed);
                t_us0 = nv.tween_shared.took_us.load(Relaxed);
            }
            nv.clear(&st, 0xF1, 0xFF_10_10_10, 0);
            for d in 0..DRAWS {
                st.mesh = 1000 + d as u64;
                nv.draw(&st, &draws[d], &idx, dummy_decode);
            }
            nv.flip(st.color_base);
            if f >= 2 {
                measured += 1;
            }
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        nv.settle();
        std::thread::sleep(std::time::Duration::from_millis(120));
        nv.tweens = nv.tween_shared.tweens.load(Relaxed);
        nv.cuts = nv.tween_shared.cuts.load(Relaxed);
        let ho_us = nv.hand_over_us.load(Relaxed);
        let rec_us = nv.recorder.took[1].load(Relaxed);
        let tw_steps = nv.tween_shared.steps.load(Relaxed).saturating_sub(t_steps0);
        let tw_us = nv.tween_shared.took_us.load(Relaxed).saturating_sub(t_us0);
        eprintln!(
            "[BENCH] steps={measured} tw_steps={tw_steps} draws={DRAWS} verts={} | hand_over={:.2}ms tween_total={:.2}ms recorder={:.2}ms | tweens={} cuts={} late={}",
            DRAWS * VERTS_PER_DRAW,
            ho_us as f64 / measured as f64 / 1000.0,
            tw_us as f64 / tw_steps.max(1) as f64 / 1000.0,
            rec_us as f64 / measured as f64 / 1000.0,
            nv.tweens,
            nv.cuts,
            nv.late,
        );
    }
}
