//! The thread that draws what the title's GPU commands come to.
//!
//! The thread that reads the commands (src/kernel/nv2a_pb_exec.c) and works the vertices out has a sixtieth of a second
//! for all of a frame, and so does this one: together they took longer. What passes between them does so in order, the
//! title's fences too, as the title writes over a texture once the fence behind it has been reached.

use crate::{c_texel_decode, NV2A_FLIPS, SHARED_NV2A};
use hp2_gpu::nv2a::{Nv2aBackend, Nv2aGpuState, Nv2aGpuVertex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Mutex, OnceLock};

enum Step {
    Clear { st: Nv2aGpuState, param: u32, color: u32, zs: u32 },
    Draw { st: Nv2aGpuState, verts: usize, indices: usize },
    /// And what the game wrote over that picture.
    Flip(u32, Option<hp2_ui::Overlay2d>),
    Then(unsafe extern "C" fn(u32), u32),
}

/// Steps in order, and one after the other what their draws draw.
#[derive(Default)]
struct Work {
    steps: Vec<Step>,
    verts: Vec<Nv2aGpuVertex>,
    indices: Vec<u32>,
}

/// So many steps are handed over together: few enough that the other thread starts early.
const TOGETHER: usize = 64;
/// How many of those may wait: no more than about a frame, or the picture falls behind the title.
const WAITING: usize = 32;

struct Queue {
    now: Work,
    to: SyncSender<Work>,
    /// Lists that have been through, to be used again.
    back: Receiver<Work>,
}

static QUEUE: OnceLock<Mutex<Queue>> = OnceLock::new();
static HIDDEN: AtomicBool = AtomicBool::new(false);

/// Skip hidden NV2A rendering while an opaque menu covers the whole screen; guest fences still run.
pub fn set_hidden(hidden: bool) {
    HIDDEN.store(hidden, Ordering::Relaxed);
}

/// Takes the backend and starts the thread. Not from one of the title's: those are kept to one processor, and it would be too.
pub fn start(nv: Nv2aBackend) {
    let (to, work) = sync_channel::<Work>(WAITING);
    let (give, back) = channel();
    if QUEUE.set(Mutex::new(Queue { now: Work::default(), to, back })).is_ok() {
        std::thread::spawn(move || run(work, give));
    }
    let _ = SHARED_NV2A.set(Mutex::new(nv));
}

fn run(work: Receiver<Work>, give: Sender<Work>) {
    // Latch per flip so transitioning hidden -> visible never executes half a frame.
    let mut skip_frame = HIDDEN.load(Ordering::Relaxed);
    for mut w in work {
        let (mut v, mut i) = (0, 0);
        for step in w.steps.drain(..) {
            hp2_ffi::ffi_guard((), || match step {
                Step::Clear { st, param, color, zs } => {
                    if !skip_frame {
                        with(|nv| nv.clear(&st, param, color, zs));
                    }
                }
                Step::Draw { st, verts, indices } => {
                    let (from_v, from_i) = (v, i);
                    (v, i) = (v + verts, i + indices);
                    if !skip_frame {
                        with(|nv| nv.draw(&st, &w.verts[from_v..v], &w.indices[from_i..i], c_texel_decode));
                    }
                }
                Step::Flip(base, play) => {
                    if skip_frame {
                        with(|nv| {
                            nv.flips += 1;
                            NV2A_FLIPS.store(nv.flips, Ordering::Relaxed);
                        });
                    } else {
                        flip(base);
                    }
                    if let Some(play) = play {
                        crate::bridge::show_play(play);
                    }
                    skip_frame = HIDDEN.load(Ordering::Relaxed);
                }
                // SAFETY: a function of the kernel's, handed over with its argument by `hp2_nv2a_gpu_then`'s caller.
                Step::Then(f, arg) => unsafe { f(arg) },
            });
        }
        w.verts.clear();
        w.indices.clear();
        let _ = give.send(w);
    }
}

fn with(f: impl FnOnce(&mut Nv2aBackend)) {
    if let Some(Ok(mut nv)) = SHARED_NV2A.get().map(Mutex::lock) {
        f(&mut nv);
    }
}

fn flip(base: u32) {
    with(|nv| {
        if let Some((aspect, thf)) = crate::bridge::ao_proj() {
            nv.set_ao_proj(aspect, thf);
        }
        nv.flip(base);
        NV2A_FLIPS.store(nv.flips, Ordering::Relaxed);
        if nv.flips == 1 || nv.flips % 300 == 0 {
            log::info!(
                "[NV2A-GPU] flip={} draws={} clears={} last_cb=0x{base:08X} tweens={} cuts={} late={}",
                nv.flips, nv.draws, nv.clears, nv.tweens, nv.cuts, nv.late
            );
        }
    });
}

fn push(step: Step, verts: &[Nv2aGpuVertex], indices: &[u32]) {
    let Some(Ok(mut q)) = QUEUE.get().map(Mutex::lock) else { return };
    let at_once = matches!(step, Step::Flip(..) | Step::Then(..));
    q.now.steps.push(step);
    q.now.verts.extend_from_slice(verts);
    q.now.indices.extend_from_slice(indices);
    if at_once || q.now.steps.len() >= TOGETHER {
        let next = q.back.try_recv().unwrap_or_default();
        let work = std::mem::replace(&mut q.now, next);
        let _ = q.to.send(work);
    }
}

#[no_mangle]
pub extern "C" fn hp2_nv2a_gpu_clear(st: *const Nv2aGpuState, param: u32, color: u32, zs: u32) {
    hp2_ffi::ffi_guard((), || {
        if !st.is_null() {
            // SAFETY: C caller provides a valid `Nv2aGpuState` pointer for the call duration.
            push(Step::Clear { st: unsafe { *st }, param, color, zs }, &[], &[]);
        }
    });
}

#[no_mangle]
pub extern "C" fn hp2_nv2a_gpu_draw(
    st: *const Nv2aGpuState,
    v: *const Nv2aGpuVertex,
    nv_count: u32,
    idx: *const u32,
    nidx: u32,
) {
    hp2_ffi::ffi_guard((), || {
        if st.is_null() || v.is_null() || idx.is_null() || nv_count == 0 || nidx < 3 {
            return;
        }
        // SAFETY: C caller provides valid pointers and counts for vertices and indices.
        let (st, verts, indices) = unsafe {
            (
                *st,
                std::slice::from_raw_parts(v, nv_count as usize),
                std::slice::from_raw_parts(idx, nidx as usize),
            )
        };
        push(Step::Draw { st, verts: verts.len(), indices: indices.len() }, verts, indices);
    });
}

#[no_mangle]
pub extern "C" fn hp2_nv2a_gpu_flip(color_base: u32) {
    hp2_ffi::ffi_guard((), || {
        crate::bridge::wait_while_paused();
        crate::apply_free_mouse_look();
        // Taken for a picture that is not shown (0) too, or the next one would wear its words
        let play = crate::bridge::take_play();
        if color_base != 0 {
            push(Step::Flip(color_base, play), &[], &[]);
        }
    });
}

/// Calls `f(arg)` once everything asked for up to now has been drawn.
#[no_mangle]
pub extern "C" fn hp2_nv2a_gpu_then(f: unsafe extern "C" fn(u32), arg: u32) {
    hp2_ffi::ffi_guard((), || push(Step::Then(f, arg), &[], &[]));
}
