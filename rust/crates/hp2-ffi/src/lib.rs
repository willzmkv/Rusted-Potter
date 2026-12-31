#[cfg(feature = "link-xboxrecomp")]
use std::ffi::{c_char, c_int, c_void};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;

/// Xbox controller button bitmasks (matches XDK `XINPUT_GAMEPAD`).
pub mod buttons {
    pub const DPAD_UP: u16 = 0x0001;
    pub const DPAD_DOWN: u16 = 0x0002;
    pub const DPAD_LEFT: u16 = 0x0004;
    pub const DPAD_RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const LEFT_THUMB: u16 = 0x0040;
    pub const RIGHT_THUMB: u16 = 0x0080;
}

/// Analog button indices matching Xbox `bAnalogButtons[8]`.
pub mod analog {
    pub const A: usize = 0;
    pub const B: usize = 1;
    pub const X: usize = 2;
    pub const Y: usize = 3;
    pub const BLACK: usize = 4;
    pub const WHITE: usize = 5;
    pub const LT: usize = 6;
    pub const RT: usize = 7;
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XboxGamepad {
    pub buttons: u16,
    pub analog_buttons: [u8; 8],
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XboxInputState {
    pub packet_number: u32,
    pub gamepad: XboxGamepad,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GpuSurface {
    pub data_va: u32,
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub format: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GpuClearParams {
    pub flags: u32,
    pub color: u32,
    pub z: f32,
    pub stencil: u32,
}

/// Bounds-checked view over mapped Xbox guest memory.
#[derive(Clone, Copy)]
pub struct GuestMem {
    base: *mut u8,
    len: usize,
}

impl GuestMem {
    /// # Safety
    /// Caller must ensure `base` is valid for reads and writes of `len` bytes
    /// for the lifetime of the returned `GuestMem` (or null with `len == 0`).
    pub unsafe fn from_raw(base: *mut u8, len: usize) -> Self {
        Self { base, len }
    }

    pub fn is_valid(&self) -> bool {
        !self.base.is_null() && self.len > 0
    }

    pub fn slice(&self, va: u32, size: usize) -> Option<&[u8]> {
        let start = va as usize;
        let end = start.checked_add(size)?;
        if self.base.is_null() || end > self.len {
            return None;
        }
        // SAFETY: range [start, end) was verified within [0, self.len).
        Some(unsafe { slice::from_raw_parts(self.base.add(start), size) })
    }

    pub fn slice_mut(&mut self, va: u32, size: usize) -> Option<&mut [u8]> {
        let start = va as usize;
        let end = start.checked_add(size)?;
        if self.base.is_null() || end > self.len {
            return None;
        }
        // SAFETY: range [start, end) was verified within [0, self.len).
        Some(unsafe { slice::from_raw_parts_mut(self.base.add(start), size) })
    }

    pub fn read_u32(&self, va: u32) -> Option<u32> {
        let b = self.slice(va, 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn write_u32(&mut self, va: u32, val: u32) -> bool {
        let Some(b) = self.slice_mut(va, 4) else {
            return false;
        };
        b.copy_from_slice(&val.to_le_bytes());
        true
    }
}

/// Prevent Rust panics from unwinding across an `extern "C"` boundary (which is UB).
pub fn ffi_guard<T, F: FnOnce() -> T>(default: T, f: F) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
}

#[cfg(feature = "link-xboxrecomp")]
extern "C" {
    pub fn xbox_MemoryLayoutInit(xbe_data: *const c_void, xbe_size: usize) -> bool;
    pub fn xbox_MemoryLayoutShutdown();
    pub fn xbox_GetMemoryOffset() -> isize;
    pub fn xbox_GetMemoryBase() -> *mut c_void;
    pub fn xbox_kernel_init();
    pub fn xbox_kernel_shutdown();
    pub fn xbox_path_init(game_dir: *const c_char, save_dir: *const c_char);
    pub fn xbox_kernel_bridge_setup();
    pub fn xbox_GuestMainThread();
    pub fn xbox_OhciInit();
    pub fn xbox_Nv2aMirrorFence(dev_ptr_va: u32, inserted_off: u32, completed_off: u32);
    pub fn xbox_Nv2aFenceEvent(event_off: u32);
    pub fn xbox_WatchdogStart();
    pub fn mcpx_apu_init_standalone(ram_ptr: *mut u8) -> *mut c_void;
    pub fn apu_hook_handle_mmio_signal(uctx: *mut c_void, fault_xbox_va: u32) -> bool;
    pub fn xbe_entry_point();
    pub fn recomp_dispatch_init() -> c_int;
    pub fn hp2_init_guest_stack();
    pub fn hp2_get_framebuffer(out_va: *mut u32, out_pitch: *mut u32, out_flips: *mut u32) -> c_int;
    pub fn hp2_copy_overlay_rgba(dst_rgba: *mut u8, dst_w: u32, dst_h: u32, out_non_black: *mut u32) -> c_int;
    pub fn hp2_film_has_bars() -> c_int;
    pub fn nv2a_tex_texel(t: *const c_void, face_offset: u32, u: u32, v: u32, out_argb: *mut u32) -> c_int;
    pub fn nv2a_set_aspect(aspect: f32);
    pub static mut g_xbox_mem_offset: isize;
    pub static mut g_apu_state: *mut c_void;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_mem_bounds_checked() {
        let mut backing = vec![0u8; 64];
        // SAFETY: backing lives for the whole test and has 64 bytes.
        let mut mem = unsafe { GuestMem::from_raw(backing.as_mut_ptr(), backing.len()) };
        assert!(mem.write_u32(8, 0xDEAD_BEEF));
        assert_eq!(mem.read_u32(8), Some(0xDEAD_BEEF));
        assert_eq!(mem.read_u32(62), None);
        assert!(!mem.write_u32(u32::MAX, 1));
    }

    #[test]
    fn ffi_guard_catches_panic() {
        let v = ffi_guard(-1, || panic!("boom"));
        assert_eq!(v, -1);
    }
}
