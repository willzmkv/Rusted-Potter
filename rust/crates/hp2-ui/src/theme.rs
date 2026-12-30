//! The menu's look: midnight ink, the game's gold rails, and wand light.

use egui::{
    pos2, vec2, Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Mesh,
    Painter, Pos2, Rect, Shape, Stroke, Visuals,
};

pub const INK: Color32 = Color32::from_rgb(0x07, 0x09, 0x14);
pub const MIDNIGHT: Color32 = Color32::from_rgb(0x12, 0x17, 0x33);
/// The blue of the mist behind the game's own title.
pub const MIST: Color32 = Color32::from_rgb(0x3A, 0x3C, 0x9C);
pub const GOLD: Color32 = Color32::from_rgb(0xE6, 0xBF, 0x62);
pub const GOLD_DEEP: Color32 = Color32::from_rgb(0x8E, 0x65, 0x24);
pub const GOLD_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xEE, 0xB8);
pub const PARCHMENT: Color32 = Color32::from_rgb(0xF3, 0xEA, 0xD6);
pub const PARCHMENT_DIM: Color32 = Color32::from_rgb(0xBD, 0xB5, 0xA8);
pub const PARCHMENT_FAINT: Color32 = Color32::from_rgb(0x95, 0x91, 0x94);

pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

pub fn display_bold() -> FontFamily {
    FontFamily::Name("display-bold".into())
}

pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

pub fn configure_theme(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), FontData::from_static(bytes).into());
    };
    add("cinzel", include_bytes!("../assets/fonts/Cinzel-Regular.ttf"));
    add("cinzel-bold", include_bytes!("../assets/fonts/Cinzel-Bold.ttf"));
    add("crimson", include_bytes!("../assets/fonts/CrimsonText-Regular.ttf"));
    add("crimson-semibold", include_bytes!("../assets/fonts/CrimsonText-SemiBold.ttf"));
    add("icons", include_bytes!("../assets/fonts/RustedIcons.ttf"));
    fonts.families.insert(FontFamily::Name("icons".into()), vec!["icons".to_owned()]);
    // egui's own faces stay behind ours for the odd missing glyph.
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (family, face) in [
        (FontFamily::Proportional, "crimson"),
        (strong(), "crimson-semibold"),
        (display(), "cinzel"),
        (display_bold(), "cinzel-bold"),
    ] {
        let mut faces = vec![face.to_owned(), "crimson".to_owned()];
        faces.extend(fallback.iter().cloned());
        fonts.families.insert(family, faces);
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::dark();
    style.visuals.override_text_color = Some(PARCHMENT);
    style.visuals.widgets.inactive.bg_fill = GOLD_DEEP;
    style.visuals.widgets.hovered.bg_fill = GOLD;
    style.visuals.widgets.active.bg_fill = GOLD_LIGHT;
    style.visuals.extreme_bg_color = alpha(INK, 120);
    style.spacing.scroll.bar_width = 4.0;
    style.spacing.scroll.floating = false;
    style.spacing.scroll.foreground_color = false;
    style.spacing.scroll.bar_inner_margin = 12.0;
    ctx.set_style(style);
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// `t` from 0 to 1 as an opacity.
pub fn fade(c: Color32, t: f32) -> Color32 {
    alpha(c, (t.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn text(p: &Painter, at: Pos2, anchor: Align2, s: impl ToString, size: f32, family: FontFamily, c: Color32) -> Rect {
    p.text(at, anchor, s, FontId::new(size, family), c)
}

/// A quad shaded between its corners: left top, right top, right bottom, left bottom.
pub fn shaded(p: &Painter, r: Rect, c: [Color32; 4]) {
    let mut m = Mesh::default();
    for (at, c) in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].into_iter().zip(c) {
        m.colored_vertex(at, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

pub fn shade_down(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    shaded(p, r, [top, top, bottom, bottom]);
}

pub fn shade_across(p: &Painter, r: Rect, left: Color32, right: Color32) {
    shaded(p, r, [left, right, right, left]);
}

/// A soft round patch of light: `c` in the middle, nothing at the rim.
pub fn glow(p: &Painter, at: Pos2, radius: egui::Vec2, c: Color32) {
    const SIDES: u32 = 28;
    const RINGS: [(f32, f32); 3] = [(0.35, 0.72), (0.68, 0.24), (1.0, 0.0)];
    let mut m = Mesh::default();
    m.colored_vertex(at, c);
    for (r, a) in RINGS {
        for i in 0..SIDES {
            let (s, co) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(at + vec2(co * radius.x, s * radius.y) * r, c.gamma_multiply(a));
        }
    }
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        m.add_triangle(0, 1 + i, 1 + j);
        for ring in 0..RINGS.len() as u32 - 1 {
            let (a, b) = (1 + ring * SIDES, 1 + (ring + 1) * SIDES);
            m.add_triangle(a + i, b + i, b + j);
            m.add_triangle(a + i, b + j, a + j);
        }
    }
    p.add(Shape::mesh(m));
}

/// The four-pointed star the game's own lettering dots its i with.
pub fn star(p: &Painter, at: Pos2, r: f32, c: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(at, c);
    for i in 0..8 {
        let (s, co) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let d = if i % 2 == 1 { r * 0.24 } else if i % 4 == 0 { r * 0.72 } else { r };
        m.colored_vertex(at + vec2(co, s) * d, c);
    }
    for i in 0..8 {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
    }
    p.add(Shape::mesh(m));
}

/// A gold rail as in the frames around the game's loading and options screens: a lit edge over a darker body.
pub fn rail(p: &Painter, left: Pos2, right: f32, fade_ends: bool) {
    let ends = if fade_ends { ((right - left.x) * 0.18).min(140.0) } else { 0.0 };
    for (dy, h, c) in [(0.0, 1.0, GOLD_LIGHT), (1.0, 1.5, GOLD), (2.5, 1.0, GOLD_DEEP)] {
        let band = |a: f32, b: f32| Rect::from_min_max(pos2(a, left.y + dy), pos2(b, left.y + dy + h));
        p.rect_filled(band(left.x + ends, right - ends), 0.0, c);
        if fade_ends {
            shade_across(p, band(left.x, left.x + ends), Color32::TRANSPARENT, c);
            shade_across(p, band(right - ends, right), c, Color32::TRANSPARENT);
        }
    }
}

/// The chosen entry's frame: a double gold line with notched corners, and a spark of wand light that has run
/// `spark` (0 to 1) of the way round it.
pub fn gilt_frame(p: &Painter, r: Rect, strength: f32, spark: f32) {
    let n = 7.0;
    let outline = |r: Rect, n: f32| {
        vec![
            pos2(r.left() + n, r.top()),
            pos2(r.right() - n, r.top()),
            pos2(r.right(), r.top() + n),
            pos2(r.right(), r.bottom() - n),
            pos2(r.right() - n, r.bottom()),
            pos2(r.left() + n, r.bottom()),
            pos2(r.left(), r.bottom() - n),
            pos2(r.left(), r.top() + n),
        ]
    };
    let middle = r.center().x;
    let (edge, lit) = (fade(GOLD_DEEP, 0.05 * strength), fade(GOLD, 0.13 * strength));
    shade_across(p, Rect::from_min_max(r.min + vec2(n, 1.0), pos2(middle, r.bottom() - 1.0)), edge, lit);
    shade_across(p, Rect::from_min_max(pos2(middle, r.top() + 1.0), r.max - vec2(n, 1.0)), lit, edge);
    p.add(Shape::closed_line(outline(r, n), Stroke::new(1.5_f32, fade(GOLD, strength))));
    p.add(Shape::closed_line(outline(r.shrink(4.0), n - 2.0), Stroke::new(1.0_f32, fade(GOLD_DEEP, 0.8 * strength))));
    for x in [r.left(), r.right()] {
        star(p, pos2(x, r.center().y), 7.0, fade(GOLD_LIGHT, strength));
    }
    if spark < 1.0 {
        // From the left star, over the top and under the bottom at once, to the right star.
        let along = |t: f32, up: bool| {
            let (w, h) = (r.width(), r.height() * 0.5);
            let d = t * (w + 2.0 * h);
            let dir = if up { -1.0 } else { 1.0 };
            if d < h {
                pos2(r.left(), r.center().y + dir * d)
            } else if d < h + w {
                pos2(r.left() + d - h, r.center().y + dir * h)
            } else {
                pos2(r.right(), r.center().y + dir * (h - (d - h - w)))
            }
        };
        for up in [true, false] {
            for i in 0..24 {
                let (a, b) = (spark - i as f32 * 0.008, spark - (i + 1) as f32 * 0.008);
                if b > 0.0 {
                    let left = 1.0 - i as f32 / 24.0;
                    let c = fade(GOLD_LIGHT, left * (1.0 - spark * spark));
                    p.line_segment([along(a, up), along(b, up)], Stroke::new(1.0 + 2.0 * left, c));
                }
            }
            glow(p, along(spark, up), vec2(16.0, 16.0), fade(GOLD_LIGHT, 0.55 * (1.0 - spark)));
        }
    }
}

/// A corner flourish: a rail end curling into a star. `sx`, `sy` turn it into each corner.
pub fn flourish(p: &Painter, at: Pos2, size: f32, sx: f32, sy: f32, c: Color32) {
    let s = |x: f32, y: f32| at + vec2(x * sx, y * sy) * size;
    let curve = |a: Pos2, b: Pos2, d: Pos2, e: Pos2, w: f32| {
        p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [a, b, d, e],
            false,
            Color32::TRANSPARENT,
            Stroke::new(w, c),
        ));
    };
    curve(s(0.0, 1.0), s(0.0, 0.35), s(0.35, 0.0), s(1.0, 0.0), 1.6);
    curve(s(0.12, 0.78), s(0.62, 0.86), s(0.66, 0.34), s(0.36, 0.36), 1.1);
    curve(s(0.78, 0.12), s(0.86, 0.62), s(0.34, 0.66), s(0.36, 0.36), 1.1);
    star(p, s(0.36, 0.36), size * 0.16, c);
}

/// A cheap repeatable number in 0..1 for the `i`th mote's `k`th trait.
fn noise(i: u32, k: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h & 0xFFFF) as f32 / 65535.0
}

/// The title's blue mist, drifting.
pub fn mist(p: &Painter, r: Rect, time: f32, strength: f32) {
    for i in 0..9 {
        let n = |k| noise(i + 40, k);
        let sway = (time * (0.03 + 0.04 * n(0)) + n(1) * 6.3).sin();
        let at = pos2(
            r.left() + r.width() * (n(2) + 0.06 * sway),
            r.top() + r.height() * (0.1 + 0.75 * n(3) + 0.03 * (time * 0.05 + n(4) * 6.3).cos()),
        );
        let size = vec2(r.width() * (0.22 + 0.18 * n(5)), r.height() * (0.2 + 0.2 * n(6)));
        glow(p, at, size, fade(MIST, strength * (0.12 + 0.12 * n(7))));
    }
}

/// Wand dust: motes rising slowly, a few of them stars that twinkle.
pub fn dust(p: &Painter, r: Rect, time: f32, count: u32, strength: f32) {
    for i in 0..count {
        let n = |k| noise(i, k);
        let life = (n(0) + time * (0.010 + 0.022 * n(1))).fract();
        let x = r.left() + r.width() * (n(2) + 0.02 * (time * (0.2 + 0.3 * n(3)) + n(4) * 6.3).sin());
        let at = pos2(x, r.bottom() - r.height() * life);
        let twinkle = 0.55 + 0.45 * (time * (0.8 + 1.8 * n(5)) + n(6) * 6.3).sin();
        let a = strength * twinkle * (life * 6.0).min(1.0) * ((1.0 - life) * 3.0).min(1.0);
        if i % 7 == 0 {
            glow(p, at, vec2(13.0, 13.0), fade(GOLD, 0.35 * a));
            star(p, at, 4.0 + 4.0 * n(7), fade(GOLD_LIGHT, a));
        } else {
            p.circle_filled(at, 0.7 + 1.1 * n(7), fade(GOLD, 0.8 * a));
        }
    }
}

/// A key or pad button with what it does. Returns the width taken; drawn leftwards from `right`.
pub fn prompt(p: &Painter, right: Pos2, key: &str, label: &str, pad: bool) -> f32 {
    let l = text(p, right, Align2::RIGHT_CENTER, label, 19.0, FontFamily::Proportional, PARCHMENT);
    let tint = match key {
        "A" => Color32::from_rgb(0x2F, 0x8F, 0x3E),
        "B" => Color32::from_rgb(0xB4, 0x2B, 0x35),
        _ => MIDNIGHT,
    };
    let g = p.layout_no_wrap(key.to_owned(), FontId::new(15.0, strong()), PARCHMENT);
    let w = (g.size().x + 14.0).max(26.0);
    let cap = Rect::from_min_size(pos2(l.left() - 10.0 - w, right.y - 13.0), vec2(w, 26.0));
    p.rect(
        cap,
        if pad { 13.0 } else { 5.0 },
        if pad { tint } else { alpha(INK, 220) },
        Stroke::new(1.0_f32, GOLD_DEEP),
        egui::StrokeKind::Inside,
    );
    p.galley(cap.center() - g.size() * 0.5, g, PARCHMENT);
    right.x - cap.left()
}

/// The foot of the dark column: two scrolls meeting at a star.
pub fn tailpiece(p: &Painter, at: Pos2, size: f32, c: Color32) {
    for side in [-1.0, 1.0] {
        flourish(p, at + vec2(side * size * 1.15, 0.0), size, -side, -1.0, c);
        rail(p, at + vec2(if side < 0.0 { -size * 2.6 } else { size * 1.15 }, -1.0), at.x + if side < 0.0 { -size * 1.15 } else { size * 2.6 }, true);
    }
    star(p, at - vec2(0.0, size * 0.2), size * 0.3, GOLD);
}
