mod theme;

use egui::{
    vec2, Align, Align2, Color32, Context, CornerRadius, FontId, Frame, Layout, Margin, RawInput,
    RichText, ScrollArea, Stroke,
};
use egui_wgpu::{Renderer, ScreenDescriptor};
use egui_winit::State as WinitState;
use hp2_config::{
    AaMode, AspectMode, ColorBlindMode, DisplayMode, MoveMode, Page, Settings, UiLanguage, UiScale,
    UpscalerMode, DEFAULT_KEYS, KEY_BINDS, KEY_BIND_NAMES,
};
use hp2_input::{active_prompt_badges, vk_name, PromptDevice};
use std::collections::VecDeque;
use std::path::Path;
use theme::{
    configure_theme, draw_crest_mark, keycap, section_heading, setting_row, sidebar_action_item,
    sidebar_nav_item, slider_control, toggle_switch, ACCENT, ACCENT_BORDER, ACCENT_SOFT,
    CONTROL_BG, CONTROL_HOVER, HAIRLINE, RADIUS_CONTROL, RADIUS_SHELL, SCRIM, SHELL_BG,
    SIDEBAR_BG, SIDEBAR_WIDTH, STATUS_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use wgpu::{CommandEncoder, Device, Queue, TextureFormat, TextureView};
use winit::event::WindowEvent;
use winit::window::Window;

const RES_PRESETS: [(u32, u32, &str); 7] = [
    (1280, 720, "1280×720 (16:9)"),
    (1920, 1080, "1920×1080 (16:9)"),
    (2560, 1440, "2560×1440 (16:9)"),
    (3840, 2160, "3840×2160 (4K)"),
    (2560, 1080, "2560×1080 (21:9 UW)"),
    (3440, 1440, "3440×1440 (21:9 UW)"),
    (5120, 1440, "5120×1440 (32:9 SUW)"),
];

/// Navigation commands shared by keyboard arrows/Q/E/Enter/Esc and gamepad D-pad/LB/RB/A/B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuNavAction {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    PrevTab,
    NextTab,
}

/// What the game itself is showing, as the guest reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameScreen {
    Playing,
    Title {
        has_save: bool,
    },
    Paused,
    /// Loading, a movie, a cutscene, or one of the game's own pages.
    #[default]
    Other,
}

/// A row of the game's own menus, chosen in the hub. The values are port/linux/host.h's `HP2_CMD_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameCommand {
    NewGame = 1,
    Continue = 2,
    GameOptions = 3,
    Resume = 4,
    QuitToTitle = 5,
    PauseOptions = 6,
}

#[inline]
fn tr<'a>(lang: UiLanguage, en: &'a str, pt: &'a str) -> &'a str {
    match lang {
        UiLanguage::En => en,
        UiLanguage::PtBr => pt,
    }
}

fn page_title(page: Page, lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::En => page.title(),
        UiLanguage::PtBr => page.title_pt(),
    }
}

fn step_index(cur: usize, len: usize, dir: i32) -> usize {
    if len == 0 {
        return 0;
    }
    ((cur as i32 + dir).rem_euclid(len as i32)) as usize
}

fn cycle_slice<T: Copy + PartialEq>(items: &[T], cur: &mut T, dir: i32) -> bool {
    let idx = items.iter().position(|x| x == cur).unwrap_or(0);
    let next = items[step_index(idx, items.len(), dir)];
    if next != *cur {
        *cur = next;
        true
    } else {
        false
    }
}

fn step_u32(val: &mut u32, delta: i32, min: u32, max: u32) -> bool {
    let next = (*val as i32 + delta).clamp(min as i32, max as i32) as u32;
    if next != *val {
        *val = next;
        true
    } else {
        false
    }
}

fn key_bind_label(idx: usize, lang: UiLanguage) -> &'static str {
    if lang == UiLanguage::En {
        return KEY_BIND_NAMES[idx];
    }
    match idx {
        8 => "Direcional cima",
        9 => "Direcional baixo",
        10 => "Direcional esquerda",
        11 => "Direcional direita",
        14 => "Clique analógico esq.",
        15 => "Clique analógico dir.",
        16 => "Mover frente",
        17 => "Mover trás",
        18 => "Mover esquerda",
        19 => "Mover direita",
        20 => "Câmera cima",
        21 => "Câmera baixo",
        22 => "Câmera esquerda",
        23 => "Câmera direita",
        _ => KEY_BIND_NAMES[idx],
    }
}

fn display_mode_label(mode: DisplayMode, lang: UiLanguage) -> &'static str {
    match mode {
        DisplayMode::Windowed => tr(lang, "Windowed", "Janela"),
        DisplayMode::Borderless => tr(lang, "Borderless", "Sem bordas"),
        DisplayMode::Fullscreen => tr(lang, "Fullscreen", "Tela cheia"),
    }
}

fn ui_scale_label(scale: UiScale, lang: UiLanguage) -> &'static str {
    match scale {
        UiScale::Smaller => tr(lang, "Smaller", "Menor"),
        UiScale::Standard => tr(lang, "Standard", "Padrão"),
        UiScale::Larger => tr(lang, "Larger", "Maior"),
    }
}

fn aa_mode_label(mode: AaMode, lang: UiLanguage) -> &'static str {
    match mode {
        AaMode::Off => tr(lang, "Off", "Desligado"),
        AaMode::Fxaa => "FXAA",
        AaMode::Smaa => tr(lang, "SMAA (morphological)", "SMAA (morfológico)"),
    }
}

fn upscaler_label(mode: UpscalerMode, lang: UiLanguage) -> &'static str {
    match mode {
        UpscalerMode::Off => tr(lang, "Off", "Desligado"),
        UpscalerMode::Fsr1 => "FSR 1.0 (EASU + RCAS)",
    }
}

fn move_mode_label(mode: MoveMode, lang: UiLanguage) -> &'static str {
    match mode {
        MoveMode::SlowWalk => tr(lang, "Slow walk", "Caminhada lenta"),
        MoveMode::Walk => tr(lang, "Walk", "Caminhar"),
        MoveMode::Run => tr(lang, "Run", "Correr"),
    }
}

fn colorblind_label(mode: ColorBlindMode, lang: UiLanguage) -> &'static str {
    match mode {
        ColorBlindMode::Off => tr(lang, "Off", "Desligado"),
        ColorBlindMode::Protanopia => "Protanopia",
        ColorBlindMode::Deuteranopia => "Deuteranopia",
        ColorBlindMode::Tritanopia => "Tritanopia",
    }
}

fn reset_video_defaults(settings: &mut Settings) {
    let def = Settings::default();
    settings.display_mode = def.display_mode;
    settings.aspect = def.aspect;
    settings.internal_scale = def.internal_scale;
    settings.ui_scale = def.ui_scale;
    settings.vsync = def.vsync;
    settings.fps_counter = def.fps_counter;
    settings.aniso = def.aniso;
    settings.msaa = def.msaa;
    settings.aa_mode = def.aa_mode;
    settings.smaa = def.smaa;
    settings.upscaler = def.upscaler;
    settings.sharpen = def.sharpen;
    settings.stochastic_tiling = def.stochastic_tiling;
    settings.stochastic_strength = def.stochastic_strength;
    settings.brightness = def.brightness;
    settings.contrast = def.contrast;
    settings.saturation = def.saturation;
    settings.warmth = def.warmth;
    settings.vignette = def.vignette;
}

fn info_row(ui: &mut egui::Ui, label: &str, value: &str) {
    Frame::NONE
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(13.0).color(TEXT_SECONDARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(value)
                            .font(FontId::monospace(12.0))
                            .color(TEXT_PRIMARY),
                    );
                });
            });
        });
}

/// Pure UI state & layout builder decoupled from winit so offscreen GPU tests render directly.
struct MenuState {
    open: bool,
    active_page: Page,
    focus_idx: usize,
    fps: f32,
    active_device: PromptDevice,
    listening_bind: Option<usize>,
    resize_request: Option<(u32, u32)>,
    reload_request: bool,
    quit_request: bool,
    pending_nav: VecDeque<MenuNavAction>,
    save_notice_frames: u32,
}

impl Default for MenuState {
    fn default() -> Self {
        Self {
            open: false,
            active_page: Page::Graphics,
            focus_idx: 0,
            fps: 0.0,
            active_device: PromptDevice::KeyboardMouse,
            listening_bind: None,
            resize_request: None,
            reload_request: false,
            quit_request: false,
            pending_nav: VecDeque::new(),
            save_notice_frames: 0,
        }
    }
}

impl MenuState {
    fn page_row_count(page: Page, settings: &Settings) -> usize {
        match page {
            Page::Graphics => 19 + usize::from(settings.stochastic_tiling),
            Page::Audio => 1,
            Page::Controls => 13 + KEY_BINDS,
            Page::Gameplay => 2,
            Page::Accessibility => 2,
            Page::System => 3,
        }
    }

    fn process_nav_queue(&mut self, settings: &mut Settings, height: u32) -> bool {
        let mut changed = false;
        while let Some(action) = self.pending_nav.pop_front() {
            if self.listening_bind.is_some() {
                if action == MenuNavAction::Back {
                    self.listening_bind = None;
                }
                continue;
            }
            let count = Self::page_row_count(self.active_page, settings);
            self.focus_idx = self.focus_idx.min(count.saturating_sub(1));
            match action {
                MenuNavAction::Back => {
                    self.open = false;
                    break;
                }
                MenuNavAction::PrevTab => {
                    let cur = Page::ALL
                        .iter()
                        .position(|p| *p == self.active_page)
                        .unwrap_or(0);
                    self.active_page = Page::ALL[step_index(cur, Page::ALL.len(), -1)];
                    self.focus_idx = 0;
                    self.listening_bind = None;
                }
                MenuNavAction::NextTab => {
                    let cur = Page::ALL
                        .iter()
                        .position(|p| *p == self.active_page)
                        .unwrap_or(0);
                    self.active_page = Page::ALL[step_index(cur, Page::ALL.len(), 1)];
                    self.focus_idx = 0;
                    self.listening_bind = None;
                }
                MenuNavAction::Up => {
                    self.focus_idx = step_index(self.focus_idx, count, -1);
                }
                MenuNavAction::Down => {
                    self.focus_idx = step_index(self.focus_idx, count, 1);
                }
                MenuNavAction::Left => {
                    changed |= self.adjust_focused(settings, height, -1, false);
                }
                MenuNavAction::Right => {
                    changed |= self.adjust_focused(settings, height, 1, false);
                }
                MenuNavAction::Confirm => {
                    changed |= self.adjust_focused(settings, height, 1, true);
                }
            }
        }
        changed
    }

    fn adjust_focused(
        &mut self,
        settings: &mut Settings,
        height: u32,
        dir: i32,
        confirm: bool,
    ) -> bool {
        let idx = self.focus_idx;
        match self.active_page {
            Page::Graphics => {
                let stoch_shift = usize::from(settings.stochastic_tiling);
                match idx {
                    0 => cycle_slice(
                        &[
                            DisplayMode::Windowed,
                            DisplayMode::Borderless,
                            DisplayMode::Fullscreen,
                        ],
                        &mut settings.display_mode,
                        dir,
                    ),
                    1 => {
                        let cur = RES_PRESETS
                            .iter()
                            .position(|(w, h, _)| *w == settings.width && *h == settings.height)
                            .unwrap_or(0);
                        let (nw, nh, _) = RES_PRESETS[step_index(cur, RES_PRESETS.len(), dir)];
                        settings.width = nw;
                        settings.height = nh;
                        self.resize_request = Some((nw, nh));
                        true
                    }
                    2 => cycle_slice(&[1u32, 2, 3, 4], &mut settings.internal_scale, dir),
                    3 => cycle_slice(
                        &[
                            AspectMode::Standard,
                            AspectMode::Wide,
                            AspectMode::Ultrawide,
                            AspectMode::SuperWide,
                            AspectMode::Stretch,
                        ],
                        &mut settings.aspect,
                        dir,
                    ),
                    4 => {
                        let opts: &[UiScale] = if UiScale::smaller_available(height) {
                            &UiScale::ALL
                        } else {
                            &[UiScale::Standard, UiScale::Larger]
                        };
                        cycle_slice(opts, &mut settings.ui_scale, dir)
                    }
                    5 => {
                        settings.vsync = !settings.vsync;
                        true
                    }
                    6 => {
                        settings.fps_counter = !settings.fps_counter;
                        true
                    }
                    7 => cycle_slice(&[0u32, 2, 4, 8, 16], &mut settings.aniso, dir),
                    8 => cycle_slice(&[0u32, 2, 4], &mut settings.msaa, dir),
                    9 => cycle_slice(
                        &[AaMode::Off, AaMode::Fxaa, AaMode::Smaa],
                        &mut settings.aa_mode,
                        dir,
                    ),
                    10 => cycle_slice(
                        &[UpscalerMode::Off, UpscalerMode::Fsr1],
                        &mut settings.upscaler,
                        dir,
                    ),
                    11 => step_u32(&mut settings.sharpen, dir * 5, 0, 100),
                    12 => {
                        settings.stochastic_tiling = !settings.stochastic_tiling;
                        true
                    }
                    13 if settings.stochastic_tiling => {
                        step_u32(&mut settings.stochastic_strength, dir * 5, 0, 100)
                    }
                    i if i == 13 + stoch_shift => {
                        step_u32(&mut settings.brightness, dir * 5, 0, 100)
                    }
                    i if i == 14 + stoch_shift => {
                        step_u32(&mut settings.contrast, dir * 5, 0, 100)
                    }
                    i if i == 15 + stoch_shift => {
                        step_u32(&mut settings.saturation, dir * 5, 0, 200)
                    }
                    i if i == 16 + stoch_shift => step_u32(&mut settings.warmth, dir * 5, 0, 100),
                    i if i == 17 + stoch_shift => {
                        step_u32(&mut settings.vignette, dir * 5, 0, 100)
                    }
                    i if i == 18 + stoch_shift && confirm => {
                        reset_video_defaults(settings);
                        true
                    }
                    _ => false,
                }
            }
            Page::Audio => {
                settings.speakers = if settings.speakers >= 6 { 2 } else { 6 };
                true
            }
            Page::Controls => match idx {
                0 => {
                    settings.controller = !settings.controller;
                    true
                }
                1 => {
                    settings.kbm = !settings.kbm;
                    true
                }
                2 => {
                    settings.mouse_capture = !settings.mouse_capture;
                    true
                }
                3 => step_u32(&mut settings.mouse_sensitivity, dir * 5, 1, 100),
                4 => {
                    settings.mouse_invert_y = !settings.mouse_invert_y;
                    true
                }
                5 => {
                    settings.show_prompts = !settings.show_prompts;
                    true
                }
                6 => {
                    settings.prompt_auto_switch = !settings.prompt_auto_switch;
                    true
                }
                7 => step_u32(&mut settings.deadzone_left, dir * 5, 0, 90),
                8 => step_u32(&mut settings.deadzone_right, dir * 5, 0, 90),
                9 => {
                    settings.vibration = !settings.vibration;
                    true
                }
                10 => step_u32(&mut settings.vibration_strength, dir * 10, 0, 200),
                11 => cycle_slice(
                    &[MoveMode::SlowWalk, MoveMode::Walk, MoveMode::Run],
                    &mut settings.move_mode,
                    dir,
                ),
                12 if confirm => {
                    settings.keys = DEFAULT_KEYS;
                    self.listening_bind = None;
                    true
                }
                i if i >= 13 && i < 13 + KEY_BINDS && confirm => {
                    self.listening_bind = Some(i - 13);
                    false
                }
                _ => false,
            },
            Page::Gameplay => match idx {
                0 => {
                    settings.intro_skip = !settings.intro_skip;
                    true
                }
                1 => {
                    settings.cutscene_skip = !settings.cutscene_skip;
                    true
                }
                _ => false,
            },
            Page::Accessibility => match idx {
                0 => cycle_slice(
                    &[
                        ColorBlindMode::Off,
                        ColorBlindMode::Protanopia,
                        ColorBlindMode::Deuteranopia,
                        ColorBlindMode::Tritanopia,
                    ],
                    &mut settings.colorblind,
                    dir,
                ),
                1 => step_u32(&mut settings.colorblind_strength, dir * 5, 0, 100),
                _ => false,
            },
            Page::System => match idx {
                0 => cycle_slice(&UiLanguage::ALL, &mut settings.ui_language, dir),
                1 if confirm => {
                    self.reload_request = true;
                    false
                }
                2 if confirm => {
                    *settings = Settings::default();
                    true
                }
                _ => false,
            },
        }
    }

    fn build_ui(
        &mut self,
        ctx: &Context,
        window_height: u32,
        settings: &mut Settings,
        config_path: &Path,
        boot_status: &str,
    ) -> bool {
        let mut changed = false;
        let lang = settings.ui_language;

        if settings.fps_counter && !self.open {
            egui::Area::new("hp2-fps".into())
                .fade_in(false)
                .anchor(Align2::RIGHT_TOP, [-12.0, 12.0])
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(12, 14, 18, 200))
                        .stroke(Stroke::new(1.0_f32, HAIRLINE))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{:.0} FPS", self.fps))
                                    .font(FontId::monospace(12.0))
                                    .color(ACCENT),
                            );
                        });
                });
        }

        if settings.show_prompts && !self.open {
            let badges = active_prompt_badges(settings, self.active_device);
            let dev_tag = match self.active_device {
                PromptDevice::KeyboardMouse => "KBM",
                PromptDevice::Gamepad => "PAD",
            };
            egui::Area::new("hp2-prompts".into())
                .fade_in(false)
                .anchor(Align2::CENTER_BOTTOM, [0.0, -10.0])
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(12, 14, 18, 210))
                        .stroke(Stroke::new(1.0_f32, HAIRLINE))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new(dev_tag)
                                        .font(FontId::monospace(11.0))
                                        .color(ACCENT),
                                );
                                for (action, key) in badges {
                                    Frame::NONE
                                        .fill(CONTROL_HOVER)
                                        .stroke(Stroke::new(1.0_f32, ACCENT_BORDER))
                                        .corner_radius(CornerRadius::same(3))
                                        .inner_margin(Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(key)
                                                    .font(FontId::monospace(10.5))
                                                    .color(TEXT_PRIMARY),
                                            );
                                        });
                                    ui.label(
                                        RichText::new(action).size(11.5).color(TEXT_SECONDARY),
                                    );
                                }
                            });
                        });
                });
        }

        if !self.open {
            return false;
        }

        let screen_rect = ctx.screen_rect();
        let scrim_layer = egui::LayerId::new(egui::Order::Background, "hp2-scrim".into());
        ctx.layer_painter(scrim_layer)
            .rect_filled(screen_rect, 0.0, SCRIM);

        let shell_w = (screen_rect.width() - 48.0).clamp(640.0, 980.0);
        let shell_h = (screen_rect.height() - 48.0).clamp(440.0, 620.0);
        let shell_rect = egui::Rect::from_center_size(screen_rect.center(), vec2(shell_w, shell_h));

        let mut close_now = false;
        let mut quit_now = false;
        let mut reload_now = false;

        egui::Area::new("hp2-global-menu".into())
            .fade_in(false)
            .order(egui::Order::Foreground)
            .fixed_pos(shell_rect.min)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(SHELL_BG)
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                    ))
                    .corner_radius(CornerRadius::same(RADIUS_SHELL as u8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 18],
                        blur: 42,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                    })
                    .show(ui, |ui| {
                        ui.set_min_size(shell_rect.size());
                        ui.set_max_size(shell_rect.size());

                        let footer_h = 44.0;
                        let body_h = (shell_rect.height() - footer_h).max(200.0);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                            // Docked left sidebar
                            Frame::NONE
                                .fill(SIDEBAR_BG)
                                .corner_radius(CornerRadius {
                                    nw: RADIUS_SHELL as u8,
                                    sw: 0,
                                    ne: 0,
                                    se: 0,
                                })
                                .inner_margin(Margin::symmetric(16, 20))
                                .show(ui, |ui| {
                                    let inner_w = SIDEBAR_WIDTH - 32.0;
                                    ui.set_min_size(vec2(inner_w, body_h - 40.0));
                                    ui.set_max_size(vec2(inner_w, body_h - 40.0));
                                    ui.vertical(|ui| {
                                        let (brand_rect, _) = ui.allocate_exact_size(
                                            vec2(inner_w, 40.0),
                                            egui::Sense::hover(),
                                        );
                                        draw_crest_mark(
                                            ui.painter(),
                                            egui::pos2(
                                                brand_rect.left() + 10.0,
                                                brand_rect.center().y,
                                            ),
                                            16.0,
                                            ACCENT,
                                        );
                                        ui.painter().text(
                                            egui::pos2(
                                                brand_rect.left() + 28.0,
                                                brand_rect.center().y - 7.0,
                                            ),
                                            Align2::LEFT_CENTER,
                                            "Chamber of Secrets",
                                            FontId::proportional(14.0),
                                            TEXT_PRIMARY,
                                        );
                                        ui.painter().text(
                                            egui::pos2(
                                                brand_rect.left() + 28.0,
                                                brand_rect.center().y + 9.0,
                                            ),
                                            Align2::LEFT_CENTER,
                                            "HP2-Recompiled",
                                            FontId::proportional(11.0),
                                            TEXT_MUTED,
                                        );

                                        ui.add_space(16.0);
                                        let (div, _) = ui.allocate_exact_size(
                                            vec2(inner_w, 1.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(div, 0.0, HAIRLINE);
                                        ui.add_space(12.0);

                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        for page in Page::ALL {
                                            if sidebar_nav_item(
                                                ui,
                                                page,
                                                page_title(page, lang),
                                                self.active_page == page,
                                            )
                                            .clicked()
                                            {
                                                self.active_page = page;
                                                self.focus_idx = 0;
                                                self.listening_bind = None;
                                            }
                                        }

                                        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                                            ui.spacing_mut().item_spacing.y = 4.0;
                                            if sidebar_action_item(
                                                ui,
                                                tr(lang, "Quit game", "Sair do jogo"),
                                                true,
                                            )
                                            .clicked()
                                            {
                                                quit_now = true;
                                            }
                                            if sidebar_action_item(
                                                ui,
                                                tr(lang, "Resume", "Retomar"),
                                                false,
                                            )
                                            .clicked()
                                            {
                                                close_now = true;
                                            }
                                            ui.add_space(8.0);
                                            let (div2, _) = ui.allocate_exact_size(
                                                vec2(inner_w, 1.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect_filled(div2, 0.0, HAIRLINE);
                                        });
                                    });
                                });

                            let (vline, _) = ui.allocate_exact_size(
                                vec2(1.0, body_h),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(vline, 0.0, HAIRLINE);

                            // Right content pane
                            let pane_w = (shell_rect.width() - SIDEBAR_WIDTH - 1.0).max(300.0);
                            Frame::NONE
                                .fill(SHELL_BG)
                                .inner_margin(Margin::symmetric(28, 22))
                                .show(ui, |ui| {
                                    let inner_w = (pane_w - 56.0).max(240.0);
                                    let inner_h = (body_h - 44.0).max(160.0);
                                    ui.set_min_size(vec2(inner_w, inner_h));
                                    ui.set_max_size(vec2(inner_w, inner_h));
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(page_title(self.active_page, lang))
                                                    .size(22.0)
                                                    .color(TEXT_PRIMARY),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let meta = format!(
                                                        "{}×{} · {}× · {:.0} FPS",
                                                        settings.width,
                                                        settings.height,
                                                        settings.internal_scale,
                                                        self.fps
                                                    );
                                                    ui.label(
                                                        RichText::new(meta)
                                                            .font(FontId::monospace(11.5))
                                                            .color(TEXT_MUTED),
                                                    );
                                                    if self.save_notice_frames > 0 {
                                                        ui.add_space(12.0);
                                                        ui.label(
                                                            RichText::new(tr(
                                                                lang, "Saved", "Salvo",
                                                            ))
                                                            .size(11.5)
                                                            .color(STATUS_OK),
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                        ui.add_space(12.0);
                                        let (hdiv, _) = ui.allocate_exact_size(
                                            vec2(inner_w, 1.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(hdiv, 0.0, HAIRLINE);
                                        ui.add_space(8.0);

                                        ScrollArea::vertical()
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width() - 6.0);
                                                match self.active_page {
                                                    Page::Graphics => {
                                                        changed |= self.render_video_page(
                                                            ui,
                                                            settings,
                                                            window_height,
                                                            lang,
                                                        );
                                                    }
                                                    Page::Audio => {
                                                        changed |= self
                                                            .render_audio_page(ui, settings, lang);
                                                    }
                                                    Page::Controls => {
                                                        changed |= self.render_controls_page(
                                                            ui, settings, lang,
                                                        );
                                                    }
                                                    Page::Gameplay => {
                                                        changed |= self.render_gameplay_page(
                                                            ui, settings, lang,
                                                        );
                                                    }
                                                    Page::Accessibility => {
                                                        changed |= self.render_accessibility_page(
                                                            ui, settings, lang,
                                                        );
                                                    }
                                                    Page::System => {
                                                        let (c, rel) = self.render_system_page(
                                                            ui,
                                                            settings,
                                                            config_path,
                                                            boot_status,
                                                            lang,
                                                        );
                                                        changed |= c;
                                                        reload_now |= rel;
                                                    }
                                                }
                                            });
                                    });
                                });
                        });

                        let (fline, _) = ui.allocate_exact_size(
                            vec2(shell_rect.width(), 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(fline, 0.0, HAIRLINE);

                        Frame::NONE
                            .fill(SIDEBAR_BG)
                            .corner_radius(CornerRadius {
                                nw: 0,
                                ne: 0,
                                sw: RADIUS_SHELL as u8,
                                se: RADIUS_SHELL as u8,
                            })
                            .inner_margin(Margin::symmetric(20, 10))
                            .show(ui, |ui| {
                                ui.set_min_size(vec2(shell_rect.width() - 40.0, footer_h - 21.0));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 16.0;
                                    match self.active_device {
                                        PromptDevice::KeyboardMouse => {
                                            keycap(ui, "↑↓", tr(lang, "Navigate", "Navegar"));
                                            keycap(ui, "←→", tr(lang, "Adjust", "Ajustar"));
                                            keycap(ui, "Enter", tr(lang, "Select", "Selecionar"));
                                            keycap(ui, "Q / E", tr(lang, "Tabs", "Abas"));
                                            keycap(ui, "F10", tr(lang, "Close", "Fechar"));
                                        }
                                        PromptDevice::Gamepad => {
                                            keycap(ui, "D-Pad", tr(lang, "Navigate", "Navegar"));
                                            keycap(ui, "←→", tr(lang, "Adjust", "Ajustar"));
                                            keycap(ui, "A", tr(lang, "Select", "Selecionar"));
                                            keycap(ui, "LB / RB", tr(lang, "Tabs", "Abas"));
                                            keycap(ui, "B", tr(lang, "Close", "Fechar"));
                                        }
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let dev_name = match self.active_device {
                                            PromptDevice::KeyboardMouse => "KBM",
                                            PromptDevice::Gamepad => "PAD",
                                        };
                                        let (dot_r, _) = ui.allocate_exact_size(
                                            vec2(8.0, 8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(dot_r.center(), 3.0, STATUS_OK);
                                        ui.label(
                                            RichText::new(dev_name)
                                                .font(FontId::monospace(11.0))
                                                .color(TEXT_SECONDARY),
                                        );
                                    });
                                });
                            });
                    });
            });

        if close_now {
            self.open = false;
            self.listening_bind = None;
        }
        if quit_now {
            self.quit_request = true;
        }
        if reload_now {
            self.reload_request = true;
        }
        changed
    }

    fn render_video_page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        window_height: u32,
        lang: UiLanguage,
    ) -> bool {
        let mut changed = false;
        let f = self.focus_idx;

        section_heading(ui, tr(lang, "Display", "Tela"), 4.0);
        setting_row(
            ui,
            tr(lang, "Display mode", "Modo de tela"),
            None,
            f == 0,
            |ui| {
                egui::ComboBox::from_id_salt("cb-disp")
                    .width(180.0)
                    .selected_text(display_mode_label(settings.display_mode, lang))
                    .show_ui(ui, |ui| {
                        for mode in [
                            DisplayMode::Windowed,
                            DisplayMode::Borderless,
                            DisplayMode::Fullscreen,
                        ] {
                            changed |= ui
                                .selectable_value(
                                    &mut settings.display_mode,
                                    mode,
                                    display_mode_label(mode, lang),
                                )
                                .changed();
                        }
                    });
            },
        );
        setting_row(
            ui,
            tr(lang, "Window resolution", "Resolução da janela"),
            None,
            f == 1,
            |ui| {
                egui::ComboBox::from_id_salt("cb-res")
                    .width(180.0)
                    .selected_text(format!("{}×{}", settings.width, settings.height))
                    .show_ui(ui, |ui| {
                        for (rw, rh, label) in RES_PRESETS {
                            if ui
                                .selectable_label(
                                    settings.width == rw && settings.height == rh,
                                    label,
                                )
                                .clicked()
                            {
                                settings.width = rw;
                                settings.height = rh;
                                self.resize_request = Some((rw, rh));
                                changed = true;
                            }
                        }
                    });
            },
        );
        let scale_lbl = format!(
            "{}× ({}×{})",
            settings.internal_scale,
            640 * settings.internal_scale,
            480 * settings.internal_scale
        );
        setting_row(
            ui,
            tr(lang, "Internal resolution", "Resolução interna"),
            None,
            f == 2,
            |ui| {
                egui::ComboBox::from_id_salt("cb-scale")
                    .width(180.0)
                    .selected_text(scale_lbl)
                    .show_ui(ui, |ui| {
                        for (sc, label) in [
                            (1, "1× (640×480)"),
                            (2, "2× (1280×960)"),
                            (3, "3× (1920×1440)"),
                            (4, "4× (2560×1920)"),
                        ] {
                            changed |= ui
                                .selectable_value(&mut settings.internal_scale, sc, label)
                                .changed();
                        }
                    });
            },
        );
        setting_row(
            ui,
            tr(lang, "Aspect ratio", "Proporção"),
            Some(tr(
                lang,
                "3D expands Hor+ while menus and FMVs stay 4:3",
                "3D expande em Hor+; menus e vídeos mantêm 4:3",
            )),
            f == 3,
            |ui| {
                egui::ComboBox::from_id_salt("cb-aspect")
                    .width(180.0)
                    .selected_text(settings.aspect.label())
                    .show_ui(ui, |ui| {
                        for mode in [
                            AspectMode::Standard,
                            AspectMode::Wide,
                            AspectMode::Ultrawide,
                            AspectMode::SuperWide,
                            AspectMode::Stretch,
                        ] {
                            changed |= ui
                                .selectable_value(&mut settings.aspect, mode, mode.label())
                                .changed();
                        }
                    });
            },
        );
        let smaller_ok = UiScale::smaller_available(window_height);
        setting_row(
            ui,
            tr(lang, "Interface size", "Tamanho da interface"),
            if smaller_ok {
                None
            } else {
                Some(tr(
                    lang,
                    "Smaller requires at least 960px window height",
                    "Menor requer janela com pelo menos 960px de altura",
                ))
            },
            f == 4,
            |ui| {
                egui::ComboBox::from_id_salt("cb-uiscale")
                    .width(180.0)
                    .selected_text(ui_scale_label(settings.ui_scale, lang))
                    .show_ui(ui, |ui| {
                        for opt in UiScale::ALL {
                            if opt == UiScale::Smaller && !smaller_ok {
                                continue;
                            }
                            changed |= ui
                                .selectable_value(
                                    &mut settings.ui_scale,
                                    opt,
                                    ui_scale_label(opt, lang),
                                )
                                .changed();
                        }
                    });
            },
        );
        setting_row(ui, "VSync", None, f == 5, |ui| {
            changed |= toggle_switch(ui, &mut settings.vsync).changed();
        });
        setting_row(
            ui,
            tr(lang, "Show FPS counter", "Mostrar contador de FPS"),
            None,
            f == 6,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.fps_counter).changed();
            },
        );

        section_heading(
            ui,
            tr(lang, "Filtering and anti-aliasing", "Filtragem e anti-aliasing"),
            18.0,
        );
        setting_row(
            ui,
            tr(lang, "Anisotropic filtering", "Filtragem anisotrópica"),
            None,
            f == 7,
            |ui| {
                let lbl = if settings.aniso <= 1 {
                    tr(lang, "Off", "Desligado").to_string()
                } else {
                    format!("{}×", settings.aniso)
                };
                egui::ComboBox::from_id_salt("cb-aniso")
                    .width(180.0)
                    .selected_text(lbl)
                    .show_ui(ui, |ui| {
                        for (v, l) in [
                            (0, tr(lang, "Off", "Desligado")),
                            (2, "2×"),
                            (4, "4×"),
                            (8, "8×"),
                            (16, "16×"),
                        ] {
                            changed |= ui.selectable_value(&mut settings.aniso, v, l).changed();
                        }
                    });
            },
        );
        setting_row(
            ui,
            tr(lang, "MSAA (hardware)", "MSAA (hardware)"),
            None,
            f == 8,
            |ui| {
                let lbl = if settings.msaa <= 1 {
                    tr(lang, "Off", "Desligado").to_string()
                } else {
                    format!("{}×", settings.msaa)
                };
                egui::ComboBox::from_id_salt("cb-msaa")
                    .width(180.0)
                    .selected_text(lbl)
                    .show_ui(ui, |ui| {
                        for (v, l) in [(0, tr(lang, "Off", "Desligado")), (2, "2×"), (4, "4×")] {
                            changed |= ui.selectable_value(&mut settings.msaa, v, l).changed();
                        }
                    });
            },
        );
        setting_row(
            ui,
            tr(lang, "Post anti-aliasing", "Anti-aliasing pós-processo"),
            None,
            f == 9,
            |ui| {
                egui::ComboBox::from_id_salt("cb-aa")
                    .width(180.0)
                    .selected_text(aa_mode_label(settings.aa_mode, lang))
                    .show_ui(ui, |ui| {
                        for m in [AaMode::Off, AaMode::Fxaa, AaMode::Smaa] {
                            changed |= ui
                                .selectable_value(&mut settings.aa_mode, m, aa_mode_label(m, lang))
                                .changed();
                        }
                    });
            },
        );
        setting_row(
            ui,
            tr(lang, "Upscaler", "Escalonamento"),
            Some(tr(
                lang,
                "FSR 3.1 needs motion vectors; FSR 4.1 needs RDNA4",
                "FSR 3.1 requer vetores de movimento; FSR 4.1 requer RDNA4",
            )),
            f == 10,
            |ui| {
                egui::ComboBox::from_id_salt("cb-up")
                    .width(180.0)
                    .selected_text(upscaler_label(settings.upscaler, lang))
                    .show_ui(ui, |ui| {
                        for m in [UpscalerMode::Off, UpscalerMode::Fsr1] {
                            changed |= ui
                                .selectable_value(&mut settings.upscaler, m, upscaler_label(m, lang))
                                .changed();
                        }
                    });
            },
        );
        setting_row(
            ui,
            tr(lang, "Sharpen (RCAS)", "Nitidez (RCAS)"),
            None,
            f == 11,
            |ui| {
                changed |= slider_control(ui, &mut settings.sharpen, 0..=100, "%").changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Stochastic texture tiling", "Texturas estocásticas"),
            Some(tr(
                lang,
                "Breaks visible tile repetition on ground and stone",
                "Reduz repetição visível em pisos e paredes",
            )),
            f == 12,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.stochastic_tiling).changed();
            },
        );
        let mut color_base = 13usize;
        if settings.stochastic_tiling {
            setting_row(
                ui,
                tr(lang, "Stochastic strength", "Intensidade estocástica"),
                None,
                f == 13,
                |ui| {
                    changed |=
                        slider_control(ui, &mut settings.stochastic_strength, 0..=100, "%")
                            .changed();
                },
            );
            color_base = 14;
        }

        section_heading(ui, tr(lang, "Color", "Cor"), 18.0);
        setting_row(
            ui,
            tr(lang, "Brightness", "Brilho"),
            None,
            f == color_base,
            |ui| {
                changed |= slider_control(ui, &mut settings.brightness, 0..=100, "").changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Contrast", "Contraste"),
            None,
            f == color_base + 1,
            |ui| {
                changed |= slider_control(ui, &mut settings.contrast, 0..=100, "").changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Saturation", "Saturação"),
            None,
            f == color_base + 2,
            |ui| {
                changed |= slider_control(ui, &mut settings.saturation, 0..=200, "").changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Warmth", "Temperatura"),
            None,
            f == color_base + 3,
            |ui| {
                changed |= slider_control(ui, &mut settings.warmth, 0..=100, "").changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Vignette", "Vinheta"),
            None,
            f == color_base + 4,
            |ui| {
                changed |= slider_control(ui, &mut settings.vignette, 0..=100, "").changed();
            },
        );

        ui.add_space(12.0);
        setting_row(
            ui,
            tr(lang, "Restore video defaults", "Restaurar padrões de vídeo"),
            None,
            f == color_base + 5,
            |ui| {
                if ui.button(tr(lang, "Reset", "Restaurar")).clicked() {
                    reset_video_defaults(settings);
                    changed = true;
                }
            },
        );
        changed
    }

    fn render_audio_page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        lang: UiLanguage,
    ) -> bool {
        let mut changed = false;
        section_heading(ui, tr(lang, "Output", "Saída"), 4.0);
        setting_row(
            ui,
            tr(lang, "5.1 surround output", "Saída surround 5.1"),
            Some(tr(
                lang,
                "Switches between stereo 2.0 and 6-channel mix",
                "Alterna entre estéreo 2.0 e mixagem de 6 canais",
            )),
            self.focus_idx == 0,
            |ui| {
                let mut surround = settings.speakers >= 6;
                if toggle_switch(ui, &mut surround).changed() {
                    settings.speakers = if surround { 6 } else { 2 };
                    changed = true;
                }
            },
        );

        section_heading(ui, tr(lang, "Audio engine", "Motor de áudio"), 18.0);
        info_row(ui, tr(lang, "Backend", "Backend"), "cpal (PipeWire / ALSA)");
        info_row(
            ui,
            tr(lang, "Sample rate", "Taxa de amostragem"),
            "48 kHz MCPX APU",
        );
        info_row(
            ui,
            tr(lang, "Channels", "Canais"),
            if settings.speakers >= 6 {
                "5.1 (6 ch)"
            } else {
                "Stereo (2 ch)"
            },
        );
        changed
    }

    fn render_controls_page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        lang: UiLanguage,
    ) -> bool {
        let mut changed = false;
        let f = self.focus_idx;

        section_heading(
            ui,
            tr(lang, "Input devices", "Dispositivos de entrada"),
            4.0,
        );
        setting_row(
            ui,
            tr(lang, "Use controller (gilrs)", "Usar controle (gilrs)"),
            None,
            f == 0,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.controller).changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Keyboard and mouse", "Teclado e mouse"),
            None,
            f == 1,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.kbm).changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Free mouse camera", "Câmera livre com o mouse"),
            Some(tr(
                lang,
                "Click game window to capture cursor; Esc releases",
                "Clique na janela para capturar o cursor; Esc libera",
            )),
            f == 2,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.mouse_capture).changed();
            },
        );
        setting_row(ui, tr(lang, "Mouse sensitivity", "Sensibilidade do mouse"), None, f == 3, |ui| {
            changed |= slider_control(ui, &mut settings.mouse_sensitivity, 1..=100, "").changed();
        });
        setting_row(
            ui,
            tr(lang, "Invert mouse Y", "Inverter eixo Y do mouse"),
            None,
            f == 4,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.mouse_invert_y).changed();
            },
        );

        section_heading(ui, tr(lang, "Prompts and feel", "Ícones e resposta"), 18.0);
        setting_row(
            ui,
            tr(lang, "On-screen button prompts", "Atalhos na tela"),
            None,
            f == 5,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.show_prompts).changed();
            },
        );
        setting_row(
            ui,
            tr(
                lang,
                "Auto-switch prompts (KBM ↔ PAD)",
                "Alternar atalhos automaticamente",
            ),
            None,
            f == 6,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.prompt_auto_switch).changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Left stick deadzone", "Zona morta esq."),
            None,
            f == 7,
            |ui| {
                changed |= slider_control(ui, &mut settings.deadzone_left, 0..=90, "%").changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Right stick deadzone", "Zona morta dir."),
            None,
            f == 8,
            |ui| {
                changed |= slider_control(ui, &mut settings.deadzone_right, 0..=90, "%").changed();
            },
        );
        setting_row(ui, tr(lang, "Vibration", "Vibração"), None, f == 9, |ui| {
            changed |= toggle_switch(ui, &mut settings.vibration).changed();
        });
        setting_row(
            ui,
            tr(lang, "Vibration strength", "Intensidade da vibração"),
            None,
            f == 10,
            |ui| {
                changed |=
                    slider_control(ui, &mut settings.vibration_strength, 0..=200, "%").changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Movement pace", "Ritmo de movimento"),
            None,
            f == 11,
            |ui| {
                egui::ComboBox::from_id_salt("cb-move")
                    .width(160.0)
                    .selected_text(move_mode_label(settings.move_mode, lang))
                    .show_ui(ui, |ui| {
                        for m in [MoveMode::SlowWalk, MoveMode::Walk, MoveMode::Run] {
                            changed |= ui
                                .selectable_value(
                                    &mut settings.move_mode,
                                    m,
                                    move_mode_label(m, lang),
                                )
                                .changed();
                        }
                    });
            },
        );

        section_heading(ui, tr(lang, "Key bindings", "Mapeamento de teclas"), 18.0);
        setting_row(
            ui,
            tr(lang, "Default bindings", "Padrão das teclas"),
            None,
            f == 12,
            |ui| {
                if ui
                    .button(tr(lang, "Reset defaults", "Restaurar padrão"))
                    .clicked()
                {
                    settings.keys = DEFAULT_KEYS;
                    self.listening_bind = None;
                    changed = true;
                }
            },
        );
        if self.listening_bind.is_some() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr(
                    lang,
                    "Press any key or mouse button (Esc cancels)",
                    "Pressione uma tecla ou botão do mouse (Esc cancela)",
                ))
                .size(12.0)
                .color(ACCENT),
            );
        }
        ui.add_space(4.0);
        for i in 0..KEY_BINDS {
            let focused = f == 13 + i;
            let listening = self.listening_bind == Some(i);
            setting_row(ui, key_bind_label(i, lang), None, focused, |ui| {
                let txt = if listening {
                    tr(lang, "Listening...", "Aguardando...").to_string()
                } else {
                    vk_name(settings.keys[i])
                };
                let btn = egui::Button::new(
                    RichText::new(txt)
                        .font(FontId::monospace(12.0))
                        .color(if listening { ACCENT } else { TEXT_PRIMARY }),
                )
                .fill(if listening { ACCENT_SOFT } else { CONTROL_BG })
                .stroke(Stroke::new(
                    1.0_f32,
                    if listening { ACCENT_BORDER } else { HAIRLINE },
                ))
                .corner_radius(CornerRadius::same(RADIUS_CONTROL as u8))
                .min_size(vec2(108.0, 26.0));
                if ui.add(btn).clicked() {
                    self.listening_bind = Some(i);
                }
            });
        }
        changed
    }

    fn render_gameplay_page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        lang: UiLanguage,
    ) -> bool {
        let mut changed = false;
        section_heading(ui, tr(lang, "Flow", "Ritmo"), 4.0);
        setting_row(
            ui,
            tr(lang, "Skip startup logo movies", "Pular vídeos de abertura"),
            None,
            self.focus_idx == 0,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.intro_skip).changed();
            },
        );
        setting_row(
            ui,
            tr(lang, "Fast-forward cutscenes", "Avançar cenas (Start/Back)"),
            None,
            self.focus_idx == 1,
            |ui| {
                changed |= toggle_switch(ui, &mut settings.cutscene_skip).changed();
            },
        );
        changed
    }

    fn render_accessibility_page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        lang: UiLanguage,
    ) -> bool {
        let mut changed = false;
        section_heading(ui, tr(lang, "Color vision", "Visão de cores"), 4.0);
        setting_row(
            ui,
            tr(lang, "Color-blind filter", "Filtro de daltonismo"),
            None,
            self.focus_idx == 0,
            |ui| {
                egui::ComboBox::from_id_salt("cb-blind")
                    .width(180.0)
                    .selected_text(colorblind_label(settings.colorblind, lang))
                    .show_ui(ui, |ui| {
                        for m in [
                            ColorBlindMode::Off,
                            ColorBlindMode::Protanopia,
                            ColorBlindMode::Deuteranopia,
                            ColorBlindMode::Tritanopia,
                        ] {
                            changed |= ui
                                .selectable_value(
                                    &mut settings.colorblind,
                                    m,
                                    colorblind_label(m, lang),
                                )
                                .changed();
                        }
                    });
            },
        );
        setting_row(
            ui,
            tr(lang, "Filter strength", "Intensidade do filtro"),
            None,
            self.focus_idx == 1,
            |ui| {
                changed |=
                    slider_control(ui, &mut settings.colorblind_strength, 0..=100, "%").changed();
            },
        );
        changed
    }

    fn render_system_page(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        config_path: &Path,
        boot_status: &str,
        lang: UiLanguage,
    ) -> (bool, bool) {
        let mut changed = false;
        let mut reload = false;
        let f = self.focus_idx;

        section_heading(ui, tr(lang, "Interface", "Interface"), 4.0);
        setting_row(
            ui,
            tr(lang, "Menu language", "Idioma do menu"),
            None,
            f == 0,
            |ui| {
                egui::ComboBox::from_id_salt("cb-lang")
                    .width(180.0)
                    .selected_text(match settings.ui_language {
                        UiLanguage::En => "English",
                        UiLanguage::PtBr => "Português (BR)",
                    })
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(&mut settings.ui_language, UiLanguage::En, "English")
                            .changed();
                        changed |= ui
                            .selectable_value(
                                &mut settings.ui_language,
                                UiLanguage::PtBr,
                                "Português (BR)",
                            )
                            .changed();
                    });
            },
        );

        section_heading(ui, tr(lang, "Session", "Sessão"), 18.0);
        info_row(ui, tr(lang, "Status", "Estado"), boot_status);
        info_row(
            ui,
            tr(lang, "Internal render", "Renderização interna"),
            &format!(
                "{}× ({}×{})",
                settings.internal_scale,
                640 * settings.internal_scale,
                480 * settings.internal_scale
            ),
        );
        info_row(
            ui,
            tr(lang, "Aspect ratio", "Proporção"),
            settings.aspect.label(),
        );
        info_row(
            ui,
            tr(lang, "Config file", "Arquivo de config"),
            &config_path.display().to_string(),
        );

        section_heading(ui, tr(lang, "Configuration", "Configuração"), 18.0);
        setting_row(
            ui,
            tr(lang, "Reload from disk", "Recarregar do disco"),
            Some(tr(
                lang,
                "Discard unsaved edits and re-read hpcos.toml",
                "Descarta alterações e relê o hpcos.toml",
            )),
            f == 1,
            |ui| {
                if ui.button(tr(lang, "Reload", "Recarregar")).clicked() {
                    reload = true;
                }
            },
        );
        setting_row(
            ui,
            tr(lang, "Reset all settings", "Restaurar todas as configurações"),
            Some(tr(
                lang,
                "Restores factory defaults across all pages",
                "Restaura os padrões originais em todas as abas",
            )),
            f == 2,
            |ui| {
                if ui.button(tr(lang, "Reset all", "Restaurar tudo")).clicked() {
                    *settings = Settings::default();
                    changed = true;
                }
            },
        );
        (changed, reload)
    }
}

/// Global in-game overlay menu (inspired by HPEngine's calm, scaled, controller-first UX)
/// plus the live LCS/VCS-style keycap prompt strip during gameplay.
pub struct SettingsOverlay {
    ctx: Context,
    winit_state: WinitState,
    renderer: Renderer,
    menu: MenuState,
    pub settings_dirty: bool,
}

impl SettingsOverlay {
    pub fn new(device: &Device, format: TextureFormat, window: &Window) -> Self {
        let ctx = Context::default();
        configure_theme(&ctx);
        let viewport_id = ctx.viewport_id();
        let winit_state = WinitState::new(ctx.clone(), viewport_id, window, None, None, None);
        let renderer = Renderer::new(device, format, None, 1, false);
        Self {
            ctx,
            winit_state,
            renderer,
            menu: MenuState::default(),
            settings_dirty: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.menu.open
    }

    pub fn is_listening(&self) -> bool {
        self.menu.listening_bind.is_some()
    }

    pub fn set_fps(&mut self, fps: f32) {
        self.menu.fps = fps;
    }

    pub fn fps(&self) -> f32 {
        self.menu.fps
    }

    pub fn set_active_device(&mut self, device: PromptDevice) {
        self.menu.active_device = device;
    }

    pub fn take_resize_request(&mut self) -> Option<(u32, u32)> {
        self.menu.resize_request.take()
    }

    pub fn take_reload_request(&mut self) -> bool {
        std::mem::take(&mut self.menu.reload_request)
    }

    pub fn take_quit_request(&mut self) -> bool {
        std::mem::take(&mut self.menu.quit_request)
    }

    pub fn handle_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        if !self.menu.open || self.menu.listening_bind.is_some() {
            return false;
        }
        self.winit_state.on_window_event(window, event).consumed
    }

    pub fn push_nav(&mut self, action: MenuNavAction) {
        if self.menu.open {
            self.menu.pending_nav.push_back(action);
        }
    }

    pub fn finish_rebind(&mut self, settings: &mut Settings, vk: u32, config_path: &Path) -> bool {
        if let Some(slot) = self.menu.listening_bind.take() {
            if slot < KEY_BINDS {
                settings.keys[slot] = vk;
                let _ = settings.save_to(config_path);
                self.settings_dirty = true;
                self.menu.save_notice_frames = 180;
            }
            return true;
        }
        false
    }

    pub fn toggle(&mut self) {
        self.menu.open = !self.menu.open;
        self.menu.pending_nav.clear();
        if !self.menu.open {
            self.menu.listening_bind = None;
        }
    }

    pub fn cancel_rebind_or_close(&mut self) {
        if self.menu.listening_bind.is_some() {
            self.menu.listening_bind = None;
        } else {
            self.menu.open = false;
            self.menu.pending_nav.clear();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        view: &TextureView,
        window: &Window,
        width: u32,
        height: u32,
        settings: &mut Settings,
        config_path: &Path,
        boot_status: &str,
    ) {
        if !self.menu.open && !settings.fps_counter && !settings.show_prompts {
            return;
        }
        let ui_factor = settings.ui_scale.factor(height);
        self.ctx.set_zoom_factor(ui_factor);
        if self.menu.save_notice_frames > 0 {
            self.menu.save_notice_frames -= 1;
        }

        let mut changed = self.menu.process_nav_queue(settings, height);
        let raw_input: RawInput = self.winit_state.take_egui_input(window);
        let full_output = self.ctx.run(raw_input, |ctx| {
            changed |= self.menu.build_ui(ctx, height, settings, config_path, boot_status);
        });

        if changed {
            settings.smaa = settings.aa_mode == AaMode::Smaa;
            self.settings_dirty = true;
            if settings.save_to(config_path).is_ok() {
                self.menu.save_notice_frames = 180;
            }
        }

        self.winit_state
            .handle_platform_output(window, full_output.platform_output);
        let primitives = self
            .ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        for (id, delta) in &full_output.textures_delta.set {
            self.renderer.update_texture(device, queue, *id, delta);
        }
        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: full_output.pixels_per_point,
        };
        self.renderer
            .update_buffers(device, queue, encoder, &primitives, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hp2-egui-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            let mut pass = pass.forget_lifetime();
            self.renderer.render(&mut pass, &primitives, &screen);
        }
        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_stepping_wraps_and_clamps() {
        assert_eq!(step_index(0, 6, -1), 5);
        assert_eq!(step_index(5, 6, 1), 0);
        let mut s = Settings::default();
        assert!(cycle_slice(
            &[UiScale::Smaller, UiScale::Standard, UiScale::Larger],
            &mut s.ui_scale,
            1
        ));
        assert_eq!(s.ui_scale, UiScale::Larger);
        assert!(step_u32(&mut s.mouse_sensitivity, 100, 1, 100));
        assert_eq!(s.mouse_sensitivity, 100);
        assert!(!step_u32(&mut s.mouse_sensitivity, 5, 1, 100));
    }

    #[test]
    fn menu_nav_switches_tabs_and_adjusts_values() {
        let mut m = MenuState::default();
        m.open = true;
        let mut s = Settings::default();
        m.pending_nav.push_back(MenuNavAction::NextTab);
        m.pending_nav.push_back(MenuNavAction::Confirm);
        let changed = m.process_nav_queue(&mut s, 720);
        assert!(changed);
        assert_eq!(m.active_page, Page::Audio);
        assert_eq!(s.speakers, 6);
        m.pending_nav.push_back(MenuNavAction::Back);
        m.process_nav_queue(&mut s, 720);
        assert!(!m.open);
    }

    #[test]
    #[ignore = "requires live Vulkan GPU adapter and /tmp/hp2_row_tut/screen_94s.ppm"]
    fn render_all_menu_tabs_offscreen() {
        let ppm_path = "/tmp/hp2_row_tut/screen_94s.ppm";
        let ppm = std::fs::read(ppm_path).expect("missing Burrow reference PPM");
        let (mut nl, mut pos, mut header_end, mut dims) = (0usize, 0usize, 0usize, (0u32, 0u32));
        while pos < ppm.len() {
            if ppm[pos] == b'\n' {
                nl += 1;
                if nl == 2 {
                    let s = std::str::from_utf8(&ppm[header_end..pos]).unwrap();
                    let mut it = s.split_whitespace();
                    dims = (
                        it.next().unwrap().parse().unwrap(),
                        it.next().unwrap().parse().unwrap(),
                    );
                } else if nl == 3 {
                    pos += 1;
                    break;
                }
                header_end = pos + 1;
            }
            pos += 1;
        }
        let (sw, sh) = dims;
        let bg_rgb = &ppm[pos..];

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .expect("vulkan adapter");
        let (device, queue) = pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor::default(), None),
        )
        .expect("device");

        let out_dir = "/tmp/hp2_global_menu";
        std::fs::create_dir_all(out_dir).unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;

        let mut base = Settings::default();
        base.width = 2560;
        base.height = 1440;
        base.aspect = AspectMode::Ultrawide;
        base.internal_scale = 4;
        base.msaa = 2;
        base.aniso = 4;
        base.aa_mode = AaMode::Fxaa;
        base.stochastic_tiling = true;
        base.fps_counter = true;

        let cases: [(&str, u32, u32, Page, UiLanguage, UiScale, PromptDevice, usize); 9] = [
            (
                "video_1280",
                1280,
                720,
                Page::Graphics,
                UiLanguage::En,
                UiScale::Standard,
                PromptDevice::KeyboardMouse,
                3,
            ),
            (
                "video_uw",
                1920,
                820,
                Page::Graphics,
                UiLanguage::En,
                UiScale::Standard,
                PromptDevice::Gamepad,
                4,
            ),
            (
                "video_ptbr_large",
                1280,
                720,
                Page::Graphics,
                UiLanguage::PtBr,
                UiScale::Larger,
                PromptDevice::KeyboardMouse,
                0,
            ),
            (
                "audio",
                1280,
                720,
                Page::Audio,
                UiLanguage::En,
                UiScale::Standard,
                PromptDevice::KeyboardMouse,
                0,
            ),
            (
                "controls",
                1280,
                720,
                Page::Controls,
                UiLanguage::En,
                UiScale::Standard,
                PromptDevice::Gamepad,
                2,
            ),
            (
                "gameplay",
                1280,
                720,
                Page::Gameplay,
                UiLanguage::En,
                UiScale::Standard,
                PromptDevice::KeyboardMouse,
                0,
            ),
            (
                "accessibility",
                1280,
                720,
                Page::Accessibility,
                UiLanguage::En,
                UiScale::Standard,
                PromptDevice::KeyboardMouse,
                0,
            ),
            (
                "system",
                1280,
                720,
                Page::System,
                UiLanguage::PtBr,
                UiScale::Standard,
                PromptDevice::Gamepad,
                1,
            ),
            (
                "hud_closed",
                1280,
                720,
                Page::Graphics,
                UiLanguage::En,
                UiScale::Standard,
                PromptDevice::KeyboardMouse,
                0,
            ),
        ];

        for (name, w, h, page, lang, scale, dev, focus) in cases {
            let mut s = base.clone();
            s.ui_language = lang;
            s.ui_scale = scale;

            let mut bg_rgba = vec![0u8; (w * h * 4) as usize];
            for y in 0..h {
                let sy = (y as usize * sh as usize / h as usize).min(sh as usize - 1);
                for x in 0..w {
                    let sx = (x as usize * sw as usize / w as usize).min(sw as usize - 1);
                    let src_i = (sy * sw as usize + sx) * 3;
                    let dst_i = (y as usize * w as usize + x as usize) * 4;
                    bg_rgba[dst_i] = bg_rgb[src_i];
                    bg_rgba[dst_i + 1] = bg_rgb[src_i + 1];
                    bg_rgba[dst_i + 2] = bg_rgb[src_i + 2];
                    bg_rgba[dst_i + 3] = 255;
                }
            }

            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("menu-shot"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &target,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bg_rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            let tview = target.create_view(&wgpu::TextureViewDescriptor::default());

            let ctx = Context::default();
            configure_theme(&ctx);
            ctx.set_zoom_factor(scale.factor(h));
            let mut renderer = Renderer::new(&device, format, None, 1, false);
            let mut menu = MenuState {
                open: name != "hud_closed",
                active_page: page,
                focus_idx: focus,
                fps: 60.0,
                active_device: dev,
                save_notice_frames: if name == "system" { 120 } else { 0 },
                ..Default::default()
            };

            let z = scale.factor(h);
            let raw = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(w as f32 / z, h as f32 / z),
                )),
                ..Default::default()
            };
            // Warm up 2 passes so egui layout sizes settle (ScrollArea/ComboBox).
            let mut full_output = ctx.run(raw.clone(), |c| {
                menu.build_ui(c, h, &mut s, Path::new("hpcos.toml"), "Vulkan NV2A | flips=1840");
            });
            for (id, delta) in &full_output.textures_delta.set {
                renderer.update_texture(&device, &queue, *id, delta);
            }
            full_output = ctx.run(raw, |c| {
                menu.build_ui(c, h, &mut s, Path::new("hpcos.toml"), "Vulkan NV2A | flips=1840");
            });
            let primitives = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
            for (id, delta) in &full_output.textures_delta.set {
                renderer.update_texture(&device, &queue, *id, delta);
            }
            let screen = ScreenDescriptor {
                size_in_pixels: [w, h],
                pixels_per_point: full_output.pixels_per_point,
            };
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            renderer.update_buffers(&device, &queue, &mut enc, &primitives, &screen);
            {
                let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &tview,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                });
                let mut pass = pass.forget_lifetime();
                renderer.render(&mut pass, &primitives, &screen);
            }
            let bpr = ((w * 4 + 255) / 256) * 256;
            let rb = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (bpr * h) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &rb,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(bpr),
                        rows_per_image: Some(h),
                    },
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit(Some(enc.finish()));
            let sl = rb.slice(..);
            sl.map_async(wgpu::MapMode::Read, |_| {});
            device.poll(wgpu::Maintain::Wait);
            let data = sl.get_mapped_range();
            let mut out = Vec::with_capacity((w * h * 3 + 32) as usize);
            out.extend_from_slice(format!("P6\n{w} {h}\n255\n").as_bytes());
            for y in 0..h {
                let row = &data[(y * bpr) as usize..(y * bpr + w * 4) as usize];
                for px in row.chunks_exact(4) {
                    out.extend_from_slice(&px[..3]);
                }
            }
            drop(data);
            rb.unmap();
            std::fs::write(format!("{out_dir}/{name}.ppm"), out).unwrap();
        }
    }
}
