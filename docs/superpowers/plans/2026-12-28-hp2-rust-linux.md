# HP2-Recompiled Rust + Linux Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build and run a native Linux port of *Harry Potter and the Chamber of Secrets* (USA Xbox XBE) backed by a Cargo workspace (`winit` + `wgpu`/Vulkan + `egui` + `cpal` + `gilrs`) linked incrementally to the existing `xboxrecomp` POSIX runtime and regenerated `port/src/recomp/gen/*.c`.

**Architecture:** Keep `tools/`, `src/` (POSIX C runtime), and non-Windows `port/src/hle_*.c` intact, and add `rust/` containing 7 focused crates (`hp2-config`, `hp2-ffi`, `hp2-audio`, `hp2-input`, `hp2-gpu`, `hp2-ui`, `hp2-bin`). `hp2-bin` orchestrates the Linux build via `build.rs` + `cmake`, hosts the `winit` event loop on the main thread, and runs `xbe_entry_point()` on a dedicated guest thread.

**Tech Stack:** Rust 1.101 (`winit`, `wgpu`, `egui`, `egui-wgpu`, `egui-winit`, `cpal`, `gilrs`, `serde`, `toml`, `libc`), CMake/Ninja/GCC (`-O2`), Python 3 + `capstone` (in `.venv`).

---

### Task 1: Extract USA ISO and run static recompilation pipeline

**Files:**
- Run: `tools.xiso unpack` on `<workdir>/Harry Potter and the Chamber of Secrets (USA).iso` -> `HP2-Recompiled/game/`
- Run: `port/regen.sh` using `.venv` with `capstone`
- Verify: `sha1sum game/default.xbe` matches `dd881f2c786464046f705bbe21f222e847d970ce`

- [ ] Extract the ISO using `python3 -m tools.xiso unpack` into `game/` (already gitignored)
- [ ] Verify SHA-1 of `game/default.xbe`
- [ ] Create `.venv` inside `HP2-Recompiled/.venv` (gitignored or outside) and install `capstone`
- [ ] Run `PATH="$PWD/.venv/bin:$PATH" bash port/regen.sh`
- [ ] Confirm `port/src/recomp/gen/` contains `recomp_*.c` and `recomp_types.h`

### Task 2: Build baseline C POSIX runtime and run existing POSIX tests

**Files:**
- Build: `xboxrecomp` CMake targets on Linux (`platform`, `xbox_kernel`, `xbox_d3d8`, `xbox_dsound`, `xbox_input`, `xbox_usb`, `xbox_apu`, `xbox_nv2a`, `xbox_video`)
- Test: `tests/adpcm_decode`, `tests/kernel_memory_posix`, `tests/memory_layout_posix`, `tests/nv2a_combiner`, `tests/nv2a_vsh`

- [ ] Configure & build root `CMakeLists.txt` with Ninja into `build-linux/`
- [ ] Inspect any Linux compile issues in `xboxrecomp` and fix minimally if needed
- [ ] Verify POSIX runtime tests pass

### Task 3: Scaffold Cargo workspace (`rust/`) + `hp2-config` + `hp2-ffi`

**Files:**
- Create: `rust/Cargo.toml`, `rust/rust-toolchain.toml`
- Create: `rust/crates/hp2-config/Cargo.toml`, `rust/crates/hp2-config/src/lib.rs`
- Create: `rust/crates/hp2-ffi/Cargo.toml`, `rust/crates/hp2-ffi/src/lib.rs`

- [ ] Implement `hp2-config` (`Settings` matching `hpcos.toml`, `RECOMP_*` overrides, `rows` table, load/save with unit tests)
- [ ] Implement `hp2-ffi` (`#[repr(C)]` types, `XboxGamepad`, `GuestMem` safe wrapper, `GpuClearParams`, `GpuSurface`, `catch_unwind` helpers, `extern "C"` declarations for `xboxrecomp`)
- [ ] Run `cargo test -p hp2-config -p hp2-ffi`

### Task 4: Implement `hp2-audio` (Xbox ADPCM + software mixer + `cpal`)

**Files:**
- Create: `rust/crates/hp2-audio/Cargo.toml`
- Create: `rust/crates/hp2-audio/src/adpcm.rs`
- Create: `rust/crates/hp2-audio/src/mixer.rs`
- Create: `rust/crates/hp2-audio/src/lib.rs`

- [ ] Implement Xbox IMA ADPCM decoder (64 frames per 36-byte block) matching `tests/adpcm_decode`
- [ ] Implement 48 kHz software mixer supporting stereo and 5.1 output, volume/pan/looping/stream packet queue
- [ ] Add `cpal` output stream behind `AudioOutput::start()`
- [ ] Export `#[no_mangle] extern "C"` DirectSound HLE bridge functions wrapped in `catch_unwind`
- [ ] Run `cargo test -p hp2-audio`

### Task 5: Implement `hp2-input` (`gilrs` + keyboard/mouse + remapping)

**Files:**
- Create: `rust/crates/hp2-input/Cargo.toml`
- Create: `rust/crates/hp2-input/src/lib.rs`

- [ ] Implement `InputState` combining `gilrs` gamepads (one-player merge option) and keyboard/mouse bindings
- [ ] Implement radial deadzone, sensitivity curve, axis inversion, button remapping, move pace (slow walk / walk / run), rumble scaling
- [ ] Add unit tests for deadzone, remapping, stick merge, and key-name parsing
- [ ] Run `cargo test -p hp2-input`

### Task 6: Implement `hp2-gpu` (`wgpu` Vulkan) and `hp2-ui` (`egui`)

**Files:**
- Create: `rust/crates/hp2-gpu/Cargo.toml`
- Create: `rust/crates/hp2-gpu/src/lib.rs`
- Create: `rust/crates/hp2-gpu/src/shaders.wgsl`
- Create: `rust/crates/hp2-gpu/src/backend.rs`
- Create: `rust/crates/hp2-gpu/src/state.rs`
- Create: `rust/crates/hp2-ui/Cargo.toml`
- Create: `rust/crates/hp2-ui/src/lib.rs`

- [ ] Implement `GpuBackend` trait matching `port/src/renderer/gpu/backend.h` (`Init`, `Clear`, `Draw`, `Copy`, `Present`, `Sync`, `SyncLate`, `Flush`, `SetGamma`)
- [ ] Implement `WgpuBackend` targeting Vulkan on Linux with WGSL vertex/fragment shaders (colored/textured quads + 3D transformed vertices + gamma + aspect letterboxing/pillarboxing)
- [ ] Implement `hp2-ui` F10 overlay and start menu in `egui` driven by `hp2-config::rows`
- [ ] Export C ABI hooks (`hp2_gpu_*`) wrapped in `catch_unwind` so D3D8 HLE can drive `wgpu`
- [ ] Run `cargo test -p hp2-gpu -p hp2-ui`

### Task 7: Implement `hp2-bin` + C/Rust Linux link integration + boot verification

**Files:**
- Create: `rust/crates/hp2-bin/Cargo.toml`
- Create: `rust/crates/hp2-bin/build.rs`
- Create: `rust/crates/hp2-bin/src/main.rs`
- Create: `rust/crates/hp2-bin/src/crash.rs`
- Create: `rust/crates/hp2-bin/src/hle_bridge.c` (minimal POSIX shim for remaining `hle_*.c` and `hle_d3d8` stub/bridge)
- Modify: `port/src/*.c` (minimal `#ifdef _WIN32` / `platform/xbox_winnt.h` guards so overrides compile cleanly on Linux without breaking Windows)

- [ ] Compile `xboxrecomp` + `port/src/recomp/gen/*.c` (`-O2`, checking TLS refs with `port/tools/check_tls_refs.py`) + Linux-ready `hle_*.c` via `hp2-bin/build.rs`
- [ ] Implement POSIX `SIGSEGV`/`SIGBUS`/`SIGILL`/`SIGFPE` altstack handler with guest register dump + APU MMIO trap hook (`apu_hook_handle_mmio_signal`)
- [ ] Implement `load_xbe`, `xbox_MemoryLayoutInit`, `xbox_kernel_init`, `xbox_path_init`, `xbox_kernel_bridge_init`, `xbox_Nv2aMirrorFence`, and dedicated guest thread calling `xbe_entry_point()`
- [ ] Run `winit` + `wgpu` + `egui` loop on the main thread
- [ ] Verify: `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo build --release -p hp2-bin`, and run smoke boot against `game/default.xbe`
