use egui::{
    vec2, Align2, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Margin, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Visuals,
};
use hp2_config::Page;

// Nocturnal graphite + restrained brass-gold palette (WCAG >= 4.5:1 on text roles).
pub const SCRIM: Color32 = Color32::from_rgba_premultiplied(6, 7, 10, 184);
pub const SHELL_BG: Color32 = Color32::from_rgb(0x12, 0x15, 0x1B);
pub const SIDEBAR_BG: Color32 = Color32::from_rgb(0x0D, 0x10, 0x15);
pub const CONTROL_BG: Color32 = Color32::from_rgb(0x18, 0x1C, 0x24);
pub const CONTROL_HOVER: Color32 = Color32::from_rgb(0x22, 0x27, 0x33);
pub const ACTIVE_ROW: Color32 = Color32::from_rgb(0x1F, 0x22, 0x2A);
pub const ROW_FOCUS_FILL: Color32 = Color32::from_rgba_premultiplied(23, 19, 10, 26);

pub const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
pub const HAIRLINE_STRONG: Color32 = Color32::from_rgba_premultiplied(38, 38, 38, 38);
pub const ACCENT: Color32 = Color32::from_rgb(0xE2, 0xBD, 0x67);
pub const ACCENT_BORDER: Color32 = Color32::from_rgba_premultiplied(146, 122, 67, 165);
pub const ACCENT_SOFT: Color32 = Color32::from_rgba_premultiplied(30, 25, 14, 34);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xEC, 0xEF, 0xF4);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xA9, 0xB1, 0xBE);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x82, 0x8B, 0x9A);
pub const TEXT_ON_ACCENT: Color32 = Color32::from_rgb(0x12, 0x15, 0x1B);

pub const STATUS_OK: Color32 = Color32::from_rgb(0x7E, 0xC4, 0x9A);
pub const STATUS_DANGER: Color32 = Color32::from_rgb(0xDF, 0x7A, 0x7A);

pub const RADIUS_SHELL: f32 = 12.0;
pub const RADIUS_CONTROL: f32 = 6.0;
pub const RADIUS_KEYCAP: f32 = 4.0;
pub const SIDEBAR_WIDTH: f32 = 228.0;

pub fn configure_theme(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, paths) in [
        (
            "hp2-sans",
            &[
                "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
                "/usr/share/fonts/TTF/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ][..],
        ),
    ] {
        if let Some(bytes) = paths.iter().find_map(|p| std::fs::read(p).ok()) {
            fonts
                .font_data
                .insert(name.to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, name.to_owned());
        }
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(8.0, 4.0);
    style.spacing.button_padding = vec2(10.0, 6.0);
    style.spacing.slider_width = 152.0;
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.foreground_color = false;

    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(20.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(13.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(11.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        FontId::new(12.0, FontFamily::Monospace),
    );

    let mut v = Visuals::dark();
    v.panel_fill = SHELL_BG;
    v.window_fill = SHELL_BG;
    v.extreme_bg_color = SIDEBAR_BG;
    v.faint_bg_color = CONTROL_BG;
    v.window_stroke = Stroke::new(1.0_f32, HAIRLINE);
    v.window_corner_radius = CornerRadius::same(RADIUS_SHELL as u8);
    v.menu_corner_radius = CornerRadius::same(RADIUS_CONTROL as u8);
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 20,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
    };
    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT_BORDER);
    v.slider_trailing_fill = true;
    v.widgets.noninteractive.bg_fill = SHELL_BG;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x28, 0x2E, 0x3A);
    v.widgets.inactive.weak_bg_fill = CONTROL_BG;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE_STRONG);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_CONTROL as u8);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0x32, 0x39, 0x48);
    v.widgets.hovered.weak_bg_fill = CONTROL_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, HAIRLINE_STRONG);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_CONTROL as u8);
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACTIVE_ROW;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_BORDER);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.active.corner_radius = CornerRadius::same(RADIUS_CONTROL as u8);
    v.widgets.open.bg_fill = CONTROL_HOVER;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_BORDER);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.override_text_color = Some(TEXT_PRIMARY);
    v.handle_shape = egui::style::HandleShape::Circle;
    style.visuals = v;
    ctx.set_style(style);
}

/// Crisp geometric monogram mark (two nested diamond bevels echoing Chamber of Secrets crests).
pub fn draw_crest_mark(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.5;
    let outer = vec![
        Pos2::new(center.x, center.y - r),
        Pos2::new(center.x + r, center.y),
        Pos2::new(center.x, center.y + r),
        Pos2::new(center.x - r, center.y),
    ];
    painter.add(egui::Shape::closed_line(outer, Stroke::new(1.5_f32, color)));
    let ir = r * 0.48;
    let inner = vec![
        Pos2::new(center.x, center.y - ir),
        Pos2::new(center.x + ir, center.y),
        Pos2::new(center.x, center.y + ir),
        Pos2::new(center.x - ir, center.y),
    ];
    painter.add(egui::Shape::convex_polygon(inner, color, Stroke::NONE));
}

/// Consistent 16×16 1.5px stroke icons drawn with egui primitives (no emoji or glyphs).
pub fn draw_page_icon(painter: &Painter, rect: Rect, page: Page, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.5_f32, color);
    match page {
        Page::Graphics => {
            let screen = Rect::from_center_size(c + vec2(0.0, -1.5), vec2(12.5, 8.5));
            painter.rect_stroke(screen, 1.5, s, StrokeKind::Inside);
            painter.line_segment([c + vec2(-3.0, 5.0), c + vec2(3.0, 5.0)], s);
            painter.line_segment([c + vec2(0.0, 2.8), c + vec2(0.0, 5.0)], s);
        }
        Page::Audio => {
            let cone = vec![
                c + vec2(-5.5, -2.5),
                c + vec2(-2.5, -2.5),
                c + vec2(1.0, -5.0),
                c + vec2(1.0, 5.0),
                c + vec2(-2.5, 2.5),
                c + vec2(-5.5, 2.5),
            ];
            painter.add(egui::Shape::closed_line(cone, s));
            painter.line_segment([c + vec2(3.8, -2.5), c + vec2(3.8, 2.5)], s);
            painter.line_segment([c + vec2(6.0, -4.5), c + vec2(6.0, 4.5)], s);
        }
        Page::Controls => {
            let body = Rect::from_center_size(c, vec2(13.5, 8.5));
            painter.rect_stroke(body, 3.0, s, StrokeKind::Inside);
            // D-pad cross on left
            painter.line_segment([c + vec2(-4.2, 0.0), c + vec2(-1.4, 0.0)], s);
            painter.line_segment([c + vec2(-2.8, -1.4), c + vec2(-2.8, 1.4)], s);
            // Face buttons on right
            painter.circle_filled(c + vec2(2.6, -1.2), 1.0, color);
            painter.circle_filled(c + vec2(4.4, 0.9), 1.0, color);
        }
        Page::Gameplay => {
            let r = 6.0;
            let pts = vec![
                c + vec2(0.0, -r),
                c + vec2(r, 0.0),
                c + vec2(0.0, r),
                c + vec2(-r, 0.0),
            ];
            painter.add(egui::Shape::closed_line(pts, s));
            painter.circle_filled(c, 1.5, color);
        }
        Page::Accessibility => {
            painter.circle_stroke(c, 5.6, s);
            painter.circle_filled(c, 1.8, color);
            painter.line_segment([c + vec2(-2.8, 0.0), c + vec2(2.8, 0.0)], s);
        }
        Page::System => {
            for (y, kx) in [(-4.0, -2.0), (0.0, 2.5), (4.0, -0.5)] {
                painter.line_segment([c + vec2(-5.5, y), c + vec2(5.5, y)], s);
                painter.circle_filled(c + vec2(kx, y), 1.8, color);
            }
        }
    }
}

pub fn draw_action_icon(painter: &Painter, rect: Rect, is_quit: bool, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.5_f32, color);
    if is_quit {
        painter.line_segment([c + vec2(-4.5, -5.0), c + vec2(-4.5, 5.0)], s);
        painter.line_segment([c + vec2(-4.5, -5.0), c + vec2(0.5, -5.0)], s);
        painter.line_segment([c + vec2(-4.5, 5.0), c + vec2(0.5, 5.0)], s);
        painter.line_segment([c + vec2(-1.5, 0.0), c + vec2(5.0, 0.0)], s);
        painter.line_segment([c + vec2(2.2, -2.8), c + vec2(5.2, 0.0)], s);
        painter.line_segment([c + vec2(2.2, 2.8), c + vec2(5.2, 0.0)], s);
    } else {
        let tri = vec![
            c + vec2(-3.5, -4.8),
            c + vec2(4.8, 0.0),
            c + vec2(-3.5, 4.8),
        ];
        painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
    }
}

pub fn sidebar_nav_item(ui: &mut Ui, page: Page, label: &str, active: bool) -> Response {
    let desired = vec2(ui.available_width(), 36.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if active {
        ACCENT_SOFT
    } else if resp.hovered() {
        CONTROL_HOVER
    } else {
        Color32::TRANSPARENT
    };
    let border = if active {
        Stroke::new(1.0_f32, ACCENT_BORDER)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, HAIRLINE)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(rect, RADIUS_CONTROL, bg, border, StrokeKind::Inside);

    let fg = if active {
        ACCENT
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 20.0, rect.center().y), vec2(16.0, 16.0));
    draw_page_icon(ui.painter(), icon_rect, page, fg);
    ui.painter().text(
        Pos2::new(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.5, FontFamily::Proportional),
        if active { TEXT_PRIMARY } else { fg },
    );
    resp
}

pub fn sidebar_action_item(ui: &mut Ui, label: &str, is_quit: bool) -> Response {
    let desired = vec2(ui.available_width(), 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if resp.hovered() {
        if is_quit {
            Color32::from_rgba_unmultiplied(0xDF, 0x7A, 0x7A, 28)
        } else {
            CONTROL_HOVER
        }
    } else {
        Color32::TRANSPARENT
    };
    let border = if resp.hovered() {
        if is_quit {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xDF, 0x7A, 0x7A, 110))
        } else {
            Stroke::new(1.0_f32, HAIRLINE)
        }
    } else {
        Stroke::NONE
    };
    ui.painter().rect(rect, RADIUS_CONTROL, bg, border, StrokeKind::Inside);

    let fg = if is_quit {
        if resp.hovered() { STATUS_DANGER } else { TEXT_SECONDARY }
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 20.0, rect.center().y), vec2(15.0, 15.0));
    draw_action_icon(ui.painter(), icon_rect, is_quit, fg);
    ui.painter().text(
        Pos2::new(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.0, FontFamily::Proportional),
        fg,
    );
    resp
}

pub fn section_heading(ui: &mut Ui, title: &str, top_space: f32) {
    if top_space > 0.0 {
        ui.add_space(top_space);
    }
    ui.label(
        egui::RichText::new(title)
            .size(12.5)
            .color(ACCENT),
    );
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, HAIRLINE);
    ui.add_space(4.0);
}

/// Renders a single aligned settings row (label on left, control on right) with focus styling.
pub fn setting_row(
    ui: &mut Ui,
    label: &str,
    hint: Option<&str>,
    focused: bool,
    add_control: impl FnOnce(&mut Ui),
) -> Rect {
    let inner = egui::Frame::NONE
        .fill(if focused { ROW_FOCUS_FILL } else { Color32::TRANSPARENT })
        .stroke(if focused {
            Stroke::new(1.0_f32, ACCENT_BORDER)
        } else {
            Stroke::NONE
        })
        .corner_radius(CornerRadius::same(RADIUS_CONTROL as u8))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        egui::RichText::new(label)
                            .size(13.5)
                            .color(if focused { TEXT_PRIMARY } else { TEXT_PRIMARY }),
                    );
                    if let Some(h) = hint {
                        ui.label(
                            egui::RichText::new(h)
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    add_control(ui);
                });
            });
        });
    if focused {
        inner.response.scroll_to_me(Some(egui::Align::Center));
    }
    inner.response.rect
}

/// Renders a brass-gold track slider with a crisp right-aligned tabular numeric readout.
pub fn slider_control(
    ui: &mut Ui,
    val: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    suffix: &str,
) -> Response {
    // Runs inside `setting_row`'s right-to-left layout: allocate total box so the slider
    // pins cleanly to the right edge aligned with ComboBoxes and toggle switches.
    let track_w = 132.0;
    let val_w = 42.0;
    let gap = 10.0;
    let total_h = 20.0;
    let (full, _) = ui.allocate_exact_size(vec2(track_w + gap + val_w, total_h), Sense::hover());
    let track_rect_outer = Rect::from_min_size(full.min, vec2(track_w, total_h));
    let mut r = ui.interact(
        track_rect_outer,
        ui.make_persistent_id(format!("sld-{:.0}-{:.0}", full.left(), full.top())),
        Sense::click_and_drag(),
    );
    let min = *range.start() as f32;
    let max = *range.end() as f32;
    let span = (max - min).max(1.0);
    if r.dragged() || r.clicked() {
        if let Some(pos) = r.interact_pointer_pos() {
            let t = ((pos.x - (track_rect_outer.left() + 6.0)) / (track_w - 12.0)).clamp(0.0, 1.0);
            let next = (min + t * span).round() as u32;
            if next != *val {
                *val = next;
                r.mark_changed();
            }
        }
    }
    let t = ((*val as f32 - min) / span).clamp(0.0, 1.0);
    let cy = track_rect_outer.center().y;
    let x0 = track_rect_outer.left() + 6.0;
    let x1 = track_rect_outer.right() - 6.0;
    let kx = x0 + t * (x1 - x0);
    let bar = Rect::from_min_max(Pos2::new(x0, cy - 2.0), Pos2::new(x1, cy + 2.0));
    ui.painter()
        .rect_filled(bar, 2.0, Color32::from_rgb(0x2A, 0x30, 0x3C));
    if kx > x0 {
        let fill = Rect::from_min_max(Pos2::new(x0, cy - 2.0), Pos2::new(kx, cy + 2.0));
        ui.painter().rect_filled(fill, 2.0, ACCENT);
    }
    let knob_r = if r.hovered() || r.dragged() { 7.0 } else { 6.0 };
    ui.painter()
        .circle_filled(Pos2::new(kx, cy), knob_r, TEXT_PRIMARY);
    ui.painter()
        .circle_stroke(Pos2::new(kx, cy), knob_r, Stroke::new(1.0_f32, SHELL_BG));

    ui.painter().text(
        Pos2::new(full.right(), cy),
        Align2::RIGHT_CENTER,
        format!("{val}{suffix}"),
        FontId::new(12.0, FontFamily::Monospace),
        TEXT_PRIMARY,
    );
    r
}
pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> Response {
    let size = vec2(38.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let fill = if *on { ACCENT } else { CONTROL_BG };
    let border = if *on {
        Stroke::new(1.0_f32, ACCENT)
    } else {
        Stroke::new(1.0_f32, HAIRLINE_STRONG)
    };
    ui.painter().rect(rect, 10.0, fill, border, StrokeKind::Inside);
    let knob_x = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    let knob_color = if *on { TEXT_ON_ACCENT } else { TEXT_SECONDARY };
    ui.painter().circle_filled(Pos2::new(knob_x, rect.center().y), 6.5, knob_color);
    resp
}

pub fn keycap(ui: &mut Ui, key: &str, label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        egui::Frame::NONE
            .fill(CONTROL_HOVER)
            .stroke(Stroke::new(1.0_f32, HAIRLINE_STRONG))
            .corner_radius(CornerRadius::same(RADIUS_KEYCAP as u8))
            .inner_margin(Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(key)
                        .font(FontId::new(11.0, FontFamily::Monospace))
                        .color(TEXT_PRIMARY),
                );
            });
        ui.label(
            egui::RichText::new(label)
                .size(11.5)
                .color(TEXT_SECONDARY),
        );
    });
}
