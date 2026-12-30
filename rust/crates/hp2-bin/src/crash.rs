//! POSIX crash handler (SIGSEGV/SIGBUS/SIGILL/SIGFPE) with dedicated altstack
//! and APU MMIO trap forwarding, ported from `port/src/main_linux.c.orig`.

#[cfg(unix)]
mod unix {
    use libc::{c_int, c_void, sigaction, sigaltstack, sigemptyset, siginfo_t, stack_t, SA_ONSTACK, SA_SIGINFO};
    use std::mem;
    use std::ptr;

    #[cfg(feature = "link-xboxrecomp")]
    const APU_TRAP_BASE: u32 = 0xFE80_0000;
    #[cfg(feature = "link-xboxrecomp")]
    const APU_TRAP_END: u32 = 0xFE83_0000;

    const ALT_STACK_LEN: usize = 64 * 1024;
    static mut ALT_STACK: [u8; ALT_STACK_LEN] = [0; ALT_STACK_LEN];

    extern "C" fn handler(sig: c_int, si: *mut siginfo_t, uctx: *mut c_void) {
        #[cfg(not(feature = "link-xboxrecomp"))]
        let _ = si;
        #[cfg(feature = "link-xboxrecomp")]
        unsafe {
            if sig == libc::SIGSEGV
                && !si.is_null()
                && hp2_ffi::g_xbox_mem_offset != 0
                && !hp2_ffi::g_apu_state.is_null()
            {
                let fault = (*si).si_addr() as usize;
                let va = fault.wrapping_sub(hp2_ffi::g_xbox_mem_offset as usize) as u32;
                if (APU_TRAP_BASE..APU_TRAP_END).contains(&va)
                    && hp2_ffi::apu_hook_handle_mmio_signal(uctx, va)
                {
                    return;
                }
            }
        }
        let _ = uctx;
        let msg: &[u8] = match sig {
            libc::SIGSEGV => b"\n[CRASH] SIGSEGV\n",
            libc::SIGBUS => b"\n[CRASH] SIGBUS\n",
            libc::SIGILL => b"\n[CRASH] SIGILL\n",
            libc::SIGFPE => b"\n[CRASH] SIGFPE\n",
            _ => b"\n[CRASH] signal\n",
        };
        // SAFETY: `write` and `backtrace_symbols_fd` to stderr for post-mortem diagnostics.
        unsafe {
            libc::write(libc::STDERR_FILENO, msg.as_ptr() as *const c_void, msg.len());
            #[cfg(feature = "link-xboxrecomp")]
            if !si.is_null() {
                let fault = (*si).si_addr() as usize;
                let mut buf = [0u8; 96];
                let va = if hp2_ffi::g_xbox_mem_offset != 0 {
                    fault.wrapping_sub(hp2_ffi::g_xbox_mem_offset as usize) as u32
                } else {
                    0
                };
                let line = format!("  fault=0x{fault:x} xbox_va=0x{va:08x}\n");
                let n = line.len().min(buf.len());
                buf[..n].copy_from_slice(&line.as_bytes()[..n]);
                libc::write(libc::STDERR_FILENO, buf.as_ptr() as *const c_void, n);
            }
            let mut frames = [ptr::null_mut(); 16];
            let count = libc::backtrace(frames.as_mut_ptr(), frames.len() as c_int);
            if count > 0 {
                libc::backtrace_symbols_fd(frames.as_ptr(), count, libc::STDERR_FILENO);
            }
            libc::_exit(128 + sig);
        }
    }

    pub fn install() {
        // SAFETY: installs process signal altstack and handler for fatal signals.
        unsafe {
            let ss = stack_t {
                ss_sp: ptr::addr_of_mut!(ALT_STACK) as *mut c_void,
                ss_flags: 0,
                ss_size: ALT_STACK_LEN,
            };
            sigaltstack(&ss, ptr::null_mut());

            let mut sa: sigaction = mem::zeroed();
            sa.sa_sigaction = handler as *const () as usize;
            sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
            sigemptyset(&mut sa.sa_mask);
            for sig in [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE] {
                sigaction(sig, &sa, ptr::null_mut());
            }
        }
    }
}

pub fn install() {
    #[cfg(unix)]
    unix::install();
}
