//! The game's page of languages: its flags go round in a ring and wave, the chosen one in front.
//! The ring is seen as on the game's own page: from below, so that the near ones are higher, and leaning back.

use super::hud::rasterize;
use super::*;
use egui::Pos2;
use std::f32::consts::TAU;

/// The one language the game has no number for: its words are put over the English (`GameText::PtBr`).
pub const BRAZIL: usize = 6;

/// By the game's number for the language: its own name, which of its countries is meant, and the flag.
const LANGUAGES: [(&str, &str, &str); 7] = [
    ("English", "United States", include_str!("../assets/flags/us.svg")),
    ("English", "United Kingdom", include_str!("../assets/flags/uk.svg")),
    ("Français", "", include_str!("../assets/flags/fr.svg")),
    ("Deutsch", "", include_str!("../assets/flags/de.svg")),
    ("Español", "", include_str!("../assets/flags/es.svg")),
    ("Italiano", "", include_str!("../assets/flags/it.svg")),
    ("Português", "Brasil", include_str!("../assets/flags/br.svg")),
];

#[derive(Default)]
pub(super) struct Flags {
    /// Of each language, for the ones at the back and for the one in front.
    cloth: Vec<[TextureHandle; 2]>,
    /// The place in the ring that is in front, on its way to the chosen one's.
    front: f32,
    shown_at: f64,
}

/// The shorter way round from `from` to `to`, in a ring of `n`.
fn way_round(from: f32, to: f32, n: f32) -> f32 {
    (to - from + n * 0.5).rem_euclid(n) - n * 0.5
}

impl Flags {
    fn cloth(&mut self, ctx: &Context) -> &[[TextureHandle; 2]] {
        if self.cloth.is_empty() {
            self.cloth = LANGUAGES
                .map(|(.., svg)| {
                    [2, 9].map(|k| {
                        let (w, h) = (126 * k, 78 * k);
                        let size = [w as usize, h as usize];
                        let rgba = rasterize(svg, w, h).unwrap_or_else(|| vec![0; size[0] * size[1] * 4]);
                        ctx.load_texture("flag", ColorImage::from_rgba_premultiplied(size, &rgba), egui::TextureOptions::LINEAR)
                    })
                })
                .into();
        }
        &self.cloth
    }

    /// Draws the ring in `area`. Gives back the flag that was clicked.
    pub(super) fn ring(&mut self, ui: &mut Ui, area: Rect, languages: &[usize], at: usize, now: f64) -> Option<usize> {
        let n = languages.len() as f32;
        let p = ui.painter().clone();
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if now - self.shown_at > 0.5 {
            self.front = at as f32; // the page has just come up
        }
        self.shown_at = now;
        self.front = (self.front + way_round(self.front, at as f32, n) * (1.0 - (-dt * 9.0).exp())).rem_euclid(n);
        let front = self.front;
        let cloth = self.cloth(ui.ctx());

        let view = View::new(area);
        let mut ring: Vec<(f32, usize)> = (0..languages.len()).map(|i| ((way_round(front, i as f32, n) * TAU / n).cos(), i)).collect();
        ring.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut clicked = None;
        for (_, i) in ring {
            let Some(textures) = languages.get(i).and_then(|l| cloth.get(*l)) else { continue };
            let angle = way_round(front, i as f32, n) * TAU / n;
            let r = Rect::from_points(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(u, v)| view.at(angle, u, v, 0.0)));
            wave(&p, &view, angle, textures[(r.width() > 260.0) as usize].id(), now as f32 + i as f32 * 1.7);
            // Those in front take the clicks of what they cover, as they come later
            if ui.interact(r, ui.id().with(("flag", i)), Sense::CLICK).clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }
}

/// The game's camera on the ring, measured on its page of 640 by 360. The middle of the ring is 1 away from the eye.
struct View {
    mid: Pos2,
    scale: f32,
}

impl View {
    const RING: f32 = 0.583;
    const FOCUS: f32 = 241.0;
    const WIDE: f32 = 0.356;
    const ABOVE: f32 = 0.175;
    /// How far each flag leans back.
    const LEAN: f32 = 0.47;
    /// What the ring takes up, from the middle to each side, and above and below the eye.
    const SPAN: [f32; 3] = [256.0, 158.0, 14.0];

    fn new(area: Rect) -> Self {
        let [side, over, under] = Self::SPAN;
        let scale = (area.width() * 0.5 / side).min(area.height() / (over + under));
        Self { mid: pos2(area.center().x, area.center().y + (over - under) * 0.5 * scale), scale }
    }

    /// Where a point of the flag at `angle` is seen; `out` is how far the wind has it off the flat.
    fn at(&self, angle: f32, u: f32, v: f32, out: f32) -> Pos2 {
        let up = (0.5 - v) * Self::WIDE * 76.0 / 124.0;
        let (sin, cos) = Self::LEAN.sin_cos();
        let x = Self::RING * angle.sin() + (u - 0.5) * Self::WIDE;
        let y = Self::ABOVE + up * cos + out * sin;
        let z = 1.0 - Self::RING * angle.cos() + up * sin - out * cos;
        self.mid + vec2(x, -y) * (Self::FOCUS / z * self.scale)
    }
}

/// The cloth in the wind: broad folds that run along it, bright where they face the light and dark behind.
fn wave(p: &Painter, view: &View, angle: f32, texture: egui::TextureId, t: f32) {
    const ACROSS: usize = 40;
    const DOWN: usize = 12;
    let mut mesh = egui::Mesh::with_texture(texture);
    for y in 0..=DOWN {
        for x in 0..=ACROSS {
            let (u, v) = (x as f32 / ACROSS as f32, y as f32 / DOWN as f32);
            let fold = u * 4.4 + v * 0.35 - t * 2.4;
            let out = fold.sin() * 0.030 + (fold * 0.53 + 1.0).sin() * 0.012;
            let light = (0.98 + 0.62 * (fold + 0.5).cos()).clamp(0.3, 1.0);
            let c = (light * 255.0) as u8;
            mesh.vertices.push(egui::epaint::Vertex { pos: view.at(angle, u, v, out), uv: pos2(u, v), color: Color32::from_gray(c) });
        }
    }
    let row = ACROSS as u32 + 1;
    for y in 0..DOWN as u32 {
        for x in 0..ACROSS as u32 {
            let a = y * row + x;
            mesh.indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    p.add(mesh);
}

/// The language's own name, and its country where there are two of them.
pub(super) fn name(language: usize) -> (&'static str, &'static str) {
    LANGUAGES.get(language).map_or(("", ""), |l| (l.0, l.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_turns_the_shorter_way() {
        assert_eq!(way_round(0.0, 5.0, 6.0), -1.0);
        assert_eq!(way_round(5.0, 0.0, 6.0), 1.0);
        assert_eq!(way_round(1.0, 3.0, 6.0), 2.0);
    }

    #[test]
    fn every_flag_can_be_drawn() {
        for (.., svg) in LANGUAGES {
            let cloth = rasterize(svg, 126, 78).unwrap();
            let opaque = cloth.chunks_exact(4).filter(|c| c[3] == 255).count();
            assert_eq!(opaque, 124 * 76);
        }
    }
}
