use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io;
use std::path::Path;

pub const PAD_INPUTS: usize = 16;
pub const KEY_BINDS: usize = PAD_INPUTS + 8;

pub const PAD_INPUT_NAMES: [&str; PAD_INPUTS] = [
    "A", "B", "X", "Y", "Black", "White", "LT", "RT", "Up", "Down", "Left", "Right", "Start",
    "Back", "LThumb", "RThumb",
];

/// Default key bindings using Windows VK codes so `hpcos.toml` stays compatible with Windows builds.
pub const DEFAULT_KEYS: [u32; KEY_BINDS] = [
    0x20, 'E' as u32, 'F' as u32, 'G' as u32, 'R' as u32, 'Q' as u32, 0x02, 0x11,
    'I' as u32, 'K' as u32, 'J' as u32, 'L' as u32, 0x1B, 0x09, 'C' as u32, 0x04,
    'W' as u32, 'S' as u32, 'A' as u32, 'D' as u32,
    0x26, 0x28, 0x25, 0x27,
];

/// The keys before the mouse cast spells and the number keys chose them.
const KEYS_BEFORE_SPELLS: [u32; KEY_BINDS] = [
    0x20, 'E' as u32, 0x01, 0x02, 'R' as u32, 'Q' as u32, 0x10, 0x11,
    '1' as u32, '2' as u32, '3' as u32, '4' as u32, 0x1B, 0x09, 'C' as u32, 0x04,
    'W' as u32, 'S' as u32, 'A' as u32, 'D' as u32,
    0x26, 0x28, 0x25, 0x27,
];

/// Spells and things to throw that have a key of their own: 1 to 9, then 0 (`k_things` in port/linux/spells.c).
pub const SPELL_KEYS: usize = 10;
/// The place in `ALL_BINDS` of the key that casts; the soft step's is just before it.
pub const CAST_BIND: usize = KEY_BINDS + 1;
/// Every key that can be changed: the pad's, then the one that casts, then the ones that choose a spell.
pub const ALL_BINDS: usize = KEY_BINDS + 2 + SPELL_KEYS;
const DEFAULT_SPELL_KEYS: [u32; SPELL_KEYS] = [
    '1' as u32, '2' as u32, '3' as u32, '4' as u32, '5' as u32, '6' as u32, '7' as u32, '8' as u32, '9' as u32, '0' as u32,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AspectMode {
    #[default]
    Standard,
    Wide,
    Ultrawide,
    SuperWide,
    Stretch,
}

impl AspectMode {
    pub fn ratio(self, window_w: u32, window_h: u32) -> f32 {
        match self {
            AspectMode::Standard => 4.0 / 3.0,
            AspectMode::Wide => 16.0 / 9.0,
            // Sold as 21:9, but 2560x1080 and 3440x1440 are a little wider: fill the screens that come close.
            AspectMode::Ultrawide => match window_w as f32 / window_h.max(1) as f32 {
                near if (2.25..2.45).contains(&near) => near,
                _ => 21.0 / 9.0,
            },
            AspectMode::SuperWide => 32.0 / 9.0,
            AspectMode::Stretch => {
                if window_h == 0 {
                    16.0 / 9.0
                } else {
                    window_w as f32 / window_h as f32
                }
            }
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AspectMode::Standard => "4:3",
            AspectMode::Wide => "16:9",
            AspectMode::Ultrawide => "21:9 (Ultrawide)",
            AspectMode::SuperWide => "32:9 (Super Ultrawide)",
            AspectMode::Stretch => "Stretch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AaMode {
    #[default]
    Off,
    Fxaa,
    Smaa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UpscalerMode {
    #[default]
    Off,
    Fsr1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AoMode {
    #[default]
    Off,
    Ssao,
    Hbao,
    HbaoPlus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ColorBlindMode {
    #[default]
    Off,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MoveMode {
    SlowWalk,
    Walk,
    #[default]
    Run,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiScale {
    Smaller,
    #[default]
    Standard,
    Larger,
}

impl UiScale {
    pub const ALL: [UiScale; 3] = [UiScale::Smaller, UiScale::Standard, UiScale::Larger];

    /// Mirrors HPEngine's whole-step Interface Size: `Smaller` collapses to `Standard` below 960px tall.
    pub fn factor(self, window_height: u32) -> f32 {
        match self {
            UiScale::Smaller if window_height >= 960 => 0.875,
            UiScale::Smaller | UiScale::Standard => 1.0,
            UiScale::Larger => 1.25,
        }
    }

    pub fn smaller_available(window_height: u32) -> bool {
        window_height >= 960
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiLanguage {
    #[default]
    En,
    PtBr,
}

impl UiLanguage {
    pub const ALL: [UiLanguage; 2] = [UiLanguage::En, UiLanguage::PtBr];
}

/// Whose words the game shows. What is said stays in the disc's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GameText {
    #[default]
    Disc,
    PtBr,
    /// The player's own (`textos.toml`), and Portuguese where that has none.
    Own,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub display_mode: DisplayMode,
    pub width: u32,
    pub height: u32,
    pub aspect: AspectMode,
    pub internal_height: u32,
    pub render_percent: u32,
    pub render_max_height: u32,
    pub brightness: u32,
    pub contrast: u32,
    pub fps_counter: bool,
    pub bloom: bool,
    pub bloom_strength: u32,
    pub sharpen: u32,
    pub saturation: u32,
    pub vibrance: u32,
    pub warmth: u32,
    pub vignette: u32,
    pub grain: u32,
    pub fov: u32,
    pub vsync: bool,
    pub frame_rate: u32,
    pub aniso: u32,
    pub msaa: u32,
    pub smaa: bool,
    pub aa_mode: AaMode,
    pub upscaler: UpscalerMode,
    pub internal_scale: u32,
    pub stochastic_tiling: bool,
    pub stochastic_strength: u32,
    pub ao_mode: AoMode,
    pub ao_strength: u32,
    pub controller: bool,
    pub background_pad: bool,
    pub intro_skip: bool,
    pub cutscene_skip: bool,
    pub colorblind: ColorBlindMode,
    pub colorblind_strength: u32,
    pub speakers: u32,
    pub kbm: bool,
    pub mouse_capture: bool,
    pub show_prompts: bool,
    pub prompt_auto_switch: bool,
    pub mouse_sensitivity: u32,
    pub mouse_invert_y: bool,
    pub move_mode: MoveMode,
    pub deadzone_left: u32,
    pub deadzone_right: u32,
    pub sensitivity_left: u32,
    pub sensitivity_right: u32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub vibration: bool,
    pub vibration_strength: u32,
    pub pad_map: [u32; PAD_INPUTS],
    pub keys: [u32; KEY_BINDS],
    /// Held with the movement keys: Harry walks softly.
    pub sneak_key: u32,
    pub cast_key: u32,
    pub spell_keys: [u32; SPELL_KEYS],
    pub ui_scale: UiScale,
    pub ui_language: UiLanguage,
    pub game_text: GameText,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            display_mode: DisplayMode::Windowed,
            width: 1280,
            height: 720,
            aspect: AspectMode::Standard,
            internal_height: 0,
            render_percent: 100,
            render_max_height: 1080,
            brightness: 50,
            contrast: 50,
            fps_counter: false,
            bloom: false,
            bloom_strength: 40,
            sharpen: 0,
            saturation: 100,
            vibrance: 0,
            warmth: 50,
            vignette: 0,
            grain: 0,
            fov: 100,
            vsync: true,
            frame_rate: 60,
            aniso: 0,
            msaa: 0,
            smaa: false,
            aa_mode: AaMode::Off,
            upscaler: UpscalerMode::Off,
            internal_scale: 2,
            stochastic_tiling: false,
            stochastic_strength: 65,
            ao_mode: AoMode::Off,
            ao_strength: 100,
            controller: true,
            background_pad: true,
            intro_skip: true,
            cutscene_skip: true,
            colorblind: ColorBlindMode::Off,
            colorblind_strength: 100,
            speakers: 2,
            kbm: true,
            mouse_capture: true,
            show_prompts: true,
            prompt_auto_switch: true,
            mouse_sensitivity: 50,
            mouse_invert_y: false,
            move_mode: MoveMode::Run,
            deadzone_left: 10,
            deadzone_right: 10,
            sensitivity_left: 100,
            sensitivity_right: 100,
            invert_x: false,
            invert_y: false,
            vibration: true,
            vibration_strength: 100,
            pad_map: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            keys: DEFAULT_KEYS,
            sneak_key: 0x12,
            cast_key: 0x01,
            spell_keys: DEFAULT_SPELL_KEYS,
            ui_scale: UiScale::Standard,
            ui_language: UiLanguage::En,
            game_text: GameText::Disc,
        }
    }
}

impl Settings {
    pub fn load_from(path: &Path) -> Self {
        let read = Self::read_from(path).unwrap_or_else(|e| {
            // The next save would write over a file that may only have a slip in it.
            let bad = path.with_extension("toml.bad");
            let kept = fs::copy(path, &bad).map_or_else(|e| e.to_string(), |_| bad.display().to_string());
            eprintln!("[CONFIG] {} cannot be read, starting with the defaults (a copy: {kept}): {e}", path.display());
            None
        });
        read.unwrap_or_else(|| {
            let mut s = Settings::default();
            s.apply_env_overrides(|k| env::var(k).ok());
            s.clamp();
            s
        })
    }

    /// The file's settings; None when there is no file, an error when there is one that cannot be read.
    pub fn read_from(path: &Path) -> io::Result<Option<Self>> {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            text => text?,
        };
        let mut s: Settings = toml::from_str(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if !text.lines().any(|l| l.trim_start().starts_with("cast_key")) {
            s.make_room_for_spells();
        }
        s.apply_env_overrides(|k| env::var(k).ok());
        s.clamp();
        Ok(Some(s))
    }

    /// A file from before the spells' keys: what the player never changed moves out of their way.
    fn make_room_for_spells(&mut self) {
        for ((key, before), now) in self.keys.iter_mut().zip(KEYS_BEFORE_SPELLS).zip(DEFAULT_KEYS) {
            if *key == before {
                *key = now;
            }
        }
    }

    /// The key at `slot` of `ALL_BINDS`.
    pub fn bind_mut(&mut self, slot: usize) -> Option<&mut u32> {
        match slot {
            0..KEY_BINDS => self.keys.get_mut(slot),
            KEY_BINDS => Some(&mut self.sneak_key),
            CAST_BIND => Some(&mut self.cast_key),
            _ => self.spell_keys.get_mut(slot - CAST_BIND - 1),
        }
    }

    pub fn binds(&self) -> impl Iterator<Item = u32> + '_ {
        self.keys.iter().copied().chain([self.sneak_key, self.cast_key]).chain(self.spell_keys)
    }

    pub fn reset_binds(&mut self) {
        (self.keys, self.sneak_key, self.cast_key, self.spell_keys) = (DEFAULT_KEYS, 0x12, 0x01, DEFAULT_SPELL_KEYS);
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let mut copy = self.clone();
        copy.clamp();
        let text = toml::to_string_pretty(&copy)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        // Whole or not at all: a crash halfway must not leave half a file.
        let part = path.with_extension("toml.part");
        fs::write(&part, text)?;
        fs::rename(part, path)
    }

    pub fn apply_env_overrides<F: Fn(&str) -> Option<String>>(&mut self, get: F) {
        if let Some(v) = get("RECOMP_DISPLAY_MODE") {
            match v.to_ascii_lowercase().as_str() {
                "windowed" | "0" => self.display_mode = DisplayMode::Windowed,
                "borderless" | "1" => self.display_mode = DisplayMode::Borderless,
                "fullscreen" | "2" => self.display_mode = DisplayMode::Fullscreen,
                _ => {}
            }
        }
        if let Some(v) = get("RECOMP_WINDOW_SIZE") {
            if let Some((w, h)) = v.split_once('x').or_else(|| v.split_once('X')) {
                if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
                    self.width = w;
                    self.height = h;
                }
            }
        }
        if let Some(v) = get("RECOMP_ASPECT") {
            match v.to_ascii_lowercase().as_str() {
                "standard" | "4:3" | "0" => self.aspect = AspectMode::Standard,
                "wide" | "16:9" | "1" => self.aspect = AspectMode::Wide,
                "ultrawide" | "21:9" => self.aspect = AspectMode::Ultrawide,
                "superwide" | "32:9" => self.aspect = AspectMode::SuperWide,
                "stretch" | "2" => self.aspect = AspectMode::Stretch,
                _ => {}
            }
        }
        if let Some(v) = get("RECOMP_GPU_SCALE") {
            if let Ok(sc) = v.parse::<u32>() {
                self.internal_scale = sc;
            }
        }
        if let Some(v) = get("RECOMP_ANISO") {
            if let Ok(a) = v.parse::<u32>() {
                self.aniso = a;
            }
        }
        if let Some(v) = get("RECOMP_MSAA") {
            if let Ok(m) = v.parse::<u32>() {
                self.msaa = m;
            }
        }
        if let Some(v) = get("RECOMP_AA") {
            match v.to_ascii_lowercase().as_str() {
                "off" | "0" => self.aa_mode = AaMode::Off,
                "fxaa" | "1" => self.aa_mode = AaMode::Fxaa,
                "smaa" | "2" => self.aa_mode = AaMode::Smaa,
                _ => {}
            }
        }
        if let Some(v) = get("RECOMP_UPSCALER") {
            match v.to_ascii_lowercase().as_str() {
                "off" | "0" => self.upscaler = UpscalerMode::Off,
                "fsr" | "fsr1" | "1" => self.upscaler = UpscalerMode::Fsr1,
                _ => {}
            }
        }
        if let Some(v) = get("RECOMP_STOCHASTIC") {
            self.stochastic_tiling = v != "0" && !v.eq_ignore_ascii_case("false");
        }
        if let Some(v) = get("RECOMP_AO") {
            match v.to_ascii_lowercase().as_str() {
                "off" | "0" => self.ao_mode = AoMode::Off,
                "ssao" | "1" => self.ao_mode = AoMode::Ssao,
                "hbao" | "2" => self.ao_mode = AoMode::Hbao,
                "hbao+" | "hbaoplus" | "3" => self.ao_mode = AoMode::HbaoPlus,
                _ => {}
            }
        }
        if let Some(v) = get("RECOMP_VSYNC") {
            self.vsync = v != "0" && !v.eq_ignore_ascii_case("false");
        }
        if let Some(v) = get("RECOMP_FRAME_RATE") {
            if let Ok(fps) = v.parse::<u32>() {
                self.frame_rate = fps;
            }
        }
        if let Some(v) = get("RECOMP_SPEAKERS") {
            if let Ok(ch) = v.parse::<u32>() {
                self.speakers = if ch >= 6 { 6 } else { 2 };
            }
        }
        if let Some(v) = get("RECOMP_INTERNAL_HEIGHT") {
            if let Ok(h) = v.parse::<u32>() {
                self.internal_height = h;
            }
        }
    }

    /// How many lines the game is drawn with in a window this tall: a number of them, a multiple of the console's
    /// 480, or, with both at 0, a share of the window's own.
    pub fn render_lines(&self, window: u32) -> u32 {
        match (self.internal_height, self.internal_scale) {
            (0, 0) => {
                let lines = window * self.render_percent / 100;
                if self.render_max_height == 0 { lines } else { lines.min(self.render_max_height) }
            }
            (0, times) => 480 * times,
            (lines, _) => lines,
        }
    }

    pub fn clamp(&mut self) {
        self.brightness = self.brightness.min(100);
        self.contrast = self.contrast.min(100);
        self.bloom_strength = self.bloom_strength.min(100);
        self.sharpen = self.sharpen.min(100);
        self.saturation = self.saturation.min(200);
        self.vibrance = self.vibrance.min(100);
        self.warmth = self.warmth.min(100);
        self.vignette = self.vignette.min(100);
        self.grain = self.grain.min(100);
        self.fov = self.fov.clamp(80, 130);
        self.internal_scale = self.internal_scale.min(4);
        if self.internal_height != 0 {
            self.internal_height = self.internal_height.clamp(240, 2880);
        }
        self.render_percent = self.render_percent.clamp(25, 200);
        self.frame_rate = [30, 60, 75, 100, 120, 144]
            .into_iter()
            .min_by_key(|&r| self.frame_rate.abs_diff(r))
            .unwrap();
        self.aniso = match self.aniso {
            0 | 1 => 0,
            2 => 2,
            3..=4 => 4,
            5..=8 => 8,
            _ => 16,
        };
        self.msaa = match self.msaa {
            0 | 1 => 0,
            2..=3 => 2,
            _ => 4,
        };
        if self.smaa && self.aa_mode == AaMode::Off {
            self.aa_mode = AaMode::Smaa;
        }
        self.stochastic_strength = self.stochastic_strength.min(100);
        self.ao_strength = self.ao_strength.min(100);
        self.mouse_sensitivity = self.mouse_sensitivity.clamp(1, 100);
        self.deadzone_left = self.deadzone_left.min(90);
        self.deadzone_right = self.deadzone_right.min(90);
        self.sensitivity_left = self.sensitivity_left.clamp(10, 300);
        self.sensitivity_right = self.sensitivity_right.clamp(10, 300);
        self.vibration_strength = self.vibration_strength.min(200);
        self.colorblind_strength = self.colorblind_strength.min(100);
        self.speakers = if self.speakers >= 6 { 6 } else { 2 };
        for slot in &mut self.pad_map {
            *slot = (*slot).min((PAD_INPUTS - 1) as u32);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Graphics,
    Audio,
    Controls,
    Gameplay,
    Accessibility,
    System,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Graphics,
        Page::Audio,
        Page::Controls,
        Page::Gameplay,
        Page::Accessibility,
        Page::System,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Graphics => "Video",
            Page::Audio => "Audio",
            Page::Controls => "Controls",
            Page::Gameplay => "Gameplay",
            Page::Accessibility => "Accessibility",
            Page::System => "System",
        }
    }

    pub fn title_pt(self) -> &'static str {
        match self {
            Page::Graphics => "Vídeo",
            Page::Audio => "Áudio",
            Page::Controls => "Controles",
            Page::Gameplay => "Jogabilidade",
            Page::Accessibility => "Acessibilidade",
            Page::System => "Sistema",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_follow_the_window_a_multiple_or_a_number() {
        let mut s = Settings { internal_scale: 3, ..Default::default() };
        assert_eq!(s.render_lines(900), 1440);
        (s.internal_scale, s.render_percent, s.render_max_height) = (0, 150, 0);
        assert_eq!(s.render_lines(900), 1350);
        s.render_max_height = 1080;
        assert_eq!(s.render_lines(900), 1080);
        s.internal_height = 720;
        assert_eq!(s.render_lines(900), 720);
    }

    #[test]
    fn roundtrip_toml() {
        let mut s = Settings::default();
        s.width = 1920;
        s.height = 1080;
        s.speakers = 6;
        s.aspect = AspectMode::Standard;
        let encoded = toml::to_string_pretty(&s).unwrap();
        let decoded: Settings = toml::from_str(&encoded).unwrap();
        assert_eq!(s, decoded);
    }

    #[test]
    fn env_overrides_and_clamp() {
        let mut s = Settings::default();
        s.fov = 999;
        s.speakers = 4;
        s.apply_env_overrides(|k| match k {
            "RECOMP_WINDOW_SIZE" => Some("2560x1440".into()),
            "RECOMP_VSYNC" => Some("0".into()),
            "RECOMP_ASPECT" => Some("4:3".into()),
            _ => None,
        });
        s.clamp();
        assert_eq!((s.width, s.height), (2560, 1440));
        assert!(!s.vsync);
        assert_eq!(s.aspect, AspectMode::Standard);
        assert_eq!(s.fov, 130);
        assert_eq!(s.speakers, 2);
        s.apply_env_overrides(|k| match k {
            "RECOMP_ASPECT" => Some("21:9".into()),
            "RECOMP_FRAME_RATE" => Some("120".into()),
            "RECOMP_ANISO" => Some("16".into()),
            "RECOMP_MSAA" => Some("4".into()),
            "RECOMP_AA" => Some("fxaa".into()),
            "RECOMP_UPSCALER" => Some("fsr1".into()),
            "RECOMP_STOCHASTIC" => Some("1".into()),
            "RECOMP_GPU_SCALE" => Some("3".into()),
            _ => None,
        });
        s.clamp();
        assert_eq!(s.aspect, AspectMode::Ultrawide);
        assert_eq!(s.frame_rate, 120);
        assert_eq!((s.aniso, s.msaa, s.internal_scale), (16, 4, 3));
        assert_eq!(s.aa_mode, AaMode::Fxaa);
        assert_eq!(s.upscaler, UpscalerMode::Fsr1);
        assert!(s.stochastic_tiling);
        assert_eq!(s.ao_mode, AoMode::Off);
        s.apply_env_overrides(|k| (k == "RECOMP_AO").then(|| "hbao+".into()));
        assert_eq!(s.ao_mode, AoMode::HbaoPlus);
        s.ao_strength = 250;
        s.clamp();
        assert_eq!(s.ao_strength, 100);
        for (raw, want) in [(0, 30), (30, 30), (44, 30), (46, 60), (67, 60), (70, 75), (90, 100), (115, 120), (133, 144), (240, 144)] {
            s.frame_rate = raw;
            s.clamp();
            assert_eq!(s.frame_rate, want, "raw={raw}");
        }
    }

    #[test]
    fn old_toml_without_ui_fields_loads_defaults() {
        let legacy = "display_mode = \"borderless\"\nwidth = 2560\nheight = 1440\n";
        let decoded: Settings = toml::from_str(legacy).unwrap();
        assert_eq!(decoded.ui_scale, UiScale::Standard);
        assert_eq!(decoded.ui_language, UiLanguage::En);
        assert_eq!(decoded.frame_rate, 60);
        assert_eq!(UiScale::Smaller.factor(720), 1.0);
        assert!(!UiScale::smaller_available(720));
        assert!(UiScale::smaller_available(1080));
        assert!((UiScale::Smaller.factor(1440) - 0.875).abs() < 1e-4);
        assert!((UiScale::Larger.factor(720) - 1.25).abs() < 1e-4);
    }

    #[test]
    fn a_file_with_a_slip_is_kept_and_not_taken_for_an_empty_one() {
        let dir = std::env::temp_dir().join(format!("hp2-config-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hpcos.toml");
        assert!(Settings::read_from(&path).unwrap().is_none());
        fs::write(&path, "width = ").unwrap();
        assert!(Settings::read_from(&path).is_err());
        assert_eq!(Settings::load_from(&path).width, Settings::default().width);
        assert_eq!(fs::read_to_string(dir.join("hpcos.toml.bad")).unwrap(), "width = ");
        Settings::default().save_to(&path).unwrap();
        assert!(Settings::read_from(&path).unwrap().is_some());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_old_file_gives_way_to_the_spells_keys_and_keeps_what_was_changed() {
        let dir = std::env::temp_dir().join(format!("hp2-keys-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hpcos.toml");
        let mut keys = KEYS_BEFORE_SPELLS;
        keys[2] = 'Z' as u32;
        fs::write(&path, format!("keys = {keys:?}\n")).unwrap();
        let mut s = Settings::read_from(&path).unwrap().unwrap();
        assert_eq!((s.keys[2], s.keys[3], s.keys[6]), ('Z' as u32, 'G' as u32, 0x02));
        // Once saved, a key the player puts back where it was stays there.
        s.keys[8] = '1' as u32;
        s.save_to(&path).unwrap();
        assert_eq!(Settings::read_from(&path).unwrap().unwrap().keys[8], '1' as u32);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn every_bind_has_its_place_and_no_two_defaults_share_a_key() {
        let mut s = Settings::default();
        for slot in 0..ALL_BINDS {
            *s.bind_mut(slot).unwrap() = 500 + slot as u32;
        }
        assert!(s.bind_mut(ALL_BINDS).is_none());
        assert!(s.binds().enumerate().all(|(i, k)| k == 500 + i as u32));
        s.reset_binds();
        let keys: std::collections::HashSet<_> = s.binds().collect();
        assert_eq!(keys.len(), ALL_BINDS);
    }
    #[test]
    fn ultrawide_fills_the_screens_sold_as_such() {
        assert_eq!(AspectMode::Ultrawide.ratio(3440, 1440), 3440.0 / 1440.0);
        assert_eq!(AspectMode::Ultrawide.ratio(1920, 1080), 21.0 / 9.0);
    }
}
