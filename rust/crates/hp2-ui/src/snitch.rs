//! The Snitch on the wing, drawn from willzmkv's model (tools/icons/relief/flying_snitch.py): one beat in 16 pictures.

use super::*;
use egui::{Mesh, Pos2, Shape, Stroke, Vec2};

const COLUMNS: usize = 4;
const FRAMES: usize = 16;
const ASPECT: f32 = 288.0 / 234.0;
/// The middle of the ball in each picture.
const BALL: Vec2 = vec2(0.5, 30.0 / 52.0);

const FLYING: &[u8] = include_bytes!("../assets/art/flying-snitch.png");
const LINES: &[u8] = include_bytes!("../assets/art/line-snitch.png");

#[derive(Default)]
pub(super) struct Snitch {
    flying: Option<TextureHandle>,
    lines: Option<TextureHandle>,
}

/// One of the pictures with its ball at `at`, turned by `tilt` about it.
fn draw(p: &Painter, sheet: &mut Option<TextureHandle>, png: &[u8], at: Pos2, width: f32, beats: f32, now: f64, tilt: f32, shown: f32) {
    let sheet = sheet.get_or_insert_with(|| {
        let art = resvg::tiny_skia::Pixmap::decode_png(png).expect("our own picture");
        let size = [art.width() as usize, art.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(size, art.data());
        p.ctx().load_texture("snitch", image, egui::TextureOptions::LINEAR)
    });
    let i = (now * beats as f64 * FRAMES as f64) as usize % FRAMES;
    let cell = vec2(1.0 / COLUMNS as f32, 1.0 / (FRAMES / COLUMNS) as f32);
    let from = pos2((i % COLUMNS) as f32 * cell.x, (i / COLUMNS) as f32 * cell.y);
    let size = vec2(width, width / ASPECT);
    let mut m = Mesh::with_texture(sheet.id());
    m.add_rect_with_uv(Rect::from_min_size(at - size * BALL, size), Rect::from_min_size(from, cell), fade(Color32::WHITE, shown));
    m.rotate(egui::emath::Rot2::from_angle(tilt), at);
    p.add(Shape::mesh(m));
}

impl Snitch {
    /// In thin gold lines, hovering about `at`: the ornament at the foot of the column.
    pub(super) fn hover(&mut self, p: &Painter, at: Pos2, now: f64) {
        let t = now as f32;
        let at = at + vec2(4.0 * (t * 0.7).sin(), 4.0 * (t * 1.9).sin());
        draw(p, &mut self.lines, LINES, at, 150.0, 1.5, now, 0.05 * (t * 0.7).cos(), 1.0);
    }

    /// Darting along over `tip`, the end of the loading line, with a thread of gold where it has just been.
    pub(super) fn fly(&mut self, p: &Painter, tip: Pos2, now: f64, shown: f32) {
        let way = |t: f32| vec2(14.0 * (t * 1.3).sin(), -42.0 + 13.0 * (t * 2.3).sin() + 5.0 * (t * 5.1).sin());
        let t = now as f32;
        const THREAD: usize = 28;
        let past = |i: usize| {
            let ago = i as f32 / THREAD as f32;
            tip + way(t - ago * 1.1) - vec2(130.0 * ago, 0.0)
        };
        for i in 0..THREAD {
            let left = 1.0 - i as f32 / THREAD as f32;
            p.line_segment([past(i), past(i + 1)], Stroke::new(0.6 + 1.6 * left, fade(GOLD, 0.6 * left * left * shown)));
        }
        let at = tip + way(t);
        // The nose goes up and down with the way
        let climb = (way(t + 0.05).y - way(t - 0.05).y) / 0.1;
        glow(p, at, vec2(60.0, 44.0), fade(GOLD, 0.26 * shown));
        draw(p, &mut self.flying, FLYING, at, 132.0, 3.0, now, (climb * 0.006).clamp(-0.35, 0.35), shown);
    }
}
