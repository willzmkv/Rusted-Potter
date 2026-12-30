//! What the guest-side glue in `port/linux` asks of the host, and the guest's pause.
//!
//! The ids and values are kept in step with `port/linux/host.h`.

use hp2_config::{AspectMode, MoveMode, Settings};
use hp2_ui::{GameCommand, GameScreen};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const SETTINGS: usize = 7;
static VALUES: [AtomicI32; SETTINGS] = [const { AtomicI32::new(0) }; SETTINGS];
static NATIVE_MENU: AtomicBool = AtomicBool::new(false);

const SCREEN_GAME: u32 = 1;
const SCREEN_TITLE: u32 = 2;
const SCREEN_TITLE_SAVE: u32 = 4;
const SCREEN_PAUSE: u32 = 8;
/// A screen counts as up this long after the guest last ran it.
const SCREEN_MS: u32 = 400;
static SCREEN: AtomicU32 = AtomicU32::new(0);
static SCREEN_AT: AtomicU32 = AtomicU32::new(0);

static MOUSE_CAMERA: AtomicBool = AtomicBool::new(false);
static MOUSE_LOOK: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));

static COMMAND: AtomicI32 = AtomicI32::new(0);
static RUMBLE: AtomicU32 = AtomicU32::new(0);
static PAUSED: AtomicBool = AtomicBool::new(false);
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

pub fn aspect_ratio(aspect: AspectMode) -> f32 {
    match aspect {
        AspectMode::Standard | AspectMode::Stretch => 4.0 / 3.0,
        AspectMode::Wide => 16.0 / 9.0,
        AspectMode::Ultrawide => 21.0 / 9.0,
        AspectMode::SuperWide => 32.0 / 9.0,
    }
}

/// Hand the guest side the settings it reads (`hp2_setting`).
pub fn publish(s: &Settings, kbm_active: bool) {
    let move_mode = match s.move_mode {
        MoveMode::SlowWalk => 0,
        MoveMode::Walk => 1,
        MoveMode::Run => 2,
    };
    // HP2_INTRO_SKIP=0/1 still wins over the setting, for test runs.
    let intro = std::env::var("HP2_INTRO_SKIP").map_or(s.intro_skip, |v| v == "1");
    let values = [
        intro as i32,
        s.cutscene_skip as i32,
        move_mode,
        s.fov as i32,
        (aspect_ratio(s.aspect) * 1000.0).round() as i32,
        NATIVE_MENU.load(Relaxed) as i32,
        kbm_active as i32,
    ];
    MOUSE_CAMERA.store(kbm_active && s.kbm && s.mouse_capture, Relaxed);
    for (slot, v) in VALUES.iter().zip(values) {
        slot.store(v, Relaxed);
    }
}

/// Turn the camera by this much (yaw, pitch; radians) on the guest's next step.
pub fn add_mouse_look((yaw, pitch): (f32, f32)) {
    if let Ok(mut look) = MOUSE_LOOK.lock() {
        look.0 += yaw;
        look.1 += pitch;
    }
}

pub fn take_mouse_look() -> (f32, f32) {
    MOUSE_LOOK.lock().map(|mut look| std::mem::take(&mut *look)).unwrap_or_default()
}

/// Whether the Rust menu stands in for the game's title and pause rows (`RECOMP_NATIVE_MENU=0`: never).
pub fn set_native_menu(on: bool) {
    let allowed = std::env::var("RECOMP_NATIVE_MENU").map_or(true, |v| v != "0");
    NATIVE_MENU.store(on && allowed, Relaxed);
}

pub fn screen() -> GameScreen {
    let bits = SCREEN.load(Relaxed);
    if now_ms().wrapping_sub(SCREEN_AT.load(Relaxed)) > SCREEN_MS {
        return GameScreen::Other;
    }
    match bits {
        b if b & SCREEN_TITLE != 0 => GameScreen::Title { has_save: b & SCREEN_TITLE_SAVE != 0 },
        b if b & SCREEN_PAUSE != 0 => GameScreen::Paused,
        b if b & SCREEN_GAME != 0 => GameScreen::Playing,
        _ => GameScreen::Other,
    }
}

pub fn send(cmd: GameCommand) {
    COMMAND.store(cmd as i32, Relaxed);
}

/// Stop or resume the whole guest: its render thread waits in the flip, its audio thread in the submit.
pub fn set_paused(on: bool) {
    PAUSED.store(on, Relaxed);
}

/// Let threads parked by the pause run again before the process leaves.
pub fn shut_down() {
    SHUTDOWN.store(true, Relaxed);
}

/// Called by guest threads. Never with the renderer's lock held: the window draws while this waits.
pub fn wait_while_paused() {
    while PAUSED.load(Relaxed) && !SHUTDOWN.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// The motor speeds the game last asked for.
pub fn rumble() -> (u16, u16) {
    let v = RUMBLE.load(Relaxed);
    ((v >> 16) as u16, v as u16)
}

#[no_mangle]
pub extern "C" fn hp2_setting(id: i32) -> i32 {
    VALUES.get(id as usize).map_or(0, |v| v.load(Relaxed))
}

/// # Safety
/// `yaw` and `pitch` point to writable floats.
#[no_mangle]
pub unsafe extern "C" fn hp2_mouse_look(yaw: *mut f32, pitch: *mut f32) -> i32 {
    let look = take_mouse_look();
    // SAFETY: the caller's two locals.
    unsafe { (*yaw, *pitch) = look };
    MOUSE_CAMERA.load(Relaxed) as i32
}

#[no_mangle]
pub extern "C" fn hp2_screen_seen(bits: i32) {
    SCREEN.store(bits as u32, Relaxed);
    SCREEN_AT.store(now_ms(), Relaxed);
}

#[no_mangle]
pub extern "C" fn hp2_menu_command(title: i32) -> i32 {
    let cmd = COMMAND.load(Relaxed);
    let for_title = (1..=3).contains(&cmd);
    if cmd == 0 || for_title != (title != 0) {
        return 0;
    }
    COMMAND.store(0, Relaxed);
    cmd
}

#[no_mangle]
pub extern "C" fn hp2_input_rumble(left: u32, right: u32) {
    RUMBLE.store((left.min(0xFFFF) << 16) | right.min(0xFFFF), Relaxed);
}

/// `HP2_NAV_SCRIPT="ms:BTN:dur,…"`: a pad played from a script, for headless runs.
/// Sticks are `LU LD LL LR` and `RU RD RL RR`; `CMD1`…`CMD6` send a menu command (`GameCommand`).
pub struct NavScript(Vec<(u128, u128, String)>);

impl NavScript {
    pub fn parse(s: &str) -> Self {
        Self(
            s.split(',')
                .filter_map(|item| {
                    let mut it = item.trim().split(':');
                    let t0 = it.next()?.parse().ok()?;
                    let btn = it.next()?.to_string();
                    let dur = it.next().and_then(|d| d.parse().ok()).unwrap_or(220);
                    Some((t0, dur, btn))
                })
                .collect(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn uses_menu(&self) -> bool {
        self.0.iter().any(|(_, _, b)| b.starts_with("CMD"))
    }

    pub fn pad_at(&mut self, ms: u128) -> hp2_ffi::XboxGamepad {
        use hp2_ffi::{analog, buttons};
        let mut g = hp2_ffi::XboxGamepad::default();
        self.0.retain(|(t0, _, btn)| match btn.strip_prefix("CMD") {
            Some(n) if ms >= *t0 => {
                COMMAND.store(n.parse().unwrap_or(0), Relaxed);
                false
            }
            _ => true,
        });
        for (t0, dur, btn) in &self.0 {
            if ms < *t0 || ms >= t0 + dur {
                continue;
            }
            match btn.as_str() {
                "START" => g.buttons |= buttons::START,
                "BACK" => g.buttons |= buttons::BACK,
                "UP" => g.buttons |= buttons::DPAD_UP,
                "DOWN" => g.buttons |= buttons::DPAD_DOWN,
                "LEFT" => g.buttons |= buttons::DPAD_LEFT,
                "RIGHT" => g.buttons |= buttons::DPAD_RIGHT,
                "A" => g.analog_buttons[analog::A] = 255,
                "B" => g.analog_buttons[analog::B] = 255,
                "X" => g.analog_buttons[analog::X] = 255,
                "Y" => g.analog_buttons[analog::Y] = 255,
                "LT" => g.analog_buttons[analog::LT] = 255,
                "RT" => g.analog_buttons[analog::RT] = 255,
                "LU" => g.thumb_ly = 32767,
                "LD" => g.thumb_ly = -32767,
                "LL" => g.thumb_lx = -32767,
                "LR" => g.thumb_lx = 32767,
                "RU" => g.thumb_ry = 32767,
                "RD" => g.thumb_ry = -32767,
                "RL" => g.thumb_rx = -32767,
                "RR" => g.thumb_rx = 32767,
                _ => {}
            }
        }
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_reach_only_their_own_menu_and_once() {
        send(GameCommand::Resume);
        assert_eq!(hp2_menu_command(1), 0);
        assert_eq!(hp2_menu_command(0), GameCommand::Resume as i32);
        assert_eq!(hp2_menu_command(0), 0);
        send(GameCommand::NewGame);
        assert_eq!(hp2_menu_command(0), 0);
        assert_eq!(hp2_menu_command(1), 1);
    }

    #[test]
    fn script_holds_buttons_for_their_time() {
        let mut s = NavScript::parse("100:LU:50,120:A:10");
        assert_eq!(s.pad_at(99).thumb_ly, 0);
        assert_eq!(s.pad_at(125).thumb_ly, 32767);
        assert_eq!(s.pad_at(125).analog_buttons[hp2_ffi::analog::A], 255);
        assert_eq!(s.pad_at(150).thumb_ly, 0);
    }
}
