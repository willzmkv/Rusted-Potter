//! What the guest-side glue in `port/linux` asks of the host, and the guest's pause.
//!
//! The ids and values are kept in step with `port/linux/host.h`.

use hp2_config::{AspectMode, MoveMode, Settings};
use hp2_ui::{GameCommand, GameScreen};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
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
/// The longest a report holds while no new picture comes; a movie plays without any.
const SCREEN_STALL_MS: u32 = 3000;
static SCREEN: AtomicU32 = AtomicU32::new(0);
static SCREEN_AT: AtomicU32 = AtomicU32::new(0);
static SCREEN_FLIP: AtomicU64 = AtomicU64::new(0);

static MOUSE_CAMERA: AtomicBool = AtomicBool::new(false);
static MOUSE_LOOK: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));

static COMMAND: AtomicI32 = AtomicI32::new(0);
static COMMAND_AT: AtomicU32 = AtomicU32::new(0);
/// A command the game has not taken by then is dropped, as the menu has gone back to listening.
const COMMAND_MS: u32 = 2000;
static RUMBLE: AtomicU32 = AtomicU32::new(0);
static PAUSED: AtomicBool = AtomicBool::new(false);
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

/// The window's size, for the shapes that go by it.
static WINDOW: Mutex<(u32, u32)> = Mutex::new((1920, 1080));

pub fn set_window(size: (u32, u32)) {
    *WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = size;
}

/// The shape the game draws in.
pub fn aspect_ratio(aspect: AspectMode) -> f32 {
    let (w, h) = *WINDOW.lock().unwrap_or_else(|e| e.into_inner());
    match aspect {
        AspectMode::Stretch => 4.0 / 3.0,
        a => a.ratio(w, h),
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

/// The spell keys since the guest last asked, and whether the key that casts is held.
static SPELL_PICK: AtomicI32 = AtomicI32::new(0);
static SPELL_CAST: AtomicBool = AtomicBool::new(false);

pub fn set_spell_keys((pick, cast): (i32, bool)) {
    if pick != 0 {
        SPELL_PICK.store(pick, Relaxed);
    }
    SPELL_CAST.store(cast, Relaxed);
}

/// # Safety
/// `pick` points to a writable int.
#[no_mangle]
pub unsafe extern "C" fn hp2_spell_input(pick: *mut i32) -> i32 {
    // SAFETY: the caller's local.
    unsafe { *pick = SPELL_PICK.swap(0, Relaxed) };
    SPELL_CAST.load(Relaxed) as i32
}

pub fn take_mouse_look() -> (f32, f32) {
    MOUSE_LOOK.lock().map(|mut look| std::mem::take(&mut *look)).unwrap_or_default()
}

/// Whether the Rust menu stands in for the game's title and pause rows (`RECOMP_NATIVE_MENU=0`: never).
pub fn set_native_menu(on: bool) {
    let allowed = std::env::var("RECOMP_NATIVE_MENU").map_or(true, |v| v != "0");
    NATIVE_MENU.store(on && allowed, Relaxed);
}

/// The page the game is drawing, line by line, and the last whole one.
static PAGE_LINES: Mutex<(i32, Vec<hp2_ui::PageLine>)> = Mutex::new((0, Vec::new()));
static PAGE: Mutex<Option<hp2_ui::GamePage>> = Mutex::new(None);
/// The languages whose flags the page is, when it is that one.
static PAGE_FLAGS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static BLANK_FRAMES: AtomicU32 = AtomicU32::new(0);
static PAGE_ROW: AtomicI32 = AtomicI32::new(-1);
const SCREEN_PAGE: u32 = 16;
/// A page that is a picture, such as the flags of the languages: the game shows it, the menu only passes the keys on.
const SCREEN_PICTURE: u32 = 32;
const SCREEN_OVER_TITLE: u32 = 64;
const SCREEN_LOADING: u32 = 128;
/// How full the loading bar is, in thousandths.
static LOADING: AtomicU32 = AtomicU32::new(0);

#[no_mangle]
pub extern "C" fn hp2_loading(part: f32) {
    LOADING.store((part.clamp(0.0, 1.0) * 1000.0) as u32, Relaxed);
    hp2_screen_seen(SCREEN_LOADING as i32);
}

pub fn loading() -> f32 {
    LOADING.load(Relaxed) as f32 / 1000.0
}

/// The words, buttons and HUD of the picture the game is making, and of the one it last showed.
static PLAY_NEXT: Mutex<Option<hp2_ui::Overlay2d>> = Mutex::new(None);
static PLAY: Mutex<Option<hp2_ui::Overlay2d>> = Mutex::new(None);

fn play_next(add: impl FnOnce(&mut hp2_ui::Overlay2d)) {
    add(PLAY_NEXT.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default());
}

/// The game's colours double as they are drawn: 0x80 is full.
fn argb(c: u32) -> hp2_ui::egui::Color32 {
    let twice = |shift: u32| ((c >> shift & 0xFF) * 2).min(255) as u8;
    hp2_ui::egui::Color32::from_rgba_unmultiplied(twice(16), twice(8), twice(0), (c >> 24) as u8)
}

fn guest_rect(x0: f32, y0: f32, x1: f32, y1: f32) -> hp2_ui::egui::Rect {
    hp2_ui::egui::Rect::from_min_max(hp2_ui::egui::pos2(x0, y0), hp2_ui::egui::pos2(x1, y1))
}

/// # Safety
/// `text` has `n` characters.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn hp2_text_run(
    line: i32, style: i32, prompt: i32, colour: u32, edge: u32, x0: f32, y0: f32, x1: f32, y1: f32, text: *const u16, n: i32,
) {
    let chars = (0..n.max(0) as usize).map(|i| unsafe { text.add(i).read_unaligned() });
    // The edge's colour comes without an opacity of its own: it takes the letters'.
    let edge = argb((edge & 0xFF_FFFF) | (colour & 0xFF00_0000));
    let words = hp2_ui::Words {
        text: char::decode_utf16(chars).map(|c| c.unwrap_or(' ')).collect(),
        at: guest_rect(x0, y0, x1, y1),
        line: line as u32,
        color: argb(colour),
        edge: match style {
            s if s & 16 != 0 => hp2_ui::Edge::Outline(edge),
            s if s & 8 != 0 => hp2_ui::Edge::Shadow(edge),
            _ => hp2_ui::Edge::None,
        },
        font: match style {
            s if s & 1 != 0 => hp2_ui::Face::Gold,
            s if s & 32 != 0 => hp2_ui::Face::Bronze,
            _ => hp2_ui::Face::Lines,
        },
        prompt: prompt as u8,
    };
    log::debug!("[TEXT] {words:?}");
    play_next(|o| o.words.push(words));
}

#[no_mangle]
pub extern "C" fn hp2_text_box_rect(x0: f32, y0: f32, x1: f32, y1: f32, alpha: u32) {
    play_next(|o| o.text_box = Some((guest_rect(x0, y0, x1, y1), alpha.min(255) as u8)));
}

#[no_mangle]
pub extern "C" fn hp2_text_button(line: i32, code: i32, alpha: u32, x0: f32, y0: f32, x1: f32, y1: f32) {
    let mark = hp2_ui::ButtonMark { code: code as u16, line: line as u32, at: guest_rect(x0, y0, x1, y1), alpha: alpha as u8 };
    log::debug!("[TEXT] {mark:?}");
    play_next(|o| o.buttons.push(mark));
}

/// A part of the game's button cluster was drawn; its opacity is the HUD's.
#[no_mangle]
pub extern "C" fn hp2_cluster_seen(alpha: u32, page: i32) {
    play_next(|o| {
        let hud = o.hud.get_or_insert_default();
        hud.alpha = hud.alpha.max(alpha as u8);
        hud.page = page != 0;
    });
}

/// In step with `Hp2Hud` in port/linux/host.h.
#[cfg(feature = "link-xboxrecomp")]
#[repr(C)]
#[derive(Default)]
struct GuestHud {
    slots: [i32; 3],
    broom: i32,
    owned: u32,
    chosen: i32,
    pellets: i32,
    balloons: i32,
    in_match: i32,
}

#[cfg(feature = "link-xboxrecomp")]
extern "C" {
    fn hp2_hud_state(out: *mut GuestHud);
}

/// What goes over each picture the game has finished and whose commands have not been read to the end, oldest first.
#[cfg(feature = "link-xboxrecomp")]
static WRITTEN: Mutex<std::collections::VecDeque<hp2_ui::Overlay2d>> = Mutex::new(std::collections::VecDeque::new());

/// The game's own thread has finished a picture.
#[cfg(feature = "link-xboxrecomp")]
#[no_mangle]
pub extern "C" fn hp2_frame_written() {
    let mut play = PLAY_NEXT.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
    if let Some(hud) = &mut play.hud {
        let mut g = GuestHud::default();
        // SAFETY: a local the guest side fills from its own memory.
        unsafe { hp2_hud_state(&mut g) };
        (hud.slots, hud.broom, hud.owned, hud.chosen) = (g.slots, g.broom != 0, g.owned, g.chosen.max(0) as usize);
        hud.in_match = g.in_match != 0;
        (hud.pellets, hud.balloons) = (g.pellets as u32, g.balloons as u32);
    }
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    // The game waits for its pictures to be drawn before it is this far ahead: a flip has gone missing
    if written.len() >= 4 {
        written.pop_front();
    }
    written.push_back(play);
}

/// What goes over the picture whose commands have just been read; it is shown (`show_play`) when that is drawn.
#[cfg(feature = "link-xboxrecomp")]
pub fn take_play() -> Option<hp2_ui::Overlay2d> {
    WRITTEN.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
}

#[cfg(feature = "link-xboxrecomp")]
pub fn show_play(play: hp2_ui::Overlay2d) {
    *PLAY.lock().unwrap_or_else(|e| e.into_inner()) = Some(play);
}

pub fn play(aspect: AspectMode) -> hp2_ui::Overlay2d {
    let mut play = PLAY.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
    play.squeeze = 4.0 / 3.0 / aspect_ratio(aspect);
    play.aspect = (aspect != AspectMode::Stretch).then(|| aspect_ratio(aspect));
    play
}

#[no_mangle]
pub extern "C" fn hp2_page_begin(kind: i32) {
    let mut lines = PAGE_LINES.lock().unwrap_or_else(|e| e.into_inner());
    lines.0 = kind;
    lines.1.clear();
}

/// # Safety
/// `text` is a UTF-16 string that ends in 0 or has at least `n` characters.
#[no_mangle]
pub unsafe extern "C" fn hp2_page_text(style: i32, y: i32, text: *const u16, n: i32) {
    let most = if n > 0 { (n as usize).min(400) } else { 400 };
    let chars = (0..most).map(|i| unsafe { text.add(i).read_unaligned() }).take_while(|&c| c != 0);
    let line = hp2_ui::PageLine {
        text: hp2_ui::guest_string(chars),
        y,
        lettering: style & 1 != 0,
        small: style & 2 != 0,
        centred: style & 4 != 0,
    };
    PAGE_LINES.lock().unwrap_or_else(|e| e.into_inner()).1.push(line);
}

/// # Safety
/// `languages` has `n` of them.
#[no_mangle]
pub unsafe extern "C" fn hp2_page_flags(languages: *const u32, n: i32) {
    static BRAZIL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let portuguese = *BRAZIL.get_or_init(|| crate::find_game_dir().join("_BRA").is_dir());
    let games = (0..n.max(0) as usize).map(|i| unsafe { *languages.add(i) } as usize);
    let all = games.chain(portuguese.then_some(hp2_ui::BRAZIL)).collect();
    *PAGE_FLAGS.lock().unwrap_or_else(|e| e.into_inner()) = all;
}

#[no_mangle]
pub extern "C" fn hp2_page_end(row: i32) {
    let lines = PAGE_LINES.lock().unwrap_or_else(|e| e.into_inner());
    let notice = lines.0 == 3;
    let over_title = lines.0 == 1 || notice;
    let row = row.max(0) as usize;
    let flags = std::mem::take(&mut *PAGE_FLAGS.lock().unwrap_or_else(|e| e.into_inner()));
    let page = match flags.is_empty() {
        true if notice => hp2_ui::GamePage::notice(&lines.1),
        true => hp2_ui::GamePage::read(&lines.1, row, !over_title),
        false => Some(hp2_ui::GamePage::flags(flags, row)),
    };
    // A page comes up without its words at first: what was up before stays until then.
    let blank = if page.is_some() { 0 } else { BLANK_FRAMES.load(Relaxed).saturating_add(1) };
    BLANK_FRAMES.store(blank, Relaxed);
    if (1..if lines.1.is_empty() { 120 } else { 6 }).contains(&blank) {
        hp2_screen_seen(SCREEN.load(Relaxed) as i32);
        return;
    }
    let kind = if page.is_some() { SCREEN_PAGE } else { SCREEN_PICTURE };
    *PAGE.lock().unwrap_or_else(|e| e.into_inner()) = page;
    hp2_screen_seen((kind | if over_title { SCREEN_OVER_TITLE } else { 0 }) as i32);
}

#[no_mangle]
pub extern "C" fn hp2_page_row() -> i32 {
    PAGE_ROW.swap(-1, Relaxed)
}

pub fn page() -> Option<hp2_ui::GamePage> {
    PAGE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The game's own "sound effects volume", 0 to 1.
pub fn effects_volume() -> f32 {
    // 0 to 1, next to the music's (0x1E1658, set by 0x41060)
    const AT: usize = 0x001E_1654;
    // SAFETY: the guest's memory is mapped for as long as the program runs, once its offset is known.
    unsafe {
        match hp2_ffi::g_xbox_mem_offset {
            0 => 1.0,
            base => std::ptr::read_unaligned((base as usize + AT) as *const f32).clamp(0.0, 1.0),
        }
    }
}

/// The game opens a model's file. Harry's comes with every level, right after the level's own; at the Burrow he is given
/// his jumper as soon as the whole of him is in memory.
///
/// # Safety
/// `name` is a C string.
#[no_mangle]
pub unsafe extern "C" fn hp2_geo_opened(name: *const std::ffi::c_char) {
    static BURROW: AtomicBool = AtomicBool::new(false);
    let name = std::ffi::CStr::from_ptr(name).to_string_lossy().to_ascii_lowercase();
    if name.starts_with("burrow") {
        BURROW.store(true, Relaxed);
    } else if name == "harry.geo" && BURROW.swap(false, Relaxed) {
        std::thread::spawn(dress_harry);
    }
}

fn dress_harry() {
    // Models lie where the console's graphics chip sees them (XBOX_CONTIG_BASE, XBOX_CONTIG_SIZE)
    const FROM: usize = 0x8000_0000;
    const SIZE: usize = 64 << 20;
    let game = crate::find_game_dir();
    let read = |name: &str| {
        let mut all = std::fs::read_dir(&game).ok()?.flatten();
        std::fs::read(all.find(|f| f.file_name().eq_ignore_ascii_case(name))?.path()).ok()
    };
    let patches = read("harry.geo").zip(read("BurChars.geo")).and_then(|(h, w)| hp2_gpu::jumper::dress(&h, &w));
    let Some(patches) = patches else {
        eprintln!("[JUMPER] Harry keeps his robes: harry.geo or BurChars.geo is not as expected");
        return;
    };
    // SAFETY: the guest's memory is mapped for as long as the program runs, once its offset is known; it has opened a
    // file by now.
    let mut memory = unsafe { hp2_ffi::GuestMem::from_raw(hp2_ffi::g_xbox_mem_offset as *mut u8, FROM + SIZE) };
    let first = &patches[0];
    for _ in 0..300 {
        std::thread::sleep(Duration::from_millis(100));
        let found = memory.slice(FROM as u32, SIZE).and_then(|ram| {
            (0..ram.len() - first.was.len()).step_by(4).find(|&at| ram[at..].starts_with(&first.was)).map(|at| at + FROM)
        });
        let Some(base) = found.and_then(|at| at.checked_sub(first.at)) else { continue };
        if !patches.iter().all(|p| memory.slice((base + p.at) as u32, p.was.len()) == Some(&p.was[..])) {
            continue;
        }
        for p in &patches {
            if let Some(to) = memory.slice_mut((base + p.at) as u32, p.new.len()) {
                to.copy_from_slice(&p.new);
            }
        }
        eprintln!("[JUMPER] Harry has his jumper on (his model is at {base:08X})");
        return;
    }
    eprintln!("[JUMPER] Harry keeps his robes: his model was not found in memory");
}

pub fn set_page_row(row: usize) {
    PAGE_ROW.store(row as i32, Relaxed);
}

/// The menu's keys as presses of the pad, for the game's own pages. Each is held long enough for the game to see it,
/// with a gap after it; left and right run on while they repeat, since the volumes move while they are held.
#[derive(Default)]
pub struct Presses {
    now: Option<(hp2_ui::MenuNavAction, u128)>,
    next: std::collections::VecDeque<hp2_ui::MenuNavAction>,
}

impl Presses {
    const HELD_MS: u128 = 70;
    const RUN_ON_MS: u128 = 130;
    const GAP_MS: u128 = 50;

    pub fn push(&mut self, a: hp2_ui::MenuNavAction, ms: u128) {
        use hp2_ui::MenuNavAction::{Left, Right};
        match &mut self.now {
            Some((held, until)) if *held == a && matches!(a, Left | Right) && ms < *until => *until = ms + Self::RUN_ON_MS,
            _ if self.next.len() < 8 => self.next.push_back(a),
            _ => {}
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn pad_at(&mut self, ms: u128) -> hp2_ffi::XboxGamepad {
        use hp2_ffi::{analog, buttons};
        use hp2_ui::MenuNavAction::*;
        if self.now.is_none_or(|(_, until)| ms >= until + Self::GAP_MS) {
            self.now = self.next.pop_front().map(|a| (a, ms + Self::HELD_MS));
        }
        let mut g = hp2_ffi::XboxGamepad::default();
        if let Some((a, _)) = self.now.filter(|(_, until)| ms < *until) {
            match a {
                Up => g.buttons = buttons::DPAD_UP,
                Down => g.buttons = buttons::DPAD_DOWN,
                Left => g.buttons = buttons::DPAD_LEFT,
                Right => g.buttons = buttons::DPAD_RIGHT,
                Confirm => g.analog_buttons[analog::A] = 255,
                Back => g.analog_buttons[analog::B] = 255,
                PrevTab | NextTab => {}
            }
        }
        g
    }
}

pub fn screen() -> GameScreen {
    let bits = SCREEN.load(Relaxed);
    // A game that stands still for a moment is still where it was: it takes new pictures without the report to tell.
    let ago = now_ms().wrapping_sub(SCREEN_AT.load(Relaxed));
    let pictures = crate::NV2A_FLIPS.load(Relaxed).wrapping_sub(SCREEN_FLIP.load(Relaxed));
    let gone = match bits & SCREEN_LOADING {
        0 => ago > SCREEN_MS && (pictures > 3 || ago > SCREEN_STALL_MS),
        _ => pictures > 2 || ago > 10 * SCREEN_STALL_MS,
    };
    if gone {
        return GameScreen::Other;
    }
    match bits {
        b if b & SCREEN_TITLE != 0 => GameScreen::Title { has_save: b & SCREEN_TITLE_SAVE != 0 },
        b if b & SCREEN_PAUSE != 0 => GameScreen::Paused,
        b if b & SCREEN_GAME != 0 => GameScreen::Playing,
        b if b & SCREEN_PAGE != 0 => GameScreen::Page { over_title: b & SCREEN_OVER_TITLE != 0 },
        b if b & SCREEN_LOADING != 0 => GameScreen::Loading,
        b if b & SCREEN_PICTURE != 0 => GameScreen::Picture,
        _ => GameScreen::Other,
    }
}

pub fn send(cmd: GameCommand) {
    COMMAND.store(cmd as i32, Relaxed);
    COMMAND_AT.store(now_ms(), Relaxed);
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

static AO_PROJ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Publish the guest camera's active `(aspect, tan_half_fov)` for screen-space AO.
#[no_mangle]
pub extern "C" fn hp2_ao_proj(aspect: f32, tan_half_fov: f32) {
    if aspect.is_finite()
        && tan_half_fov.is_finite()
        && (0.5..=4.5).contains(&aspect)
        && (0.1..=2.0).contains(&tan_half_fov)
    {
        let packed = (aspect.to_bits() as u64) | ((tan_half_fov.to_bits() as u64) << 32);
        AO_PROJ.store(packed, Relaxed);
    }
}

pub fn ao_proj() -> Option<(f32, f32)> {
    let packed = AO_PROJ.load(Relaxed);
    if packed == 0 {
        return None;
    }
    let aspect = f32::from_bits(packed as u32);
    let thf = f32::from_bits((packed >> 32) as u32);
    Some((aspect, thf))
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
    SCREEN_FLIP.store(crate::NV2A_FLIPS.load(Relaxed), Relaxed);
}

#[no_mangle]
pub extern "C" fn hp2_menu_command(title: i32) -> i32 {
    let cmd = COMMAND.load(Relaxed);
    let for_title = (1..=3).contains(&cmd);
    if cmd == 0 || for_title != (title != 0) {
        return 0;
    }
    COMMAND.store(0, Relaxed);
    if now_ms().wrapping_sub(COMMAND_AT.load(Relaxed)) > COMMAND_MS {
        return 0;
    }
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
                COMMAND_AT.store(now_ms(), Relaxed);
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
    fn presses_come_one_by_one_and_run_on_sideways() {
        use hp2_ffi::{analog, buttons};
        use hp2_ui::MenuNavAction::{Confirm, Down, Right};
        let mut p = Presses::default();
        p.push(Down, 0);
        p.push(Down, 0);
        p.push(Confirm, 0);
        let downs: Vec<bool> = (0..400).map(|ms| p.pad_at(ms).buttons == buttons::DPAD_DOWN).collect();
        assert_eq!(downs.windows(2).filter(|w| !w[0] && w[1]).count() + downs[0] as usize, 2);
        assert_eq!(p.pad_at(400).analog_buttons[analog::A], 0);
        p.push(Right, 500);
        assert_eq!(p.pad_at(500).buttons, buttons::DPAD_RIGHT);
        p.push(Right, 530);
        assert_eq!(p.pad_at(620).buttons, buttons::DPAD_RIGHT);
        assert_eq!(p.pad_at(700).buttons, 0);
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
