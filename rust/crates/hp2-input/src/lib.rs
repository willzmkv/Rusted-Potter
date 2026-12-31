use gilrs::{Axis, Button, Event, Gilrs};
use hp2_config::{MoveMode, Settings, PAD_INPUTS};
use hp2_ffi::{analog, buttons, XboxGamepad, XboxInputState};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptDevice {
    #[default]
    KeyboardMouse,
    Gamepad,
}

/// Human-readable short keycap label for a Windows VK code (matching LCS/VCS prompt style).
pub fn vk_name(vk: u32) -> String {
    match vk {
        0 => "-".into(),
        0x01 => "LMB".into(),
        0x02 => "RMB".into(),
        0x04 => "MMB".into(),
        0x05 => "M4".into(),
        0x06 => "M5".into(),
        0x08 => "BKSP".into(),
        0x09 => "TAB".into(),
        0x0D => "ENTER".into(),
        0x10 => "SHIFT".into(),
        0x11 => "CTRL".into(),
        0x12 => "ALT".into(),
        0x1B => "ESC".into(),
        0x20 => "SPACE".into(),
        0x25 => "LEFT".into(),
        0x26 => "UP".into(),
        0x27 => "RIGHT".into(),
        0x28 => "DOWN".into(),
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        _ => format!("0x{vk:X}"),
    }
}

/// Translates raw desktop mouse deltas directly into camera yaw/pitch radians
/// (matching `MouseAim::consume_look_radians` in `gta-lcs-recomp/src/input/mouse_aim.cpp`).
#[derive(Default)]
pub struct MouseAim {
    accum_dx: f32,
    accum_dy: f32,
}

impl MouseAim {
    pub fn add_delta(&mut self, dx: f32, dy: f32) {
        self.accum_dx += dx;
        self.accum_dy += dy;
    }

    pub fn reset(&mut self) {
        self.accum_dx = 0.0;
        self.accum_dy = 0.0;
    }

    pub fn consume_look_radians(
        &mut self,
        in_menu: bool,
        sensitivity_pct: u32,
        invert_y: bool,
    ) -> (f32, f32) {
        let dx = self.accum_dx;
        let dy = self.accum_dy;
        self.accum_dx = 0.0;
        self.accum_dy = 0.0;
        if in_menu || (dx.abs() < 0.001 && dy.abs() < 0.001) {
            return (0.0, 0.0);
        }
        const LOOK_RAD_PER_COUNT: f32 = 0.0025;
        let sens = (sensitivity_pct.clamp(1, 100) as f32) / 50.0;
        // HP2 chase yaw (0x50C2F4) increases clockwise from above: +dx turns view right.
        let yaw = dx * (LOOK_RAD_PER_COUNT * sens);
        let mut pitch = -dy * (LOOK_RAD_PER_COUNT * sens);
        if invert_y {
            pitch = -pitch;
        }
        (yaw, pitch)
    }
}

/// Apply radial deadzone, sensitivity scaling, and clamping to a stick axis pair.
pub fn shape_stick(raw_x: f32, raw_y: f32, deadzone_pct: u32, sensitivity_pct: u32) -> (i16, i16) {
    let dz = (deadzone_pct.min(90) as f32) / 100.0;
    let mag = (raw_x * raw_x + raw_y * raw_y).sqrt();
    if mag <= dz || mag < f32::EPSILON {
        return (0, 0);
    }
    let norm = ((mag - dz) / (1.0 - dz)).min(1.0);
    let scaled = (norm * (sensitivity_pct as f32 / 100.0)).min(1.0);
    let dir_x = raw_x / mag;
    let dir_y = raw_y / mag;
    let out_x = (dir_x * scaled * 32767.0).clamp(-32768.0, 32767.0) as i16;
    let out_y = (dir_y * scaled * 32767.0).clamp(-32768.0, 32767.0) as i16;
    (out_x, out_y)
}

/// The share of full tilt that counts as full: some PC pads fall short in one direction, and the game only runs past
/// half tilt after its own deadzone (`stick_compensate` in port/src/hle_input.c).
const STICK_RANGE: f32 = 0.65;

fn stick_compensate(x: i16, y: i16) -> (i16, i16) {
    let (fx, fy) = (x as f32 / 32767.0, y as f32 / 32767.0);
    let m = (fx * fx + fy * fy).sqrt();
    if m <= 0.0 {
        return (0, 0);
    }
    let s = (1.0 / STICK_RANGE).min(1.0 / m);
    let out = |v: f32| (v * s * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
    (out(fx), out(fy))
}

/// The movement keys as a stick tilt that gives the chosen pace. The game takes each axis past a 0.35 deadzone and
/// makes the speed 0.8534 (e^m - 1) of full, so the tilt is that inverted (port/src/renderer/app/input.cpp).
fn move_keys_stick(dx: f32, dy: f32, mode: MoveMode) -> (i16, i16) {
    const K: f32 = 0.8534;
    const DEAD: f32 = 0.35;
    let speed: f32 = match mode {
        MoveMode::SlowWalk => 0.30,
        MoveMode::Walk => 0.5625,
        MoveMode::Run => 1.0,
    };
    let m = (1.0 + speed / K).ln();
    let len = (dx * dx + dy * dy).sqrt();
    let axis = |d: f32| -> i16 {
        if d == 0.0 {
            return 0;
        }
        let v = m * d / len;
        ((DEAD + (1.0 - DEAD) * v.abs()).min(1.0) * 32767.0).copysign(v) as i16
    };
    (axis(dx), axis(dy))
}

fn merge_stick(dst_x: &mut i16, dst_y: &mut i16, ox: i16, oy: i16) {
    let d_mag = (*dst_x as i32) * (*dst_x as i32) + (*dst_y as i32) * (*dst_y as i32);
    let o_mag = (ox as i32) * (ox as i32) + (oy as i32) * (oy as i32);
    if o_mag > d_mag {
        *dst_x = ox;
        *dst_y = oy;
    }
}

/// Merges two Xbox gamepads (buttons ORed, analog max, furthest stick tilt wins).
/// The buttons' bits in the order of `PAD_INPUT_NAMES`, after the eight that are pressed by degrees.
const PAD_BITS: [u16; 8] = [
    buttons::DPAD_UP,
    buttons::DPAD_DOWN,
    buttons::DPAD_LEFT,
    buttons::DPAD_RIGHT,
    buttons::START,
    buttons::BACK,
    buttons::LEFT_THUMB,
    buttons::RIGHT_THUMB,
];

/// Each of the game's inputs taken from the pad's input that `map` names for it. The sticks stay.
pub fn remap_pad(pad: &XboxGamepad, map: &[u32; PAD_INPUTS]) -> XboxGamepad {
    let mut out = *pad;
    out.buttons = 0;
    for (to, from) in map.iter().map(|&m| m as usize).enumerate() {
        let level = match from {
            0..8 => pad.analog_buttons[from],
            _ => PAD_BITS.get(from - 8).map_or(0, |bit| if pad.buttons & bit != 0 { 0xFF } else { 0 }),
        };
        if to < 8 {
            out.analog_buttons[to] = level;
        } else if level > 32 {
            out.buttons |= PAD_BITS[to - 8];
        }
    }
    out
}

pub fn merge_gamepad(dst: &mut XboxGamepad, src: &XboxGamepad) {
    dst.buttons |= src.buttons;
    for i in 0..8 {
        dst.analog_buttons[i] = dst.analog_buttons[i].max(src.analog_buttons[i]);
    }
    merge_stick(&mut dst.thumb_lx, &mut dst.thumb_ly, src.thumb_lx, src.thumb_ly);
    merge_stick(&mut dst.thumb_rx, &mut dst.thumb_ry, src.thumb_rx, src.thumb_ry);
}

pub fn scale_rumble(left: u16, right: u16, enabled: bool, strength_pct: u32) -> (u16, u16) {
    if !enabled || strength_pct == 0 {
        return (0, 0);
    }
    let scale = strength_pct.min(200) as f32 / 100.0;
    (
        (left as f32 * scale).min(65535.0) as u16,
        (right as f32 * scale).min(65535.0) as u16,
    )
}

/// Host input aggregator combining `gilrs` gamepads and keyboard/mouse state.
pub struct InputManager {
    gilrs: Option<Gilrs>,
    pressed_vks: HashSet<u32>,
    spell_pick: i32,
    mouse_aim: MouseAim,
    packet: u32,
    rumble: (u16, u16),
    rumble_effect: Option<gilrs::ff::Effect>,
    pub one_player: bool,
    pub active_device: PromptDevice,
    /// Whether the window has the focus; without it the pad rests, unless the settings say otherwise.
    pub focused: bool,
}

impl InputManager {
    pub fn new(one_player: bool) -> Self {
        let gilrs = match Gilrs::new() {
            Ok(g) => {
                log::info!("[INPUT] gilrs initialized");
                Some(g)
            }
            Err(e) => {
                log::warn!("[INPUT] gilrs unavailable: {e}");
                None
            }
        };
        Self {
            gilrs,
            pressed_vks: HashSet::new(),
            spell_pick: 0,
            mouse_aim: MouseAim::default(),
            packet: 1,
            rumble: (0, 0),
            rumble_effect: None,
            one_player,
            active_device: PromptDevice::KeyboardMouse,
            focused: true,
        }
    }

    pub fn set_vk(&mut self, vk: u32, down: bool) {
        if down {
            self.pressed_vks.insert(vk);
            self.active_device = PromptDevice::KeyboardMouse;
        } else {
            self.pressed_vks.remove(&vk);
        }
    }

    /// A key that chooses a spell went down; the wheel's turns are -1 (next) and -2 (last).
    pub fn choose_spell(&mut self, settings: &Settings, vk: u32) {
        if let Some(i) = settings.spell_keys.iter().position(|&k| k == vk && k != 0) {
            self.spell_pick = i as i32 + 1;
        }
    }

    pub fn turn_wheel(&mut self, down: bool) {
        self.spell_pick = if down { -1 } else { -2 };
    }

    /// What was chosen since the last call (0 nothing) and whether the key that casts is held.
    pub fn take_spell_keys(&mut self, settings: &Settings) -> (i32, bool) {
        let pick = std::mem::take(&mut self.spell_pick);
        let cast = settings.cast_key != 0 && self.pressed_vks.contains(&settings.cast_key);
        if settings.kbm { (pick, cast) } else { (0, false) }
    }

    /// Let go of every key: a window that loses focus never hears of their release.
    pub fn release_keys(&mut self) {
        self.pressed_vks.clear();
    }

    /// Run the pads' motors at the speeds the game asked for.
    pub fn set_rumble(&mut self, settings: &Settings, left: u16, right: u16) {
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
        let speeds = scale_rumble(left, right, settings.vibration, settings.vibration_strength);
        if speeds == self.rumble {
            return;
        }
        self.rumble = speeds;
        self.rumble_effect = None;
        let Some(gilrs) = self.gilrs.as_mut() else { return };
        let pads: Vec<_> = gilrs.gamepads().filter(|(_, p)| p.is_ff_supported()).map(|(id, _)| id).collect();
        if speeds == (0, 0) || pads.is_empty() {
            return;
        }
        // The motors stop by themselves after two seconds should the game's "off" never come.
        let scheduling = Replay { play_for: Ticks::from_ms(2000), ..Default::default() };
        let motor = |kind| BaseEffect { kind, scheduling, ..Default::default() };
        let effect = EffectBuilder::new()
            .add_effect(motor(BaseEffectType::Strong { magnitude: speeds.0 }))
            .add_effect(motor(BaseEffectType::Weak { magnitude: speeds.1 }))
            .repeat(gilrs::ff::Repeat::For(Ticks::from_ms(2000)))
            .gamepads(&pads)
            .finish(gilrs);
        match effect.and_then(|e| e.play().map(|()| e)) {
            Ok(e) => self.rumble_effect = Some(e),
            Err(e) => log::warn!("[INPUT] rumble failed: {e}"),
        }
    }

    pub fn add_mouse_delta(&mut self, dx: f32, dy: f32) {
        if dx.abs() > 0.01 || dy.abs() > 0.01 {
            self.mouse_aim.add_delta(dx, dy);
            self.active_device = PromptDevice::KeyboardMouse;
        }
    }

    pub fn reset_mouse(&mut self) {
        self.mouse_aim.reset();
    }

    pub fn consume_mouse_look(&mut self, settings: &Settings, in_menu: bool) -> (f32, f32) {
        if !settings.kbm || !settings.mouse_capture {
            self.mouse_aim.reset();
            return (0.0, 0.0);
        }
        self.mouse_aim
            .consume_look_radians(in_menu, settings.mouse_sensitivity, settings.mouse_invert_y)
    }

    pub fn poll(&mut self, settings: &Settings) -> XboxInputState {
        self.poll_with_dt(settings, 1.0 / 60.0, false)
    }

    pub fn poll_with_dt(&mut self, settings: &Settings, _dt_sec: f32, _in_menu: bool) -> XboxInputState {
        let mut gp = XboxGamepad::default();
        let mut pad_touched = false;

        if settings.controller && (self.focused || settings.background_pad) {
            if let Some(gilrs) = self.gilrs.as_mut() {
                while let Some(Event { .. }) = gilrs.next_event() {}
                for (_id, pad) in gilrs.gamepads() {
                    if !pad.is_connected() {
                        continue;
                    }
                    let mut p = XboxGamepad::default();
                    let set_a = |g: &mut XboxGamepad, idx: usize, btn: Button| {
                        if pad.is_pressed(btn) {
                            g.analog_buttons[idx] = 0xFF;
                        }
                    };
                    set_a(&mut p, analog::A, Button::South);
                    set_a(&mut p, analog::B, Button::East);
                    set_a(&mut p, analog::X, Button::West);
                    set_a(&mut p, analog::Y, Button::North);
                    set_a(&mut p, analog::BLACK, Button::RightTrigger);
                    set_a(&mut p, analog::WHITE, Button::LeftTrigger);
                    p.analog_buttons[analog::LT] = pad
                        .button_data(Button::LeftTrigger2)
                        .map(|d| (d.value().clamp(0.0, 1.0) * 255.0) as u8)
                        .unwrap_or(0);
                    p.analog_buttons[analog::RT] = pad
                        .button_data(Button::RightTrigger2)
                        .map(|d| (d.value().clamp(0.0, 1.0) * 255.0) as u8)
                        .unwrap_or(0);
                    if pad.is_pressed(Button::DPadUp) {
                        p.buttons |= buttons::DPAD_UP;
                    }
                    if pad.is_pressed(Button::DPadDown) {
                        p.buttons |= buttons::DPAD_DOWN;
                    }
                    if pad.is_pressed(Button::DPadLeft) {
                        p.buttons |= buttons::DPAD_LEFT;
                    }
                    if pad.is_pressed(Button::DPadRight) {
                        p.buttons |= buttons::DPAD_RIGHT;
                    }
                    if pad.is_pressed(Button::Start) {
                        p.buttons |= buttons::START;
                    }
                    if pad.is_pressed(Button::Select) {
                        p.buttons |= buttons::BACK;
                    }
                    if pad.is_pressed(Button::LeftThumb) {
                        p.buttons |= buttons::LEFT_THUMB;
                    }
                    if pad.is_pressed(Button::RightThumb) {
                        p.buttons |= buttons::RIGHT_THUMB;
                    }

                    p = remap_pad(&p, &settings.pad_map);

                    let lx = pad.value(Axis::LeftStickX);
                    let ly = pad.value(Axis::LeftStickY);
                    let (slx, sly) = shape_stick(lx, ly, settings.deadzone_left, settings.sensitivity_left);
                    let (slx, sly) = stick_compensate(slx, sly);
                    p.thumb_lx = slx;
                    p.thumb_ly = sly;

                    let mut rx = pad.value(Axis::RightStickX);
                    let mut ry = pad.value(Axis::RightStickY);
                    if settings.invert_x {
                        rx = -rx;
                    }
                    if settings.invert_y {
                        ry = -ry;
                    }
                    let (srx, sry) = shape_stick(rx, ry, settings.deadzone_right, settings.sensitivity_right);
                    (p.thumb_rx, p.thumb_ry) = stick_compensate(srx, sry);

                    if p.buttons != 0
                        || p.analog_buttons.iter().any(|&a| a > 32)
                        || p.thumb_lx.abs() > 0
                        || p.thumb_ly.abs() > 0
                        || p.thumb_rx.abs() > 0
                        || p.thumb_ry.abs() > 0
                    {
                        pad_touched = true;
                    }
                    merge_gamepad(&mut gp, &p);
                    if !self.one_player {
                        break;
                    }
                }
            }
        }
        if pad_touched && settings.prompt_auto_switch {
            self.active_device = PromptDevice::Gamepad;
        }

        if settings.kbm {
            let k = &settings.keys;
            let down = |idx: usize| k[idx] != 0 && self.pressed_vks.contains(&k[idx]);
            for i in 0..8 {
                if down(i) {
                    gp.analog_buttons[i] = 0xFF;
                }
            }
            let dpad = [
                (8, buttons::DPAD_UP),
                (9, buttons::DPAD_DOWN),
                (10, buttons::DPAD_LEFT),
                (11, buttons::DPAD_RIGHT),
                (12, buttons::START),
                (13, buttons::BACK),
                (14, buttons::LEFT_THUMB),
                (15, buttons::RIGHT_THUMB),
            ];
            for (idx, mask) in dpad {
                if down(idx) {
                    gp.buttons |= mask;
                }
            }
            let mx: f32 = (if down(19) { 1.0 } else { 0.0 }) - (if down(18) { 1.0 } else { 0.0 });
            let my: f32 = (if down(16) { 1.0 } else { 0.0 }) - (if down(17) { 1.0 } else { 0.0 });
            if mx != 0.0 || my != 0.0 {
                let soft = settings.sneak_key != 0 && self.pressed_vks.contains(&settings.sneak_key);
                let (kx, ky) = move_keys_stick(mx, my, if soft { MoveMode::SlowWalk } else { settings.move_mode });
                merge_stick(&mut gp.thumb_lx, &mut gp.thumb_ly, kx, ky);
            }
            let cx: f32 = (if down(23) { 1.0 } else { 0.0 }) - (if down(22) { 1.0 } else { 0.0 });
            let cy: f32 = (if down(20) { 1.0 } else { 0.0 }) - (if down(21) { 1.0 } else { 0.0 });
            if cx != 0.0 || cy != 0.0 {
                let kx = (cx * 32767.0) as i16;
                let ky = (cy * 32767.0) as i16;
                merge_stick(&mut gp.thumb_rx, &mut gp.thumb_ry, kx, ky);
            }
            if !settings.mouse_capture {
                self.mouse_aim.reset();
            }
        }

        self.packet = self.packet.wrapping_add(1);
        XboxInputState {
            packet_number: self.packet,
            gamepad: gp,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pads_buttons_go_where_the_map_sends_them() {
        let mut pad = XboxGamepad { buttons: buttons::START, thumb_lx: 900, ..Default::default() };
        pad.analog_buttons[analog::A] = 0xFF;
        let same: [u32; PAD_INPUTS] = std::array::from_fn(|i| i as u32);
        let kept = remap_pad(&pad, &same);
        assert_eq!((kept.buttons, kept.analog_buttons, kept.thumb_lx), (pad.buttons, pad.analog_buttons, 900));
        let mut map = same;
        (map[1], map[0], map[13]) = (0, 12, 0); // B from A, A from Start, Back from A
        let out = remap_pad(&pad, &map);
        assert_eq!(out.analog_buttons[..2], [0xFF, 0xFF]);
        assert_eq!(out.buttons, buttons::START | buttons::BACK);
    }

    #[test]
    fn deadzone_zeroes_small_tilt() {
        assert_eq!(shape_stick(0.05, 0.05, 10, 100), (0, 0));
        let (x, y) = shape_stick(1.0, 0.0, 10, 100);
        assert!(x > 32000 && y == 0);
    }

    #[test]
    fn merge_picks_furthest_stick_and_ors_buttons() {
        let mut a = XboxGamepad {
            buttons: buttons::DPAD_UP,
            thumb_lx: 1000,
            ..Default::default()
        };
        let b = XboxGamepad {
            buttons: buttons::START,
            thumb_lx: 20000,
            ..Default::default()
        };
        merge_gamepad(&mut a, &b);
        assert_eq!(a.buttons, buttons::DPAD_UP | buttons::START);
        assert_eq!(a.thumb_lx, 20000);
    }

    #[test]
    fn move_keys_reach_each_pace_past_the_games_deadzone() {
        // The game's own reading of the stick: speed as a share of full.
        let speed = |x: i16, y: i16| {
            let past = |v: i16| ((v as f32 / 32768.0).abs() - 0.35).max(0.0) / 0.65;
            0.8534 * ((past(x).hypot(past(y))).exp() - 1.0)
        };
        for (mode, want) in [(MoveMode::SlowWalk, 0.30), (MoveMode::Walk, 0.5625), (MoveMode::Run, 1.0)] {
            for (dx, dy) in [(0.0, 1.0), (1.0, -1.0)] {
                let (x, y) = move_keys_stick(dx, dy, mode);
                assert!((speed(x, y) - want).abs() < 0.01, "{mode:?} {dx} {dy}: {}", speed(x, y));
            }
        }
    }

    #[test]
    fn short_pads_still_reach_full_tilt() {
        assert_eq!(stick_compensate(0, -21900).1, -32767);
        assert_eq!(stick_compensate(0, 0), (0, 0));
        assert!(stick_compensate(8000, 0).0 < 13000);
    }

    #[test]
    fn rumble_respects_enabled_and_strength() {
        assert_eq!(scale_rumble(10000, 20000, false, 100), (0, 0));
        assert_eq!(scale_rumble(10000, 20000, true, 50), (5000, 10000));
    }

    #[test]
    fn mouse_look_is_linear_radians_and_does_not_drive_stick() {
        let mut m = MouseAim::default();
        m.add_delta(10.0, -4.0);
        let (yaw1, pitch1) = m.consume_look_radians(false, 50, false);
        m.add_delta(20.0, -8.0);
        let (yaw2, pitch2) = m.consume_look_radians(false, 50, false);
        assert!((yaw2 - yaw1 * 2.0).abs() < 1e-6);
        assert!((pitch2 - pitch1 * 2.0).abs() < 1e-6);
        assert!(yaw1 > 0.0 && pitch1 > 0.0);
        m.add_delta(0.0, -8.0);
        let (_, pitch_inv) = m.consume_look_radians(false, 50, true);
        assert!(pitch_inv < 0.0);
        m.add_delta(20.0, 20.0);
        assert_eq!(m.consume_look_radians(true, 50, false), (0.0, 0.0));

        let mut im = InputManager::new(true);
        let s = Settings::default();
        im.add_mouse_delta(15.0, -10.0);
        let st = im.poll(&s);
        assert_eq!((st.gamepad.thumb_rx, st.gamepad.thumb_ry), (0, 0));
        let (yaw, pitch) = im.consume_mouse_look(&s, false);
        assert!(yaw > 0.0 && pitch > 0.0);
    }

    #[test]
    fn the_soft_step_lasts_while_its_key_is_held() {
        let s = Settings::default();
        let mut im = InputManager::new(true);
        im.set_vk('W' as u32, true);
        let run = im.poll(&s).gamepad.thumb_ly;
        im.set_vk(0x12, true);
        let soft = im.poll(&s).gamepad.thumb_ly;
        im.set_vk(0x12, false);
        assert!(0 < soft && soft < run, "{soft} {run}");
        assert_eq!(im.poll(&s).gamepad.thumb_ly, run);
    }

    #[test]
    fn the_spell_keys_choose_once_and_cast_while_held() {
        assert_eq!(vk_name(0x01), "LMB");
        assert_eq!(vk_name(0x20), "SPACE");
        assert_eq!(vk_name('E' as u32), "E");
        let s = Settings::default();
        let mut im = InputManager::new(true);
        im.set_vk(0x01, true);
        im.choose_spell(&s, 0x01);
        im.choose_spell(&s, '3' as u32);
        assert_eq!(im.take_spell_keys(&s), (3, true));
        im.set_vk(0x01, false);
        im.turn_wheel(true);
        assert_eq!(im.take_spell_keys(&s), (-1, false));
        assert_eq!(im.take_spell_keys(&s), (0, false));
    }
}
