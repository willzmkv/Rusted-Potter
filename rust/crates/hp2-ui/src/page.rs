//! The game's own menu pages (saves, options, questions), read from the text the game draws and shown in the menus' look.
//!
//! The game still runs each page: the keys go to it as presses of the pad, and the next frame it draws tells what came
//! of them. See port/linux/frontend.c.

use super::*;
use hp2_config::GameText;

/// A line of text as the game draws it, on its 640 by 480 screen.
#[derive(Debug, Clone, Default)]
pub struct PageLine {
    pub text: String,
    pub y: i32,
    /// In the title's lettering, not the rows' font.
    pub lettering: bool,
    pub small: bool,
    pub centred: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GamePage {
    title: String,
    rows: Vec<(String, String)>,
    /// The row the game's cursor is on.
    at: usize,
    message: String,
    /// What A and B do.
    accept: String,
    back: String,
    /// The languages to choose from, by the game's numbers: the page is their flags, and `at` one of these.
    languages: Vec<usize>,
    /// One of the game's messages about saving, between the levels: its answers are part of its text.
    pub(super) notice: bool,
}

/// What the menu sends to the page the game has up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageInput {
    Press(MenuNavAction),
    Row(usize),
}

/// The game's text as ours; its font's 0x1701 to 0x1708 are pictures of the pad's buttons.
pub fn guest_string(chars: impl Iterator<Item = u16>) -> String {
    let mut out = String::new();
    for c in chars {
        match c {
            0x1701..=0x1708 => out.push(BUTTONS[c as usize - 0x1701]),
            c => out.push(char::from_u32(c as u32).unwrap_or(' ')),
        }
    }
    out
}

/// Stand-ins for the button pictures the pages use; the others are left out.
const BUTTONS: [char; 8] = ['Ⓐ', ' ', 'Ⓑ', ' ', ' ', ' ', ' ', ' '];

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text the game has in capitals, as a sentence.
fn sentence(s: &str) -> String {
    if s.chars().any(char::is_lowercase) {
        return s.to_owned();
    }
    let mut start = true;
    let mut out = String::new();
    for c in s.chars() {
        if start { out.extend(c.to_uppercase()) } else { out.extend(c.to_lowercase()) }
        start = if c.is_alphanumeric() { false } else { start || ".?!".contains(c) };
    }
    out.replace("xbox", "Xbox").replace("potter", "Potter")
}

impl GamePage {
    /// None for a page that is not made of text, or is not drawn yet.
    pub fn read(lines: &[PageLine], row: usize, in_pause: bool) -> Option<Self> {
        let mut page = Self::default();
        let mut row_y = None;
        let top = lines.iter().filter(|l| l.centred).map(|l| l.y).min();
        for line in lines {
            let s = tidy(&line.text);
            if s.is_empty() {
                continue;
            }
            match line {
                // The pause's page has its title and its last line, on Start, in the rows' font.
                _ if in_pause && line.centred => {
                    if Some(line.y) == top {
                        page.title = s;
                    }
                }
                l if l.lettering && !l.small => page.title = s,
                l if l.lettering && page.accept.is_empty() => page.accept = s,
                l if l.lettering => page.back = s,
                l if l.centred => page.message = tidy(&format!("{} {s}", page.message)),
                // The volumes' own arrows; ours are drawn
                l if row_y == Some(l.y) && s.chars().all(|c| "<> ".contains(c)) => {}
                l if row_y == Some(l.y) => {
                    let value = &mut page.rows.last_mut().unwrap().1;
                    *value = tidy(&format!("{value} {s}"));
                }
                l => {
                    row_y = Some(l.y);
                    page.rows.push((s.trim_end_matches(':').trim_end().to_owned(), String::new()));
                }
            }
        }
        for (_, value) in &mut page.rows {
            *value = value.trim_matches(['(', ')', ' ']).to_owned();
        }
        page.at = row.min(page.rows.len().saturating_sub(1));
        let whole = !page.title.is_empty() && (!page.rows.is_empty() || !page.message.is_empty());
        whole.then_some(page)
    }

    /// One of the messages about saving: lines in the middle of the screen, the answers behind their buttons' pictures.
    pub fn notice(lines: &[PageLine]) -> Option<Self> {
        let mut page = Self { title: "Save Game".into(), notice: true, ..Default::default() };
        for line in lines.iter().flat_map(|l| l.text.split('\n')) {
            let after = |button| line.split_once(button).map(|(_, does)| {
                let does = tidy(does);
                let verb = ["TO ", "PARA "].iter().find_map(|to| does.get(..to.len()).filter(|d| d.eq_ignore_ascii_case(to)).map(|_| &does[to.len()..]));
                sentence(&verb.unwrap_or(&does).to_uppercase())
            });
            match (after('Ⓐ'), after('Ⓑ')) {
                (Some(does), _) => page.accept = does,
                (_, Some(does)) => page.back = does,
                _ => page.message = tidy(&format!("{} {line}", page.message)),
            }
        }
        page.message = sentence(&page.message);
        page.asks().then_some(page)
    }

    /// The page of the languages, which the game draws as a picture.
    pub fn flags(languages: Vec<usize>, at: usize) -> Self {
        Self { title: "Language Selection".into(), at: at.min(languages.len().saturating_sub(1)), languages, ..Default::default() }
    }

    /// Its rows are saved games: "Potter A" and "Potter B", whatever the language calls them.
    pub(crate) fn has_saves(&self) -> bool {
        let but_last = |i: usize| self.rows.get(i).and_then(|(name, value)| (!value.is_empty()).then(|| name.char_indices().last().map(|(at, _)| &name[..at]))?);
        but_last(0).is_some_and(|name| !name.is_empty() && but_last(1) == Some(name))
    }

    /// A question or a notice: no rows to go through.
    pub(super) fn asks(&self) -> bool {
        !self.message.is_empty()
    }
}

/// The game's English in sentence case, and in Portuguese; what is not here is shown as the game has it.
const WORDS: &[(&str, &str, &str)] = &[
    ("New Game", "New Game", "Novo jogo"),
    ("Continue", "Continue", "Continuar"),
    ("Save Game", "Save game", "Salvar jogo"),
    ("Options", "Game Options", "Opções do jogo"),
    ("Select", "Select", "Selecionar"),
    ("Exit", "Back", "Voltar"),
    ("Yes", "Yes", "Sim"),
    ("No", "No", "Não"),
    ("On", "On", "Ligado"),
    ("Off", "Off", "Desligado"),
    ("Empty", "Empty", "Vazio"),
    ("Damaged", "Damaged", "Danificado"),
    ("Save game damaged!", "Damaged save", "Jogo salvo danificado"),
    ("Continue Without Saving", "Continue without saving", "Jogar sem salvar"),
    ("Language Selection", "Language", "Idioma"),
    ("Flying Control", "Flying control", "Controle de voo"),
    ("Camera Control", "Camera control", "Controle da câmera"),
    ("Vibration", "Vibration", "Vibração"),
    ("Subtitles", "Subtitles", "Legendas"),
    ("Music Volume", "Music volume", "Volume da música"),
    ("Sound Effects Volume", "Sound effects volume", "Volume dos efeitos"),
    ("Normal", "Normal", "Normal"),
    ("Reverse", "Inverted", "Invertido"),
    (
        "YOU WILL BE UNABLE TO SAVE YOUR PROGRESS OR OPTIONS AT ANY POINT IN THE GAME ARE YOU SURE YOU WANT TO CONTINUE ?",
        "You will not be able to save your progress or options at any point in the game. Continue anyway?",
        "Você não poderá salvar seu progresso nem suas opções em nenhum momento do jogo. Continuar mesmo assim?",
    ),
    (
        "Previous save data will be lost. Do You wish to continue with Overwrite?",
        "The game saved here will be lost. Write over it?",
        "O jogo salvo aqui será perdido. Salvar por cima?",
    ),
    (
        "Overwrite when saving? Warning, previous save data will be lost!",
        "The game saved here will be lost the first time you save. Use this slot?",
        "O jogo salvo aqui será perdido na primeira vez que você salvar. Usar este espaço?",
    ),
    (
        "UNABLE TO LOAD SAVEGAME THE SAVEGAME IS DAMAGED PRESS Ⓐ TO CONTINUE",
        "This save is damaged and cannot be loaded.",
        "Este jogo salvo está danificado e não pode ser carregado.",
    ),
];

fn word(s: &str, l: UiLanguage) -> String {
    match WORDS.iter().find(|(game, ..)| game.eq_ignore_ascii_case(s)) {
        Some((_, en, pt)) => tr(l, en, pt).to_owned(),
        None => s.to_owned(),
    }
}

/// "Day 3 Night 12 Nov 2002" and the like: only the words for the time of day are the game's.
fn details(s: &str, l: UiLanguage) -> String {
    let one = |w: &str| match w {
        "Day" => tr(l, "Day", "Dia").to_owned(),
        "Night" => tr(l, "Night", "Noite").to_owned(),
        w => w.to_owned(),
    };
    let whole = word(s, l);
    if whole != s { whole } else { s.split(' ').map(one).collect::<Vec<_>>().join(" ") }
}

impl MenuState {
    pub(super) fn page_nav(&mut self, action: MenuNavAction) {
        use MenuNavAction::*;
        if let (GameScreen::Page { .. }, true) = (self.screen, self.page_asks()) {
            // The game answers a question by its two buttons; here the answers are rows as well.
            let one_answer = self.game_page.as_ref().is_some_and(|p| p.back.is_empty());
            match action {
                Up | Down | Left | Right if !one_answer => {
                    self.sound(Cue::Move);
                    self.answer_yes = !self.answer_yes;
                    self.focused_at = self.now;
                }
                Confirm => self.page_input.push(PageInput::Press(if self.answer_yes || one_answer { Confirm } else { Back })),
                Back => self.page_input.push(PageInput::Press(Back)),
                _ => {}
            }
            return;
        }
        // Only the volumes go left and right in the game; what has two sides changes with A.
        let steps = |p: &GamePage| p.rows.get(p.at).is_none_or(|(_, v)| v.is_empty() || v.parse::<u32>().is_ok());
        if matches!(action, Left | Right) && self.screen != GameScreen::Picture && !self.game_page.as_ref().is_some_and(steps) {
            self.page_input.push(PageInput::Press(Confirm));
        } else if !matches!(action, PrevTab | NextTab) {
            self.page_input.push(PageInput::Press(action));
        }
    }

    /// The page of the languages is up: takes note of the flag it opens on, the one whose words the game speaks.
    pub(super) fn on_languages(&mut self, s: &Settings) -> bool {
        let page = self.game_page.as_ref().filter(|p| !p.languages.is_empty() && matches!(self.screen, GameScreen::Page { .. }));
        self.language = page.map(|p| {
            let brazil = || p.languages.iter().position(|l| *l == flags::BRAZIL).filter(|_| s.game_text != GameText::Disc);
            self.language.or_else(brazil).unwrap_or(p.at)
        });
        self.language.is_some()
    }

    /// The menu goes round the flags by itself, as Brazil's is not one the game knows, and tells the game when one is
    /// chosen. Says whether the settings have changed.
    pub(super) fn language_nav(&mut self, action: MenuNavAction, s: &mut Settings) -> bool {
        use MenuNavAction::*;
        let (Some(page), Some(at)) = (&self.game_page, self.language) else { return false };
        match action {
            Left | Right => {
                self.language = Some(step_index(at, page.languages.len(), if action == Left { -1 } else { 1 }));
                self.sound(Cue::Move);
            }
            Confirm => {
                let before = (s.game_text, s.ui_language);
                let chosen = page.languages[at];
                let row = if chosen == flags::BRAZIL {
                    s.ui_language = UiLanguage::PtBr;
                    if s.game_text == GameText::Disc {
                        s.game_text = GameText::PtBr; // the player's own words are Portuguese already
                    }
                    // What has no Portuguese is left in English
                    page.languages.iter().position(|l| *l < 2).unwrap_or(page.at)
                } else {
                    s.game_text = GameText::Disc;
                    if chosen < 2 {
                        s.ui_language = UiLanguage::En;
                    }
                    at
                };
                self.page_input.extend([PageInput::Row(row), PageInput::Press(Confirm)]);
                return (s.game_text, s.ui_language) != before;
            }
            Back => self.page_input.push(PageInput::Press(Back)),
            _ => {}
        }
        false
    }

    fn page_asks(&self) -> bool {
        self.game_page.as_ref().is_some_and(GamePage::asks)
    }

    pub(super) fn set_page(&mut self, page: Option<GamePage>) {
        let same = match (&self.game_page, &page) {
            (Some(a), Some(b)) => a.title == b.title && a.message == b.message && a.rows.len() == b.rows.len(),
            _ => false,
        };
        if !same {
            self.answer_yes = page.as_ref().is_some_and(|p| p.notice); // nothing is lost by saving
            self.asked_row = None;
            self.focused_at = self.now;
        } else if self.game_page.as_ref().map(|p| p.at) != page.as_ref().map(|p| p.at) {
            self.asked_row = None;
            self.focused_at = self.now;
        }
        self.game_page = page;
    }

    fn flags_view(&mut self, ui: &mut Ui, screen: Rect, column: Rect, page: &GamePage, l: UiLanguage) {
        let p = ui.painter().clone();
        let (left, right) = (column.right() + 42.0, screen.right() - 26.0);
        let (top, bottom) = (screen.top() + 150.0, screen.bottom() - 210.0);
        p.rect_filled(Rect::from_min_max(pos2(left, top - 76.0), pos2(right, bottom + 116.0)), 0.0, alpha(INK, 150));
        text(&p, pos2(left + 22.0, top - 22.0), Align2::LEFT_BOTTOM, word(&page.title, l), 38.0, display(), GOLD);
        for y in [top, bottom + 112.0] {
            rail(&p, pos2(left, y), right, false);
            for x in [left, right] {
                star(&p, pos2(x, y + 2.0), 11.0, GOLD_LIGHT);
            }
        }
        let area = Rect::from_min_max(pos2(left + 40.0, top + 40.0), pos2(right - 40.0, bottom));
        let at = self.language.unwrap_or(page.at);
        if let Some(i) = self.flags.ring(ui, area, &page.languages, at, self.now) {
            if i == at {
                self.pending_nav.push_back(MenuNavAction::Confirm);
            } else {
                self.language = Some(i);
                self.sound(Cue::Move);
            }
        }

        let (name, country) = flags::name(page.languages[at]);
        let mid = pos2(area.center().x, bottom + if country.is_empty() { 56.0 } else { 42.0 });
        let shown = text(&p, mid, Align2::CENTER_CENTER, name, 36.0, display(), GOLD_LIGHT);
        text(&p, mid + vec2(0.0, 36.0), Align2::CENTER_CENTER, country, 21.0, FontFamily::Proportional, PARCHMENT);
        for (x, dir, press) in [(shown.right() + 44.0, 1.0, MenuNavAction::Right), (shown.left() - 44.0, -1.0, MenuNavAction::Left)] {
            let hit = ui.interact(Rect::from_center_size(pos2(x, mid.y), vec2(48.0, 48.0)), ui.id().with(("turn", press == MenuNavAction::Right)), Sense::CLICK);
            let pts = [pos2(x - 5.0 * dir, mid.y - 10.0), pos2(x + 5.0 * dir, mid.y), pos2(x - 5.0 * dir, mid.y + 10.0)];
            p.add(egui::Shape::line(pts.to_vec(), egui::Stroke::new(3.0_f32, if hit.hovered() { GOLD_LIGHT } else { GOLD })));
            if hit.clicked() {
                self.pending_nav.push_back(press);
            }
        }
        self.prompts(&p, pos2(screen.right() - 40.0, screen.bottom() - 40.0), &[
            ("Esc", &[1], Some(tr(l, "Back", "Voltar"))),
            ("Enter", &[0], Some(tr(l, "Select", "Selecionar"))),
        ]);
    }

    /// The page beside the column, as the settings have it.
    pub(super) fn page_view(&mut self, ui: &mut Ui, screen: Rect, column: Rect, l: UiLanguage) {
        let Some(page) = self.game_page.clone() else { return };
        let p = ui.painter().clone();
        // Where the player came from, under the logo
        if !page.notice {
            let from = self.came_from.map(|c| entry_label(Entry::Game(c), l).to_owned()).unwrap_or_else(|| word(&page.title, l));
            let mark = Rect::from_min_size(pos2(column.left() + 22.0, column.top() + 318.0), vec2(column.width() - 44.0, 48.0));
            for y in [mark.top(), mark.bottom() - 4.0] {
                rail(&p, pos2(mark.left(), y), mark.right(), true);
            }
            text(&p, mark.center(), Align2::CENTER_CENTER, from, 20.0, display(), GOLD_LIGHT);
        }

        if !page.languages.is_empty() {
            self.flags_view(ui, screen, column, &page, l);
            return;
        }
        let saves = page.has_saves();
        let middle = screen.center();
        let (left, right) = if page.notice {
            (middle.x - 300.0, middle.x + 300.0)
        } else {
            (column.right() + 64.0, (screen.right() - 48.0).min(column.right() + 64.0 + 860.0))
        };
        let step = if saves { 84.0 } else { 52.0 };
        let galley = page.asks().then(|| {
            // The save it is about, when it is about one
            let about = page.rows.first().map(|(name, value)| format!("{name}: {}\n", details(value, l)));
            let said = about.unwrap_or_default() + &word(&page.message, l);
            let mut job = egui::text::LayoutJob::simple(said, egui::FontId::proportional(25.0), PARCHMENT, right - left);
            job.halign = if page.notice { egui::Align::Center } else { egui::Align::LEFT };
            p.layout_job(job)
        });
        let yes = if page.accept.is_empty() { "Continue" } else { &page.accept };
        let mut answers = Vec::new();
        if !page.back.is_empty() {
            answers.push((false, page.back.as_str()));
        }
        // The game says that it is saving, and goes on by itself
        if !page.notice || !page.accept.is_empty() {
            answers.push((true, yes));
        }
        if page.notice {
            answers.reverse();
        }
        let tall = match &galley {
            Some(g) => 34.0 + g.size().y + 34.0 + 64.0 * answers.len() as f32,
            None => 20.0 + step * page.rows.len() as f32,
        } + 14.0;
        let top = if page.notice { middle.y - tall / 2.0 + 38.0 } else { screen.top() + 318.0 - 34.0 }.min(screen.bottom() - 120.0 - tall).max(screen.top() + 116.0);
        let bottom = top + tall;
        let plate = Rect::from_min_max(pos2(left - 22.0, top), pos2(right + 22.0, bottom + 4.0));
        p.rect_filled(plate, 0.0, alpha(INK, 205));
        // The title stands on the scene, whatever its colours
        p.rect_filled(Rect::from_min_max(pos2(plate.left(), top - 76.0), pos2(plate.right(), top)), 0.0, alpha(INK, 165));
        let (x, side) = if page.notice { (middle.x, Align2::CENTER_BOTTOM) } else { (left, Align2::LEFT_BOTTOM) };
        text(&p, pos2(x, top - 22.0), side, word(&page.title, l), 38.0, display(), GOLD);
        for y in [top, bottom] {
            rail(&p, pos2(plate.left(), y), plate.right(), false);
            for x in [plate.left(), plate.right()] {
                star(&p, pos2(x, y + 2.0), 11.0, GOLD_LIGHT);
            }
        }

        let (strength, spark) = self.sparkle();
        let foot = screen.bottom() - 40.0;
        let moving = ui.input(|i| i.pointer.is_moving());
        if let Some(galley) = galley {
            let mut y = top + 34.0;
            let size = galley.size();
            p.galley(pos2(x, y), galley, PARCHMENT);
            y += size.y + 34.0;
            for (is_yes, label) in &answers {
                let (from, wide) = if page.notice { (middle.x - 170.0, 340.0) } else { (left, 280.0) };
                let r = Rect::from_min_size(pos2(from, y), vec2(wide, 52.0));
                let hit = ui.interact(r, ui.id().with(("answer", *is_yes)), Sense::CLICK);
                if hit.clicked() || (hit.hovered() && moving) {
                    self.focused_at = if self.answer_yes == *is_yes { self.focused_at } else { self.now };
                    if self.answer_yes != *is_yes {
                        self.sound(Cue::Move);
                    }
                    self.answer_yes = *is_yes;
                }
                if hit.clicked() {
                    self.page_nav(MenuNavAction::Confirm);
                }
                let on = answers.len() == 1 || self.answer_yes == *is_yes;
                if on {
                    gilt_frame(&p, r, strength, spark);
                }
                text(&p, r.center(), Align2::CENTER_CENTER, word(label, l), 22.0, display(), if on { GOLD_LIGHT } else { PARCHMENT });
                y += 64.0;
            }
            let back = word(&page.back, l);
            self.prompts(&p, pos2(screen.right() - 40.0, foot), &[
                ("Esc", &[1], (answers.len() == 2).then(|| if page.notice { back.as_str() } else { tr(l, "Back", "Voltar") })),
                ("Enter", &[0], (!answers.is_empty()).then(|| tr(l, "Select", "Selecionar"))),
            ]);
            return;
        }

        for (i, (name, value)) in page.rows.iter().enumerate() {
            let full = Rect::from_min_size(pos2(left - 14.0, top + 14.0 + step * i as f32), vec2(right - left + 28.0, step));
            let r = full.shrink2(vec2(0.0, 3.0));
            let hit = ui.interact(r, ui.id().with(("game row", i)), Sense::CLICK);
            let on = page.at == i;
            // The game answers a frame or more later: it is asked, and heard, once
            if !on && (hit.clicked() || (hit.hovered() && moving && self.asked_row != Some(i))) {
                self.asked_row = Some(i);
                self.page_input.push(PageInput::Row(i));
                self.sound(Cue::Move);
            }
            if on {
                gilt_frame(&p, r, strength, spark);
            } else if i + 1 < page.rows.len() {
                p.hline((r.left() + 14.0)..=(r.right() - 14.0), full.bottom(), (1.0, alpha(GOLD_DEEP, 70)));
            }
            let (c, dim) = if on { (GOLD_LIGHT, PARCHMENT) } else { (PARCHMENT, PARCHMENT_DIM) };
            let mid = r.center().y;
            let at = pos2(r.left() + 24.0, mid);
            if saves {
                text(&p, at, Align2::LEFT_CENTER, word(name, l), 27.0, display(), c);
            } else {
                text(&p, at, Align2::LEFT_CENTER, word(name, l), 21.0, FontFamily::Proportional, c);
            }
            if hit.clicked() {
                let less = hit.interact_pointer_pos().is_some_and(|at| at.x < r.right() - 90.0);
                let volume = value.parse::<u32>().is_ok();
                self.page_input.push(PageInput::Press(match volume {
                    false => MenuNavAction::Confirm,
                    true if less => MenuNavAction::Left,
                    true => MenuNavAction::Right,
                }));
            }
            if value.is_empty() {
                continue;
            }
            let end = pos2(r.right() - if saves { 24.0 } else { 46.0 }, mid);
            let shown = text(&p, end, Align2::RIGHT_CENTER, details(value, l), 21.0, FontFamily::Proportional, dim);
            if on && !saves {
                for (x, dir) in [(end.x + 18.0, 1.0), (shown.left() - 18.0, -1.0)] {
                    let pts = [pos2(x - 3.0 * dir, mid - 6.0), pos2(x + 3.0 * dir, mid), pos2(x - 3.0 * dir, mid + 6.0)];
                    p.add(egui::Shape::line(pts.to_vec(), egui::Stroke::new(2.0_f32, GOLD)));
                }
            }
        }
        let act = page.rows[page.at].1.is_empty() || saves;
        self.prompts(&p, pos2(screen.right() - 40.0, foot), &[
            ("Esc", &[1], Some(tr(l, "Back", "Voltar"))),
            ("Enter", &[0], act.then(|| tr(l, "Select", "Selecionar"))),
        ]);
    }
}
