use super::*;
use MenuNavAction::*;

fn nav(m: &mut MenuState, s: &mut Settings, actions: &[MenuNavAction]) -> bool {
    m.pending_nav.extend(actions);
    m.process_nav_queue(s, 1080)
}

#[test]
fn the_flag_of_brazil_puts_the_portuguese_over_the_games_english() {
    use hp2_config::GameText;
    let (mut s, mut m) = (Settings::default(), MenuState::default());
    m.set_screen(GameScreen::Page { over_title: true });
    m.set_page(Some(GamePage::flags(vec![0, 1, 2, BRAZIL], 0)));
    assert!(!nav(&mut m, &mut s, &[Left]) && m.page_input.is_empty(), "the game does not know of this one");
    assert!(nav(&mut m, &mut s, &[Confirm]));
    assert_eq!((s.game_text, s.ui_language), (GameText::PtBr, UiLanguage::PtBr));
    assert_eq!(std::mem::take(&mut m.page_input), [PageInput::Row(0), PageInput::Press(Confirm)]);

    // It opens on Brazil's from then on; the player's own words stay
    m.set_screen(GameScreen::Title { has_save: false });
    nav(&mut m, &mut s, &[]);
    s.game_text = GameText::Own;
    m.set_screen(GameScreen::Page { over_title: true });
    assert!(!nav(&mut m, &mut s, &[Confirm]));
    assert_eq!(s.game_text, GameText::Own);

    // French: nothing of the Portuguese is left over it
    m.page_input.clear();
    assert!(nav(&mut m, &mut s, &[Left, Confirm]));
    assert_eq!((s.game_text, &m.page_input[..]), (GameText::Disc, &[PageInput::Row(2), PageInput::Press(Confirm)][..]));
}

#[test]
fn title_offers_continue_only_with_a_save_and_sends_one_command() {
    let mut s = Settings::default();
    let mut m = MenuState::default();
    m.set_screen(GameScreen::Title { has_save: false });
    assert_eq!(m.entries()[0], Entry::Game(GameCommand::NewGame));
    m.set_screen(GameScreen::Title { has_save: true });
    assert_eq!(m.entries()[0], Entry::Game(GameCommand::Continue));
    nav(&mut m, &mut s, &[Confirm, Down, Confirm]);
    assert_eq!(m.command.take(), Some(GameCommand::Continue));
    assert_eq!(m.hub_focus, 0, "deaf until the game has answered");
}

#[test]
fn back_resumes_a_paused_game_and_leaving_asks_first() {
    let mut s = Settings::default();
    let mut m = MenuState::default();
    m.set_screen(GameScreen::Paused);
    nav(&mut m, &mut s, &[Up, Confirm]);
    assert!(m.asking.is_some() && !m.quit_request);
    nav(&mut m, &mut s, &[Back]);
    assert!(m.asking.is_none() && m.command.is_none());
    nav(&mut m, &mut s, &[Back]);
    assert_eq!(m.command, Some(GameCommand::Resume));
    m.set_screen(GameScreen::Playing);
    assert!(!m.is_open());
}

#[test]
fn what_the_game_does_not_sound_the_menu_does() {
    let mut s = Settings::default();
    let mut m = MenuState::default();
    m.set_screen(GameScreen::Title { has_save: false });
    let mut heard = |m: &mut MenuState, a: MenuNavAction| {
        nav(m, &mut s, &[a]);
        m.cue.take()
    };
    assert_eq!(heard(&mut m, Down), Some(Cue::Move));
    assert_eq!(heard(&mut m, Down), Some(Cue::Move));
    assert_eq!(heard(&mut m, Confirm), Some(Cue::Accept));
    assert!(m.settings_open);
    for a in [Down, Up, NextTab, PrevTab, Right] {
        assert_eq!(heard(&mut m, a), Some(Cue::Move), "{a:?}");
    }
    assert_eq!(heard(&mut m, Back), Some(Cue::Back));
    m.focus_hub(0);
    m.cue = None;
    assert_eq!(heard(&mut m, Confirm), None, "New Game is the game's own row");
}

fn line(text: &str, y: i32, style: &str) -> PageLine {
    let has = |c| style.contains(c);
    PageLine { text: text.into(), y, lettering: has('L'), small: has('s'), centred: has('c') }
}

#[test]
fn restoring_everything_takes_two_presses_and_keeps_the_language() {
    let mut s = Settings { ui_language: UiLanguage::PtBr, msaa: 4, ..Default::default() };
    let page = Page::ALL.len() - 1;
    let mut m = MenuState { page, settings_open: true, ..Default::default() };
    let all = |r: &Row| matches!(r.kind, Kind::Action { act: Act::ResetAll, .. });
    m.focus = m.rows(&s, 1080, "", Path::new("")).iter().position(all).unwrap();
    assert!(!nav(&mut m, &mut s, &[Confirm]) && s.msaa == 4);
    assert!(nav(&mut m, &mut s, &[Confirm]));
    assert_eq!((s.msaa, s.ui_language), (0, UiLanguage::PtBr));
}

#[test]
fn quitting_to_the_title_asks_in_the_hub_then_sends_one_command() {
    let mut s = Settings::default();
    let mut m = MenuState::default();
    m.set_screen(GameScreen::Paused);
    nav(&mut m, &mut s, &[Down, Down, Down, Confirm]);
    assert_eq!((m.asking, m.command), (Some(Way::Title), None));
    nav(&mut m, &mut s, &[Down, Confirm]);
    assert_eq!(m.command, Some(GameCommand::QuitToTitle));
}

#[test]
fn the_games_pages_are_read_from_the_lines_it_draws() {
    let saves = [
        line("New Game", 70, "L"),
        line("Potter A", 158, ""),
        line("( Empty )", 158, ""),
        line("Potter B", 188, ""),
        line("Day 2", 188, ""),
        line("Nov 12", 188, ""),
        line("Continue Without Saving", 248, ""),
        line("Select", 350, "Ls"),
        line("Exit", 390, "Ls"),
    ];
    let page = GamePage::read(&saves, 1, false).unwrap();
    assert!(!page.asks() && page.has_saves());
    let volumes = [line("Options", 70, "L"), line("Music", 158, ""), line("8", 158, ""), line("Sound", 188, ""), line("8", 188, "")];
    assert!(!GamePage::read(&volumes, 0, false).unwrap().has_saves());
    let mut s = Settings::default();
    let mut m = MenuState::default();
    m.set_screen(GameScreen::Page { over_title: true });
    m.set_page(Some(page));
    nav(&mut m, &mut s, &[Down, Confirm, Back]);
    let sent = [Down, Confirm, Back].map(PageInput::Press);
    assert_eq!(std::mem::take(&mut m.page_input), sent);

    // A question: the answers are rows, "No" first
    let ask = [
        line("New Game", 70, "L"),
        line("YOU WILL BE UNABLE TO SAVE YOUR PROGRESS\n", 176, "c"),
        line(" OR OPTIONS AT ANY POINT IN THE GAME\n", 195, "c"),
        line("Yes", 350, "Ls"),
        line("No", 390, "Ls"),
    ];
    m.set_page(GamePage::read(&ask, 0, false));
    nav(&mut m, &mut s, &[Confirm, Down, Confirm]);
    assert_eq!(m.page_input, [Back, Confirm].map(PageInput::Press));

    // The messages between the levels carry their answers in their own text; saving is the answer at hand
    let ask = [line("QUER SALVAR", 150, "c"), line("ATÉ AQUI?", 170, "c"), line("Ⓐ Sim", 190, "c"), line("Ⓑ Não", 210, "c")];
    m.page_input.clear();
    m.set_page(GamePage::notice(&ask));
    nav(&mut m, &mut s, &[Confirm, Back]);
    assert_eq!(m.page_input, [Confirm, Back].map(PageInput::Press));
    let text = format!("{:?}", GamePage::notice(&ask).unwrap());
    assert!(text.contains("\"Quer salvar até aqui?\"") && text.contains("\"Não\""), "{text}");
    let full = [line("LIBERE MAIS 1 BLOCO.", 1, "c"), line("APERTE Ⓐ PARA CONTINUAR SEM SALVAR", 2, "c")];
    assert!(format!("{:?}", GamePage::notice(&full)).contains("\"Continuar sem salvar\""));
    assert_eq!(GamePage::notice(&[]), None);

    // The flags of the languages have no text but the two buttons'
    assert_eq!(GamePage::read(&ask[3..], 0, false), None);
}

#[test]
fn every_row_can_be_reached_and_changed_in_both_languages() {
    for lang in UiLanguage::ALL {
        for page in 0..Page::ALL.len() {
            let mut s = Settings { ui_language: lang, stochastic_tiling: true, ..Default::default() };
            let mut m = MenuState { page, settings_open: true, ..Default::default() };
            let rows = m.rows(&s, 1080, "", Path::new("x"));
            for i in (0..rows.len()).filter(|&i| rows[i].selectable()) {
                assert!(!rows[i].help.is_empty(), "{} has no help", rows[i].name);
                m.focus = i;
                m.listening_bind = None;
                let before = s.clone();
                match rows[i].kind {
                    Kind::Choice { .. } | Kind::Slider { .. } => {
                        let changed = nav(&mut m, &mut s, &[Right]) || nav(&mut m, &mut s, &[Left]);
                        assert!(changed, "{} does not change", rows[i].name);
                    }
                    Kind::Bind { slot, .. } => {
                        nav(&mut m, &mut s, &[Confirm]);
                        assert_eq!(m.listening_bind, Some(slot));
                    }
                    _ => {}
                }
                s = before;
            }
        }
    }
}

#[test]
fn back_leaves_the_settings_and_restoring_graphics_keeps_the_keys() {
    let mut s = Settings { msaa: 4, ..Default::default() };
    s.keys[0] = 0x41;
    let mut m = MenuState { settings_open: true, ..Default::default() };
    nav(&mut m, &mut s, &[Up, Confirm]);
    assert_eq!((s.msaa, s.keys[0]), (0, 0x41));
    nav(&mut m, &mut s, &[Back]);
    assert!(!m.is_open());
}

fn read_ppm(path: &Path) -> Option<(usize, usize, Vec<u8>)> {
    let ppm = std::fs::read(path).ok()?;
    let mut parts = ppm.splitn(4, |b| *b == b'\n');
    let (_, size, _, rgb) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let mut size = std::str::from_utf8(size).ok()?.split(' ').map(|n| n.parse().unwrap());
    Some((size.next()?, size.next()?, rgb.to_vec()))
}

/// Draws the menus to `HP2_MENU_SHOTS/<name>.ppm`. `HP2_MENU_SCENE` and `HP2_MENU_TITLE` are frames dumped from the
/// game (a place in the world, and its title screen); without them the menus draw their own night.
#[test]
#[ignore = "needs a Vulkan adapter; HP2_MENU_SHOTS=<dir>"]
fn draw_menus() {
    let out = std::path::PathBuf::from(std::env::var("HP2_MENU_SHOTS").expect("HP2_MENU_SHOTS"));
    let frame = |var: &str| std::env::var(var).ok().and_then(|p| read_ppm(Path::new(&p)));
    let (scene, title) = (frame("HP2_MENU_SCENE"), frame("HP2_MENU_TITLE"));

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..Default::default() });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default(), None)).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;

    use GameScreen::{Loading, Page, Paused, Playing, Title};
    let (en, pt) = (UiLanguage::En, UiLanguage::PtBr);
    // name, size, screen, settings page and row, language, exit question, scene, pad
    type Case = (&'static str, u32, u32, GameScreen, Option<(usize, usize)>, UiLanguage, bool, bool, bool);
    let cases: [Case; 16] = [
        ("title", 1920, 1080, Title { has_save: true }, None, en, false, true, false),
        ("title_first_run", 1920, 1080, Title { has_save: false }, None, pt, false, false, false),
        ("title_ultrawide", 2560, 1080, Title { has_save: true }, None, pt, false, true, true),
        ("pause", 1920, 1080, Paused, None, pt, false, true, false),
        ("pause_4x3", 1280, 960, Paused, None, en, false, true, true),
        ("exit", 1920, 1080, Paused, None, pt, true, true, false),
        ("video", 1920, 1080, Title { has_save: true }, Some((0, 2)), pt, false, true, false),
        ("video_end", 1920, 1080, Playing, Some((0, 17)), en, false, true, true),
        ("audio", 1920, 1080, Paused, Some((1, 0)), en, false, true, false),
        ("controls", 1920, 1080, Paused, Some((2, 7)), pt, false, true, false),
        ("access_4x3", 1280, 960, Paused, Some((4, 1)), pt, false, true, false),
        ("system", 1920, 1080, Paused, Some((5, 2)), en, false, true, false),
        ("playing", 1920, 1080, Playing, None, en, false, true, false),
        ("loading", 1920, 1080, Loading, None, pt, false, true, false),
        ("save", 1920, 1080, Page { over_title: true }, None, pt, false, true, false),
        ("save_4x3", 1280, 960, Page { over_title: true }, None, pt, false, true, true),
    ];
    for (name, w, h, screen, page, lang, asking, with_scene, pad) in cases {
        let mut s = Settings { ui_language: lang, stochastic_tiling: true, fps_counter: true, ..Default::default() };
        let ctx = Context::default();
        configure_theme(&ctx);
        ctx.set_zoom_factor(zoom(&s, (w, h), 1.0));
        let mut m = MenuState {
            screen,
            settings_open: page.is_some(),
            asking: asking.then_some(Way::Desktop),
            page: page.map_or(0, |p| p.0),
            focus: page.map_or(0, |p| p.1),
            scroll_to_focus: true,
            fps: 60.0,
            active_device: if pad { PromptDevice::Gamepad } else { PromptDevice::KeyboardMouse },
            ..Default::default()
        };
        let ask = ["QUER SALVAR", "ATÉ AQUI?", "Ⓐ Sim", "Ⓑ Não"].map(|s| line(s, 0, "c"));
        m.set_page(GamePage::notice(&ask));
        m.loading = 0.4;
        let mut bg = vec![0u8; (w * h * 4) as usize];
        if let Some((sw, sh, rgb)) = scene.as_ref().filter(|_| with_scene) {
            for (i, px) in bg.chunks_exact_mut(4).enumerate() {
                let (x, y) = (i % w as usize * sw / w as usize, i / w as usize * sh / h as usize);
                px[..3].copy_from_slice(&rgb[(y * sw + x) * 3..][..3]);
                px[3] = 255;
            }
            let image = ColorImage::from_rgb([*sw, *sh], rgb);
            m.scene = Some((ctx.load_texture("scene", image, egui::TextureOptions::LINEAR), 4.0 / 3.0));
        }
        if let Some((tw, th, rgb)) = &title {
            let rgba: Vec<u8> = rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
            let logo = cut_logo(&rgba, *tw, *th, 1.0).expect("no title lettering in HP2_MENU_TITLE");
            m.logo_at = -1.0;
            m.logo = Some(ctx.load_texture("logo", logo, egui::TextureOptions::LINEAR));
        }

        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let row = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) };
        queue.write_texture(target.as_image_copy(), &bg, row, target.size());

        let mut renderer = Renderer::new(&device, format, None, 1, false);
        // The first pass settles the layout, the last lands in the middle of the spark's run.
        let mut output = None;
        for time in [0.0, 0.3, 0.55] {
            let size = vec2(w as f32, h as f32) / zoom(&s, (w, h), 1.0);
            let raw = egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let full = ctx.run(raw, |c| {
                m.build_ui(c, h, &mut s, Path::new("hpcos.toml"), "Vulkan, frame 1840");
            });
            for (id, delta) in &full.textures_delta.set {
                renderer.update_texture(&device, &queue, *id, delta);
            }
            output = Some(full);
        }
        let output = output.unwrap();
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        let size = ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: output.pixels_per_point };
        let mut enc = device.create_command_encoder(&Default::default());
        renderer.update_buffers(&device, &queue, &mut enc, &primitives, &size);
        paint(&mut renderer, &mut enc, &target.create_view(&Default::default()), &primitives, &size);

        let stride = (w * 4).next_multiple_of(256);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (stride * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) };
        enc.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, target.size());
        queue.submit([enc.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::Maintain::Wait);
        let data = buffer.slice(..).get_mapped_range();
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for line in data.chunks_exact(stride as usize) {
            ppm.extend(line[..w as usize * 4].chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
        }
        std::fs::write(out.join(format!("{name}.ppm")), ppm).unwrap();
    }
}
