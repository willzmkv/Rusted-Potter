#[cfg(feature = "link-xboxrecomp")]
mod bridge;
mod crash;
#[cfg(feature = "link-xboxrecomp")]
mod drawer;
#[cfg(feature = "link-xboxrecomp")]
mod scene;
mod texts;

use hp2_audio::AudioOutput;
use hp2_config::Settings;
use hp2_gpu::WgpuRenderer;
use hp2_input::InputManager;
use hp2_ui::{MenuNavAction, SettingsOverlay};
use std::env;
use std::path::PathBuf;
#[cfg(feature = "link-xboxrecomp")]
use std::sync::OnceLock;
use std::sync::{Arc, Mutex};

#[cfg(feature = "link-xboxrecomp")]
static SHARED_INPUT: OnceLock<Mutex<hp2_ffi::XboxInputState>> = OnceLock::new();
#[cfg(feature = "link-xboxrecomp")]
static AUDIO_SUBMITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static AUDIO_PEAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(feature = "link-xboxrecomp")]
static INPUT_POLLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(feature = "link-xboxrecomp")]
static SHARED_AUDIO: std::sync::RwLock<Option<hp2_audio::AudioSink>> = std::sync::RwLock::new(None);
#[cfg(feature = "link-xboxrecomp")]
static SHARED_NV2A: OnceLock<Mutex<hp2_gpu::nv2a::Nv2aBackend>> = OnceLock::new();
#[cfg(feature = "link-xboxrecomp")]
static NV2A_FLIPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(feature = "link-xboxrecomp")]
fn c_texel_decode(t: &hp2_gpu::nv2a::Nv2aTexture, face_offset: u32, u: u32, v: u32) -> Option<u32> {
    let mut argb = 0u32;
    // SAFETY: `t` has the exact `#[repr(C)]` layout of C `Texture`, and `nv2a_tex_texel`
    // only reads guest RAM through the initialized memory layout.
    let ok = unsafe {
        hp2_ffi::nv2a_tex_texel(
            t as *const hp2_gpu::nv2a::Nv2aTexture as *const std::ffi::c_void,
            face_offset,
            u,
            v,
            &mut argb,
        )
    };
    if ok != 0 { Some(argb) } else { None }
}

#[cfg(feature = "link-xboxrecomp")]
#[no_mangle]
pub extern "C" fn hp2_nv2a_gpu_enabled() -> i32 {
    hp2_ffi::ffi_guard(0, || if SHARED_NV2A.get().is_some() { 1 } else { 0 })
}

/// The mouse in the cameras port/src/hle_mousecam.c does not run: the developers' free camera, and the few that circle
/// Harry their own way.
#[cfg(feature = "link-xboxrecomp")]
fn apply_free_mouse_look() {
    const TAU: f32 = std::f32::consts::TAU;
    // SAFETY: guest RAM is mapped and initialized before flips run; addresses match HP2 camera state
    // in sub_00021750 / sub_00022320 (0x50C0E8 struct).
    unsafe {
        let base = hp2_ffi::g_xbox_mem_offset as usize;
        if base == 0 {
            return;
        }
        let flags = std::ptr::read_unaligned((base + 0x0050_C348) as *const u32);
        // The camera's mode, picked as the title does (0x282C4): 4 (a spell at the ready), 5 (behind Harry) and 11 (his eyes) are hle_mousecam.c's, 7 a cutscene.
        let mode = [0x0050_C2E4usize, 0x0050_C2E0, 0x0050_C2DC, 0x0050_C2D8]
            .iter()
            .map(|a| std::ptr::read_unaligned((base + a) as *const u32))
            .find(|m| *m != 0);
        if (flags & 2) == 0 && matches!(mode, Some(4 | 5 | 11)) {
            return;
        }
        let (dyaw, dpitch) = bridge::take_mouse_look();
        if ((flags & 2) == 0 && mode == Some(7)) || (dyaw == 0.0 && dpitch == 0.0) {
            return;
        }
        if (flags & 2) != 0 {
            // Free-look (sub_00021750): target = cam + (-cos(yaw)*sin(pitch), cos(pitch), -sin(yaw)*sin(pitch)) * dist,
            // so decreasing yaw turns right and decreasing pitch (polar angle around π/2) looks up.
            let yaw_p = (base + 0x0050_C454) as *mut f32;
            let pitch_p = (base + 0x0050_C458) as *mut f32;
            let mut yaw = std::ptr::read_unaligned(yaw_p) - dyaw;
            let pitch = (std::ptr::read_unaligned(pitch_p) - dpitch).clamp(0.25, 2.85);
            if yaw.is_finite() {
                yaw = yaw.rem_euclid(TAU);
                std::ptr::write_unaligned(yaw_p, yaw);
            }
            if pitch.is_finite() {
                std::ptr::write_unaligned(pitch_p, pitch);
            }
        } else {
            // Chase camera (sub_00022320 / sub_00022CF0, struct at 0x50C0E8):
            // 0x50C2F4 (esi+0x20C) is recomputed every frame via atan2(cam - target),
            // so orbit both the desired (esi+0x200/0x208) and current (esi+0x00/0x08)
            // camera positions around target (esi+0x0C/0x14).
            let tgt_x = std::ptr::read_unaligned((base + 0x0050_C0F4) as *const f32);
            let tgt_z = std::ptr::read_unaligned((base + 0x0050_C0FC) as *const f32);
            let (s, c) = dyaw.sin_cos();
            let rotate_xz = |px: *mut f32, pz: *mut f32| {
                let rx = std::ptr::read_unaligned(px) - tgt_x;
                let rz = std::ptr::read_unaligned(pz) - tgt_z;
                let nx = tgt_x + rx * c + rz * s;
                let nz = tgt_z - rx * s + rz * c;
                if nx.is_finite() && nz.is_finite() {
                    std::ptr::write_unaligned(px, nx);
                    std::ptr::write_unaligned(pz, nz);
                }
            };
            rotate_xz((base + 0x0050_C2E8) as *mut f32, (base + 0x0050_C2F0) as *mut f32);
            rotate_xz((base + 0x0050_C0E8) as *mut f32, (base + 0x0050_C0F0) as *mut f32);

            let yaw_p = (base + 0x0050_C2F4) as *mut f32;
            let mut yaw = std::ptr::read_unaligned(yaw_p) + dyaw;
            if yaw.is_finite() {
                yaw = yaw.rem_euclid(TAU);
                std::ptr::write_unaligned(yaw_p, yaw);
            }
            let elev_p = (base + 0x0050_C118) as *mut f32;
            let elev = (std::ptr::read_unaligned(elev_p) - dpitch * 2.0).clamp(1.0, 3.5);
            if elev.is_finite() {
                std::ptr::write_unaligned(elev_p, elev);
            }
            std::ptr::write_unaligned((base + 0x0050_C45C) as *mut u8, 0);
        }
    }
}

#[cfg(feature = "link-xboxrecomp")]
fn nv2a_gpu_requested() -> bool {
    env::var("RECOMP_GPU").ok().as_deref() != Some("0")
}

#[cfg(feature = "link-xboxrecomp")]
#[no_mangle]
pub extern "C" fn hp2_input_is_connected(port: u32) -> i32 {
    hp2_ffi::ffi_guard(0, || if port == 0 && SHARED_INPUT.get().is_some() { 1 } else { 0 })
}

#[cfg(feature = "link-xboxrecomp")]
/// # Safety
/// `out` is null or a place for one state.
#[no_mangle]
pub unsafe extern "C" fn hp2_input_get_state(port: u32, out: *mut hp2_ffi::XboxInputState) -> i32 {
    hp2_ffi::ffi_guard(1, || {
        if port != 0 || out.is_null() {
            return 1;
        }
        let Some(state_lock) = SHARED_INPUT.get() else {
            return 1;
        };
        let Ok(st) = state_lock.lock() else {
            return 1;
        };
        INPUT_POLLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: `out` is checked non-null and matches C `XBOX_INPUT_STATE` layout.
        unsafe { *out = *st };
        0
    })
}

/// Sends the game's sound to `audio` from now on.
#[cfg(feature = "link-xboxrecomp")]
fn share_audio(audio: &AudioOutput) {
    if let Ok(mut shared) = SHARED_AUDIO.write() {
        *shared = Some(audio.sink());
    }
}

#[cfg(feature = "link-xboxrecomp")]
#[no_mangle]
pub extern "C" fn hp2_audio_init() -> i32 {
    hp2_ffi::ffi_guard(0, || SHARED_AUDIO.read().is_ok_and(|a| a.is_some()) as i32)
}

#[cfg(feature = "link-xboxrecomp")]
#[no_mangle]
pub extern "C" fn hp2_audio_is_active() -> i32 {
    hp2_ffi::ffi_guard(0, || SHARED_AUDIO.read().is_ok_and(|a| a.is_some()) as i32)
}

#[cfg(feature = "link-xboxrecomp")]
/// # Safety
/// `samples` is null or has `num_frames` stereo frames.
#[no_mangle]
pub unsafe extern "C" fn hp2_audio_submit_samples(samples: *const i16, num_frames: i32) -> i32 {
    hp2_ffi::ffi_guard(0, || {
        if samples.is_null() || num_frames <= 0 {
            return 0;
        }
        bridge::wait_while_paused();
        let shared = SHARED_AUDIO.read();
        let Some(audio) = shared.as_ref().ok().and_then(|a| a.as_ref()) else {
            return 0;
        };
        let total = (num_frames as usize).saturating_mul(2);
        // SAFETY: C caller guarantees `num_frames` stereo i16 frames at `samples`.
        let slice = unsafe { std::slice::from_raw_parts(samples, total) };
        let peak = slice.iter().fold(0u32, |m, &s| m.max(s.unsigned_abs() as u32));
        AUDIO_PEAK.fetch_max(peak, std::sync::atomic::Ordering::Relaxed);
        AUDIO_SUBMITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        audio.push_pcm_i16(slice, 2);
        1
    })
}
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

fn mouse_btn_to_vk(btn: MouseButton) -> Option<u32> {
    Some(match btn {
        MouseButton::Left => 0x01,
        MouseButton::Right => 0x02,
        MouseButton::Middle => 0x04,
        MouseButton::Back => 0x05,
        MouseButton::Forward => 0x06,
        _ => return None,
    })
}

fn on_wayland(window: &Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window.window_handle().is_ok_and(|h| matches!(h.as_raw(), RawWindowHandle::Wayland(_)))
}

fn primary_monitor(window: &Window) -> Option<winit::monitor::MonitorHandle> {
    window
        .primary_monitor()
        .or_else(|| window.available_monitors().find(|m| m.position() == PhysicalPosition::new(0, 0)))
}

/// `size`: the monitor's own mode to ask for when the whole screen is wanted.
fn apply_display_mode(window: &Window, mode: hp2_config::DisplayMode, size: PhysicalSize<u32>) {
    let target = primary_monitor(window);
    match mode {
        hp2_config::DisplayMode::Windowed => {
            window.set_fullscreen(None);
            window.set_maximized(false);
            window.set_decorations(true);
        }
        hp2_config::DisplayMode::Borderless => window.set_fullscreen(Some(Fullscreen::Borderless(target))),
        hp2_config::DisplayMode::Fullscreen => {
            // The monitor to itself, in the window's size where it has such a mode
            let monitor = target.clone().or_else(|| window.current_monitor()).filter(|_| !on_wayland(window));
            let mode = monitor.and_then(|m| {
                m.video_modes()
                    .filter(|v| v.size() == size)
                    .max_by_key(|v| (v.bit_depth(), v.refresh_rate_millihertz()))
            });
            window.set_fullscreen(Some(mode.map_or(Fullscreen::Borderless(target), Fullscreen::Exclusive)));
        }
    }
}

fn set_cursor_captured(window: &Window, capture: bool) {
    if capture {
        if window.set_cursor_grab(CursorGrabMode::Locked).is_err() {
            let _ = window.set_cursor_grab(CursorGrabMode::Confined);
        }
        window.set_cursor_visible(false);
    } else {
        let _ = window.set_cursor_grab(CursorGrabMode::None);
        window.set_cursor_visible(true);
    }
}

fn keycode_to_vk(code: KeyCode) -> Option<u32> {
    Some(match code {
        KeyCode::Space => 0x20,
        KeyCode::Escape => 0x1B,
        KeyCode::Tab => 0x09,
        KeyCode::Enter | KeyCode::NumpadEnter => 0x0D,
        KeyCode::Backspace => 0x08,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => 0x10,
        KeyCode::ControlLeft | KeyCode::ControlRight => 0x11,
        KeyCode::AltLeft | KeyCode::AltRight => 0x12,
        KeyCode::ArrowUp => 0x26,
        KeyCode::ArrowDown => 0x28,
        KeyCode::ArrowLeft => 0x25,
        KeyCode::ArrowRight => 0x27,
        KeyCode::KeyA => 'A' as u32,
        KeyCode::KeyB => 'B' as u32,
        KeyCode::KeyC => 'C' as u32,
        KeyCode::KeyD => 'D' as u32,
        KeyCode::KeyE => 'E' as u32,
        KeyCode::KeyF => 'F' as u32,
        KeyCode::KeyG => 'G' as u32,
        KeyCode::KeyH => 'H' as u32,
        KeyCode::KeyI => 'I' as u32,
        KeyCode::KeyJ => 'J' as u32,
        KeyCode::KeyK => 'K' as u32,
        KeyCode::KeyL => 'L' as u32,
        KeyCode::KeyM => 'M' as u32,
        KeyCode::KeyN => 'N' as u32,
        KeyCode::KeyO => 'O' as u32,
        KeyCode::KeyP => 'P' as u32,
        KeyCode::KeyQ => 'Q' as u32,
        KeyCode::KeyR => 'R' as u32,
        KeyCode::KeyS => 'S' as u32,
        KeyCode::KeyT => 'T' as u32,
        KeyCode::KeyU => 'U' as u32,
        KeyCode::KeyV => 'V' as u32,
        KeyCode::KeyW => 'W' as u32,
        KeyCode::KeyX => 'X' as u32,
        KeyCode::KeyY => 'Y' as u32,
        KeyCode::KeyZ => 'Z' as u32,
        KeyCode::Digit0 => '0' as u32,
        KeyCode::Digit1 => '1' as u32,
        KeyCode::Digit2 => '2' as u32,
        KeyCode::Digit3 => '3' as u32,
        KeyCode::Digit4 => '4' as u32,
        KeyCode::Digit5 => '5' as u32,
        KeyCode::Digit6 => '6' as u32,
        KeyCode::Digit7 => '7' as u32,
        KeyCode::Digit8 => '8' as u32,
        KeyCode::Digit9 => '9' as u32,
        KeyCode::F1 => 0x70,
        KeyCode::F2 => 0x71,
        KeyCode::F3 => 0x72,
        KeyCode::F4 => 0x73,
        KeyCode::F5 => 0x74,
        KeyCode::F6 => 0x75,
        KeyCode::F7 => 0x76,
        KeyCode::F8 => 0x77,
        KeyCode::F9 => 0x78,
        KeyCode::F11 => 0x7A,
        KeyCode::F12 => 0x7B,
        _ => return None,
    })
}

/// The game's own pictures of foes and people, larger, and Harry's likeness, for the HUD.
fn restore() -> hp2_ui::Restore {
    let game = find_game_dir();
    let from = game.clone();
    hp2_ui::Restore {
        picture: Box::new(move |file, texture| hp2_gpu::restore::picture(&from, file, texture)),
        harry: Box::new(move |side| hp2_gpu::portrait::draw(&game, side)),
    }
}

fn find_game_dir() -> PathBuf {
    if let Ok(dir) = env::var("HP2_GAME_DIR") {
        return PathBuf::from(dir);
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let candidate = cwd.join("game");
    if candidate.join("default.xbe").is_file() {
        return candidate;
    }
    // Walk up from the executable path (e.g. .../HP2-Recompiled/rust/target/release/hp2-bin)
    // so launching hp2-bin from any working directory or file manager still finds game/.
    if let Ok(exe) = env::current_exe() {
        for dir in exe.ancestors() {
            let p = dir.join("game");
            if p.join("default.xbe").is_file() {
                return p;
            }
        }
    }
    candidate
}

#[cfg(feature = "link-xboxrecomp")]
fn set_default_recomp_env() {
    // Matches port/src/main.c set_default_env(): existing env vars always win.
    const DEFAULTS: [(&str, &str); 9] = [
        ("RECOMP_TITLE_KEVENTS", "1"),
        ("RECOMP_VBLANK", "1"),
        ("RECOMP_AC97_READY", "1"),
        ("RECOMP_DSP_ACK", "0x834D0810"),
        ("RECOMP_PB_EXEC", "1"),
        ("RECOMP_GPU", "1"),
        ("RECOMP_FB_WINDOW", "1"),
        ("RECOMP_USB", "1"),
        ("RECOMP_ACK_SLEEP_US", "250"),
    ];
    for (k, v) in DEFAULTS {
        if env::var_os(k).is_none() {
            env::set_var(k, v);
        }
    }
}

#[cfg(feature = "link-xboxrecomp")]
fn apply_guest_aspect(aspect: hp2_config::AspectMode) {
    let ratio = bridge::aspect_ratio(aspect);
    // Match port/src/renderer/xdk/hle_d3d8.cpp: patch HP2's camera aspect constant (0x001E2FC0)
    // for true Hor+ widescreen/ultrawide and adjust 2D HUD squeeze accordingly.
    // SAFETY: guest RAM is initialized before this helper runs.
    unsafe {
        if hp2_ffi::g_xbox_mem_offset != 0 {
            let ptr = (hp2_ffi::g_xbox_mem_offset as usize + 0x001E_2FC0) as *mut f32;
            std::ptr::write_unaligned(ptr, ratio);
        }
        hp2_ffi::nv2a_set_aspect(ratio);
    }
    log::info!("[WIDESCREEN] guest camera aspect={ratio:.4} ({})", aspect.label());
}

#[cfg(feature = "link-xboxrecomp")]
fn apply_frame_rate(frame_rate: u32) {
    extern "C" {
        static mut g_xbox_frame_rate: i32;
    }
    // SAFETY: `g_xbox_frame_rate` is a `volatile LONG` read by the guest pacing loop.
    unsafe { std::ptr::write_volatile(std::ptr::addr_of_mut!(g_xbox_frame_rate), frame_rate as i32) };
}

#[cfg(feature = "link-xboxrecomp")]
fn init_guest_memory_early(game_dir: &PathBuf, settings: &Settings) -> Result<(Vec<u8>, AudioOutput), String> {
    use std::ffi::CString;
    set_default_recomp_env();
    let xbe_path = game_dir.join("default.xbe");
    let xbe_data = std::fs::read(&xbe_path)
        .map_err(|e| format!("Missing XBE {}: {e}", xbe_path.display()))?;
    let game_c = CString::new(game_dir.to_string_lossy().as_bytes()).unwrap();
    let audio: AudioOutput;
    // SAFETY: must run BEFORE Vulkan/wgpu/gilrs allocate virtual memory so the
    // Xbox fixed contiguous window (base + 0x80000000) and RAM mirrors succeed.
    unsafe {
        if !hp2_ffi::xbox_MemoryLayoutInit(xbe_data.as_ptr() as *const _, xbe_data.len()) {
            return Err("xbox_MemoryLayoutInit failed".into());
        }
        hp2_ffi::g_xbox_mem_offset = hp2_ffi::xbox_GetMemoryOffset();
        // Start Rust cpal audio sink BEFORE mcpx_apu_init_standalone calls xa2_init().
        audio = AudioOutput::start(settings.speakers);
        share_audio(&audio);
        let _ = SHARED_INPUT.set(Mutex::new(hp2_ffi::XboxInputState::default()));
        if env::var_os("RECOMP_AC97_READY").is_some() {
            hp2_ffi::g_apu_state =
                hp2_ffi::mcpx_apu_init_standalone(hp2_ffi::xbox_GetMemoryBase() as *mut u8);
        }
        hp2_ffi::xbox_kernel_init();
        hp2_ffi::xbox_path_init(game_c.as_ptr(), std::ptr::null());
        hp2_ffi::xbox_kernel_bridge_setup();
        hp2_ffi::xbox_OhciInit();
        hp2_ffi::xbox_Nv2aMirrorFence(0x0014_0888, 0x2C, 0x30);
        hp2_ffi::xbox_Nv2aFenceEvent(0x1964);
        hp2_ffi::recomp_dispatch_init();
    }
    apply_guest_aspect(settings.aspect);
    apply_frame_rate(settings.frame_rate);
    Ok((xbe_data, audio))
}

#[cfg(feature = "link-xboxrecomp")]
fn spawn_guest_thread(xbe_keepalive: Vec<u8>, status: Arc<Mutex<String>>) {
    let xbe_len = xbe_keepalive.len();
    std::thread::Builder::new()
        .name("hp2-guest".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let _keep = xbe_keepalive;
            // SAFETY: memory layout and kernel are already initialized on the main thread
            // before Vulkan/Wayland touched virtual address space; set TLS g_esp here.
            unsafe {
                hp2_ffi::hp2_init_guest_stack();
                hp2_ffi::xbox_WatchdogStart();
                hp2_ffi::xbox_GuestMainThread();
                if let Ok(mut s) = status.lock() {
                    *s = format!("Guest running ({xbe_len} bytes XBE)");
                }
                hp2_ffi::xbe_entry_point();
                hp2_ffi::xbox_kernel_shutdown();
                hp2_ffi::xbox_MemoryLayoutShutdown();
            }
        })
        .expect("failed to spawn guest thread");
}

#[cfg(feature = "link-xboxrecomp")]
fn sample_guest_framebuffer(dst_rgba: &mut [u8]) -> Option<(u32, u32, u32, usize)> {
    const FB_W: usize = 640;
    const FB_H: usize = 480;
    let (mut va, mut pitch, mut flips) = (0u32, 0u32, 0u32);
    // SAFETY: queries atomically updated overlay/framebuffer state and reads valid guest RAM.
    unsafe {
        let mut ov_non_black = 0u32;
        if hp2_ffi::hp2_copy_overlay_rgba(dst_rgba.as_mut_ptr(), FB_W as u32, FB_H as u32, &mut ov_non_black) != 0 {
            let _ = hp2_ffi::hp2_get_framebuffer(&mut va, &mut pitch, &mut flips);
            return Some((va, pitch, flips, ov_non_black as usize));
        }
        let ready = hp2_ffi::hp2_get_framebuffer(&mut va, &mut pitch, &mut flips);
        if ready == 0 {
            log::debug!("[FB] not ready: va=0x{va:08X} pitch={pitch} flips={flips}");
            return None;
        }
        let mem_off = hp2_ffi::g_xbox_mem_offset;
        if mem_off == 0 || pitch < (FB_W * 4) as u32 {
            log::warn!("[FB] bad offset/pitch: offset=0x{mem_off:X} va=0x{va:08X} pitch={pitch}");
            return None;
        }
        let needed = pitch as usize * FB_H;
        // Guest RAM covers 0..64 MB and the contiguous aperture 0x8000_0000..0x8400_0000.
        let ok_ram = (va >= 0x1000 && (va as usize).saturating_add(needed) <= 0x0400_0000)
            || (va >= 0x8000_0000 && (va - 0x8000_0000) as usize + needed <= 0x0400_0000);
        if !ok_ram {
            log::warn!("[FB] va out of range: va=0x{va:08X} pitch={pitch} flips={flips}");
            return None;
        }
        let ptr = (mem_off as usize + va as usize) as *const u8;
        let src = std::slice::from_raw_parts(ptr, needed);
        let non_black = hp2_gpu::convert_xrgb_to_rgba(src, pitch as usize, FB_W, FB_H, dst_rgba);
        Some((va, pitch, flips, non_black))
    }
}

/// What the player would see, without a window: the video while one plays, then the GPU's picture, and the guest's
/// framebuffer before the GPU has drawn any. With its size and a line about it for the log.
#[cfg(feature = "link-xboxrecomp")]
fn headless_picture() -> Option<(u32, u32, Vec<u8>, String)> {
    let mut rgba = vec![0u8; 640 * 480 * 4];
    let mut non_black = 0u32;
    // SAFETY: copies the current video frame, if any, into a buffer of the size given.
    let video = unsafe { hp2_ffi::hp2_copy_overlay_rgba(rgba.as_mut_ptr(), 640, 480, &mut non_black) != 0 };
    let flips = NV2A_FLIPS.load(std::sync::atomic::Ordering::Relaxed);
    if !video && flips > 0 {
        let mut nv = SHARED_NV2A.get()?.lock().ok()?;
        let (w, h, rgba) = nv.read_output_rgba();
        let non_black = rgba.chunks_exact(4).filter(|px| px[..3] != [0, 0, 0]).count();
        let about = format!("nv2a {w}x{h} draws={} flips={flips} non_black_pixels={non_black}", nv.draws);
        return Some((w, h, rgba, about));
    }
    let (va, pitch, flips, non_black) = sample_guest_framebuffer(&mut rgba)?;
    Some((640, 480, rgba, format!("va=0x{va:08X} pitch={pitch} flips={flips} non_black_pixels={non_black}")))
}

#[cfg(feature = "link-xboxrecomp")]
fn write_ppm(path: &str, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    ppm.extend(rgba.chunks_exact(4).flat_map(|px| &px[..3]));
    std::fs::write(path, ppm)
}

struct App {
    settings: Settings,
    config_path: PathBuf,
    window: Option<Arc<Window>>,
    renderer: Option<WgpuRenderer>,
    overlay: Option<SettingsOverlay>,
    input: InputManager,
    audio: AudioOutput,
    speakers: u32,
    audio_tried: Instant,
    /// The window's height a frame ago: the picture's size follows once it stands still.
    last_height: u32,
    boot_status: Arc<Mutex<String>>,
    #[cfg_attr(not(feature = "link-xboxrecomp"), allow(dead_code))]
    fb_rgba: Vec<u8>,
    #[cfg(feature = "link-xboxrecomp")]
    xbe_data: Option<Vec<u8>>,
    last_frame: Instant,
    /// When the counter last changed and how many frames the game had drawn; the window's since then.
    fps_since: (Instant, u64),
    fps_frames: u32,
    guest_started: bool,
    cursor_captured: bool,
    focused: bool,
    #[cfg(feature = "link-xboxrecomp")]
    menu_was_open: bool,
    last_display_mode: hp2_config::DisplayMode,
    pad_nav: PadNav,
    muted: Muted,
    /// `HP2_NAV_SCRIPT` plays the pad in a window too.
    #[cfg(feature = "link-xboxrecomp")]
    script: (bridge::NavScript, Instant),
    #[cfg(feature = "link-xboxrecomp")]
    art: MenuArt,
    #[cfg(feature = "link-xboxrecomp")]
    presses: bridge::Presses,
    /// The game's picture has a new size since this many pictures.
    #[cfg(feature = "link-xboxrecomp")]
    new_output: Option<u64>,
    #[cfg(feature = "link-xboxrecomp")]
    tween_queue: Option<hp2_gpu::nv2a::TweenQueue>,
    /// When the window loop's next turn is due.
    next_turn: Instant,
    /// Pictures between two steps shown since the counter last looked.
    #[cfg(feature = "link-xboxrecomp")]
    tweens_shown: u64,
    /// When the last in-between picture was shown, and the flip count then.
    #[cfg(feature = "link-xboxrecomp")]
    showing_tween: Option<(Instant, u64)>,
}

/// The pad as the menus' arrows and buttons: a press counts once, and a held direction repeats.
#[derive(Default)]
struct PadNav {
    held: [bool; 9],
    repeat_in: f32,
}

impl PadNav {
    fn step(&mut self, g: &hp2_ffi::XboxGamepad, start: MenuNavAction, dt: f32) -> Vec<MenuNavAction> {
        use hp2_ffi::{analog, buttons};
        use MenuNavAction::*;
        const STICK: i16 = 18000;
        const DELAY: f32 = 0.42;
        const EVERY: f32 = 0.11;
        let bit = |b: u16| g.buttons & b != 0;
        let analog = |i: usize| g.analog_buttons[i] > 128;
        let tilted = |main: i16, other: i16| main > STICK && main.unsigned_abs() >= other.unsigned_abs();
        let (x, y) = (g.thumb_lx, g.thumb_ly);
        let down = [
            (Up, bit(buttons::DPAD_UP) || tilted(y, x)),
            (Down, bit(buttons::DPAD_DOWN) || tilted(y.saturating_neg(), x)),
            (Left, bit(buttons::DPAD_LEFT) || tilted(x.saturating_neg(), y)),
            (Right, bit(buttons::DPAD_RIGHT) || tilted(x, y)),
            (Confirm, analog(analog::A)),
            (Back, analog(analog::B)),
            (PrevTab, analog(analog::WHITE)),
            (NextTab, analog(analog::BLACK)),
            (start, bit(buttons::START)),
        ];
        let now = down.map(|(_, d)| d);
        let mut out: Vec<_> = (0..down.len()).filter(|&i| now[i] && !self.held[i]).map(|i| down[i].0).collect();
        if now != self.held {
            self.repeat_in = DELAY;
        } else {
            self.repeat_in -= dt;
            if self.repeat_in <= 0.0 {
                self.repeat_in = EVERY;
                out.extend(down[..4].iter().filter(|(_, d)| *d).map(|(a, _)| *a));
            }
        }
        self.held = now;
        out
    }
}

/// What was held when a menu closed stays unheard by the game until it is let go.
#[derive(Default)]
struct Muted {
    buttons: u16,
    analog: [bool; 8],
}

impl Muted {
    fn apply(&mut self, g: &mut hp2_ffi::XboxGamepad, menu_open: bool) {
        if menu_open {
            self.buttons = g.buttons;
            self.analog = g.analog_buttons.map(|v| v > 0);
            *g = Default::default();
            return;
        }
        self.buttons &= g.buttons;
        g.buttons &= !self.buttons;
        for (v, muted) in g.analog_buttons.iter_mut().zip(&mut self.analog) {
            *muted &= *v > 0;
            if *muted {
                *v = 0;
            }
        }
    }
}

/// The pictures the menus take from the running game.
#[cfg(feature = "link-xboxrecomp")]
struct MenuArt {
    /// When the title or the pause now showing came up.
    since: Option<(hp2_ui::GameScreen, Instant)>,
    taken: bool,
    next_logo: Instant,
    last_logo: Option<hp2_ui::ColorImage>,
    title: TitleArt,
    sounds: Option<Arc<hp2_audio::scene::Sounds>>,
}

/// The title's background, read from the game's files while the logos play.
#[cfg(feature = "link-xboxrecomp")]
enum TitleArt {
    Reading(std::sync::mpsc::Receiver<Option<hp2_gpu::title::TitleScene>>),
    Ready(Box<hp2_gpu::title::TitleScene>),
    None,
}

#[cfg(feature = "link-xboxrecomp")]
impl TitleArt {
    fn read(device: &wgpu::Device, queue: &wgpu::Queue, game: PathBuf) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let (device, queue) = (device.clone(), queue.clone());
        std::thread::spawn(move || {
            let begun = Instant::now();
            let scene = hp2_gpu::title::TitleScene::load(&device, &queue, &game);
            log::info!("[MENU] title scene: {} in {:.1?}", if scene.is_some() { "ready" } else { "not to be had" }, begun.elapsed());
            let _ = tx.send(scene);
        });
        Self::Reading(rx)
    }

    fn scene(&mut self) -> Option<&mut hp2_gpu::title::TitleScene> {
        if let Self::Reading(rx) = self {
            use std::sync::mpsc::TryRecvError;
            match rx.try_recv() {
                Ok(Some(scene)) => *self = Self::Ready(Box::new(scene)),
                Ok(None) | Err(TryRecvError::Disconnected) => *self = Self::None,
                Err(TryRecvError::Empty) => {}
            }
        }
        match self {
            Self::Ready(scene) => Some(scene),
            _ => None,
        }
    }
}

#[cfg(feature = "link-xboxrecomp")]
impl MenuArt {
    fn update(&mut self, screen: hp2_ui::GameScreen, settings: &Settings, overlay: &mut SettingsOverlay) {
        use hp2_ui::GameScreen::{Paused, Title};
        let now = Instant::now();
        let same = self.since.is_some_and(|(s, _)| std::mem::discriminant(&s) == std::mem::discriminant(&screen));
        if !same {
            log::info!("[MENU] screen {screen:?}");
            self.since = Some((screen, now));
            self.taken = false;
        }
        let up = self.since.map_or(0.0, |(_, at)| (now - at).as_secs_f32());
        let frame = || {
            let mut nv = SHARED_NV2A.get()?.lock().ok()?;
            Some(nv.read_output_rgba())
        };
        match screen {
            // The lettering fades in: take it once two looks in a row are the same.
            Title { .. } if !overlay.has_logo() && now >= self.next_logo => {
                self.next_logo = now + std::time::Duration::from_millis(200);
                let squeeze = (4.0 / 3.0) / bridge::aspect_ratio(settings.aspect);
                let logo = frame().and_then(|(w, h, px)| hp2_ui::cut_logo(&px, w as usize, h as usize, squeeze));
                let light = |i: &Option<hp2_ui::ColorImage>| {
                    i.as_ref().map_or(0, |i| i.pixels.iter().map(|p| p.r() as u64).sum::<u64>())
                };
                let (was, is) = (light(&self.last_logo), light(&logo));
                if is > 0 && was.abs_diff(is) * 500 < is {
                    overlay.set_logo(logo.unwrap());
                } else {
                    self.last_logo = logo;
                }
            }
            // The HUD is out of the picture a few frames into the pause.
            Paused if !self.taken && up > 0.3 => {
                self.taken = true;
                let aspect = bridge::aspect_ratio(settings.aspect);
                if let Some(image) = frame().and_then(|(w, h, px)| scene::keep(w, h, &px, aspect)) {
                    overlay.set_scene(image, aspect);
                }
            }
            _ => {}
        }
    }
}

/// `hpcos.toml` in the working folder if there is one, else beside the program.
fn config_path() -> PathBuf {
    let here = PathBuf::from("hpcos.toml");
    if here.is_file() {
        return here;
    }
    env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("hpcos.toml"))).unwrap_or(here)
}

impl App {
    fn new(
        settings: Settings,
        audio: AudioOutput,
        #[cfg(feature = "link-xboxrecomp")] xbe_data: Option<Vec<u8>>,
    ) -> Self {
        let config_path = config_path();
        let game_dir = find_game_dir();
        let xbe_exists = game_dir.join("default.xbe").is_file();
        let initial_status = if xbe_exists {
            format!("XBE ready: {}", game_dir.join("default.xbe").display())
        } else {
            format!("Waiting for game/default.xbe in {}", game_dir.display())
        };
        Self {
            speakers: settings.speakers,
            audio_tried: Instant::now(),
            settings,
            config_path,
            window: None,
            renderer: None,
            overlay: None,
            input: InputManager::new(true),
            audio,
            last_height: 0,
            boot_status: Arc::new(Mutex::new(initial_status)),
            fb_rgba: vec![0u8; 640 * 480 * 4],
            #[cfg(feature = "link-xboxrecomp")]
            xbe_data,
            last_frame: Instant::now(),
            fps_since: (Instant::now(), 0),
            fps_frames: 0,
            guest_started: false,
            cursor_captured: false,
            focused: true,
            #[cfg(feature = "link-xboxrecomp")]
            menu_was_open: false,
            last_display_mode: hp2_config::DisplayMode::Windowed,
            pad_nav: PadNav::default(),
            muted: Muted::default(),
            #[cfg(feature = "link-xboxrecomp")]
            script: (
                bridge::NavScript::parse(&env::var("HP2_NAV_SCRIPT").unwrap_or_default()),
                Instant::now(),
            ),
            #[cfg(feature = "link-xboxrecomp")]
            art: MenuArt { since: None, taken: false, next_logo: Instant::now(), last_logo: None, title: TitleArt::None, sounds: None },
            #[cfg(feature = "link-xboxrecomp")]
            presses: bridge::Presses::default(),
            #[cfg(feature = "link-xboxrecomp")]
            new_output: None,
            #[cfg(feature = "link-xboxrecomp")]
            tween_queue: None,
            next_turn: Instant::now(),
            #[cfg(feature = "link-xboxrecomp")]
            tweens_shown: 0,
            #[cfg(feature = "link-xboxrecomp")]
            showing_tween: None,
        }
    }

    fn menu_open(&self) -> bool {
        self.overlay.as_ref().is_some_and(|o| o.is_open())
    }

    fn capture_cursor(&mut self, capture: bool) {
        if capture == self.cursor_captured {
            return;
        }
        if let Some(window) = self.window.as_ref() {
            set_cursor_captured(window, capture);
        }
        self.cursor_captured = capture;
        self.input.reset_mouse();
    }

    /// Bring the menus, the game's pause, the pointer and the motors in step with what the game is showing.
    #[cfg(feature = "link-xboxrecomp")]
    fn follow_game(&mut self) {
        let screen = bridge::screen();
        let kbm = self.input.active_device == hp2_input::PromptDevice::KeyboardMouse;
        bridge::publish(&self.settings, kbm);
        texts::keep_up(self.settings.game_text, &self.config_path);
        let Some(overlay) = self.overlay.as_mut() else { return };
        if matches!(screen, hp2_ui::GameScreen::Page { .. }) {
            overlay.set_page(bridge::page());
        }
        overlay.set_loading(bridge::loading());
        overlay.set_play(bridge::play(self.settings.aspect));
        overlay.set_screen(screen);
        if let Some(command) = overlay.take_command() {
            bridge::send(command);
        }
        self.art.update(screen, &self.settings, overlay);
        bridge::set_paused(overlay.stops_the_game());
        let open = overlay.is_open();
        if open && !self.menu_was_open {
            self.input.release_keys(); // their releases go to the menu
        }
        self.menu_was_open = open;
        // The pointer is taken when play starts and kept through what comes between.
        let playing = screen == hp2_ui::GameScreen::Playing;
        let take = self.focused && !open && self.settings.kbm && self.settings.mouse_capture && (self.cursor_captured || playing);
        self.capture_cursor(take);
        let (left, right) = if open || !self.focused { (0, 0) } else { bridge::rumble() };
        self.input.set_rumble(&self.settings, left, right);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("HP2-Recompiled (Linux / Rust + wgpu)")
            .with_inner_size(PhysicalSize::new(
                self.settings.width as f64,
                self.settings.height as f64,
            ));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        #[cfg_attr(not(feature = "link-xboxrecomp"), allow(unused_mut))]
        let mut renderer = WgpuRenderer::new(Arc::clone(&window), &self.settings)
            .expect("initialize wgpu renderer");
        if self.settings.display_mode != hp2_config::DisplayMode::Windowed {
            apply_display_mode(&window, self.settings.display_mode, PhysicalSize::new(self.settings.width, self.settings.height));
        }
        self.last_display_mode = self.settings.display_mode;
        #[cfg(feature = "link-xboxrecomp")]
        if nv2a_gpu_requested() && SHARED_NV2A.get().is_none() {
            let mut nv = hp2_gpu::nv2a::Nv2aBackend::new(
                Arc::clone(&renderer.device),
                Arc::clone(&renderer.queue),
                self.settings.internal_scale.clamp(1, 4),
            );
            nv.set_lines(self.settings.render_lines(window.inner_size().height));
            nv.set_aniso(self.settings.aniso);
            nv.set_frame_rate(self.settings.frame_rate);
            nv.set_msaa(self.settings.msaa);
            hp2_ui::redraw_ahead(restore());
            nv.set_redraw(hp2_ui::redraw);
            nv.set_stochastic(self.settings.stochastic_tiling, self.settings.stochastic_strength);
            nv.set_ao(self.settings.ao_mode, self.settings.ao_strength);
            // SAFETY: guest memory layout is initialized before the event loop starts.
            nv.set_guest_mem_offset(unsafe { hp2_ffi::g_xbox_mem_offset } as usize);
            let (rw, rh) = nv.resolution();
            renderer.set_nv2a_output_sized(&nv.output_view, rw, rh);
            self.tween_queue = Some(nv.tween_queue());
            log::info!("[NV2A-GPU] active (wgpu/Vulkan) internal={rw}x{rh}");
            drawer::start(nv);
        }
        #[cfg_attr(not(feature = "link-xboxrecomp"), allow(unused_mut))]
        let mut overlay = SettingsOverlay::new(&renderer.device, renderer.config.format, &window);
        #[cfg(feature = "link-xboxrecomp")]
        {
            if let Some((image, aspect)) = scene::last() {
                overlay.set_scene(image, aspect);
            }
            let sounds = hp2_audio::scene::Sounds::load(&find_game_dir()).map(Arc::new);
            log::info!("[MENU] title sounds: {}", if sounds.is_some() { "ready" } else { "not to be had" });
            self.art.sounds = sounds;
            if let Some(sounds) = self.art.sounds.clone() {
                self.audio.sink().with_scene(|p| p.set_sounds(sounds));
            }
            self.art.title = TitleArt::read(&renderer.device, &renderer.queue, find_game_dir());
        }

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.overlay = Some(overlay);

        if !self.guest_started {
            self.guest_started = true;
            #[cfg(feature = "link-xboxrecomp")]
            if let Some(xbe) = self.xbe_data.take() {
                bridge::set_native_menu(true);
                bridge::publish(&self.settings, true);
                texts::keep_up(self.settings.game_text, &self.config_path);
                spawn_guest_thread(xbe, Arc::clone(&self.boot_status));
            }
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            let overlay_open = self.overlay.as_ref().map(|o| o.is_open()).unwrap_or(false);
            if self.cursor_captured && self.settings.mouse_capture && !overlay_open {
                self.input.add_mouse_delta(dx as f32, dy as f32);
                // Straight to the guest: waiting for the window's next frame would add its time to the camera's.
                let turn = self.input.consume_mouse_look(&self.settings, false);
                #[cfg(feature = "link-xboxrecomp")]
                bridge::add_mouse_look(turn);
                #[cfg(not(feature = "link-xboxrecomp"))]
                let _ = turn;
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(window), Some(overlay)) = (self.window.as_ref(), self.overlay.as_mut()) {
            if overlay.is_open() && matches!(event, WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }) {
                self.input.active_device = hp2_input::PromptDevice::KeyboardMouse;
            }
            if overlay.handle_event(window, &event) {
                return;
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.input.focused = focused;
                if !focused {
                    self.capture_cursor(false);
                    self.input.release_keys();
                }
            }
            WindowEvent::Resized(size) => {
                #[cfg(feature = "link-xboxrecomp")]
                {
                    bridge::set_window((size.width, size.height));
                    apply_guest_aspect(self.settings.aspect);
                }
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if let Some(vk) = mouse_btn_to_vk(button) {
                    if down {
                        if let Some(overlay) = self.overlay.as_mut() {
                            if overlay.finish_rebind(&mut self.settings, vk, &self.config_path) {
                                return;
                            }
                        }
                        if self.menu_open() {
                            return;
                        }
                        // Outside play (a cutscene, the game's own pages) a click takes the pointer.
                        if self.settings.kbm && self.settings.mouse_capture {
                            self.capture_cursor(true);
                        }
                    }
                    self.input.set_vk(vk, down);
                    if down {
                        self.input.choose_spell(&self.settings, vk);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !self.menu_open() => {
                let turn = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if turn != 0.0 {
                    self.input.turn_wheel(turn < 0.0);
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat,
                        ..
                    },
                ..
            } => {
                let down = state == ElementState::Pressed;
                let open = self.menu_open();
                let Some(overlay) = self.overlay.as_mut() else { return };
                if code == KeyCode::F10 {
                    if down && !repeat {
                        overlay.toggle_settings();
                    }
                } else if down && overlay.is_listening() {
                    if repeat {
                        return;
                    }
                    if code == KeyCode::Escape {
                        overlay.push_nav(MenuNavAction::Back);
                    } else if let Some(vk) = keycode_to_vk(code) {
                        overlay.finish_rebind(&mut self.settings, vk, &self.config_path);
                    }
                } else if down && open {
                    self.input.active_device = hp2_input::PromptDevice::KeyboardMouse;
                    use MenuNavAction::*;
                    let (action, repeats) = match code {
                        KeyCode::ArrowUp | KeyCode::KeyW => (Up, true),
                        KeyCode::ArrowDown | KeyCode::KeyS => (Down, true),
                        KeyCode::ArrowLeft | KeyCode::KeyA => (Left, true),
                        KeyCode::ArrowRight | KeyCode::KeyD => (Right, true),
                        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => (Confirm, false),
                        KeyCode::Escape => (Back, false),
                        KeyCode::KeyQ => (PrevTab, false),
                        KeyCode::KeyE => (NextTab, false),
                        _ => return,
                    };
                    if repeats || !repeat {
                        overlay.push_nav(action);
                    }
                } else if let Some(vk) = keycode_to_vk(code).filter(|_| !repeat) {
                    self.input.set_vk(vk, down);
                    if down {
                        self.input.choose_spell(&self.settings, vk);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32();
                self.last_frame = now;
                #[cfg(feature = "link-xboxrecomp")]
                self.follow_game();
                let overlay_open = self.menu_open();
                let mut pad = self.input.poll_with_dt(&self.settings, dt, overlay_open);
                let spell_keys = self.input.take_spell_keys(&self.settings);
                #[cfg(feature = "link-xboxrecomp")]
                bridge::set_spell_keys(if overlay_open { (0, false) } else { spell_keys });
                #[cfg(not(feature = "link-xboxrecomp"))]
                let _ = spell_keys;
                #[cfg(feature = "link-xboxrecomp")]
                if !self.script.0.is_empty() {
                    pad.gamepad = self.script.0.pad_at(self.script.1.elapsed().as_millis());
                }
                if let Some(overlay) = self.overlay.as_mut() {
                    // Start picks on the title and leaves everywhere else, as Back does.
                    let start = if overlay.on_title() { MenuNavAction::Confirm } else { MenuNavAction::Back };
                    for action in self.pad_nav.step(&pad.gamepad, start, dt) {
                        overlay.push_nav(action);
                    }
                }
                self.muted.apply(&mut pad.gamepad, overlay_open);
                #[cfg(feature = "link-xboxrecomp")]
                if let Some(overlay) = self.overlay.as_mut() {
                    let ms = self.script.1.elapsed().as_millis();
                    if !overlay.on_game_page() {
                        self.presses.clear();
                    }
                    for input in overlay.take_page_input() {
                        match input {
                            hp2_ui::PageInput::Press(a) => self.presses.push(a, ms),
                            hp2_ui::PageInput::Row(n) => bridge::set_page_row(n),
                        }
                    }
                    if overlay.on_game_page() {
                        pad.gamepad = self.presses.pad_at(ms);
                    }
                }
                if let Some(overlay) = self.overlay.as_mut() {
                    overlay.set_active_device(self.input.active_device);
                    if overlay.take_quit_request() {
                        event_loop.exit();
                        return;
                    }
                    if overlay.take_reload_request() {
                        match Settings::read_from(&self.config_path) {
                            Ok(read) => {
                                self.settings = read.unwrap_or_else(|| self.settings.clone());
                                overlay.settings_dirty = true;
                                overlay.say_reloaded(true);
                            }
                            Err(e) => {
                                log::error!("[CONFIG] {}: {e}", self.config_path.display());
                                overlay.say_reloaded(false);
                            }
                        }
                        if let Some(window) = self.window.as_ref() {
                            let _ = window.request_inner_size(PhysicalSize::new(
                                self.settings.width as f64,
                                self.settings.height as f64,
                            ));
                        }
                    }
                    if let Some((rw, rh)) = overlay.take_resize_request() {
                        if let Some(window) = self.window.as_ref() {
                            let _ = window.request_inner_size(PhysicalSize::new(rw as f64, rh as f64));
                        }
                    }
                    let lost = self.audio.is_lost() && self.audio_tried.elapsed().as_secs() >= 3;
                    if lost || self.speakers != self.settings.speakers {
                        self.speakers = self.settings.speakers;
                        self.audio_tried = Instant::now();
                        self.audio.restart(self.speakers);
                        #[cfg(feature = "link-xboxrecomp")]
                        {
                            share_audio(&self.audio);
                            if let Some(sounds) = self.art.sounds.clone() {
                                self.audio.sink().with_scene(|p| p.set_sounds(sounds));
                            }
                        }
                    }
                    if overlay.settings_dirty {
                        let size = PhysicalSize::new(self.settings.width, self.settings.height);
                        overlay.settings_dirty = false;
                        if let Some(renderer) = self.renderer.as_mut() {
                            renderer.set_vsync(self.settings.vsync);
                        }
                        if self.last_display_mode != self.settings.display_mode {
                            if let Some(window) = self.window.as_ref() {
                                apply_display_mode(window, self.settings.display_mode, size);
                            }
                            self.last_display_mode = self.settings.display_mode;
                        }
                        #[cfg(feature = "link-xboxrecomp")]
                        apply_guest_aspect(self.settings.aspect);
                        #[cfg(feature = "link-xboxrecomp")]
                        apply_frame_rate(self.settings.frame_rate);
                        #[cfg(feature = "link-xboxrecomp")]
                        if let Some(lock) = SHARED_NV2A.get() {
                            if let Ok(mut nv) = lock.lock() {
                                nv.set_aniso(self.settings.aniso);
                                nv.set_frame_rate(self.settings.frame_rate);
                                nv.set_msaa(self.settings.msaa);
                                nv.set_stochastic(self.settings.stochastic_tiling, self.settings.stochastic_strength);
                                nv.set_ao(self.settings.ao_mode, self.settings.ao_strength);
                            }
                        }
                    }
                }
                #[cfg(feature = "link-xboxrecomp")]
                if let (Some(window), Some(lock)) = (self.window.as_ref(), SHARED_NV2A.get()) {
                    let height = window.inner_size().height;
                    let still = std::mem::replace(&mut self.last_height, height) == height && height > 0;
                    if let Some(mut nv) = lock.lock().ok().filter(|_| still) {
                        if nv.set_lines(self.settings.render_lines(height)) {
                            // The last picture stays until the game has drawn one at the new size
                            self.new_output = Some(NV2A_FLIPS.load(std::sync::atomic::Ordering::Relaxed));
                        }
                    }
                }
                #[cfg(feature = "link-xboxrecomp")]
                if let Some(st) = SHARED_INPUT.get() {
                    if let Ok(mut guard) = st.lock() {
                        *guard = pad;
                    }
                }
                #[cfg(not(feature = "link-xboxrecomp"))]
                let _ = pad;

                let status_str = self
                    .boot_status
                    .lock()
                    .map(|s| s.clone())
                    .unwrap_or_default();

                if let (Some(window), Some(renderer), Some(overlay)) = (
                    self.window.as_ref(),
                    self.renderer.as_mut(),
                    self.overlay.as_mut(),
                ) {
                    #[cfg_attr(not(feature = "link-xboxrecomp"), allow(unused_mut))]
                    let mut use_nv2a = false;
                    #[cfg(feature = "link-xboxrecomp")]
                    {
                        static GUI_FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                        let fc = GUI_FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                        let mut ov_non_black = 0u32;
                        // SAFETY: checks active XMV overlay and copies RGBA if enabled.
                        let ov_active = unsafe {
                            hp2_ffi::hp2_copy_overlay_rgba(
                                self.fb_rgba.as_mut_ptr(),
                                640,
                                480,
                                &mut ov_non_black,
                            ) != 0
                        };
                        let nv_flips = NV2A_FLIPS.load(std::sync::atomic::Ordering::Relaxed);
                        if self.settings.frame_rate > 60 {
                            let mut picked = None;
                            if let Some(q) = self.tween_queue.as_ref() {
                                if let Ok(mut q) = q.lock() {
                                    // Two that come together are shown one after the other; what is older is late
                                    let ready = q.iter().take_while(|f| f.due <= now).count();
                                    q.drain(..ready.saturating_sub(2));
                                    if ready > 0 {
                                        picked = q.pop_front();
                                    }
                                }
                            }
                            if let Some(frame) = picked {
                                renderer.set_nv2a_output_sized(&frame.view, frame.width, frame.height);
                                self.showing_tween = Some((now, nv_flips));
                                self.tweens_shown += 1;
                                self.new_output = None;
                            } else if self
                                .showing_tween
                                .is_some_and(|(at, flips)| now.duration_since(at).as_secs_f32() > 0.25 && nv_flips > flips)
                                || self.new_output.is_some_and(|at| nv_flips > at)
                            {
                                if let Some(Ok(nv)) = SHARED_NV2A.get().map(|n| n.lock()) {
                                    let (rw, rh) = nv.resolution();
                                    renderer.set_nv2a_output_sized(&nv.output_view, rw, rh);
                                    self.showing_tween = None;
                                    self.new_output = None;
                                }
                            }
                        } else {
                            if let Some(q) = self.tween_queue.as_ref() {
                                if let Ok(mut q) = q.lock() {
                                    q.clear();
                                }
                            }
                            if self.showing_tween.take().is_some() || self.new_output.is_some_and(|at| nv_flips > at) {
                                if let Some(Ok(nv)) = SHARED_NV2A.get().map(|n| n.lock()) {
                                    let (rw, rh) = nv.resolution();
                                    renderer.set_nv2a_output_sized(&nv.output_view, rw, rh);
                                    self.new_output = None;
                                }
                            }
                        }
                        // SAFETY: reads a flag.
                        let bars = ov_active && unsafe { hp2_ffi::hp2_film_has_bars() != 0 };
                        renderer.set_film(bars);
                        if ov_active {
                            renderer.upload_framebuffer(&self.fb_rgba, 640, 480);
                            if fc == 1 || fc % 60 == 0 {
                                log::info!("[GUI] frame={fc} overlay non_black={ov_non_black}");
                            }
                            if let Ok(mut s) = self.boot_status.lock() {
                                *s = format!("XMV video | non_black={ov_non_black}");
                            }
                        } else if nv_flips > 0 {
                            use_nv2a = true;
                            if fc == 1 || fc % 60 == 0 {
                                log::info!("[GUI] frame={fc} nv2a_gpu flips={nv_flips}");
                            }
                            if let Ok(mut s) = self.boot_status.lock() {
                                *s = format!("Vulkan NV2A | flips={nv_flips}");
                            }
                        } else if let Some((va, pitch, flips, non_black)) = sample_guest_framebuffer(&mut self.fb_rgba) {
                            renderer.upload_framebuffer(&self.fb_rgba, 640, 480);
                            if fc == 1 || fc % 60 == 0 {
                                log::info!("[GUI] frame={fc} sw va=0x{va:08X} pitch={pitch} flips={flips} non_black={non_black}");
                            }
                            if let Ok(mut s) = self.boot_status.lock() {
                                *s = format!("Guest live | flips={flips} | non_black={non_black}");
                            }
                        }
                    }
                    // The game's own frames: the window's say nothing of how the game runs. While it draws none, the window's
                    self.fps_frames += 1;
                    let since = self.fps_since.0.elapsed().as_secs_f32();
                    if since >= 0.5 {
                        #[cfg(feature = "link-xboxrecomp")]
                        let flips = NV2A_FLIPS.load(std::sync::atomic::Ordering::Relaxed);
                        #[cfg(not(feature = "link-xboxrecomp"))]
                        let flips = 0u64;
                        let game = flips.saturating_sub(self.fps_since.1);
                        // Above 60 the pictures between two steps are what is seen; the game's own stay at 60
                        #[cfg(feature = "link-xboxrecomp")]
                        let game = match std::mem::take(&mut self.tweens_shown) {
                            0 => game,
                            shown => shown,
                        };
                        overlay.set_fps(if game > 0 { game as f32 } else { self.fps_frames as f32 } / since);
                        (self.fps_since, self.fps_frames) = ((now, flips), 0);
                    }
                    let sz = window.inner_size();
                    if sz.width > 0 && sz.height > 0 && renderer.surface_size() != (sz.width, sz.height) {
                        renderer.resize(sz.width, sz.height);
                    }
                    let cfg_path = &self.config_path;
                    let settings = &mut self.settings;
                    let snapshot = settings.clone();
                    #[cfg(feature = "link-xboxrecomp")]
                    let title_up = overlay.over_title();
                    #[cfg(feature = "link-xboxrecomp")]
                    {
                        drawer::set_hidden(title_up);
                        renderer.set_covered(title_up);
                    }
                    let result = renderer.render_frame_src(&snapshot, use_nv2a, |dev, q, enc, view, _fmt, w, h| {
                        #[cfg(feature = "link-xboxrecomp")]
                        let mut heard = (hp2_audio::scene::Heard::default(), 0.0, None);
                        #[cfg(feature = "link-xboxrecomp")]
                        if overlay.over_title() {
                            if let Some(scene) = self.art.title.scene() {
                                let th = snapshot.render_lines(h).min(h).max(1);
                                let tw = ((th as f32 * w as f32 / h.max(1) as f32).round() as u32).max(1);
                                if scene.render(dev, q, enc, (tw, th), dt) {
                                    overlay.set_title_view(dev, scene.view().unwrap());
                                }
                                let (near, side, pitch, rush) = scene.engine();
                                let engine = hp2_audio::scene::Heard { near, side, pitch, rush };
                                heard = (engine, bridge::effects_volume(), scene.take_stroke());
                            }
                        }
                        #[cfg(feature = "link-xboxrecomp")]
                        self.audio.sink().bring_forward(overlay.over_title());
                        #[cfg(feature = "link-xboxrecomp")]
                        self.audio.sink().with_scene(|p| {
                            p.hear(heard.0, heard.1);
                            if let Some(s) = heard.2 {
                                log::debug!("[MENU] thunder {s:?} engine {:?} volume {}", heard.0, heard.1);
                                p.thunder(s.n, if s.seen { 0.15 } else { 0.8 }, s.side);
                            }
                            if let Some(cue) = overlay.take_cue() {
                                p.cue(cue as usize, bridge::effects_volume());
                            }
                        });
                        overlay.render(dev, q, enc, view, window, w, h, settings, cfg_path, &status_str);
                    });
                    match result {
                        Ok(()) => {}
                        Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                            let sz = window.inner_size();
                            log::info!("[GPU] surface lost/outdated; reconfiguring to {}x{}", sz.width, sz.height);
                            renderer.reconfigure_surface(sz.width, sz.height);
                        }
                        Err(wgpu::SurfaceError::Timeout) => {
                            log::warn!("[GPU] surface acquire timeout; skipping frame");
                        }
                        Err(wgpu::SurfaceError::OutOfMemory) => {
                            log::error!("[GPU] surface out of memory");
                            event_loop.exit();
                        }
                        Err(wgpu::SurfaceError::Other) => {
                            log::warn!("[GPU] surface error (other); skipping frame");
                        }
                    }
                    // Follow the configured frame rate, letting AutoVsync pace when it already matches or caps the rate.
                    let screen = window.current_monitor().and_then(|m| m.refresh_rate_millihertz());
                    if let Some(period) = menu_frame_period(self.settings.frame_rate, screen, renderer.waits_for_screen()) {
                        // From the last turn's time, not from now: a turn that came late is made up for by the next
                        let done = Instant::now();
                        self.next_turn = (self.next_turn + period).clamp(done.checked_sub(period).unwrap_or(done), done + period);
                        std::thread::sleep(self.next_turn.saturating_duration_since(done));
                    }
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    crash::install();
    log::info!("=== HP2-Recompiled (Linux / Rust host) ===");
    let game_dir = find_game_dir();
    let settings = Settings::load_from(&config_path());
    #[cfg(feature = "link-xboxrecomp")]
    let (preloaded_xbe, audio) = match init_guest_memory_early(&game_dir, &settings) {
        Ok((data, audio)) => {
            log::info!("[BOOT] guest memory, kernel & audio ready ({} bytes XBE)", data.len());
            (Some(data), audio)
        }
        Err(e) => {
            log::error!("[BOOT] {e}");
            (None, AudioOutput::start(settings.speakers))
        }
    };
    #[cfg(not(feature = "link-xboxrecomp"))]
    let audio = AudioOutput::start(settings.speakers);
    if env::args().any(|a| a == "--headless") {
        let _keep_audio = audio;
        log::info!("[HEADLESS] game_dir={}", game_dir.display());
        #[cfg(feature = "link-xboxrecomp")]
        {
            if nv2a_gpu_requested() && SHARED_NV2A.get().is_none() {
                match hp2_gpu::nv2a::Nv2aBackend::new_headless(settings.internal_scale.clamp(1, 4)) {
                    Ok(mut nv) => {
                        nv.set_lines(settings.render_lines(settings.height));
                        nv.set_aniso(settings.aniso);
                        nv.set_frame_rate(settings.frame_rate);
                        nv.set_msaa(settings.msaa);
                        hp2_ui::redraw_ahead(restore());
                        nv.set_redraw(hp2_ui::redraw);
                        nv.set_stochastic(settings.stochastic_tiling, settings.stochastic_strength);
                        nv.set_ao(settings.ao_mode, settings.ao_strength);
                        // SAFETY: guest memory layout is initialized above.
                        nv.set_guest_mem_offset(unsafe { hp2_ffi::g_xbox_mem_offset } as usize);
                        drawer::start(nv);
                    }
                    Err(e) => log::warn!("[NV2A-GPU] headless init failed, using software: {e}"),
                }
            }
            let mut nav = bridge::NavScript::parse(&env::var("HP2_NAV_SCRIPT").unwrap_or_default());
            let scripted = !nav.is_empty();
            bridge::set_native_menu(nav.uses_menu());
            bridge::publish(&settings, false);
            texts::keep_up(settings.game_text, &config_path());
            let status = Arc::new(Mutex::new(String::new()));
            if let Some(xbe) = preloaded_xbe {
                spawn_guest_thread(xbe, Arc::clone(&status));
            }
            let secs = env::var("HP2_HEADLESS_SECS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(3);
            let auto_start = env::var("HP2_AUTO_SKIP_TEST").ok().as_deref() == Some("1");
            let dump_dir = env::var("HP2_MULTI_DUMP_DIR").ok();
            let mut next_dump = 0usize;
            let dump_times: Vec<u64> = env::var("HP2_DUMP_TIMES")
                .ok()
                .map(|s| s.split(',').filter_map(|p| p.trim().parse::<u64>().ok()).collect())
                .filter(|v: &Vec<u64>| !v.is_empty())
                .unwrap_or_else(|| vec![8, 12, 16, 20, 24, 28]);
            let start_t = Instant::now();
            while start_t.elapsed() < std::time::Duration::from_secs(secs) {
                let elapsed_s = start_t.elapsed().as_secs();
                let elapsed_ms = start_t.elapsed().as_millis();
                if scripted {
                    let gamepad = nav.pad_at(elapsed_ms);
                    if let Some(mut st) = SHARED_INPUT.get().and_then(|l| l.lock().ok()) {
                        st.packet_number = st.packet_number.wrapping_add(1);
                        st.gamepad = gamepad;
                    }
                } else if auto_start && elapsed_s >= 4 {
                    if let Some(lock) = SHARED_INPUT.get() {
                        if let Ok(mut st) = lock.lock() {
                            st.packet_number = st.packet_number.wrapping_add(1);
                            st.gamepad.buttons = 0;
                            st.gamepad.analog_buttons = [0; 8];
                            if dump_dir.is_some() {
                                // Scripted test navigation: skip intro -> press Start -> Down to Options -> A -> Down
                                if (4..12).contains(&elapsed_s) && (elapsed_ms / 250) % 2 == 0 {
                                    st.gamepad.buttons = hp2_ffi::buttons::START;
                                } else if elapsed_s == 16 && (elapsed_ms % 1000) < 250 {
                                    st.gamepad.buttons = hp2_ffi::buttons::DPAD_DOWN;
                                } else if elapsed_s == 18 && (elapsed_ms % 1000) < 250 {
                                    st.gamepad.buttons = hp2_ffi::buttons::DPAD_DOWN;
                                } else if elapsed_s == 20 && (elapsed_ms % 1000) < 250 {
                                    st.gamepad.analog_buttons[hp2_ffi::analog::A] = 255;
                                } else if elapsed_s == 24 && (elapsed_ms % 1000) < 250 {
                                    st.gamepad.buttons = hp2_ffi::buttons::DPAD_DOWN;
                                }
                            } else if (elapsed_ms / 300) % 2 == 0 {
                                st.gamepad.buttons = hp2_ffi::buttons::START;
                                st.gamepad.analog_buttons[hp2_ffi::analog::A] = 255;
                            }
                        }
                    }
                }
                if let Some(ref dir) = dump_dir {
                    if next_dump < dump_times.len() && elapsed_s >= dump_times[next_dump] {
                        let path = format!("{dir}/screen_{}s.ppm", dump_times[next_dump]);
                        if let Some((w, h, rgba, about)) = headless_picture() {
                            let _ = write_ppm(&path, w, h, &rgba);
                            log::info!("[MULTIDUMP] {path} {about}");
                        }
                        next_dump += 1;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
            log::info!(
                "[HEADLESS] io input_polls={} audio_submits={} audio_peak={}",
                INPUT_POLLS.load(std::sync::atomic::Ordering::Relaxed),
                AUDIO_SUBMITS.load(std::sync::atomic::Ordering::Relaxed),
                AUDIO_PEAK.load(std::sync::atomic::Ordering::Relaxed)
            );
            #[cfg(feature = "link-xboxrecomp")]
            {
                if let Some((w, h, rgba, about)) = headless_picture() {
                    log::info!("[HEADLESS] fb {about}");
                    if let Ok(dump_path) = env::var("HP2_DUMP_FB") {
                        match write_ppm(&dump_path, w, h, &rgba) {
                            Ok(()) => log::info!("[HEADLESS] dumped {dump_path}"),
                            Err(e) => log::warn!("[HEADLESS] dump failed: {e}"),
                        }
                    }
                } else {
                    log::warn!("[HEADLESS] no framebuffer ready yet");
                }
            }
            log::info!("[HEADLESS] status={}", status.lock().map(|s| s.clone()).unwrap_or_default());
        }
        return;
    }
    let event_loop = EventLoop::new().expect("create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(
        settings,
        audio,
        #[cfg(feature = "link-xboxrecomp")]
        preloaded_xbe,
    );
    let ran = event_loop.run_app(&mut app);
    #[cfg(feature = "link-xboxrecomp")]
    bridge::shut_down();
    ran.expect("run event loop");
}

fn menu_frame_period(frame_rate: u32, screen_mhz: Option<u32>, waits_for_screen: bool) -> Option<Duration> {
    let wanted = frame_rate.clamp(1, 240);
    let sleep = !waits_for_screen || screen_mhz.is_some_and(|hz| wanted * 1000 + 1_000 < hz);
    sleep.then(|| Duration::from_secs_f64(1.0 / wanted as f64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hp2_ffi::{analog, buttons, XboxGamepad};

    #[test]
    fn menu_frame_period_follows_requested_rate() {
        assert_eq!(menu_frame_period(30, Some(144_000), false).unwrap(), Duration::from_secs_f64(1.0 / 30.0));
        assert_eq!(menu_frame_period(60, Some(144_000), false).unwrap(), Duration::from_secs_f64(1.0 / 60.0));
        assert_eq!(menu_frame_period(75, Some(144_000), false).unwrap(), Duration::from_secs_f64(1.0 / 75.0));
        assert_eq!(menu_frame_period(100, Some(144_000), false).unwrap(), Duration::from_secs_f64(1.0 / 100.0));
        assert_eq!(menu_frame_period(144, Some(165_000), false).unwrap(), Duration::from_secs_f64(1.0 / 144.0));
        assert_eq!(menu_frame_period(60, Some(144_000), true), Some(Duration::from_secs_f64(1.0 / 60.0)));
        assert_eq!(menu_frame_period(60, Some(60_000), true), None);
        assert_eq!(menu_frame_period(100, Some(60_000), true), None);
    }

    #[test]
    fn a_held_direction_repeats_and_a_button_does_not() {
        let mut nav = PadNav::default();
        let mut g = XboxGamepad { thumb_ly: -32000, ..Default::default() };
        g.analog_buttons[analog::A] = 255;
        let back = MenuNavAction::Back;
        assert_eq!(nav.step(&g, back, 0.016), [MenuNavAction::Down, MenuNavAction::Confirm]);
        assert!(nav.step(&g, back, 0.2).is_empty());
        assert_eq!(nav.step(&g, back, 0.3), [MenuNavAction::Down]);
        g = XboxGamepad { buttons: buttons::START, ..Default::default() };
        assert_eq!(nav.step(&g, back, 0.016), [back]);
    }

    #[test]
    fn the_press_that_closed_a_menu_never_reaches_the_game() {
        let mut muted = Muted::default();
        let pressed = || {
            let mut g = XboxGamepad { buttons: buttons::START, ..Default::default() };
            g.analog_buttons[analog::A] = 200;
            g
        };
        let mut g = pressed();
        muted.apply(&mut g, true);
        g = pressed();
        muted.apply(&mut g, false);
        assert_eq!((g.buttons, g.analog_buttons[analog::A]), (0, 0));
        muted.apply(&mut XboxGamepad::default(), false);
        g = pressed();
        muted.apply(&mut g, false);
        assert_eq!((g.buttons, g.analog_buttons[analog::A]), (buttons::START, 200));
    }
}
