//! The game's page of languages: its flags go round in a ring and wave, the chosen one in front.

use super::hud::rasterize;
use super::*;
use std::f32::consts::TAU;

/// By the game's number for the language: its own name, which of its countries is meant, and the flag.
const LANGUAGES: [(&str, &str, &str); 6] = [
    ("English", "United States", include_str!("../assets/flags/us.svg")),
    ("English", "United Kingdom", include_str!("../assets/flags/uk.svg")),
    ("Français", "", include_str!("../assets/flags/fr.svg")),
    ("Deutsch", "", include_str!("../assets/flags/de.svg")),
    ("Español", "", include_str!("../assets/flags/es.svg")),
    ("Italiano", "", include_str!("../assets/flags/it.svg")),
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
                    [240, 1080].map(|w| {
                        let size = [w as usize, w as usize * 2 / 3];
                        let rgba = rasterize(svg, w, w * 2 / 3).unwrap_or_else(|| vec![0; size[0] * size[1] * 4]);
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

        let mut ring: Vec<(f32, usize)> = (0..languages.len()).map(|i| ((way_round(front, i as f32, n) * TAU / n).cos(), i)).collect();
        ring.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut clicked = None;
        for (deep, i) in ring {
            let near = (deep + 1.0) * 0.5;
            let angle = way_round(front, i as f32, n) * TAU / n;
            let w = (area.width() * 0.46).min(area.height() * 0.98) * (0.3 + 0.7 * near.powf(1.8));
            let size = vec2(w, w * 2.0 / 3.0);
            let mid = pos2(
                area.center().x + angle.sin() * (area.width() * 0.5 - size.x * 0.42) * (0.66 + 0.45 * near).min(1.0),
                area.top() + area.height() * (0.17 + 0.38 * near),
            );
            let r = Rect::from_center_size(mid, size);
            let Some(textures) = languages.get(i).and_then(|l| cloth.get(*l)) else { continue };
            wave(&p, r, textures[(w > 200.0) as usize].id(), 0.42 + 0.58 * near, now as f32 + i as f32 * 1.7);
            // Those in front take the clicks of what they cover, as they come later
            if ui.interact(r, ui.id().with(("flag", i)), Sense::CLICK).clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }
}

/// The cloth in the wind, on a gilt pole: folds run from the pole to the loose end, growing, and catch the light.
fn wave(p: &Painter, r: Rect, texture: egui::TextureId, lit: f32, t: f32) {
    const ACROSS: usize = 28;
    const DOWN: usize = 10;
    let mut mesh = egui::Mesh::with_texture(texture);
    for y in 0..=DOWN {
        for x in 0..=ACROSS {
            let (u, v) = (x as f32 / ACROSS as f32, y as f32 / DOWN as f32);
            let fold = u * 7.5 + v * 0.9 - t * 3.6;
            let loose = 0.12 + 0.88 * u;
            let lift = (fold.sin() * 0.055 + (fold * 0.47 + 1.0).sin() * 0.03) * loose;
            let pull = (fold * 1.0 + 0.8).cos() * 0.016 * loose;
            let pos = pos2(r.left() + r.width() * (u * 0.97 + pull), r.top() + r.height() * (v + lift));
            let light = (0.80 + 0.20 * (fold + 0.6).cos() * loose.sqrt()) * lit;
            let c = (light.clamp(0.0, 1.0) * 255.0) as u8;
            mesh.vertices.push(egui::epaint::Vertex { pos, uv: pos2(u, v), color: Color32::from_rgb(c, c, (c as f32 * (0.96 + 0.04 * light)) as u8) });
        }
    }
    let row = ACROSS as u32 + 1;
    for y in 0..DOWN as u32 {
        for x in 0..ACROSS as u32 {
            let a = y * row + x;
            mesh.indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    let gold = |c: Color32| fade(INK, 1.0).lerp_to_gamma(c, lit);
    let pole = Rect::from_min_max(pos2(r.left() - r.width() * 0.016, r.top() - r.height() * 0.1), pos2(r.left() + r.width() * 0.004, r.bottom() + r.height() * 0.2));
    shade_across(p, pole, gold(GOLD_LIGHT), gold(GOLD_DEEP));
    p.add(mesh);
    star(p, pos2(pole.center().x, pole.top()), r.height() * 0.07, gold(GOLD_LIGHT));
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
            assert!(rasterize(svg, 60, 40).unwrap().chunks_exact(4).all(|c| c[3] == 255));
        }
    }
}
