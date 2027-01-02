//! The settings pages as data: each row says what it is called, what it does, its value and how that changes.

use crate::{key_bind_label, tr, RES_PRESETS};
use hp2_config::{
    AaMode, AoMode, AspectMode, ColorBlindMode, DisplayMode, GameText, MoveMode, Page, Settings, UiLanguage, UiScale, CAST_BIND,
    UpscalerMode, PAD_INPUT_NAMES,
};
use hp2_input::vk_name;

type Set = Box<dyn Fn(&mut Settings, u32)>;

pub enum Kind {
    /// One of several values; `set` takes the option's index.
    Choice { options: Vec<String>, cur: usize, set: Set },
    /// A number; `set` takes the number.
    Slider { val: u32, min: u32, max: u32, step: u32, unit: &'static str, set: Set },
    /// Something to do; the row carries the verb.
    Action { verb: &'static str, act: Act },
    Bind { slot: usize, key: String },
    /// Shown, never chosen.
    Info(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    ResetVideo,
    ResetKeys,
    Reload,
    ResetAll,
}

pub struct Row {
    /// The heading this row starts.
    pub section: Option<&'static str>,
    pub name: String,
    pub help: &'static str,
    pub kind: Kind,
}

impl Row {
    pub fn selectable(&self) -> bool {
        !matches!(self.kind, Kind::Info(_))
    }
}

struct Builder {
    lang: UiLanguage,
    rows: Vec<Row>,
    section: Option<&'static str>,
}

impl Builder {
    fn section(&mut self, en: &'static str, pt: &'static str) {
        self.section = Some(tr(self.lang, en, pt));
    }

    fn push(&mut self, name: impl Into<String>, help: &'static str, kind: Kind) {
        self.rows.push(Row { section: self.section.take(), name: name.into(), help, kind });
    }

    fn choice<T: Copy + PartialEq + 'static>(
        &mut self,
        name: (&'static str, &'static str),
        help: (&'static str, &'static str),
        cur: T,
        options: Vec<(T, String)>,
        set: fn(&mut Settings, T),
    ) {
        let (values, options): (Vec<T>, Vec<String>) = options.into_iter().unzip();
        let cur = values.iter().position(|v| *v == cur).unwrap_or(0);
        let kind = Kind::Choice { options, cur, set: Box::new(move |s, i| set(s, values[i as usize])) };
        self.push(tr(self.lang, name.0, name.1), tr(self.lang, help.0, help.1), kind);
    }

    fn toggle(
        &mut self,
        name: (&'static str, &'static str),
        help: (&'static str, &'static str),
        cur: bool,
        set: fn(&mut Settings, bool),
    ) {
        let l = self.lang;
        let options = vec![(false, tr(l, "Off", "Desligado").into()), (true, tr(l, "On", "Ligado").into())];
        self.choice(name, help, cur, options, set);
    }

    #[allow(clippy::too_many_arguments)]
    fn slider(
        &mut self,
        name: (&'static str, &'static str),
        help: (&'static str, &'static str),
        val: u32,
        (min, max, step): (u32, u32, u32),
        unit: &'static str,
        set: fn(&mut Settings, u32),
    ) {
        let kind = Kind::Slider { val, min, max, step, unit, set: Box::new(set) };
        self.push(tr(self.lang, name.0, name.1), tr(self.lang, help.0, help.1), kind);
    }

    fn info(&mut self, en: &'static str, pt: &'static str, value: impl Into<String>) {
        self.push(tr(self.lang, en, pt), "", Kind::Info(value.into()));
    }
}

fn times(l: UiLanguage, values: &[u32]) -> Vec<(u32, String)> {
    let label = |v: u32| if v == 0 { tr(l, "Off", "Desligado").into() } else { format!("{v}×") };
    values.iter().map(|&v| (v, label(v))).collect()
}

pub fn build(page: Page, s: &Settings, height: u32, status: &str, config: &str) -> Vec<Row> {
    let l = s.ui_language;
    let t = |en: &'static str, pt: &'static str| tr(l, en, pt).to_string();
    let mut p = Builder { lang: l, rows: Vec::new(), section: None };
    match page {
        Page::Graphics => {
            p.section("Display", "Tela");
            p.choice(
                ("Display mode", "Modo de tela"),
                (
                    "Fullscreen takes the monitor for itself, in the window's size where the system lets it.",
                    "Tela cheia toma o monitor para si, no tamanho da janela quando o sistema permite.",
                ),
                s.display_mode,
                vec![
                    (DisplayMode::Windowed, t("Windowed", "Janela")),
                    (DisplayMode::Borderless, t("Borderless", "Sem bordas")),
                    (DisplayMode::Fullscreen, t("Fullscreen", "Tela cheia")),
                ],
                |s, v| s.display_mode = v,
            );
            let mut sizes: Vec<_> = RES_PRESETS.iter().map(|&(w, h)| ((w, h), format!("{w} × {h}"))).collect();
            if !RES_PRESETS.contains(&(s.width, s.height)) {
                sizes.insert(0, ((s.width, s.height), format!("{} × {}", s.width, s.height)));
            }
            p.choice(
                ("Window size", "Tamanho da janela"),
                ("Used when the game runs in a window.", "Usado quando o jogo roda em janela."),
                (s.width, s.height),
                sizes,
                |s, v| (s.width, s.height) = v,
            );
            let mut sharpness = vec![((0, 0), t("As the window", "A da janela"))];
            sharpness.extend((1..=4).map(|n| ((0, n), format!("{n}× ({} × {})", 640 * n, 480 * n))));
            sharpness.extend([720, 1080, 2160].map(|n| ((n, 0), format!("{n} {}", tr(l, "lines", "linhas")))));
            if s.internal_height != 0 && ![720, 1080, 2160].contains(&s.internal_height) {
                sharpness.push(((s.internal_height, 0), format!("{} {}", s.internal_height, tr(l, "lines", "linhas"))));
            }
            p.choice(
                ("Internal resolution", "Resolução interna"),
                (
                    "How finely the game is drawn: as the window, as a multiple of the console's 480 lines, or a number of them.",
                    "A nitidez do desenho: a da janela, um múltiplo das 480 linhas do console ou um número delas.",
                ),
                (s.internal_height, if s.internal_height == 0 { s.internal_scale } else { 0 }),
                sharpness,
                |s, (lines, times)| {
                    s.internal_height = lines;
                    if lines == 0 {
                        s.internal_scale = times;
                    }
                },
            );
            if (s.internal_height, s.internal_scale) == (0, 0) {
                p.slider(
                    ("Render scale", "Escala de desenho"),
                    ("Over 100 is finer than the window; under 100 is lighter work.", "Acima de 100 é mais nítido que a janela; abaixo é mais leve."),
                    s.render_percent,
                    (25, 200, 5),
                    "%",
                    |s, v| s.render_percent = v,
                );
                let mut caps = vec![0, 720, 1080, 1440, 2160];
                if !caps.contains(&s.render_max_height) {
                    caps.push(s.render_max_height);
                }
                p.choice(
                    ("Most lines drawn", "Máximo de linhas"),
                    ("However large the window, no more than this.", "Por maior que seja a janela, não passa disto."),
                    s.render_max_height,
                    caps.into_iter().map(|n| (n, if n == 0 { t("No limit", "Sem limite") } else { n.to_string() })).collect(),
                    |s, v| s.render_max_height = v,
                );
            }
            p.choice(
                ("Aspect ratio", "Proporção"),
                (
                    "Wider shapes show more of the world. The game's own menus and movies stay 4:3.",
                    "Formatos largos mostram mais do mundo. Os menus do jogo e os vídeos continuam em 4:3.",
                ),
                s.aspect,
                vec![
                    (AspectMode::Standard, "4:3".into()),
                    (AspectMode::Wide, "16:9".into()),
                    (AspectMode::Ultrawide, "21:9".into()),
                    (AspectMode::SuperWide, "32:9".into()),
                    (AspectMode::Stretch, t("Stretch 4:3", "4:3 esticado")),
                ],
                |s, v| s.aspect = v,
            );
            p.slider(
                ("Field of view", "Campo de visão"),
                ("How wide the camera sees while you play.", "A largura da visão da câmera durante o jogo."),
                s.fov,
                (80, 130, 5),
                "%",
                |s, v| s.fov = v,
            );
            let mut sizes = vec![
                (UiScale::Standard, t("Standard", "Padrão")),
                (UiScale::Larger, t("Larger", "Maior")),
            ];
            if UiScale::smaller_available(height) {
                sizes.insert(0, (UiScale::Smaller, t("Smaller", "Menor")));
            }
            p.choice(
                ("Menu size", "Tamanho do menu"),
                (
                    "Smaller needs a window at least 960 pixels tall.",
                    "Menor exige uma janela com pelo menos 960 pixels de altura.",
                ),
                s.ui_scale,
                sizes,
                |s, v| s.ui_scale = v,
            );
            p.choice(
                ("Frame rate", "Taxa de quadros"),
                (
                    "30 draws every other frame: lighter, and just as fast. Above 60, the port draws the pictures between two of the game's steps.",
                    "30 desenha um quadro sim, outro não: mais leve, na mesma velocidade. Acima de 60, o port desenha os quadros entre dois passos do jogo.",
                ),
                s.frame_rate,
                vec![
                    (30, "30".into()),
                    (60, "60".into()),
                    (75, "75".into()),
                    (100, "100".into()),
                    (120, "120".into()),
                    (144, "144".into()),
                ],
                |s, v| s.frame_rate = v,
            );
            p.toggle(
                ("Vertical sync", "Sincronização vertical"),
                ("Waits for the screen, so the picture never tears.", "Espera pela tela, para a imagem não rasgar."),
                s.vsync,
                |s, v| s.vsync = v,
            );
            p.toggle(
                ("Frame counter", "Contador de quadros"),
                ("Shows frames per second in the corner.", "Mostra os quadros por segundo no canto."),
                s.fps_counter,
                |s, v| s.fps_counter = v,
            );
            p.section("Sharpness", "Nitidez");
            p.choice(
                ("Texture filtering", "Filtragem de texturas"),
                (
                    "Keeps floors and walls clear when seen at an angle.",
                    "Mantém pisos e paredes nítidos quando vistos de lado.",
                ),
                s.aniso,
                times(l, &[0, 2, 4, 8, 16]),
                |s, v| s.aniso = v,
            );
            p.choice(
                ("MSAA", "MSAA"),
                ("Smooths the edges of shapes. Costs graphics power.", "Suaviza as bordas das formas. Exige da placa de vídeo."),
                s.msaa,
                times(l, &[0, 2, 4]),
                |s, v| s.msaa = v,
            );
            p.choice(
                ("Edge smoothing", "Suavização de bordas"),
                ("A light filter over the finished picture.", "Um filtro leve sobre a imagem pronta."),
                s.aa_mode,
                vec![
                    (AaMode::Off, t("Off", "Desligado")),
                    (AaMode::Fxaa, "FXAA".into()),
                    (AaMode::Smaa, "SMAA".into()),
                ],
                |s, v| s.aa_mode = v,
            );
            p.choice(
                ("Upscaler", "Ampliação"),
                (
                    "Rebuilds detail when the game is drawn smaller than the screen. FSR 3 and 4 are not supported.",
                    "Recupera detalhes quando o jogo é desenhado menor que a tela. FSR 3 e 4 não são compatíveis.",
                ),
                s.upscaler,
                vec![(UpscalerMode::Off, t("Off", "Desligado")), (UpscalerMode::Fsr1, "FSR 1.0".into())],
                |s, v| s.upscaler = v,
            );
            p.slider(
                ("Sharpen", "Realce"),
                ("Brings out fine detail.", "Realça os detalhes finos."),
                s.sharpen,
                (0, 100, 5),
                "%",
                |s, v| s.sharpen = v,
            );
            p.choice(
                ("Ambient occlusion", "Oclusão de ambiente"),
                (
                    "Adds soft contact shadows in corners and creases. Requires MSAA off.",
                    "Adiciona sombras suaves de contato nos cantos e frestas. Requer MSAA desligado.",
                ),
                s.ao_mode,
                vec![
                    (AoMode::Off, t("Off", "Desligado")),
                    (AoMode::Ssao, "SSAO".into()),
                    (AoMode::Hbao, "HBAO".into()),
                    (AoMode::HbaoPlus, "HBAO+".into()),
                ],
                |s, v| s.ao_mode = v,
            );
            if s.ao_mode != AoMode::Off {
                p.slider(
                    ("AO strength", "Intensidade da oclusão"),
                    ("How strong the corner shadows are.", "O quanto as sombras de canto escurecem."),
                    s.ao_strength,
                    (10, 100, 5),
                    "%",
                    |s, v| s.ao_strength = v,
                );
            }
            p.toggle(
                ("Natural textures", "Texturas naturais"),
                ("Breaks up the repeating pattern on ground and stone.", "Quebra o padrão repetido no chão e nas pedras."),
                s.stochastic_tiling,
                |s, v| s.stochastic_tiling = v,
            );
            if s.stochastic_tiling {
                p.slider(
                    ("Natural texture strength", "Intensidade das texturas"),
                    ("How far the pattern is broken up.", "O quanto o padrão é quebrado."),
                    s.stochastic_strength,
                    (0, 100, 5),
                    "%",
                    |s, v| s.stochastic_strength = v,
                );
            }
            p.section("Colour", "Cor");
            p.slider(("Brightness", "Brilho"), ("50 is the game's own.", "50 é o do próprio jogo."), s.brightness, (0, 100, 5), "", |s, v| s.brightness = v);
            p.slider(("Contrast", "Contraste"), ("50 is the game's own.", "50 é o do próprio jogo."), s.contrast, (0, 100, 5), "", |s, v| s.contrast = v);
            p.slider(("Saturation", "Saturação"), ("100 is the game's own.", "100 é a do próprio jogo."), s.saturation, (0, 200, 5), "", |s, v| s.saturation = v);
            p.slider(("Warmth", "Temperatura"), ("Lower is moonlight, higher is candlelight.", "Menor é luar, maior é luz de velas."), s.warmth, (0, 100, 5), "", |s, v| s.warmth = v);
            p.slider(("Vignette", "Vinheta"), ("Darkens the corners of the picture.", "Escurece os cantos da imagem."), s.vignette, (0, 100, 5), "", |s, v| s.vignette = v);
            p.slider(("Vibrance", "Vivacidade"), ("Colour for what is dull, sparing what is vivid.", "Cor para o que é apagado, poupando o que já é vivo."), s.vibrance, (0, 100, 5), "", |s, v| s.vibrance = v);
            p.slider(("Film grain", "Granulação de filme"), ("A fine, moving grain over the picture.", "Um grão fino e em movimento sobre a imagem."), s.grain, (0, 100, 5), "", |s, v| s.grain = v);
            p.toggle(("Bloom", "Brilho difuso"), ("Bright things shed a soft light around them.", "O que é claro espalha uma luz suave em volta."), s.bloom, |s, v| s.bloom = v);
            if s.bloom {
                p.slider(("Bloom strength", "Intensidade do brilho difuso"), ("How much light is shed.", "O quanto de luz se espalha."), s.bloom_strength, (0, 100, 5), "%", |s, v| s.bloom_strength = v);
            }
            p.push(
                t("Restore graphics", "Restaurar gráficos"),
                tr(l, "Puts every setting on this page back as it was.", "Devolve todas as opções desta página ao padrão."),
                Kind::Action { verb: tr(l, "Restore", "Restaurar"), act: Act::ResetVideo },
            );
        }
        Page::Audio => {
            p.section("Output", "Saída");
            p.choice(
                ("Speakers", "Alto-falantes"),
                (
                    "Surround needs a sound output with six channels; without one the game plays in stereo.",
                    "O surround exige uma saída de som com seis canais; sem ela o jogo toca em estéreo.",
                ),
                if s.speakers >= 6 { 6 } else { 2 },
                vec![(2, t("Stereo", "Estéreo")), (6, "Surround 5.1".into())],
                |s, v| s.speakers = v,
            );
            p.section("Sound engine", "Motor de som");
            p.info("Backend", "Sistema", "PipeWire / ALSA");
            p.info("Sample rate", "Taxa de amostragem", "48 kHz");
        }
        Page::Controls => {
            p.section("Devices", "Dispositivos");
            p.toggle(("Controller", "Controle"), ("Play with a gamepad.", "Jogar com um controle."), s.controller, |s, v| s.controller = v);
            p.toggle(("Keyboard and mouse", "Teclado e mouse"), ("Play with the keys below.", "Jogar com as teclas abaixo."), s.kbm, |s, v| s.kbm = v);
            p.toggle(
                ("Mouse camera", "Câmera com o mouse"),
                ("Look around with the mouse. Click the game to take hold of the pointer.", "Olhe em volta com o mouse. Clique no jogo para prender o ponteiro."),
                s.mouse_capture,
                |s, v| s.mouse_capture = v,
            );
            p.slider(("Mouse sensitivity", "Sensibilidade do mouse"), ("How far the camera turns.", "O quanto a câmera gira."), s.mouse_sensitivity, (1, 100, 5), "", |s, v| s.mouse_sensitivity = v);
            p.toggle(("Invert vertical look (mouse)", "Inverter câmera vertical (mouse)"), ("Up looks down, down looks up.", "Para cima olha para baixo, e vice-versa."), s.mouse_invert_y, |s, v| s.mouse_invert_y = v);
            p.section("Feel", "Resposta");
            p.toggle(("Button hints", "Dicas de botões"), ("Shows which key stands for each button while you play.", "Mostra a tecla de cada botão durante o jogo."), s.show_prompts, |s, v| s.show_prompts = v);
            p.toggle(("Follow the last device", "Seguir o último dispositivo"), ("Hints change between keys and pad as you use them.", "As dicas alternam entre teclas e controle conforme o uso."), s.prompt_auto_switch, |s, v| s.prompt_auto_switch = v);
            p.slider(("Left stick deadzone", "Zona morta do analógico esquerdo"), ("Raise it if Harry walks by himself.", "Aumente se o Harry andar sozinho."), s.deadzone_left, (0, 90, 5), "%", |s, v| s.deadzone_left = v);
            p.slider(("Right stick deadzone", "Zona morta do analógico direito"), ("Raise it if the camera turns by itself.", "Aumente se a câmera girar sozinha."), s.deadzone_right, (0, 90, 5), "%", |s, v| s.deadzone_right = v);
            p.slider(("Left stick sensitivity", "Sensibilidade do analógico esquerdo"), ("How soon Harry reaches a run.", "Quão cedo o Harry chega à corrida."), s.sensitivity_left, (10, 300, 10), "%", |s, v| s.sensitivity_left = v);
            p.slider(("Right stick sensitivity", "Sensibilidade do analógico direito"), ("How soon the camera turns at full speed.", "Quão cedo a câmera gira na velocidade máxima."), s.sensitivity_right, (10, 300, 10), "%", |s, v| s.sensitivity_right = v);
            p.toggle(("Invert horizontal look (pad)", "Inverter câmera horizontal (controle)"), ("Left looks right, right looks left.", "Para a esquerda olha para a direita, e vice-versa."), s.invert_x, |s, v| s.invert_x = v);
            p.toggle(("Invert vertical look (pad)", "Inverter câmera vertical (controle)"), ("Up looks down, down looks up.", "Para cima olha para baixo, e vice-versa."), s.invert_y, |s, v| s.invert_y = v);
            p.toggle(("Pad in the background", "Controle em segundo plano"), ("The pad goes on working while another window has the focus.", "O controle continua valendo com outra janela em foco."), s.background_pad, |s, v| s.background_pad = v);
            p.toggle(("Vibration", "Vibração"), ("For controllers that have motors.", "Para controles com motores."), s.vibration, |s, v| s.vibration = v);
            p.slider(("Vibration strength", "Força da vibração"), ("100 is the game's own.", "100 é a do próprio jogo."), s.vibration_strength, (0, 200, 10), "%", |s, v| s.vibration_strength = v);
            p.choice(
                ("Walking pace", "Ritmo dos passos"),
                ("How fast the movement keys take Harry.", "A velocidade do Harry com as teclas de movimento."),
                s.move_mode,
                vec![
                    (MoveMode::SlowWalk, t("Slow walk", "Caminhada lenta")),
                    (MoveMode::Walk, t("Walk", "Caminhar")),
                    (MoveMode::Run, t("Run", "Correr")),
                ],
                |s, v| s.move_mode = v,
            );
            p.section("Pad buttons", "Botões do controle");
            for (slot, &from) in s.pad_map.iter().enumerate() {
                let kind = Kind::Choice {
                    options: PAD_INPUT_NAMES.map(String::from).to_vec(),
                    cur: from as usize,
                    set: Box::new(move |s, v| s.pad_map[slot] = v),
                };
                let help = tr(l, "The pad's button that does what this one does in the game.", "O botão do controle que faz o papel deste no jogo.");
                p.push(PAD_INPUT_NAMES[slot], help, kind);
            }
            p.section("Keys", "Teclas");
            p.push(
                t("Restore keys", "Restaurar teclas"),
                tr(l, "Puts every key and pad button back as it was.", "Devolve todas as teclas e botões do controle ao padrão."),
                Kind::Action { verb: tr(l, "Restore", "Restaurar"), act: Act::ResetKeys },
            );
            for (slot, vk) in s.binds().enumerate() {
                if slot == CAST_BIND {
                    p.section("Spells", "Feitiços");
                }
                p.push(
                    key_bind_label(slot, l),
                    tr(l, "Choose it, then press the new key or mouse button.", "Escolha e pressione a nova tecla ou botão do mouse."),
                    Kind::Bind { slot, key: vk_name(vk) },
                );
            }
        }
        Page::Gameplay => {
            p.section("Story", "História");
            p.toggle(("Skip the opening logos", "Pular logotipos de abertura"), ("Goes straight to the title.", "Vai direto para o título."), s.intro_skip, |s, v| s.intro_skip = v);
            p.toggle(
                ("Skip cutscenes", "Pular cenas"),
                ("Hold Start or Back for half a second to rush through a scene.", "Segure Start ou Back por meio segundo para acelerar uma cena."),
                s.cutscene_skip,
                |s, v| s.cutscene_skip = v,
            );
        }
        Page::Accessibility => {
            p.section("Colour vision", "Visão de cores");
            p.choice(
                ("Colour-blind filter", "Filtro para daltonismo"),
                ("Shifts colours that are hard to tell apart.", "Desloca cores difíceis de distinguir."),
                s.colorblind,
                vec![
                    (ColorBlindMode::Off, t("Off", "Desligado")),
                    (ColorBlindMode::Protanopia, "Protanopia".into()),
                    (ColorBlindMode::Deuteranopia, "Deuteranopia".into()),
                    (ColorBlindMode::Tritanopia, "Tritanopia".into()),
                ],
                |s, v| s.colorblind = v,
            );
            p.slider(("Filter strength", "Intensidade do filtro"), ("How far colours are shifted.", "O quanto as cores são deslocadas."), s.colorblind_strength, (0, 100, 5), "%", |s, v| s.colorblind_strength = v);
        }
        Page::System => {
            p.section("Language", "Idioma");
            p.choice(
                ("Menu language", "Idioma do menu"),
                ("For these menus.", "Vale para estes menus."),
                s.ui_language,
                vec![(UiLanguage::En, "English".into()), (UiLanguage::PtBr, "Português (Brasil)".into())],
                |s, v| s.ui_language = v,
            );
            p.choice(
                ("Game texts", "Textos do jogo"),
                (
                    "Subtitles and the game's own pages; the voices stay as they are. Yours come from textos.toml.",
                    "Legendas e páginas do próprio jogo; as vozes não mudam. Os seus vêm do arquivo textos.toml.",
                ),
                s.game_text,
                vec![
                    (GameText::Disc, t("As on the disc", "Como no disco")),
                    (GameText::PtBr, "Português (Brasil)".into()),
                    (GameText::Own, t("Yours", "Os seus")),
                ],
                |s, v| s.game_text = v,
            );
            p.section("Settings file", "Arquivo de configurações");
            p.push(
                t("Reload file", "Recarregar arquivo"),
                tr(l, "Takes in changes made to the file by hand.", "Aplica mudanças feitas no arquivo à mão."),
                Kind::Action { verb: tr(l, "Reload", "Recarregar"), act: Act::Reload },
            );
            p.push(
                t("Restore everything", "Restaurar tudo"),
                tr(l, "Puts every page back to its defaults. The languages stay.", "Devolve todas as páginas ao padrão. Os idiomas ficam."),
                Kind::Action { verb: tr(l, "Restore", "Restaurar"), act: Act::ResetAll },
            );
            p.info("File", "Arquivo", config);
            p.section("Session", "Sessão");
            p.info("Status", "Estado", status);
        }
    }
    p.rows
}

pub fn reset_video(s: &mut Settings) {
    let d = Settings::default();
    *s = Settings {
        display_mode: d.display_mode,
        aspect: d.aspect,
        internal_scale: d.internal_scale,
        internal_height: d.internal_height,
        render_percent: d.render_percent,
        render_max_height: d.render_max_height,
        vibrance: d.vibrance,
        grain: d.grain,
        bloom: d.bloom,
        bloom_strength: d.bloom_strength,
        fov: d.fov,
        ui_scale: d.ui_scale,
        vsync: d.vsync,
        frame_rate: d.frame_rate,
        fps_counter: d.fps_counter,
        aniso: d.aniso,
        msaa: d.msaa,
        aa_mode: d.aa_mode,
        smaa: d.smaa,
        upscaler: d.upscaler,
        sharpen: d.sharpen,
        stochastic_tiling: d.stochastic_tiling,
        stochastic_strength: d.stochastic_strength,
        brightness: d.brightness,
        contrast: d.contrast,
        saturation: d.saturation,
        warmth: d.warmth,
        vignette: d.vignette,
        ..s.clone()
    };
}

pub fn reset_keys(s: &mut Settings) {
    s.reset_binds();
    s.pad_map = Settings::default().pad_map;
}
