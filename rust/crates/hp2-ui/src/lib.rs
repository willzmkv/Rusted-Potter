//! The game's menus: a hub over the title and over a paused game, and the settings.
//!
//! The hub's entries are the game's own rows (`GameCommand`) plus the port's; see port/linux/frontend.c.

mod art;
mod flags;
mod hud;
mod page;
mod rows;
mod snitch;
mod theme;

use egui::{
    pos2, vec2, Align2, Color32, Context, FontFamily, Frame, Painter, Rect, ScrollArea, Sense,
    TextureHandle, Ui,
};
use egui_wgpu::{Renderer, ScreenDescriptor};
use egui_winit::State as WinitState;
use hp2_config::{AaMode, Page, Settings, UiLanguage, CAST_BIND, KEY_BINDS};
use hp2_input::PromptDevice;
use hud::HudView;
use rows::{Act, Kind, Row};
use std::collections::VecDeque;
use std::path::Path;
use theme::*;
use wgpu::{CommandEncoder, Device, Queue, TextureFormat, TextureView};
use winit::event::WindowEvent;
use winit::window::Window;

pub use art::{redraw, redraw_ahead, Restore};
pub use egui::{self, ColorImage};
pub use hud::{ButtonMark, Edge, Face, Hud, Overlay2d, Words};
pub use flags::BRAZIL;
pub use page::{guest_string, GamePage, PageInput, PageLine};

const RES_PRESETS: [(u32, u32); 7] = [
    (1280, 720),
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
    (2560, 1080),
    (3440, 1440),
    (5120, 1440),
];

/// The menus are laid out for a screen this tall and scaled to the real one.
const LAYOUT_HEIGHT: f32 = 900.0;
/// The narrowest screen the settings' two columns fit in; a larger menu stops growing there.
const LAYOUT_WIDTH: f32 = 1200.0;
/// The shape of the title lettering that `cut_logo` cuts: 85.5 % by 41.5 % of a 4:3 screen.
const LOGO_ASPECT: f32 = 0.855 * 4.0 / (0.415 * 3.0);
/// How long a command sent to the game may take to change the screen before the hub listens again.
const ANSWER_SECS: f64 = 2.0;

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
    /// One of the game's own pages (saves, options, a question), over the title or in the pause.
    Page {
        over_title: bool,
    },
    /// A page the game draws as a picture; it stays the game's, and only the keys go through the menu.
    Picture,
    Loading,
    /// A movie or a cutscene.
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

fn key_bind_label(slot: usize, lang: UiLanguage) -> &'static str {
    let (en, pt) = match slot {
        0 => ("A · Act, jump, roll", "A · Agir, pular, rolar"),
        1 => ("B · First spell", "B · Primeiro feitiço"),
        2 => ("X · Second spell", "X · Segundo feitiço"),
        3 => ("Y · Third spell", "Y · Terceiro feitiço"),
        4 => ("Black button", "Botão preto"),
        5 => ("White button", "Botão branco"),
        6 => ("L · Keep looking at a foe", "L · Mirar em um inimigo"),
        7 => ("R · Look through Harry's eyes", "R · Olhar pelos olhos do Harry"),
        8 => ("D-pad up", "Direcional cima"),
        9 => ("D-pad down", "Direcional baixo"),
        10 => ("D-pad left", "Direcional esquerda"),
        11 => ("D-pad right", "Direcional direita"),
        12 => ("Start · Pause", "Start · Pausa"),
        13 => ("Back · Inventory", "Back · Inventário"),
        14 => ("Left stick click", "Clique analógico esq."),
        15 => ("Right stick click", "Clique analógico dir."),
        16 => ("Move forward", "Mover frente"),
        17 => ("Move back", "Mover trás"),
        18 => ("Move left", "Mover esquerda"),
        19 => ("Move right", "Mover direita"),
        20 => ("Camera up", "Câmera cima"),
        21 => ("Camera down", "Câmera baixo"),
        22 => ("Camera left", "Câmera esquerda"),
        23 => ("Camera right", "Câmera direita"),
        KEY_BINDS => ("Walk softly (hold)", "Andar em silêncio (segurar)"),
        CAST_BIND => ("Cast the chosen spell", "Lançar o feitiço escolhido"),
        n => return hud::thing_name(n - CAST_BIND - 1, lang),
    };
    tr(lang, en, pt)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Game(GameCommand),
    Settings,
    /// Leaving for the title or the desktop, which is asked first.
    Leave(Way),
    Yes(Way),
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Title,
    Desktop,
}

fn entry_label(e: Entry, l: UiLanguage) -> &'static str {
    match e {
        Entry::Game(GameCommand::NewGame) => tr(l, "New Game", "Novo jogo"),
        Entry::Game(GameCommand::Continue) => tr(l, "Continue", "Continuar"),
        Entry::Game(GameCommand::GameOptions | GameCommand::PauseOptions) => {
            tr(l, "Game Options", "Opções do jogo")
        }
        Entry::Game(GameCommand::Resume) => tr(l, "Resume", "Voltar ao jogo"),
        Entry::Game(GameCommand::QuitToTitle) | Entry::Leave(Way::Title) => tr(l, "Quit to Title", "Voltar ao título"),
        Entry::Settings => tr(l, "Settings", "Configurações"),
        Entry::Leave(Way::Desktop) => tr(l, "Exit", "Sair do jogo"),
        Entry::Yes(Way::Title) => tr(l, "Quit to Title", "Voltar ao título"),
        Entry::Yes(Way::Desktop) => tr(l, "Exit", "Sair do jogo"),
        Entry::No => tr(l, "Keep Playing", "Continuar jogando"),
    }
}

/// What the menu wants heard. The game sounds its own rows and pages itself; the later ones win over the earlier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cue {
    Move,
    Accept,
    Back,
}

/// Pure UI state & layout builder decoupled from winit so offscreen GPU tests render directly.
#[derive(Default)]
struct MenuState {
    screen: GameScreen,
    /// A command on its way to the game, and when it was sent; the hub waits for the screen to change.
    sent: Option<(GameCommand, f64)>,
    command: Option<GameCommand>,
    settings_open: bool,
    asking: Option<Way>,
    hub_focus: usize,
    page: usize,
    focus: usize,
    scroll_to_focus: bool,
    /// When the menu came up and when the focus last moved, in egui's time.
    opened_at: f64,
    focused_at: f64,
    was_open: bool,
    now: f64,
    fps: f32,
    active_device: PromptDevice,
    listening_bind: Option<usize>,
    resize_request: Option<(u32, u32)>,
    reload_request: bool,
    quit_request: bool,
    pending_nav: VecDeque<MenuNavAction>,
    saved_at: Option<f64>,
    /// The word shown when `saved_at` was.
    said: (&'static str, &'static str),
    /// "Restore everything" was pressed once.
    sure: bool,
    logo: Option<TextureHandle>,
    /// When the logo came; it fades in.
    logo_at: f64,
    /// The last place played and the shape it was seen in; the frame itself is always 4:3.
    scene: Option<(TextureHandle, f32)>,
    /// The title's living picture, drawn by the host at the window's size.
    view: Option<egui::TextureId>,
    /// The game's own page that is up, the entry that led to it, and what goes to it.
    game_page: Option<GamePage>,
    came_from: Option<GameCommand>,
    page_input: Vec<PageInput>,
    /// The row the mouse asked the game for, until the game moves.
    asked_row: Option<usize>,
    flags: flags::Flags,
    snitch: snitch::Snitch,
    /// The flag in front on the page of the languages.
    language: Option<usize>,
    cue: Option<Cue>,
    answer_yes: bool,
    /// How full the game's loading bar is, and how full ours is on its way there.
    loading: f32,
    loading_shown: f32,
    loading_since: f64,
    /// What the game's picture carries, and how the HUD shows it.
    play: Overlay2d,
    hud: HudView,
}

impl MenuState {
    fn hub_open(&self) -> bool {
        !matches!(self.screen, GameScreen::Playing | GameScreen::Loading | GameScreen::Other)
    }

    fn over_title(&self) -> bool {
        matches!(self.screen, GameScreen::Title { .. } | GameScreen::Page { over_title: true } | GameScreen::Loading)
    }

    fn is_open(&self) -> bool {
        self.settings_open || self.hub_open()
    }

    fn set_screen(&mut self, screen: GameScreen) {
        if screen == self.screen {
            return;
        }
        if std::mem::discriminant(&screen) != std::mem::discriminant(&self.screen) {
            self.sent = None;
            self.asking = None;
            self.focused_at = self.now;
        }
        let from_page = matches!(self.screen, GameScreen::Page { .. } | GameScreen::Picture);
        if std::mem::discriminant(&screen) != std::mem::discriminant(&self.screen) {
            self.screen = screen;
            if screen == GameScreen::Loading {
                (self.loading_shown, self.loading_since) = (0.0, self.now);
            }
            // Back from a page to the entry that led there
            let back = self.came_from.filter(|_| from_page);
            self.hub_focus = self.entries().iter().position(|e| back.is_some_and(|c| *e == Entry::Game(c))).unwrap_or(0);
        }
        self.screen = screen;
    }

    fn entries(&self) -> Vec<Entry> {
        if let Some(way) = self.asking {
            return vec![Entry::No, Entry::Yes(way)];
        }
        match self.screen {
            GameScreen::Title { has_save } => {
                let mut e = Vec::new();
                if has_save {
                    e.push(Entry::Game(GameCommand::Continue));
                }
                e.extend([
                    Entry::Game(GameCommand::NewGame),
                    Entry::Game(GameCommand::GameOptions),
                    Entry::Settings,
                    Entry::Leave(Way::Desktop),
                ]);
                e
            }
            GameScreen::Paused => vec![
                Entry::Game(GameCommand::Resume),
                Entry::Game(GameCommand::PauseOptions),
                Entry::Settings,
                Entry::Leave(Way::Title),
                Entry::Leave(Way::Desktop),
            ],
            _ => Vec::new(),
        }
    }

    fn sound(&mut self, cue: Cue) {
        self.cue = self.cue.max(Some(cue));
    }

    fn choose(&mut self, e: Entry) {
        if self.sent.is_some() {
            return;
        }
        match e {
            Entry::Game(_) => {}
            Entry::No => self.sound(Cue::Back),
            _ => self.sound(Cue::Accept),
        }
        match e {
            Entry::Game(c) => {
                self.command = Some(c);
                self.came_from = Some(c);
                self.sent = Some((c, self.now));
            }
            Entry::Settings => self.open_settings(),
            Entry::Leave(way) => {
                self.asking = Some(way);
                self.focus_hub(0);
            }
            Entry::No => {
                let way = self.asking.take();
                let from = self.entries().iter().position(|e| way.is_some_and(|w| *e == Entry::Leave(w)));
                self.focus_hub(from.unwrap_or(0));
            }
            Entry::Yes(Way::Title) => {
                self.asking = None;
                self.choose(Entry::Game(GameCommand::QuitToTitle));
            }
            Entry::Yes(Way::Desktop) => self.quit_request = true,
        }
    }

    fn focus_hub(&mut self, i: usize) {
        if i != self.hub_focus {
            self.sound(Cue::Move);
        }
        self.hub_focus = i;
        self.focused_at = self.now;
    }

    fn focus_row(&mut self, i: usize) {
        if i != self.focus {
            self.sound(Cue::Move);
            self.sure = false;
            self.focused_at = self.now;
        }
        self.focus = i;
    }

    fn open_settings(&mut self) {
        self.settings_open = true;
        self.listening_bind = None;
        self.turn_page(0);
    }

    fn close_settings(&mut self) {
        self.sound(Cue::Back);
        self.settings_open = false;
        self.listening_bind = None;
        self.focused_at = self.now;
    }

    fn turn_page(&mut self, dir: i32) {
        self.sound(Cue::Move);
        self.page = step_index(self.page, Page::ALL.len(), dir);
        self.focus = 0;
        self.sure = false;
        self.focused_at = self.now;
        self.listening_bind = None;
        self.scroll_to_focus = true;
    }

    fn rows(&self, s: &Settings, height: u32, status: &str, config: &Path) -> Vec<Row> {
        rows::build(Page::ALL[self.page], s, height, status, &config.display().to_string())
    }

    /// Change the row's value by `dir` steps; `confirm` also sets off actions and key captures.
    fn change(&mut self, row: &Row, s: &mut Settings, dir: i32, confirm: bool) -> bool {
        let before = s.clone();
        match &row.kind {
            Kind::Choice { options, cur, set } => set(s, step_index(*cur, options.len(), dir) as u32),
            Kind::Slider { val, min, max, step, set, .. } if !confirm => {
                set(s, (*val as i32 + dir * *step as i32).clamp(*min as i32, *max as i32) as u32)
            }
            Kind::Bind { slot, .. } if confirm => self.listening_bind = Some(*slot),
            Kind::Action { act, .. } if confirm => match act {
                Act::ResetVideo => rows::reset_video(s),
                Act::ResetKeys => rows::reset_keys(s),
                Act::ResetAll if self.sure => {
                    *s = Settings { ui_language: s.ui_language, game_text: s.game_text, ..Default::default() };
                    self.sure = false;
                }
                Act::ResetAll => self.sure = true,
                Act::Reload => self.reload_request = true,
            },
            _ => {}
        }
        if (s.width, s.height) != (before.width, before.height) {
            self.resize_request = Some((s.width, s.height));
        }
        let acts = matches!(row.kind, Kind::Bind { .. } | Kind::Action { .. }) && confirm;
        if acts {
            self.sound(Cue::Accept);
        } else if *s != before {
            self.sound(Cue::Move);
        }
        *s != before
    }

    fn process_nav_queue(&mut self, s: &mut Settings, height: u32) -> bool {
        use MenuNavAction::*;
        let mut changed = false;
        let on_languages = self.on_languages(s);
        while let Some(action) = self.pending_nav.pop_front() {
            if self.listening_bind.is_some() {
                if action == Back {
                    self.listening_bind = None;
                }
                continue;
            }
            if self.settings_open {
                let rows = self.rows(s, height, "", Path::new(""));
                let step = |from: usize, dir: i32| {
                    let mut i = step_index(from, rows.len(), dir);
                    while !rows[i].selectable() {
                        i = step_index(i, rows.len(), dir);
                    }
                    i
                };
                self.focus = self.focus.min(rows.len() - 1);
                match action {
                    Back => self.close_settings(),
                    PrevTab => self.turn_page(-1),
                    NextTab => self.turn_page(1),
                    Up | Down => {
                        let to = step(self.focus, if action == Up { -1 } else { 1 });
                        self.focus_row(to);
                        self.scroll_to_focus = true;
                    }
                    Left => changed |= self.change(&rows[self.focus], s, -1, false),
                    Right => changed |= self.change(&rows[self.focus], s, 1, false),
                    Confirm => changed |= self.change(&rows[self.focus], s, 1, true),
                }
                continue;
            }
            if on_languages {
                changed |= self.language_nav(action, s);
                continue;
            }
            if matches!(self.screen, GameScreen::Page { .. } | GameScreen::Picture) {
                self.page_nav(action);
                continue;
            }
            let entries = self.entries();
            if entries.is_empty() || self.sent.is_some() {
                continue;
            }
            let at = self.hub_focus.min(entries.len() - 1);
            match action {
                Up => self.focus_hub(step_index(at, entries.len(), -1)),
                Down => self.focus_hub(step_index(at, entries.len(), 1)),
                Confirm => self.choose(entries[at]),
                Back if self.asking.is_some() => self.choose(Entry::No),
                Back if self.screen == GameScreen::Paused => self.choose(Entry::Game(GameCommand::Resume)),
                _ => {}
            }
        }
        changed
    }

    fn build_ui(&mut self, ctx: &Context, height: u32, s: &mut Settings, config: &Path, status: &str) -> bool {
        self.now = ctx.input(|i| i.time);
        if self.sent.is_some_and(|(_, at)| self.now - at > ANSWER_SECS) {
            self.sent = None;
        }
        let loading = self.screen == GameScreen::Loading && !self.settings_open;
        if loading {
            self.was_open = false;
            self.loading_view(ctx, s.ui_language);
            return false;
        }
        let open = self.is_open();
        if open && !self.was_open {
            self.opened_at = self.now;
            self.focused_at = self.now;
        }
        self.was_open = open;

        if !open {
            self.play_overlay(ctx, s);
            return false;
        }
        if self.screen == GameScreen::Picture && !self.settings_open {
            self.play_overlay(ctx, s);
            return false;
        }
        let mut changed = false;
        egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let screen = ui.max_rect();
            self.backdrop(ui.painter(), screen);
            // The column rises out of the dark; the scene behind it is there from the first frame.
            let shown = (((self.now - self.opened_at) / 0.4) as f32).clamp(0.0, 1.0);
            ui.set_opacity(1.0 - (1.0 - shown).powi(3));
            // A message about saving stands alone in the middle
            let alone = !self.settings_open && self.game_page.as_ref().is_some_and(|p| p.notice) && matches!(self.screen, GameScreen::Page { .. });
            let column = if alone { screen } else { self.column(ui.painter(), screen) };
            if self.settings_open {
                changed = self.settings_view(ui, screen, column, height, s, config, status);
            } else {
                match self.screen {
                    GameScreen::Page { .. } => self.page_view(ui, screen, column, s.ui_language),
                    _ => self.hub_view(ui, screen, column, s.ui_language),
                }
            }
        });
        changed
    }

    /// The night over Hogwarts again, and the game's own progress as a gilt line with the Snitch flying over its end.
    fn loading_view(&mut self, ctx: &Context, l: UiLanguage) {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "hp2-loading".into()));
        let r = ctx.screen_rect();
        self.backdrop(&p, r);
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        self.loading_shown += (self.loading - self.loading_shown).max(0.0) * (1.0 - (-dt * 7.0).exp());
        let (left, right, y) = (r.left() + 96.0, r.right() - 96.0, r.bottom() - 92.0);
        let shown = (((self.now - self.loading_since) / 0.35) as f32).clamp(0.0, 1.0);
        let word = tr(l, "Loading", "Carregando");
        text(&p, pos2(left, y + 16.0), Align2::LEFT_TOP, word, 34.0, display(), fade(GOLD, shown));
        let track = Rect::from_min_max(pos2(left, y - 1.5), pos2(right, y + 1.5));
        p.rect_filled(track, 1.5, fade(GOLD_DEEP, 0.55 * shown));
        let tip = left + (right - left) * self.loading_shown;
        shade_across(&p, track.with_max_x(tip), fade(GOLD, shown), fade(GOLD_LIGHT, shown));
        self.snitch.fly(&p, pos2(tip, y), self.now, shown);
        // A cover of the night, lifting
        p.rect_filled(r, 0.0, fade(INK, 1.0 - shown));
    }

    /// The frame counter and the button hints over the running game.
    fn play_overlay(&mut self, ctx: &Context, s: &Settings) {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "hp2-play".into()));
        let screen = ctx.screen_rect();
        self.hud.draw(&p, screen, &self.play, s, self.active_device, self.now);
        if s.fps_counter {
            let at = screen.left_bottom() + vec2(16.0, -12.0);
            for (d, c) in [(1.5, alpha(INK, 220)), (0.0, GOLD)] {
                text(&p, at + vec2(d, d), Align2::LEFT_BOTTOM, format!("{:.0} FPS", self.fps), 18.0, strong(), c);
            }
        }
    }

    fn backdrop(&self, p: &Painter, r: Rect) {
        let t = self.now as f32;
        let title = self.over_title();
        if title {
            if let Some(view) = self.view {
                p.image(view, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            } else if let Some((scene, aspect)) = &self.scene {
                // The last place played, filling the screen, with a slow breath of movement.
                let size = vec2(*aspect, 1.0);
                let zoom = 1.05 + 0.02 * (t * 0.05).sin();
                let cover = (r.width() / size.x).max(r.height() / size.y) * zoom;
                let uv = vec2(r.width(), r.height()) / (size * cover);
                let mid = pos2(0.5 + (1.0 - uv.x) * 0.45 * (t * 0.031).sin(), 0.5);
                p.image(scene.id(), r, Rect::from_center_size(mid, uv), Color32::WHITE);
                p.rect_filled(r, 0.0, alpha(INK, 70));
                shade_down(p, r.with_max_y(r.center().y), alpha(INK, 150), Color32::TRANSPARENT);
                mist(p, r, t, 0.1);
            } else {
                shade_down(p, r, INK, MIDNIGHT);
                mist(p, r, t, 1.0);
            }
        } else {
            p.rect_filled(r, 0.0, alpha(INK, 60));
        }
        shade_down(p, r.with_min_y(r.bottom() - r.height() * 0.45), Color32::TRANSPARENT, alpha(INK, 215));
        if self.settings_open {
            // The night behind the title is dark already; the running game may be anything
            p.rect_filled(r, 0.0, alpha(INK, if title { 135 } else { 190 }));
        }
    }

    /// The dark column with the logo at its head; returns its rect.
    fn column(&mut self, p: &Painter, screen: Rect) -> Rect {
        let x = screen.left() + (screen.width() * 0.075).clamp(48.0, 150.0);
        let c = Rect::from_min_max(pos2(x, screen.top()), pos2(x + 320.0, screen.bottom()));
        p.rect_filled(c, 0.0, alpha(INK, 225));
        let soft = 34.0;
        shade_across(p, Rect::from_min_max(c.min - vec2(soft, 0.0), c.left_bottom()), Color32::TRANSPARENT, alpha(INK, 225));
        shade_across(p, Rect::from_min_max(c.right_top(), c.max + vec2(soft, 0.0)), alpha(INK, 225), Color32::TRANSPARENT);
        for x in [c.left(), c.right() - 1.0] {
            let line = Rect::from_min_max(pos2(x, c.top()), pos2(x + 1.0, c.bottom()));
            shade_down(p, line.with_max_y(c.center().y), Color32::TRANSPARENT, GOLD_DEEP);
            shade_down(p, line.with_min_y(c.center().y), GOLD_DEEP, Color32::TRANSPARENT);
        }
        let mid = pos2(c.center().x, c.top() + 150.0);
        if let Some(logo) = &self.logo {
            glow(p, mid, vec2(260.0, 130.0), fade(MIST, 0.32));
            let w = 340.0; // one size on every page: wider, it would run into the settings page in 4:3
            let r = Rect::from_center_size(mid, vec2(w, w / LOGO_ASPECT));
            let shown = ((self.now - self.logo_at) / 0.7) as f32;
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            // The dark rim the letters have on the game's own title
            for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.5, 1.5)] {
                p.image(logo.id(), r.translate(d), whole, fade(Color32::BLACK, 0.55 * shown));
            }
            p.image(logo.id(), r, whole, fade(Color32::WHITE, shown));
        }
        self.snitch.hover(p, pos2(c.center().x, c.bottom() - 58.0), self.now);
        c
    }

    fn sparkle(&self) -> (f32, f32) {
        let t = (self.now - self.focused_at) as f32;
        let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        (0.35 + 0.65 * ease(t / 0.22), ease(t / 0.8))
    }

    fn hub_view(&mut self, ui: &mut Ui, screen: Rect, column: Rect, l: UiLanguage) {
        let p = ui.painter().clone();
        let entries = self.entries();
        self.hub_focus = self.hub_focus.min(entries.len().saturating_sub(1));
        let mut y = column.top() + 318.0;
        if let Some(way) = self.asking {
            let ask = match way {
                Way::Title => tr(l, "Quit to the title?", "Voltar ao título?"),
                Way::Desktop => tr(l, "Exit the game?", "Sair do jogo?"),
            };
            text(&p, pos2(column.center().x, y - 14.0), Align2::CENTER_CENTER, ask, 23.0, display(), GOLD);
            if self.screen == GameScreen::Paused {
                let line = tr(l, "Anything since your last save is lost.", "O que não foi salvo será perdido.");
                text(&p, pos2(column.center().x, y + 18.0), Align2::CENTER_CENTER, line, 18.0, FontFamily::Proportional, PARCHMENT_DIM);
            }
            y += 48.0;
        }
        let mut chosen = None;
        for (i, e) in entries.iter().enumerate() {
            let r = Rect::from_min_size(pos2(column.left() + 22.0, y), vec2(column.width() - 44.0, 52.0));
            let hit = ui.interact(r, ui.id().with(("entry", self.asking.is_some(), i)), Sense::CLICK);
            if hit.hovered() && ui.input(|i| i.pointer.is_moving()) && self.hub_focus != i {
                self.focus_hub(i);
            }
            if hit.clicked() {
                self.focus_hub(i);
                chosen = Some(*e);
            }
            let on = self.hub_focus == i;
            if on {
                let (strength, spark) = self.sparkle();
                gilt_frame(&p, r, strength, spark);
            }
            let c = if on { GOLD_LIGHT } else { PARCHMENT };
            text(&p, r.center(), Align2::CENTER_CENTER, entry_label(*e, l), 22.0, display(), c);
            y += 64.0;
        }
        if let Some(e) = chosen {
            self.choose(e);
        }

        let foot = screen.bottom() - 40.0;
        if matches!(self.screen, GameScreen::Title { .. }) {
            // The line the game prints on this screen.
            let line = "© 2002 Electronic Arts Inc. All rights reserved.";
            text(&p, pos2(column.right() + 48.0, foot), Align2::LEFT_CENTER, line, 16.0, FontFamily::Proportional, PARCHMENT_DIM);
        }
        let back = match self.screen {
            _ if self.asking.is_some() => Some(tr(l, "Back", "Voltar")),
            GameScreen::Paused => Some(tr(l, "Resume", "Voltar ao jogo")),
            _ => None,
        };
        self.prompts(&p, pos2(screen.right() - 40.0, foot), &[
            ("Esc", &[1], back),
            ("Enter", &[0], Some(tr(l, "Select", "Selecionar"))),
        ]);
    }

    /// Key hints from right to left: (key, the pad's inputs, what it does).
    fn prompts(&self, p: &Painter, mut right: egui::Pos2, hints: &[(&str, &[usize], Option<&str>)]) {
        let pad = self.active_device == PromptDevice::Gamepad;
        for (key, buttons, label) in hints {
            if let Some(label) = label {
                right.x -= prompt(p, right, key, pad.then_some(buttons), label) + 28.0;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn settings_view(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        column: Rect,
        height: u32,
        s: &mut Settings,
        config: &Path,
        status: &str,
    ) -> bool {
        let l = s.ui_language;
        let p = ui.painter().clone();

        // Chapters
        let mut turn_to = None;
        for (i, page) in Page::ALL.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(column.left() + 22.0, column.top() + 318.0 + 58.0 * i as f32),
                vec2(column.width() - 44.0, 48.0),
            );
            let hit = ui.interact(r, ui.id().with(("chapter", i)), Sense::CLICK);
            if hit.clicked() {
                turn_to = Some(i);
            }
            let on = self.page == i;
            if on {
                for y in [r.top(), r.bottom() - 4.0] {
                    rail(&p, pos2(r.left(), y), r.right(), true);
                }
            }
            let c = if on || hit.hovered() { GOLD_LIGHT } else { PARCHMENT_DIM };
            text(&p, r.center(), Align2::CENTER_CENTER, page_title(*page, l), 20.0, display(), c);
        }
        if let Some(i) = turn_to {
            self.page = i;
            self.turn_page(0);
        }

        // The page, between the game's gold rails
        let left = column.right() + 64.0;
        let right = (screen.right() - 48.0).min(left + 980.0);
        let (top, bottom) = (screen.top() + 116.0, screen.bottom() - 158.0);
        let title = page_title(Page::ALL[self.page], l);
        let plate = Rect::from_min_max(pos2(left - 22.0, top), pos2(right + 22.0, bottom));
        p.rect_filled(plate, 0.0, alpha(INK, 170));
        text(&p, pos2(left, top - 22.0), Align2::LEFT_BOTTOM, title, 38.0, display(), GOLD);
        rail(&p, pos2(left - 22.0, top), right + 22.0, false);
        rail(&p, pos2(left - 22.0, bottom), right + 22.0, false);
        for y in [top, bottom] {
            for x in [left - 22.0, right + 22.0] {
                star(&p, pos2(x, y + 2.0), 11.0, GOLD_LIGHT);
            }
        }

        let rows = self.rows(s, height, status, config);
        self.focus = self.focus.min(rows.len() - 1);
        let mut changed = false;
        let body = Rect::from_min_max(pos2(left - 22.0, top + 10.0), pos2(right + 22.0, bottom - 6.0));
        let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt(("page", self.page)));
        ScrollArea::vertical().auto_shrink([false, false]).show(&mut body_ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, row) in rows.iter().enumerate() {
                if let Some(section) = row.section {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if i == 0 { 48.0 } else { 68.0 }), Sense::hover());
                    let at = r.left_bottom() + vec2(22.0, -10.0);
                    text(ui.painter(), at, Align2::LEFT_BOTTOM, section, 18.0, display(), GOLD);
                }
                changed |= self.row(ui, i, row, s, l);
            }
            ui.add_space(12.0);
        });
        let last = Rect::from_min_max(pos2(left - 22.0, bottom - 36.0), pos2(right + 6.0, bottom));
        shade_down(&p, last, Color32::TRANSPARENT, INK);

        // What the chosen row does
        let row = &rows[self.focus];
        let help = if self.listening_bind.is_some() {
            tr(l, "Press the new key or mouse button. Esc keeps the old one.", "Pressione a nova tecla ou botão do mouse. Esc mantém a atual.")
        } else if self.sure && matches!(row.kind, Kind::Action { act: Act::ResetAll, .. }) {
            tr(l, "Press again to put every page back to its defaults, keys included.", "Pressione de novo para devolver todas as páginas ao padrão, inclusive as teclas.")
        } else {
            row.help
        };
        let galley = p.layout(help.to_owned(), egui::FontId::proportional(21.0), PARCHMENT, right - left);
        p.galley(pos2(left, bottom + 20.0), galley, PARCHMENT);

        let foot = screen.bottom() - 40.0;
        if self.saved_at.is_some_and(|at| self.now - at < 2.5) {
            text(&p, pos2(left, foot), Align2::LEFT_CENTER, tr(l, self.said.0, self.said.1), 18.0, FontFamily::Proportional, GOLD);
        }
        let act = match row.kind {
            Kind::Action { verb, .. } => Some(verb),
            Kind::Bind { .. } => Some(tr(l, "New key", "Nova tecla")),
            _ => None,
        };
        self.prompts(&p, pos2(screen.right() - 40.0, foot), &[
            ("Esc", &[1], Some(tr(l, "Back", "Voltar"))),
            ("Q  E", &[16, 17], Some(tr(l, "Section", "Seção"))),
            ("Enter", &[0], act),
        ]);
        changed
    }

    fn row(&mut self, ui: &mut Ui, i: usize, row: &Row, s: &mut Settings, l: UiLanguage) -> bool {
        let (full, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        let r = full.shrink2(vec2(8.0, 2.0));
        let hit = ui.interact(r, ui.id().with(("row", i)), Sense::CLICK | Sense::DRAG);
        let p = ui.painter().clone();
        let on = self.focus == i;
        if row.selectable() && !on && (hit.clicked() || hit.dragged() || (hit.hovered() && ui.input(|i| i.pointer.is_moving()))) {
            self.focus_row(i);
        }
        if on {
            if std::mem::take(&mut self.scroll_to_focus) {
                // Room for the heading above and the next row below.
                ui.scroll_to_rect(full.expand2(vec2(0.0, 70.0)), None);
            }
            let (strength, spark) = self.sparkle();
            gilt_frame(&p, r, strength, spark);
        } else {
            p.hline((r.left() + 14.0)..=(r.right() - 14.0), full.bottom(), (1.0, alpha(GOLD_DEEP, 70)));
        }
        let (name, value) = if on { (GOLD_LIGHT, PARCHMENT) } else { (PARCHMENT, PARCHMENT_DIM) };
        let mid = r.center().y;
        text(&p, pos2(r.left() + 14.0, mid), Align2::LEFT_CENTER, &row.name, 21.0, FontFamily::Proportional, name);
        let right = r.right() - 40.0;
        let chevron = |x: f32, dir: f32| {
            let pts = [pos2(x - 3.0 * dir, mid - 6.0), pos2(x + 3.0 * dir, mid), pos2(x - 3.0 * dir, mid + 6.0)];
            p.add(egui::Shape::line(pts.to_vec(), egui::Stroke::new(2.0_f32, GOLD)));
        };
        let pointer = hit.interact_pointer_pos();
        match &row.kind {
            Kind::Choice { options, cur, .. } => {
                let shown = text(&p, pos2(right, mid), Align2::RIGHT_CENTER, &options[*cur], 21.0, FontFamily::Proportional, value);
                if on {
                    chevron(right + 18.0, 1.0);
                    chevron(shown.left() - 18.0, -1.0);
                }
                if hit.clicked() {
                    let back = pointer.is_some_and(|at| at.x > shown.left() - 36.0 && at.x < shown.left());
                    return self.change(row, s, if back { -1 } else { 1 }, true);
                }
            }
            Kind::Slider { val, min, max, unit, set, .. } => {
                text(&p, pos2(right, mid), Align2::RIGHT_CENTER, format!("{val}{unit}"), 21.0, FontFamily::Proportional, value);
                let track = Rect::from_min_max(pos2(right - 292.0, mid - 1.5), pos2(right - 72.0, mid + 1.5));
                let part = (*val - *min) as f32 / (*max - *min) as f32;
                let x = track.left() + track.width() * part;
                p.rect_filled(track, 1.5, alpha(GOLD_DEEP, 130));
                p.rect_filled(track.with_max_x(x), 1.5, GOLD);
                star(&p, pos2(x, mid), if on { 12.0 } else { 9.0 }, if on { GOLD_LIGHT } else { GOLD });
                if let Some(at) = pointer.filter(|at| at.x > track.left() - 14.0 && at.x < track.right() + 14.0) {
                    let part = ((at.x - track.left()) / track.width()).clamp(0.0, 1.0);
                    let new = *min + (part * (*max - *min) as f32).round() as u32;
                    if new != *val {
                        set(s, new);
                        return true;
                    }
                }
            }
            Kind::Action { verb, .. } => {
                text(&p, pos2(right, mid), Align2::RIGHT_CENTER, verb, 21.0, strong(), GOLD);
                if hit.clicked() {
                    return self.change(row, s, 1, true);
                }
            }
            Kind::Bind { slot, key } => {
                let waiting = self.listening_bind == Some(*slot);
                let shown = if waiting { tr(l, "Press a key", "Pressione") } else { key.as_str() };
                text(&p, pos2(right, mid), Align2::RIGHT_CENTER, shown, 20.0, strong(), if waiting { GOLD_LIGHT } else { value });
                if hit.clicked() {
                    self.listening_bind = Some(*slot);
                    self.sound(Cue::Accept);
                }
            }
            Kind::Info(shown) => {
                text(&p, pos2(right, mid), Align2::RIGHT_CENTER, shown, 19.0, FontFamily::Proportional, PARCHMENT_FAINT);
            }
        }
        false
    }
}

/// The menus on the window: egui's state, its renderer, and what the host asks and is asked.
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
        Self { ctx, winit_state, renderer, menu: MenuState::default(), settings_dirty: false }
    }

    pub fn is_open(&self) -> bool {
        self.menu.is_open()
    }

    /// The settings are over a running game, which has no pause of its own up.
    pub fn stops_the_game(&self) -> bool {
        self.menu.settings_open && !self.menu.hub_open()
    }

    /// The title's own entries are up, with nothing over them.
    pub fn on_title(&self) -> bool {
        matches!(self.menu.screen, GameScreen::Title { .. }) && !self.menu.settings_open && self.menu.asking.is_none()
    }

    /// The title's living picture is behind what the menu shows.
    pub fn over_title(&self) -> bool {
        self.menu.over_title()
    }

    /// One of the game's own pages has the keys.
    pub fn on_game_page(&self) -> bool {
        matches!(self.menu.screen, GameScreen::Page { .. } | GameScreen::Picture) && !self.menu.settings_open
    }

    pub fn set_page(&mut self, page: Option<GamePage>) {
        self.menu.set_page(page);
    }

    /// What the game's picture carries: its words, its buttons, the spells at hand.
    pub fn set_play(&mut self, play: Overlay2d) {
        self.menu.play = play;
    }

    pub fn set_loading(&mut self, part: f32) {
        self.menu.loading = part;
    }

    pub fn take_page_input(&mut self) -> Vec<PageInput> {
        std::mem::take(&mut self.menu.page_input)
    }

    pub fn is_listening(&self) -> bool {
        self.menu.listening_bind.is_some()
    }

    pub fn set_screen(&mut self, screen: GameScreen) {
        self.menu.set_screen(screen);
    }

    /// The game's title lettering, cut out of its own screen.
    pub fn set_logo(&mut self, image: ColorImage) {
        self.menu.logo = Some(self.ctx.load_texture("logo", image, egui::TextureOptions::LINEAR));
        self.menu.logo_at = self.menu.now;
    }

    pub fn has_logo(&self) -> bool {
        self.menu.logo.is_some()
    }

    /// The last place played, shown behind the title: a 4:3 frame of what was seen at `aspect`.
    pub fn set_scene(&mut self, image: ColorImage, aspect: f32) {
        self.menu.scene = Some((self.ctx.load_texture("scene", image, egui::TextureOptions::LINEAR), aspect));
    }

    /// The title's background: a picture the host keeps drawing into. Call it again when that picture is a new one.
    pub fn set_title_view(&mut self, device: &Device, view: &TextureView) {
        let linear = egui_wgpu::wgpu::FilterMode::Linear;
        match self.menu.view {
            Some(id) => self.renderer.update_egui_texture_from_wgpu_texture(device, view, linear, id),
            None => self.menu.view = Some(self.renderer.register_native_texture(device, view, linear)),
        }
    }

    pub fn take_command(&mut self) -> Option<GameCommand> {
        self.menu.command.take()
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

    pub fn say_reloaded(&mut self, ok: bool) {
        self.menu.said = match ok {
            true => ("Reloaded", "Recarregado"),
            false => ("The file has an error; nothing changed", "O arquivo tem um erro; nada mudou"),
        };
        self.menu.saved_at = Some(self.menu.now);
    }

    pub fn take_quit_request(&mut self) -> bool {
        std::mem::take(&mut self.menu.quit_request)
    }

    pub fn handle_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        let release = matches!(event, WindowEvent::MouseInput { state: winit::event::ElementState::Released, .. });
        if !self.menu.is_open() || self.menu.listening_bind.is_some() {
            if release {
                let _ = self.winit_state.on_window_event(window, event); // or a drag cut short would go on at the next menu
            }
            return false;
        }
        self.winit_state.on_window_event(window, event).consumed
    }

    pub fn push_nav(&mut self, action: MenuNavAction) {
        if self.menu.is_open() {
            self.menu.pending_nav.push_back(action);
        }
    }

    pub fn finish_rebind(&mut self, settings: &mut Settings, vk: u32, config_path: &Path) -> bool {
        let Some(slot) = self.menu.listening_bind.take() else { return false };
        if let Some(key) = settings.bind_mut(slot) {
            *key = vk;
            self.save(settings, config_path);
        }
        true
    }

    fn save(&mut self, settings: &Settings, path: &Path) {
        self.settings_dirty = true;
        match settings.save_to(path) {
            Ok(()) => (self.menu.saved_at, self.menu.said) = (Some(self.menu.now), ("Saved", "Salvo")),
            Err(e) => eprintln!("[MENU] settings not saved to {}: {e}", path.display()),
        }
    }

    pub fn take_cue(&mut self) -> Option<Cue> {
        self.menu.cue.take()
    }

    pub fn toggle_settings(&mut self) {
        if self.menu.settings_open {
            self.menu.close_settings();
        } else {
            self.menu.sound(Cue::Accept);
            self.menu.open_settings();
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
        if !self.menu.is_open() && self.menu.screen != GameScreen::Loading && !settings.fps_counter && self.menu.play.is_empty() {
            self.menu.was_open = false;
            return;
        }
        self.ctx.set_zoom_factor(zoom(settings, (width, height), window.scale_factor() as f32));

        let mut changed = self.menu.process_nav_queue(settings, height);
        let raw_input = self.winit_state.take_egui_input(window);
        let full_output = self.ctx.run(raw_input, |ctx| {
            changed |= self.menu.build_ui(ctx, height, settings, config_path, boot_status);
        });
        if changed {
            settings.smaa = settings.aa_mode == AaMode::Smaa;
            self.save(settings, config_path);
        }

        self.winit_state.handle_platform_output(window, full_output.platform_output);
        let primitives = self.ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        for (id, delta) in &full_output.textures_delta.set {
            self.renderer.update_texture(device, queue, *id, delta);
        }
        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: full_output.pixels_per_point,
        };
        self.renderer.update_buffers(device, queue, encoder, &primitives, &screen);
        paint(&mut self.renderer, encoder, view, &primitives, &screen);
        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
    }
}

/// The gold lettering of the game's title screen, cut free of the blue mist and black behind it. `squeeze` is how much
/// narrower than 4:3 the frame holds its 2D. None when there is no lettering in the frame (still fading in).
pub fn cut_logo(rgba: &[u8], w: usize, h: usize, squeeze: f32) -> Option<ColorImage> {
    let across = |x: f32| ((0.5 + (x - 0.5) * squeeze) * w as f32) as usize;
    let (x0, x1, y0, y1) = (across(0.07), across(0.925), h * 9 / 100, h * 505 / 1000);
    let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
    let mut gold = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * w + x) * 4;
            let (r, b) = (rgba[i] as i32, rgba[i + 2] as i32);
            // Gold is redder than it is blue; its white glints are not, but no mist is that bright.
            let a = ((r - b - 4) * 5).max((r - 130) * 5).clamp(0, 255) as u8;
            gold += usize::from(r > 170 && a == 255);
            pixels.push(Color32::from_rgba_unmultiplied(rgba[i], rgba[i + 1], rgba[i + 2], a));
        }
    }
    (gold * 20 > pixels.len()).then_some(ColorImage { size: [x1 - x0, y1 - y0], pixels })
}

/// egui's zoom that gives the layout its height, times the menu size setting.
fn zoom(s: &Settings, (width, height): (u32, u32), native: f32) -> f32 {
    let by_height = height.max(1) as f32 / LAYOUT_HEIGHT * s.ui_scale.factor(height);
    (by_height.min(width as f32 / LAYOUT_WIDTH) / native).max(0.2)
}

fn paint(
    renderer: &mut Renderer,
    encoder: &mut CommandEncoder,
    view: &TextureView,
    primitives: &[egui::ClippedPrimitive],
    screen: &ScreenDescriptor,
) {
    let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("hp2-egui-pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        occlusion_query_set: None,
        timestamp_writes: None,
    });
    renderer.render(&mut pass.forget_lifetime(), primitives, screen);
}

#[cfg(test)]
mod tests;
