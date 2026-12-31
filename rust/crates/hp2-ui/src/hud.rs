//! What the game writes and marks over its picture, drawn in the window's own resolution: its words, the buttons in
//! them, and the spells at hand. Where things stand is the game's; how they look is ours.

use crate::theme::*;
use crate::tr;
use egui::text::{LayoutJob, TextFormat};
use egui::{pos2, vec2, Align2, Color32, ColorImage, FontFamily, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, TextureOptions};
use hp2_config::{Settings, UiLanguage, SPELL_KEYS};
use hp2_input::{vk_name, PromptDevice};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A run of words on the game's 640 x 480, already at its place on a wide screen before the squeeze.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    pub text: String,
    pub at: Rect,
    /// The line it is a part of, as the game wrote them; 0 when it already has the size it is to be shown in.
    pub line: u32,
    pub color: Color32,
    pub edge: Edge,
    pub font: Face,
    /// The prompt of the A (1) or X (2) button, which stands with the HUD.
    pub prompt: u8,
}

/// The game's fonts. The letters of the lines are white and take the colour they are written in; those of the titles are
/// painted, in the inventory and the books as if burnt into the page and in the menus as gold, and have capitals only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Face {
    Lines,
    Bronze,
    Gold,
}

impl Face {
    /// What its letters are painted with, from their top to their foot.
    fn paint(self) -> &'static [Color32] {
        const BRONZE: [Color32; 3] = [Color32::from_rgb(131, 113, 82), Color32::from_rgb(117, 97, 65), Color32::from_rgb(100, 83, 57)];
        const GOLD: [Color32; 4] =
            [Color32::from_rgb(255, 242, 172), Color32::from_rgb(238, 200, 100), Color32::from_rgb(196, 146, 52), Color32::from_rgb(232, 190, 92)];
        match self {
            Face::Lines => &[],
            Face::Bronze => &BRONZE,
            Face::Gold => &GOLD,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    None,
    Shadow(Color32),
    Outline(Color32),
}

/// The picture of a button inside a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonMark {
    pub code: u16,
    /// As in `Words`.
    pub line: u32,
    pub at: Rect,
    pub alpha: u8,
}

/// The spells at hand. Ids are the game's own.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hud {
    pub alpha: u8,
    /// Over the inventory, where spells are given to buttons.
    pub page: bool,
    /// On B, Y and X; negative for none.
    pub slots: [i32; 3],
    pub broom: bool,
    /// A Quidditch match: only what the buttons do is shown.
    pub in_match: bool,
    /// Bit n: `THINGS[n]` is Harry's to use.
    pub owned: u32,
    pub chosen: usize,
    pub pellets: u32,
    pub balloons: u32,
}

/// Everything of one of the game's pictures.
#[derive(Debug, Clone, Default)]
pub struct Overlay2d {
    pub words: Vec<Words>,
    pub buttons: Vec<ButtonMark>,
    /// The dark ground of a message box (`line == 0` words and buttons sit over it), with its guest alpha.
    pub text_box: Option<(Rect, u8)>,
    pub squeeze: f32,
    /// The picture's shape; None fills the window.
    pub aspect: Option<f32>,
    pub hud: Option<Hud>,
}

impl Overlay2d {
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.buttons.is_empty() && self.text_box.is_none() && self.hud.is_none()
    }
}

pub struct Thing {
    pub id: i32,
    pub name: (&'static str, &'static str),
    sign: Sign,
}

/// A drawing of ours (assets/signs), made after the game's own sign for a thing.
type Sign = &'static str;

/// In the order of the number keys (`k_things` in port/linux/spells.c).
pub const THINGS: [Thing; SPELL_KEYS] = [
    Thing { id: 0, name: ("Flipendo", "Flipendo"), sign: include_str!("../assets/signs/flipendo.svg") },
    Thing { id: 2, name: ("Lumos", "Lumos"), sign: include_str!("../assets/signs/lumos.svg") },
    Thing { id: 1, name: ("Diffindo", "Diffindo"), sign: include_str!("../assets/signs/diffindo.svg") },
    Thing { id: 0xE, name: ("Expelliarmus", "Expelliarmus"), sign: include_str!("../assets/signs/expelliarmus.svg") },
    Thing { id: 0x17, name: ("Skurge", "Skurge"), sign: include_str!("../assets/signs/skurge.svg") },
    Thing { id: 4, name: ("Avifors", "Avifors"), sign: include_str!("../assets/signs/avifors.svg") },
    Thing { id: 0x16, name: ("Incendio", "Incêndio"), sign: include_str!("../assets/signs/incendio.svg") },
    Thing { id: 0x14, name: ("Alohomora", "Alorromora"), sign: include_str!("../assets/signs/alohomora.svg") },
    Thing { id: 0x1001, name: ("Stink Pellets", "Chumbinhos Fedorentos"), sign: include_str!("../assets/signs/pellets.svg") },
    Thing { id: 0x1003, name: ("Balloons", "Balões"), sign: include_str!("../assets/signs/balloons.svg") },
];
const MOUSE: [(u32, char); 3] = [(1, '\u{E000}'), (2, '\u{E001}'), (4, '\u{E002}')];
const SPACE: char = '\u{E004}';

/// Ids as in the game's own table of these pictures (0x1F7C20).
fn sign_of(id: i32, flying: bool) -> Option<Sign> {
    Some(match id {
        0x1004 if flying => include_str!("../assets/signs/land.svg"),
        0x1004 => include_str!("../assets/signs/broom.svg"),
        0x1C..=0x1E => include_str!("../assets/signs/potion.svg"),
        0x13 => include_str!("../assets/signs/sword.svg"),
        _ => return THINGS.iter().find(|t| t.id == id).map(|t| t.sign),
    })
}

/// The drawings as they are needed: each made for the very pixels it covers, so it is sharp in any window.
type Drawn = Arc<Mutex<HashMap<(usize, u32), TextureHandle>>>;

fn draw_sign(p: &Painter, at: Pos2, size: f32, sign: Sign, a: f32) {
    let scale = p.ctx().pixels_per_point();
    let px = (size * scale).round().clamp(1.0, 2048.0) as u32;
    let drawn = p.ctx().data_mut(|d| d.get_temp_mut_or_default::<Drawn>(egui::Id::NULL).clone());
    let mut drawn = drawn.lock().unwrap();
    // Resizing the window asks for ever new sizes
    if drawn.len() > 128 {
        drawn.clear();
    }
    let texture = drawn.entry((sign.as_ptr() as usize, px)).or_insert_with(|| {
        let size = [px as usize; 2];
        let image = rasterize(sign, px, px).map_or(ColorImage::new(size, Color32::TRANSPARENT), |rgba| ColorImage {
            size,
            pixels: rgba.chunks_exact(4).map(|c| Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3])).collect(),
        });
        p.ctx().load_texture("sign", image, TextureOptions::LINEAR)
    });
    let side = px as f32 / scale;
    let corner = ((at - vec2(side, side) * 0.5).to_vec2() * scale).round() / scale;
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(texture.id(), Rect::from_min_size(corner.to_pos2(), vec2(side, side)), whole, Color32::WHITE.gamma_multiply(a));
}

/// A thing's sign over a soft shade, as the game has it in play.
fn draw_thing(p: &Painter, at: Pos2, r: f32, sign: Option<Sign>, a: f32, lit: f32) {
    glow(p, at, vec2(r, r) * 1.5, fade(INK, 0.6 * a));
    if lit > 0.0 {
        glow(p, at, vec2(r, r) * (1.4 + 0.4 * lit), fade(GOLD_LIGHT, 0.55 * lit * a));
    }
    if let Some(sign) = sign {
        draw_sign(p, at, r * 1.9, sign, a);
    }
}

/// RGBA, premultiplied.
pub(super) fn rasterize(svg: &str, w: u32, h: u32) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut out = tiny_skia::Pixmap::new(w, h)?;
    let k = w as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut out.as_mut());
    Some(out.take())
}

/// Where a point of the game's 640 x 480 comes out.
#[derive(Clone, Copy)]
pub struct Place {
    pub picture: Rect,
    pub squeeze: f32,
}

impl Place {
    pub fn new(screen: Rect, o: &Overlay2d) -> Self {
        let mut size = screen.size();
        if let Some(a) = o.aspect {
            size = if size.x > size.y * a { vec2(size.y * a, size.y) } else { vec2(size.x, size.x / a) };
        }
        Self { picture: Rect::from_center_size(screen.center(), size), squeeze: o.squeeze }
    }

    fn rect(&self, r: Rect) -> Rect {
        let at = |p: Pos2| {
            pos2(
                self.picture.center().x + (p.x - 320.0) * self.squeeze / 640.0 * self.picture.width(),
                self.picture.top() + p.y / 480.0 * self.picture.height(),
            )
        };
        Rect::from_min_max(at(r.min), at(r.max))
    }

    /// One of the game's pixels, in points.
    fn unit(&self) -> f32 {
        self.picture.height() / 480.0
    }
}

pub fn mark(p: &Painter, at: Pos2, icon: char, size: f32, c: Color32) {
    text(p, at, Align2::CENTER_CENTER, icon, size, FontFamily::Name("icons".into()), c);
}

/// The key or button behind one of the pad's, as it is drawn: a mouse, a key cap or the pad's own button.
#[derive(Clone, Copy)]
enum Cap {
    Key(u32),
    Pad(usize),
}

/// The pad's buttons as the game draws them, in the order of its inputs; then LB and RB, for our menus.
const PAD: [Sign; 18] = [
    include_str!("../assets/signs/pad-a.svg"),
    include_str!("../assets/signs/pad-b.svg"),
    include_str!("../assets/signs/pad-x.svg"),
    include_str!("../assets/signs/pad-y.svg"),
    include_str!("../assets/signs/pad-black.svg"),
    include_str!("../assets/signs/pad-white.svg"),
    include_str!("../assets/signs/pad-l.svg"),
    include_str!("../assets/signs/pad-r.svg"),
    include_str!("../assets/signs/pad-up.svg"),
    include_str!("../assets/signs/pad-down.svg"),
    include_str!("../assets/signs/pad-left.svg"),
    include_str!("../assets/signs/pad-right.svg"),
    include_str!("../assets/signs/pad-start.svg"),
    include_str!("../assets/signs/pad-back.svg"),
    include_str!("../assets/signs/pad-l3.svg"),
    include_str!("../assets/signs/pad-r3.svg"),
    include_str!("../assets/signs/pad-lb.svg"),
    include_str!("../assets/signs/pad-rb.svg"),
];

/// Draws one of the pad's buttons `h` tall about `at`; returns its width.
pub fn pad_button(p: &Painter, at: Pos2, h: f32, input: usize, a: f32) -> f32 {
    draw_sign(p, at, h, PAD[input], a);
    h * if input < 6 { 0.8 } else { 1.0 }
}

fn cap_for(s: &Settings, device: PromptDevice, input: usize) -> Cap {
    match device {
        PromptDevice::KeyboardMouse => Cap::Key(s.keys[input]),
        PromptDevice::Gamepad => Cap::Pad(input),
    }
}

/// The pad's input a button picture inside the game's words stands for; Flipendo's hand is its button, B.
fn input_of(code: u16) -> Option<usize> {
    Some(match code {
        0x1701 => 0,
        0x1702 => 2,
        0x1703 | 0x1710 => 1,
        0x1704 => 3,
        0x1705 => 6,
        0x1706 => 7,
        0x1707 => 13,
        _ => return None,
    })
}

/// Draws a cap `h` tall about `at`; returns its width.
fn cap(p: &Painter, at: Pos2, h: f32, c: Cap, a: f32) -> f32 {
    let face = |t: Color32| fade(t, a * t.a() as f32 / 255.0);
    match c {
        Cap::Key(vk) if MOUSE.iter().any(|m| m.0 == vk) => {
            let icon = MOUSE.iter().find(|m| m.0 == vk).map_or(' ', |m| m.1);
            for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.5)] {
                mark(p, at + d * (h / 26.0), icon, h * 1.32, face(alpha(INK, 210)));
            }
            mark(p, at, icon, h * 1.32, face(PARCHMENT));
            h * 0.8
        }
        Cap::Key(vk) => {
            let label = vk_name(vk);
            let space = vk == 0x20;
            let mut size = h * 0.62;
            let measure = |size: f32| p.layout_no_wrap(label.clone(), FontId::new(size, strong()), face(PARCHMENT));
            let mut g = measure(size);
            if g.size().x > h * 1.7 {
                size *= h * 1.7 / g.size().x;
                g = measure(size);
            }
            let w = if space { h * 1.5 } else { (g.size().x + h * 0.5).max(h) };
            let r = Rect::from_center_size(at, vec2(w, h));
            // The side of the key, then its face a little higher
            p.rect_filled(r.translate(vec2(0.0, h * 0.1)), h * 0.2, face(alpha(INK, 235)));
            p.rect(
                r.with_max_y(r.bottom() - h * 0.05),
                h * 0.2,
                face(Color32::from_rgb(0x1B, 0x21, 0x3E)),
                Stroke::new((h * 0.05).max(1.0), face(GOLD_DEEP)),
                egui::StrokeKind::Inside,
            );
            let mid = at - vec2(0.0, h * 0.03);
            if space {
                mark(p, mid, SPACE, h * 1.25, face(PARCHMENT));
            } else {
                p.galley(mid - g.size() * 0.5, g, PARCHMENT);
            }
            w
        }
        // Its letter is small on it: a button stands taller than a key, and the grey ones taller still
        Cap::Pad(input) => pad_button(p, at, h * if input < 6 { 1.45 } else { 1.8 }, input, a),
    }
}

/// The console's letters were made for a television across the room. Ours are this much of them.
const SMALLER: f32 = 0.8;

/// The words and buttons in the size they are shown in. Lines that stand under one another shrink towards the side they
/// are set against, or the middle they are centred on, so a paragraph stays one; each keeps its height on the page.
fn smaller(o: &Overlay2d) -> (Vec<Words>, Vec<ButtonMark>) {
    let (mut words, mut buttons) = (o.words.clone(), o.buttons.clone());
    let mut parts: Vec<(u32, &mut Rect)> = (words.iter_mut().filter(|w| w.prompt == 0 && w.font == Face::Lines).map(|w| (w.line, &mut w.at)))
        .chain(buttons.iter_mut().map(|b| (b.line, &mut b.at)))
        .filter(|(line, r)| *line != 0 && r.is_finite())
        .collect();
    parts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.top().total_cmp(&b.1.top())));
    // Rows: how far each reaches, and its parts
    let mut rows: Vec<(Rect, u32, Vec<&mut Rect>)> = vec![];
    for (line, r) in parts {
        match rows.last_mut() {
            Some((all, of, row)) if *of == line && (r.center().y - all.center().y).abs() < 0.5 * all.height() => {
                *all = all.union(*r);
                row.push(r);
            }
            _ => rows.push((*r, line, vec![r])),
        }
    }
    let mut from = 0;
    while from < rows.len() {
        let follows = |a: &Rect, b: &Rect| {
            let step = (b.center().y - a.center().y) / a.height().max(1.0);
            (0.5..1.5).contains(&step) && a.x_range().intersects(b.x_range()) && (0.8..1.25).contains(&(b.height() / a.height().max(1.0)))
        };
        let to = (from + 1..rows.len()).find(|&i| !follows(&rows[i - 1].0, &rows[i].0)).unwrap_or(rows.len());
        let spread = |x: fn(&Rect) -> f32| {
            let xs = rows[from..to].iter().map(|r| x(&r.0));
            xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min)
        };
        let left = to - from > 1 && spread(|r| r.left()) < spread(|r| r.center().x);
        for (all, _, row) in &mut rows[from..to] {
            let hold = pos2(if left { all.left() } else { all.center().x }, all.center().y);
            for r in row {
                **r = Rect::from_min_max(hold + (r.min - hold) * SMALLER, hold + (r.max - hold) * SMALLER);
            }
        }
        from = to;
    }
    (words, buttons)
}

/// The size of our letters for the height of the game's.
const LINE_TO_SIZE: f32 = 1.0;

/// One run, filling the width the game gave it, so that what it centred or put in a column still stands so.
fn words(p: &Painter, place: Place, w: &Words) {
    let r = place.rect(w.at);
    let title = w.font != Face::Lines;
    let family = if title { display_bold() } else { strong() };
    let text = if title { w.text.trim().to_uppercase() } else { w.text.trim().to_owned() };
    let n = text.chars().count();
    if n == 0 || !r.is_finite() || r.height() < 1.0 {
        return;
    }
    let lay = |size: f32, spacing: f32| {
        let format = TextFormat { font_id: FontId::new(size, family.clone()), extra_letter_spacing: spacing, color: Color32::PLACEHOLDER, ..Default::default() };
        p.layout_job(LayoutJob::single_section(text.clone(), format))
    };
    let size = r.height() * LINE_TO_SIZE;
    let natural = lay(size, 0.0).size().x.max(1.0);
    // The game sets its lines 24 apart for boxes of 29: taller, an accented capital runs into the line above
    let size = size * (r.width() / natural).clamp(0.7, 0.9);
    let spare = r.width() - lay(size, 0.0).size().x;
    let g = lay(size, if n > 1 { (spare / (n - 1) as f32).clamp(-0.06 * size, 0.12 * size) } else { 0.0 });
    let at = r.center() - g.size() * 0.5;
    let u = place.unit();
    match w.edge {
        Edge::None => {}
        Edge::Shadow(c) => {
            p.galley(at + vec2(1.0, 1.0) * u, g.clone(), c);
        }
        Edge::Outline(c) => {
            for i in 0..12 {
                let (y, x) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                p.galley(at + vec2(x, y) * (1.1 * u), g.clone(), c);
            }
        }
    }
    let paint = w.font.paint();
    if paint.is_empty() {
        p.galley(at, g, w.color);
        return;
    }
    if w.font == Face::Gold {
        for i in 0..12 {
            let (y, x) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            p.galley(at + vec2(x, y) * u, g.clone(), fade(INK, w.color.a() as f32 / 255.0));
        }
    }
    // Shaded in strips, each the colour of its height on the letters
    const STRIPS: usize = 12;
    let (top, tall) = (at.y + 0.2 * g.size().y, 0.6 * g.size().y / STRIPS as f32);
    for i in 0..STRIPS {
        let t = i as f32 / (STRIPS - 1) as f32 * (paint.len() - 1) as f32;
        let k = (t as usize).min(paint.len() - 2);
        let c = egui::lerp(egui::Rgba::from(paint[k])..=egui::Rgba::from(paint[k + 1]), t - k as f32);
        let from = if i == 0 { f32::MIN } else { top + i as f32 * tall };
        let to = if i == STRIPS - 1 { f32::MAX } else { top + (i + 1) as f32 * tall };
        let strip = p.clip_rect().intersect(Rect::from_x_y_ranges(f32::MIN..=f32::MAX, from..=to));
        p.with_clip_rect(strip).galley(at, g.clone(), Color32::from(c * egui::Rgba::from(w.color)));
    }
}

#[derive(Default)]
pub struct HudView {
    chosen: usize,
    changed_at: f64,
}

impl HudView {
    pub fn draw(&mut self, p: &Painter, screen: Rect, o: &Overlay2d, s: &Settings, device: PromptDevice, now: f64) {
        let place = Place::new(screen, o);
        let u = place.unit();
        let (lines, buttons) = smaller(o);
        let draw_button = |b: &ButtonMark| {
            let mut r = place.rect(b.at);
            // Alone, L and R stand on the arrow whose page they turn, the inventory's or a book's; a key goes to its side
            let alone = matches!(b.code, 0x1705 | 0x1706) && !o.words.iter().any(|w| w.line == b.line);
            if alone && device == PromptDevice::KeyboardMouse {
                r = r.translate(vec2(0.0, if b.at.center().y < 310.0 { 16.0 } else { -14.0 } * u));
            }
            let a = b.alpha as f32 / 255.0;
            match input_of(b.code) {
                Some(1) if b.code == 0x1710 && device == PromptDevice::KeyboardMouse => {
                    cap(p, r.center(), r.height() * 0.78, Cap::Key(s.cast_key), a);
                }
                Some(input) => {
                    cap(p, r.center(), r.height() * 0.78, cap_for(s, device, input), a);
                }
                None => {}
            }
        };
        for w in lines.iter().filter(|w| w.line != 0 && (w.prompt == 0 || o.hud.is_none())) {
            words(p, place, w);
        }
        for b in buttons.iter().filter(|b| b.line != 0) {
            draw_button(b);
        }
        // The box sits over the page's words and under its own (`line == 0`), matching the game's draw order.
        if let Some((at, a)) = o.text_box {
            let k = (a as f32 / 127.0).clamp(0.0, 1.0);
            let r = place.rect(at).expand2(vec2(4.0 * u, 0.0));
            p.rect(r, 4.0 * u, fade(INK, 0.90 * k), Stroke::new(1.0 * u, fade(GOLD_DEEP, 0.55 * k)), egui::StrokeKind::Inside);
        }
        for w in lines.iter().filter(|w| w.line == 0 && (w.prompt == 0 || o.hud.is_none())) {
            words(p, place, w);
        }
        for b in buttons.iter().filter(|b| b.line == 0) {
            draw_button(b);
        }
        let Some(h) = o.hud else { return };
        if h.chosen != self.chosen {
            (self.chosen, self.changed_at) = (h.chosen, now);
        }
        let below = if h.in_match {
            place.picture.top() + 20.0 * place.unit()
        } else if device == PromptDevice::KeyboardMouse && !h.page && !h.broom {
            self.by_number(p, place, &h, s, now)
        } else {
            by_button(p, place, &h, s, device)
        };
        // What the buttons A and X do just now
        let mut at = pos2(place.picture.right() - 20.0 * u, below + 15.0 * u);
        for (prompt, input) in [(1, 0), (2, 2)] {
            let line: Vec<&str> = o.words.iter().filter(|w| w.prompt == prompt).map(|w| w.text.trim()).collect();
            if line.is_empty() {
                continue;
            }
            let a = o.words.iter().find(|w| w.prompt == prompt).map_or(1.0, |w| w.color.a() as f32 / 255.0);
            let size = 15.0 * u;
            for (d, c) in [(1.0 * u, fade(INK, 0.9 * a)), (0.0, fade(PARCHMENT, a))] {
                text(p, at + vec2(0.0, d), Align2::RIGHT_CENTER, line.join(" "), size, strong(), c);
            }
            let w = p.layout_no_wrap(line.join(" "), FontId::new(size, strong()), PARCHMENT).size().x;
            if s.show_prompts {
                let c = cap_for(s, device, input);
                let half = if matches!(c, Cap::Key(0x20) | Cap::Pad(_)) { 12.0 } else { 9.0 };
                cap(p, pos2(at.x - w - (7.0 + half) * u, at.y), if matches!(c, Cap::Pad(_)) { 19.0 } else { 15.0 } * u, c, a);
            }
            at.y += if device == PromptDevice::Gamepad { 30.0 } else { 21.0 } * u;
        }
    }

    /// Keys and mouse: the chosen spell large, all of them beside it under their numbers. Returns its lower end.
    fn by_number(&mut self, p: &Painter, place: Place, h: &Hud, s: &Settings, now: f64) -> f32 {
        let u = place.unit();
        let a = h.alpha as f32 / 255.0;
        let r = 28.0 * u;
        let mid = pos2(place.picture.right() - 20.0 * u - r, place.picture.top() + 20.0 * u + r);
        let chosen = THINGS.get(h.chosen).unwrap_or(&THINGS[0]);
        let fresh = 1.0 - ((now - self.changed_at) as f32 / 0.35).clamp(0.0, 1.0);
        draw_thing(p, mid, r, Some(chosen.sign), a, fresh);
        count(p, mid + vec2(r * 0.74, -r * 0.74), h, chosen.id, 13.0 * u, a);
        if s.show_prompts {
            cap(p, mid + vec2(-r * 0.84, r * 0.8), 19.0 * u, Cap::Key(s.cast_key), a);
        }
        let owned: Vec<usize> = (0..THINGS.len()).filter(|i| h.owned >> i & 1 == 1).collect();
        let small = 12.0 * u;
        if owned.len() > 1 {
            let mut x = mid.x - r - 20.0 * u - small;
            for &i in owned.iter().rev() {
                let at = pos2(x, mid.y - 5.0 * u);
                let on = i == h.chosen;
                draw_thing(p, at, small, Some(THINGS[i].sign), a * if on { 1.0 } else { 0.8 }, if on { 0.7 } else { 0.0 });
                count(p, at + vec2(small * 0.8, -small * 0.8), h, THINGS[i].id, 8.5 * u, a);
                let tag = at + vec2(0.0, small + 8.0 * u);
                for (d, c) in [(1.0 * u, fade(INK, 0.9 * a)), (0.0, fade(if on { GOLD_LIGHT } else { PARCHMENT_DIM }, a))] {
                    text(p, tag + vec2(0.0, d), Align2::CENTER_CENTER, vk_name(s.spell_keys[i]), 12.5 * u, strong(), c);
                }
                x -= 2.0 * small + 6.0 * u;
            }
        }
        // Its name for a moment, as it is chosen
        let shown = 1.0 - ((now - self.changed_at - 1.6) as f32 / 0.5).clamp(0.0, 1.0);
        let below = mid.y + r;
        if shown > 0.0 && self.changed_at > 0.0 {
            let at = pos2(place.picture.right() - 20.0 * u, below + 14.0 * u);
            for (d, c) in [(1.0 * u, fade(INK, 0.9 * a * shown)), (0.0, fade(GOLD_LIGHT, a * shown))] {
                text(p, at + vec2(0.0, d), Align2::RIGHT_CENTER, tr(s.ui_language, chosen.name.0, chosen.name.1), 14.0 * u, display_bold(), c);
            }
            return below + 18.0 * u * shown;
        }
        below
    }
}

/// How many are left of what is thrown.
fn count(p: &Painter, at: Pos2, h: &Hud, id: i32, size: f32, a: f32) {
    let n = match id {
        0x1001 => h.pellets,
        0x1003 => h.balloons,
        _ => return,
    };
    for (d, c) in [(size * 0.09, fade(INK, 0.95 * a)), (0.0, fade(GOLD_LIGHT, a))] {
        text(p, at + vec2(d, d), Align2::CENTER_CENTER, n, size, strong(), c);
    }
}

/// The pad's four buttons as they stand on it, each with what is on it: sizes and places are the game's own, only nearer
/// to the corner than a television let it come. Returns the lower end.
fn by_button(p: &Painter, place: Place, h: &Hud, s: &Settings, device: PromptDevice) -> f32 {
    let u = place.unit();
    let a = h.alpha as f32 / 255.0;
    let mid = pos2(place.picture.right() - 90.0 * u, place.picture.top() + 84.0 * u);
    // The input, where it is, its slot and where the sign in it stands, over the button's outer side
    for (input, at, slot) in [
        (0, vec2(0.0, 30.0), None),
        (2, vec2(-29.7, 0.0), Some((2, vec2(-53.0, -8.0)))),
        (1, vec2(29.7, 0.0), Some((0, vec2(53.0, -8.0)))),
        (3, vec2(0.0, -30.0), Some((1, vec2(-4.0, -50.0)))),
    ] {
        let id = slot.map_or(-1, |(i, _)| h.slots[i]);
        if s.show_prompts || (slot.is_some() && id < 0) {
            match cap_for(s, device, input) {
                Cap::Pad(input) => pad_button(p, mid + at * u, 40.0 * u, input, a),
                key => cap(p, mid + at * u, 19.0 * u, key, a),
            };
        }
        if let Some((_, to)) = slot.filter(|_| id >= 0) {
            draw_thing(p, mid + to * u, 18.0 * u, sign_of(id, h.broom), a, 0.0);
            count(p, mid + (to + vec2(14.0, -13.0)) * u, h, id, 12.0 * u, a);
        }
    }
    mid.y + 50.0 * u
}

pub fn thing_name(i: usize, l: UiLanguage) -> &'static str {
    THINGS.get(i).map_or("", |t| tr(l, t.name.0, t.name.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_is_drawn() {
        let of_ids = [0x1004, 0x1C, 0x13].map(|id| sign_of(id, false).unwrap());
        for sign in THINGS.iter().map(|t| t.sign).chain(of_ids).chain(PAD).chain([sign_of(0x1004, true).unwrap()]) {
            let rgba = rasterize(sign, 64, 64).expect("a drawing that can be read");
            assert!(rgba.chunks_exact(4).filter(|c| c[3] > 200).count() > 400, "{}", &sign[..120]);
        }
    }

    /// Brazilian Portuguese, and what else the game's texts are set with.
    #[test]
    fn our_faces_have_the_letters() {
        let ctx = egui::Context::default();
        configure_theme(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            ctx.fonts(|f| {
                for family in [strong(), display_bold()] {
                    for c in "ÁÀÂÃÉÊÍÓÔÕÚÜÇáàâãéêíóôõúüçºª“”‘’–—…0123456789".chars() {
                        assert!(f.has_glyph(&FontId::new(20.0, family.clone()), c), "{family:?} {c}");
                    }
                }
            });
        });
    }

    #[test]
    fn lines_shrink_about_the_side_they_are_set_against() {
        let line = |line: u32, x0: f32, x1: f32, y: f32| Words {
            text: "Lumos".into(),
            at: Rect::from_min_max(pos2(x0, y), pos2(x1, y + 29.0)),
            line,
            color: Color32::BLACK,
            edge: Edge::None,
            font: Face::Lines,
            prompt: 0,
        };
        let page = vec![
            line(1, 100.0, 300.0, 100.0), // a paragraph set against the left
            line(2, 100.0, 200.0, 124.0),
            line(3, 400.0, 600.0, 100.0), // one that is centred
            line(4, 450.0, 550.0, 124.0),
            line(0, 100.0, 200.0, 300.0), // has its size
        ];
        let (w, _) = smaller(&Overlay2d { words: page, ..Default::default() });
        let x: Vec<[f32; 2]> = w.iter().map(|w| [w.at.left().round(), w.at.right().round()]).collect();
        assert_eq!(x, [[100.0, 260.0], [100.0, 180.0], [420.0, 580.0], [460.0, 540.0], [100.0, 200.0]]);
        assert_eq!(w[0].at.center().y, 114.5);
    }

    #[test]
    fn text_box_draws_between_page_and_boxed_words() {
        let word = |line: u32, text: &str| Words {
            text: text.into(),
            at: Rect::from_min_max(pos2(120.0, 150.0), pos2(220.0, 174.0)),
            line,
            color: Color32::WHITE,
            edge: Edge::None,
            font: Face::Lines,
            prompt: 0,
        };
        let o = Overlay2d {
            words: vec![word(0, "Inside"), word(1, "Behind")],
            text_box: Some((Rect::from_min_max(pos2(110.0, 134.0), pos2(530.0, 346.0)), 127)),
            squeeze: 1.0,
            ..Default::default()
        };
        assert!(!Overlay2d { text_box: o.text_box, ..Default::default() }.is_empty());
        let ctx = egui::Context::default();
        configure_theme(&ctx);
        let mut shapes = vec![];
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "test".into()));
            let mut hud = HudView::default();
            hud.draw(&p, Rect::from_min_size(pos2(0.0, 0.0), vec2(640.0, 480.0)), &o, &Settings::default(), PromptDevice::KeyboardMouse, 0.0);
            ctx.graphics(|g| {
                shapes = g.get(egui::LayerId::new(egui::Order::Foreground, "test".into())).unwrap().all_entries().cloned().collect();
            });
        });
        let kind: Vec<&str> = shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                egui::Shape::Rect(_) => Some("BOX"),
                _ => None,
            })
            .collect();
        assert_eq!(kind, ["Behind", "BOX", "Inside"]);
    }
}
