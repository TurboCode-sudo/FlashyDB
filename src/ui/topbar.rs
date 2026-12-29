use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Margin, Mesh, PointerButton, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Vec2, epaint::Vertex, pos2, vec2,
};

use crate::app::FlashyApp;
use crate::glass::{
    ButtonFace, accent_button, lerp_color, liquid_button, liquid_surface, paint_accent_glow,
    show_glass_box,
};
use crate::icons::Icon;
use crate::style::StyleId;
use crate::theme::{Palette, ThemeId, contrast_text, with_alpha};

#[inline]
fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn traffic_light_controls(ui: &mut egui::Ui) {
    let dot_d = 12.0;
    let gap = 8.0;
    let total_w = dot_d * 3.0 + gap * 2.0;
    let height = 22.0;

    let (cluster_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
    let cy = cluster_rect.center().y;

    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let is_light = !ui.visuals().dark_mode;

    let mut dot_rects = [Rect::NOTHING; 3];
    let mut responses = [None, None, None];
    for i in 0..3 {
        let cx = cluster_rect.left() + dot_d * 0.5 + i as f32 * (dot_d + gap);
        let r = Rect::from_center_size(pos2(cx, cy), Vec2::splat(dot_d));
        dot_rects[i] = r;
        let id = ui.scope_id().with(("traffic_light", i));
        let resp = ui.interact(r.expand(2.5), id, Sense::click());
        let label = [
            if maximized { "Restore" } else { "Maximize" },
            "Minimize",
            "Close",
        ][i];
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        responses[i] = Some(resp);
    }

    // Left-to-right: Green (Maximize/Restore), Yellow (Minimize), Red (Close).
    let active_colors = [
        Color32::from_rgb(0x28, 0xC8, 0x40),
        Color32::from_rgb(0xFE, 0xBC, 0x2E),
        Color32::from_rgb(0xFF, 0x5F, 0x57),
    ];
    let border_col = Color32::from_rgba_unmultiplied(0, 0, 0, if is_light { 38 } else { 70 });

    let painter = ui.painter();
    for i in 0..3 {
        let center = dot_rects[i].center();
        let r = dot_d * 0.5;
        painter.circle_filled(center, r, active_colors[i]);
        painter.circle_stroke(center, r, Stroke::new(0.6, border_col));
    }

    if responses[0].as_ref().is_some_and(|r| r.clicked()) {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
    if responses[1].as_ref().is_some_and(|r| r.clicked()) {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
    if responses[2].as_ref().is_some_and(|r| r.clicked()) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

fn toolbar_divider(ui: &mut egui::Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0, p.divider),
    );
}

fn paint_mini_wave(
    painter: &egui::Painter,
    rect: Rect,
    y_frac: f32,
    amp: f32,
    thickness: f32,
    freq: f32,
    phase: f32,
    color: Color32,
    peak_alpha: u8,
) {
    let segs = 32usize;
    let mut mesh = Mesh::default();
    let white_uv = egui::epaint::WHITE_UV;
    let c_zero = with_alpha(color, 0);
    let c_peak = with_alpha(color, peak_alpha);

    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let x = rect.left() + rect.width() * u;
        let wave_y = rect.top()
            + rect.height() * y_frac
            + (u * freq * std::f32::consts::TAU + phase).sin() * amp
            + (u * freq * 1.65 * std::f32::consts::TAU - phase * 0.7).cos() * (amp * 0.35);
        // Gentle horizontal fade only very slightly at extreme edges for extra silkiness
        let crest = c_peak;
        mesh.vertices.push(Vertex {
            pos: pos2(x, wave_y - thickness),
            uv: white_uv,
            color: c_zero,
        });
        mesh.vertices.push(Vertex {
            pos: pos2(x, wave_y),
            uv: white_uv,
            color: crest,
        });
        mesh.vertices.push(Vertex {
            pos: pos2(x, wave_y + thickness * 1.15),
            uv: white_uv,
            color: c_zero,
        });
    }

    for i in 0..segs as u32 {
        let a = i * 3;
        let b = (i + 1) * 3;
        mesh.indices.extend_from_slice(&[
            a,
            a + 1,
            b,
            b,
            a + 1,
            b + 1,
            a + 1,
            a + 2,
            b + 1,
            b + 1,
            a + 2,
            b + 2,
        ]);
    }

    painter.add(egui::Shape::mesh(mesh));
}

#[inline]
fn paint_pill_gloss(painter: &egui::Painter, rect: Rect, is_light: bool, boost: f32) {
    // Subtle top-half glossy gradient highlight strictly inset inside a 12px rounded pill.
    let inner = rect.shrink(1.2);
    let top_h = (inner.height() * 0.52).max(6.0);
    let top_rect = Rect::from_min_size(inner.left_top(), vec2(inner.width(), top_h));
    let top_cr = CornerRadius {
        nw: 11,
        ne: 11,
        sw: 4,
        se: 4,
    };
    let top_alpha = if is_light {
        (82.0 + 30.0 * boost).round() as u8
    } else {
        (22.0 + 16.0 * boost).round() as u8
    };
    painter.rect_filled(top_rect, top_cr, Color32::from_rgba_unmultiplied(255, 255, 255, top_alpha));

    // Delicate inner shading along the lower half for genuine convex pill depth.
    let bot_h = (inner.height() * 0.36).max(4.0);
    let bot_rect = Rect::from_min_size(
        pos2(inner.left(), inner.bottom() - bot_h),
        vec2(inner.width(), bot_h),
    );
    let bot_cr = CornerRadius {
        nw: 4,
        ne: 4,
        sw: 11,
        se: 11,
    };
    let bot_alpha = if is_light { 12 } else { 28 };
    painter.rect_filled(bot_rect, bot_cr, Color32::from_rgba_unmultiplied(0, 0, 0, bot_alpha));
}

fn toolbar_button(ui: &mut egui::Ui, label: &str, p: &Palette) -> egui::Response {
    let font = FontId::proportional(12.5);
    if p.liquid() {
        return liquid_button(ui, p, label, font, vec2(13.0, 6.5), ButtonFace::Neutral);
    }
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, p.text_primary);
    let pad_x = 13.0;
    let pad_y = 6.5;
    let width = galley.size().x + pad_x * 2.0;
    let height = (galley.size().y + pad_y * 2.0).max(30.0);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let id = resp.id;
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hover_t = ui
        .ctx()
        .animate_value_with_time(id.with("hover"), if resp.hovered() { 1.0 } else { 0.0 }, 0.16);
    let press_t = ui.ctx().animate_value_with_time(
        id.with("press"),
        if resp.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        0.09,
    );

    let draw_rect = rect.translate(vec2(0.0, 0.7 * press_t));
    let cr = CornerRadius::same(12);
    let painter = ui.painter();

    if hover_t > 0.01 {
        paint_accent_glow(painter, draw_rect, 12, p.accent, 0.22 * hover_t);
    }

    let base_fill = lerp_color(p.glass_fill, p.glass_fill_hover, hover_t);
    let fill = lerp_color(base_fill, with_alpha(p.accent_soft, 235), press_t * 0.45);
    let border = lerp_color(
        p.glass_border,
        with_alpha(p.accent, 115),
        hover_t.max(press_t * 0.8),
    );
    let text_color = lerp_color(p.text_primary, p.accent, press_t * 0.35);

    painter.rect_filled(draw_rect, cr, fill);
    paint_pill_gloss(painter, draw_rect, p.is_light, hover_t);
    painter.rect_stroke(draw_rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);

    let text_pos = pos2(
        draw_rect.center().x - galley.size().x * 0.5,
        draw_rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, text_color);

    resp
}

fn themes_trigger_button(
    ui: &mut egui::Ui,
    icons: &mut crate::icons::IconCache,
    p: &Palette,
    is_open: bool,
) -> egui::Response {
    let label_font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap("Themes".to_owned(), label_font, p.text_primary);
    let icon_size = 14.5;
    let dot_d = 7.0;
    let pad_x = 12.0;
    let pad_y = 6.5;
    let gap = 6.0;
    let width = pad_x + icon_size + gap + galley.size().x + gap + dot_d + pad_x;
    let height = (galley.size().y.max(icon_size) + pad_y * 2.0).max(30.0);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let resp = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Browse color themes");

    let id = egui::Id::unique("topbar_themes_trigger");
    let open_t = ui.ctx().animate_bool(id.with("open"), is_open);
    let hover_t = ui
        .ctx()
        .animate_value_with_time(id.with("hover"), if resp.hovered() { 1.0 } else { 0.0 }, 0.16);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Themes"));
    let painter = ui.painter();
    let draw_rect = if p.liquid() {
        liquid_surface(ui, p, &resp, rect, &ButtonFace::Neutral)
    } else {
        let press_t = ui.ctx().animate_value_with_time(
            id.with("press"),
            if resp.is_pointer_button_down_on() {
                1.0
            } else {
                0.0
            },
            0.09,
        );

        let draw_rect = rect.translate(vec2(0.0, 0.7 * press_t));
        let cr = CornerRadius::same(12);

        let glow_strength = (open_t * 0.44).max(hover_t * 0.24);
        if glow_strength > 0.01 {
            paint_accent_glow(painter, draw_rect, 12, p.accent, glow_strength);
        }

        let hover_fill = lerp_color(p.glass_fill, p.glass_fill_hover, hover_t);
        let base_fill = lerp_color(hover_fill, p.accent_soft, open_t);
        let fill = lerp_color(
            base_fill,
            with_alpha(p.glass_fill_hover, 235),
            press_t * 0.45,
        );
        let hover_border = lerp_color(p.glass_border, with_alpha(p.accent, 98), hover_t);
        let border = lerp_color(hover_border, with_alpha(p.accent, 148), open_t);

        painter.rect_filled(draw_rect, cr, fill);
        paint_pill_gloss(painter, draw_rect, p.is_light, hover_t.max(open_t));
        painter.rect_stroke(draw_rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);

        draw_rect
    };

    let mut x = draw_rect.left() + pad_x;
    let cy = draw_rect.center().y;

    let icon_color = lerp_color(p.text_secondary, p.accent, open_t.max(hover_t));
    let px = ((icon_size * ui.ctx().pixels_per_point()).ceil() as u32).clamp(16, 128);
    if let Some(tex) = icons.get(ui.ctx(), Icon::Palette, px, icon_color) {
        let icon_rect = Rect::from_center_size(pos2(x + icon_size * 0.5, cy), Vec2::splat(icon_size));
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    x += icon_size + gap;

    let text_pos = pos2(x, cy - galley.size().y * 0.5);
    painter.galley(text_pos, galley, p.text_primary);
    x += draw_rect.right() - pad_x - dot_d - x;

    let time = ui.ctx().input(|i| i.time) as f32;
    let pulse = if open_t > 0.01 {
        0.5 + 0.5 * (time * 3.0).sin()
    } else {
        0.0
    };
    let dot_center = pos2(x + dot_d * 0.5, cy);
    let halo_r = dot_d * 0.5 + 1.8 + 1.2 * hover_t.max(open_t) + 0.8 * pulse * open_t;
    let halo_a = lerp_f32(58.0, 112.0, open_t.max(hover_t * 0.65)).round() as u8;
    painter.circle_filled(dot_center, halo_r, with_alpha(p.accent, halo_a));
    painter.circle_filled(dot_center, dot_d * 0.5, p.accent);
    painter.circle_stroke(
        dot_center,
        dot_d * 0.5,
        Stroke::new(0.75, with_alpha(Color32::WHITE, if p.is_light { 160 } else { 95 })),
    );

    resp
}

fn paint_theme_preview_card(
    ui: &mut egui::Ui,
    theme: ThemeId,
    active_palette: &Palette,
    is_active: bool,
    card_size: Vec2,
) -> egui::Response {
    let tp = theme.palette();
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();

    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, is_active, theme.name())
    });
    if resp.gained_focus() {
        resp.scroll_to_me(None);
    }
    let card_id = egui::Id::unique(("theme_preview_card", theme.name()));
    let hover_t = ui
        .ctx()
        .animate_value_with_time(card_id.with("hover"), if hovered { 1.0 } else { 0.0 }, 0.16);
    let active_t = ui.ctx().animate_value_with_time(
        card_id.with("active"),
        if is_active { 1.0 } else { 0.0 },
        0.22,
    );
    let press_t = ui
        .ctx()
        .animate_value_with_time(card_id.with("press"), if pressed { 1.0 } else { 0.0 }, 0.09);

    let time = ui.ctx().input(|i| i.time) as f32;
    let pulse = if active_t > 0.01 {
        0.5 + 0.5 * (time * 3.2).sin()
    } else {
        0.0
    };

    // Smooth lift on hover and gentle press feedback.
    let lift = -2.0 * ease_out_cubic(hover_t) + 2.2 * press_t;
    let card_rect = rect.translate(vec2(0.0, lift));
    let cr = CornerRadius::same(active_palette.style.control_radius);
    let painter = ui.painter();

    let glow = (active_t * (0.50 + 0.14 * pulse)).max(hover_t * 0.30);
    if glow > 0.01 {
        paint_accent_glow(painter, card_rect, 12, tp.accent, glow);
    }

    // Card surface backing.
    let rest_bg = active_palette.glass_fill;
    let active_bg = with_alpha(tp.accent, if active_palette.is_light { 26 } else { 32 });
    let hover_bg = lerp_color(rest_bg, active_palette.glass_fill_hover, hover_t);
    let card_bg = lerp_color(hover_bg, active_bg, active_t);
    painter.rect_filled(card_rect, cr, card_bg);

    // Top mini live preview viewport.
    let label_strip_h = 28.0;
    let pad = 5.0;
    let preview_rect = Rect::from_min_max(
        pos2(card_rect.left() + pad, card_rect.top() + pad),
        pos2(card_rect.right() - pad, card_rect.bottom() - label_strip_h),
    );
    let preview_cr = CornerRadius::same(8);
    painter.rect_filled(preview_rect, preview_cr, tp.bg_base);

    let clipped = painter.with_clip_rect(preview_rect);
    let ph = preview_rect.height();
    let seed = (tp.mesh_a.r() as f32 * 0.031)
        + (tp.mesh_b.g() as f32 * 0.047)
        + (tp.mesh_c.b() as f32 * 0.023);
    let wave_t = time * 0.55;
    let alpha_a = if tp.is_light { 115 } else { 100 };
    let alpha_b = if tp.is_light { 105 } else { 90 };
    let alpha_c = if tp.is_light { 92 } else { 78 };

    paint_mini_wave(
        &clipped,
        preview_rect,
        0.30,
        ph * 0.14,
        ph * 0.34,
        0.85,
        seed + wave_t,
        tp.mesh_a,
        alpha_a,
    );
    paint_mini_wave(
        &clipped,
        preview_rect,
        0.58,
        ph * 0.16,
        ph * 0.36,
        1.05,
        seed * 1.4 - wave_t * 0.8 + 1.8,
        tp.mesh_b,
        alpha_b,
    );
    paint_mini_wave(
        &clipped,
        preview_rect,
        0.82,
        ph * 0.13,
        ph * 0.30,
        1.25,
        seed * 0.7 + wave_t * 1.1 + 3.4,
        tp.mesh_c,
        alpha_c,
    );

    // Mini Apple Liquid Glass card floating over the smooth flowing waves.
    let mini_rect = preview_rect.shrink2(vec2(10.0, 9.0));
    let mini_cr = CornerRadius::same(7);
    clipped.rect_filled(
        mini_rect.translate(vec2(0.0, 2.0)),
        mini_cr,
        Color32::from_rgba_unmultiplied(0, 0, 0, if tp.is_light { 22 } else { 68 }),
    );
    let mini_glass = if tp.is_light {
        Color32::from_rgba_unmultiplied(255, 255, 255, 162)
    } else {
        Color32::from_rgba_unmultiplied(245, 248, 255, 26)
    };
    clipped.rect_filled(mini_rect, mini_cr, mini_glass);
    // Delicate rounded inner specular rim
    clipped.rect_stroke(
        mini_rect.shrink(0.9),
        CornerRadius::same(6),
        Stroke::new(0.8, tp.glass_rim_inner),
        StrokeKind::Inside,
    );
    // Crisp hairline outer border
    clipped.rect_stroke(
        mini_rect,
        mini_cr,
        Stroke::new(0.85, tp.glass_border),
        StrokeKind::Inside,
    );

    // Mini accent button pill inside the floating glass card.
    let btn_rect = Rect::from_min_size(
        pos2(mini_rect.left() + 7.0, mini_rect.top() + 7.0),
        vec2(26.0, 9.0),
    );
    clipped.rect_filled(btn_rect, CornerRadius::same(4), tp.accent);

    // Subtle secondary chrome bar beside the accent pill.
    let hdr_bar = Rect::from_min_size(
        pos2(btn_rect.right() + 6.0, mini_rect.top() + 9.5),
        vec2((mini_rect.width() - 48.0).max(16.0), 3.5),
    );
    clipped.rect_filled(hdr_bar, CornerRadius::same(2), with_alpha(tp.text_muted, 110));

    // Three SQL syntax bars (keyword, string, number).
    let bar_y = mini_rect.top() + 23.0;
    let kw_rect = Rect::from_min_size(pos2(mini_rect.left() + 7.0, bar_y), vec2(26.0, 4.5));
    let str_rect = Rect::from_min_size(pos2(kw_rect.right() + 5.0, bar_y), vec2(34.0, 4.5));
    let num_rect = Rect::from_min_size(pos2(str_rect.right() + 5.0, bar_y), vec2(18.0, 4.5));
    let bar_cr = CornerRadius::same(2);
    clipped.rect_filled(kw_rect, bar_cr, tp.sql_kw);
    clipped.rect_filled(str_rect, bar_cr, tp.sql_str);
    clipped.rect_filled(num_rect, bar_cr, tp.sql_num);

    // Delicate second query hint line.
    let bar_y2 = bar_y + 8.0;
    if bar_y2 + 4.0 < mini_rect.bottom() - 3.0 {
        let t_rect = Rect::from_min_size(pos2(mini_rect.left() + 7.0, bar_y2), vec2(18.0, 3.2));
        let f_rect = Rect::from_min_size(pos2(t_rect.right() + 5.0, bar_y2), vec2(28.0, 3.2));
        clipped.rect_filled(t_rect, bar_cr, with_alpha(tp.sql_type, 175));
        clipped.rect_filled(f_rect, bar_cr, with_alpha(tp.sql_func, 155));
    }

    // Crisp inner border around preview viewport.
    painter.rect_stroke(
        preview_rect,
        preview_cr,
        Stroke::new(
            0.8,
            Color32::from_rgba_unmultiplied(
                255,
                255,
                255,
                if tp.is_light { 120 } else { 32 },
            ),
        ),
        StrokeKind::Inside,
    );

    // Bottom label strip: theme name + DARK / LIGHT micro-label.
    let strip_cy = card_rect.bottom() - label_strip_h * 0.5;
    let mode_text = if tp.is_light { "LIGHT" } else { "DARK" };
    let mode_font = FontId::proportional(8.5);
    let mode_color = lerp_color(
        active_palette.text_muted,
        contrast_text(tp.accent),
        active_t,
    );
    let mode_galley = painter.layout_no_wrap(mode_text.to_owned(), mode_font, mode_color);
    let badge_pad = vec2(5.0, 2.0);
    let badge_size = mode_galley.size() + badge_pad * 2.0;
    let badge_rect = Rect::from_min_size(
        pos2(
            card_rect.right() - 7.0 - badge_size.x,
            strip_cy - badge_size.y * 0.5,
        ),
        badge_size,
    );
    let badge_fill = lerp_color(
        with_alpha(
            active_palette.text_muted,
            if active_palette.is_light { 24 } else { 28 },
        ),
        tp.accent,
        active_t,
    );
    painter.rect_filled(badge_rect, CornerRadius::same(5), badge_fill);
    painter.galley(badge_rect.min + badge_pad, mode_galley, mode_color);

    let mut name_x = card_rect.left() + 8.0;
    if active_t > 0.01 {
        let dot_c = pos2(name_x + 3.0, strip_cy);
        let halo_r = 3.8 + 1.2 * pulse;
        painter.circle_filled(
            dot_c,
            halo_r * active_t,
            with_alpha(tp.accent, 68).gamma_multiply(active_t),
        );
        painter.circle_filled(dot_c, 2.6 * active_t, tp.accent.gamma_multiply(active_t));
        name_x += 10.0 * active_t;
    }

    let max_name_w = (badge_rect.left() - name_x - 5.0).max(24.0);
    let name_font = FontId::proportional(11.0);
    let name_color = lerp_color(
        active_palette.text_secondary,
        active_palette.text_primary,
        active_t.max(hover_t),
    );
    let mut name_galley = painter.layout_no_wrap(theme.name().to_owned(), name_font.clone(), name_color);
    if name_galley.size().x > max_name_w {
        let mut clipped_name = theme.name().to_owned();
        while !clipped_name.is_empty() {
            clipped_name.pop();
            let candidate = format!("{clipped_name}...");
            let g = painter.layout_no_wrap(candidate, name_font.clone(), name_color);
            if g.size().x <= max_name_w {
                name_galley = g;
                break;
            }
        }
    }
    let name_pos = pos2(name_x, strip_cy - name_galley.size().y * 0.5);
    painter.galley(name_pos, name_galley, name_color);

    // Outer card rim (glowing accent border fading smoothly for hover / active theme).
    let hover_border = lerp_color(
        active_palette.glass_border,
        with_alpha(tp.accent, 148),
        hover_t,
    );
    let border_color = lerp_color(
        hover_border,
        with_alpha(tp.accent, lerp_f32(215.0, 255.0, pulse).round() as u8),
        active_t,
    );
    let border_w = lerp_f32(1.0 + 0.2 * hover_t, 1.75, active_t);
    painter.rect_stroke(
        card_rect,
        cr,
        Stroke::new(border_w, border_color),
        StrokeKind::Inside,
    );

    resp
}

fn show_themes_popover(
    app: &mut FlashyApp,
    ctx: &egui::Context,
    p: &Palette,
    trigger_rect: Rect,
    is_open: bool,
    was_open_before_click: bool,
    popover_t: f32,
) {
    let open_id = egui::Id::unique("flashydb_themes_popover_open");
    let popover_id = egui::Id::unique("flashydb_themes_popover");

    let cols = 3usize;
    let card_w = 158.0;
    let card_h = 98.0;
    let gap = 10.0;
    let inner_grid_w = card_w * cols as f32 + gap * (cols - 1) as f32;
    let scrollbar_allowance = 10.0;
    let content_w = inner_grid_w + scrollbar_allowance;
    let popover_total_w = content_w + 32.0;

    let eased = ease_out_cubic(popover_t);
    let slide_offset_y = -12.0 * (1.0 - eased);

    let screen = ctx.content_rect();
    let max_x = (screen.right() - popover_total_w - 12.0).max(screen.left() + 12.0);
    let anchor_x = (trigger_rect.right() - popover_total_w).clamp(screen.left() + 12.0, max_x);
    let anchor_y = (trigger_rect.bottom() + 10.0)
        .min((screen.bottom() - 220.0).max(screen.top() + 12.0))
        + slide_offset_y;
    let max_scroll_h = (screen.bottom() - anchor_y - 96.0).clamp(200.0, 440.0);

    let mut should_close = false;

    let area_resp = egui::Area::new(popover_id)
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(anchor_x, anchor_y))
        .interactable(is_open)
        .show(ctx, |ui| {
            ui.multiply_opacity(eased);
            show_glass_box(ui, Margin::same(16), p, true, |ui| {
                ui.set_width(content_w);

                // Popover header
                ui.horizontal(|ui| {
                    app.icons.show(ui, Icon::Palette, 15.5, p.accent);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Themes")
                            .size(14.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(4.0);
                    let count_text = ThemeId::ALL.len().to_string();
                    let count_font = FontId::proportional(10.0);
                    let count_galley = ui
                        .painter()
                        .layout_no_wrap(count_text, count_font, p.text_secondary);
                    let cpad = vec2(6.5, 2.0);
                    let (crect, _) =
                        ui.allocate_exact_size(count_galley.size() + cpad * 2.0, Sense::hover());
                    ui.painter().rect_filled(
                        crect,
                        CornerRadius::same(99),
                        with_alpha(p.text_muted, if p.is_light { 30 } else { 36 }),
                    );
                    ui.painter().galley(crect.min + cpad, count_galley, p.text_secondary);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if app
                            .icons
                            .button(ui, Icon::X, 13.5, p.text_secondary, "Close")
                            .clicked()
                        {
                            should_close = true;
                        }
                    });
                });

                ui.add_space(8.0);
                let (div_rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().line_segment(
                    [div_rect.left_center(), div_rect.right_center()],
                    Stroke::new(1.0, p.divider),
                );
                ui.add_space(10.0);

                // Dynamic 3-column grid of live visual preview cards.
                ScrollArea::vertical()
                    .id_salt("themes_preview_grid")
                    .max_height(max_scroll_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        let light_themes: Vec<ThemeId> = ThemeId::ALL
                            .iter()
                            .copied()
                            .filter(|t| t.palette().is_light)
                            .collect();
                        let dark_themes: Vec<ThemeId> = ThemeId::ALL
                            .iter()
                            .copied()
                            .filter(|t| !t.palette().is_light)
                            .collect();

                        let sections = [("Light", &light_themes), ("Dark", &dark_themes)];
                        for (s_idx, (title, list)) in sections.iter().enumerate() {
                            if list.is_empty() {
                                continue;
                            }
                            if s_idx > 0 {
                                ui.add_space(4.0);
                                let (drect, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 1.0),
                                    Sense::hover(),
                                );
                                ui.painter().line_segment(
                                    [drect.left_center(), drect.right_center()],
                                    Stroke::new(1.0, p.divider),
                                );
                                ui.add_space(2.0);
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(*title)
                                        .size(11.0)
                                        .strong()
                                        .color(p.text_secondary),
                                );
                                let cnt = list.len().to_string();
                                let cnt_font = FontId::proportional(9.5);
                                let cnt_galley = ui
                                    .painter()
                                    .layout_no_wrap(cnt, cnt_font, p.text_muted);
                                let cpad = vec2(5.5, 1.5);
                                let (crect, _) = ui.allocate_exact_size(
                                    cnt_galley.size() + cpad * 2.0,
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    crect,
                                    CornerRadius::same(99),
                                    with_alpha(p.text_muted, if p.is_light { 24 } else { 30 }),
                                );
                                ui.painter().galley(crect.min + cpad, cnt_galley, p.text_muted);
                            });

                            for row in list.chunks(cols) {
                                ui.horizontal(|ui| {
                                    for &t in row {
                                        let is_active = app.session.theme == t;
                                        if paint_theme_preview_card(
                                            ui,
                                            t,
                                            p,
                                            is_active,
                                            Vec2::new(card_w, card_h),
                                        )
                                        .clicked()
                                        {
                                            app.session.theme = t;
                                            app.save_session_quiet();
                                        }
                                    }
                                });
                            }
                        }
                        ui.add_space(2.0);
                    });
            });
        });

    if is_open && was_open_before_click && !should_close {
        let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let clicked_outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer.interact_pos().is_some_and(|pos| {
                    !area_resp.response.rect.contains(pos) && !trigger_rect.contains(pos)
                })
        });
        if esc_pressed || clicked_outside {
            should_close = true;
        }
    }

    if should_close {
        ctx.data_mut(|d| d.insert_temp(open_id, false));
    }
}

pub fn show(app: &mut FlashyApp, ui: &mut egui::Ui) {
    let p = app.palette;
    let open_id = egui::Id::unique("flashydb_themes_popover_open");
    let rect_id = egui::Id::unique("flashydb_topbar_rect");
    let was_open = ui.ctx().data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let mut is_open = was_open;
    let mut themes_trigger_rect = Rect::NOTHING;

    let glass_resp = show_glass_box(ui, Margin::symmetric(16, 9), &p, false, |ui| {
        ui.set_width(ui.available_width());

        // Register frameless window drag & double-click maximize behind all buttons
        // so interactive controls created afterwards always win hit-testing.
        let drag_rect = ui
            .ctx()
            .data(|d| d.get_temp::<Rect>(rect_id))
            .unwrap_or_else(|| Rect::from_min_size(ui.cursor().left_top(), vec2(ui.available_width(), 34.0)));
        let drag_resp = ui.interact(
            drag_rect,
            egui::Id::unique("topbar_window_drag"),
            Sense::CLICK | Sense::DRAG,
        );
        if drag_resp.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag_resp.double_clicked() {
            let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }

        ui.horizontal(|ui| {
            // Brand lockup (theme-reactive SVG vector logo + wordmark)
            app.icons.show_logo(ui, 24.0, &p);
            ui.add_space(3.0);
            ui.label(
                RichText::new("FlashyDB")
                    .size(16.0)
                    .strong()
                    .color(p.text_primary),
            );

            ui.add_space(8.0);
            toolbar_divider(ui, &p);
            ui.add_space(8.0);

            if accent_button(ui, "New Connection", &p).clicked() {
                app.open_new_connection_dialog();
            }

            if toolbar_button(ui, "New Query", &p).clicked() {
                app.new_sql_tab(None, String::new());
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // macOS traffic light window controls at the far right edge
                traffic_light_controls(ui);
                ui.add_space(6.0);
                toolbar_divider(ui, &p);
                ui.add_space(6.0);

                // Console toggle with smoothly animated active pill glow
                let console_active = app.session.console_open;
                let console_t = ui.ctx().animate_value_with_time(
                    egui::Id::unique("topbar_console_active_anim"),
                    if console_active { 1.0 } else { 0.0 },
                    0.18,
                );
                let console_color = lerp_color(p.text_secondary, p.accent, console_t);
                if console_t > 0.01 {
                    let pill_size = 27.0;
                    let cy = ui.cursor().center().y;
                    let preview = Rect::from_min_size(
                        pos2(ui.cursor().right() - pill_size, cy - pill_size * 0.5),
                        Vec2::splat(pill_size),
                    );
                    paint_accent_glow(
                        ui.painter(),
                        preview,
                        p.style.tab_radius,
                        p.accent,
                        0.36 * console_t,
                    );
                    ui.painter().rect_filled(
                        preview,
                        CornerRadius::same(p.style.tab_radius),
                        p.accent_soft.gamma_multiply(console_t),
                    );
                    ui.painter().rect_stroke(
                        preview,
                        CornerRadius::same(p.style.tab_radius),
                        Stroke::new(
                            1.0,
                            with_alpha(p.accent, (112.0 * console_t).round() as u8),
                        ),
                        StrokeKind::Inside,
                    );
                }
                if app
                    .icons
                    .button(ui, Icon::Console, 16.0, console_color, "Toggle Log Console")
                    .clicked()
                {
                    app.session.console_open = !app.session.console_open;
                    app.save_session_quiet();
                }

                // Vault / Master Password button
                let lock_icon = if app.vault.has_master_password() {
                    Icon::Lock
                } else {
                    Icon::Unlock
                };
                let lock_color = if app.vault.is_locked() {
                    p.danger
                } else if app.vault.has_master_password() {
                    p.success
                } else {
                    p.text_secondary
                };
                if app
                    .icons
                    .button(ui, lock_icon, 16.0, lock_color, "Vault Security")
                    .clicked()
                {
                    app.vault_settings_open = true;
                    app.vault_pw_input.clear();
                    app.vault_pw_confirm.clear();
                    app.vault_error = None;
                }

                // Quick Save Session button
                if app
                    .icons
                    .button(ui, Icon::Save, 15.5, p.text_secondary, "Save Session")
                    .clicked()
                {
                    app.save_session_quiet();
                    app.push_log(crate::model::LogLevel::Info, "", "Session saved.", None, None);
                }

                ui.add_space(4.0);
                toolbar_divider(ui, &p);
                ui.add_space(4.0);

                let styles = toolbar_button(ui, "Styles", &p);
                egui::Popup::menu(&styles)
                    .gap(8.0)
                    .accessible_name("Styles")
                    .frame(egui::Frame::NONE)
                    .show(|ui| {
                        show_glass_box(ui, Margin::same(14), &p, true, |ui| {
                            ui.set_width(164.0);
                            for (style, name) in [
                                (StyleId::Standard, "Standard"),
                                (StyleId::LiquidGlass, "Liquid Glass"),
                            ] {
                                let choice = ui.radio_value(&mut app.session.style, style, name);
                                if choice.changed() {
                                    app.save_session_quiet();
                                }
                                if choice.clicked() {
                                    styles.request_focus();
                                    ui.close();
                                }
                            }
                        });
                    });

                // Theme preview grid
                let resp = themes_trigger_button(ui, &mut app.icons, &p, is_open);
                themes_trigger_rect = resp.rect;
                if resp.clicked() {
                    is_open = !is_open;
                    ui.ctx().data_mut(|d| d.insert_temp(open_id, is_open));
                }
            });
        });
    });

    ui.ctx()
        .data_mut(|d| d.insert_temp(rect_id, glass_resp.response.rect));

    let popover_t = ui.ctx().animate_value_with_time(
        egui::Id::unique("flashydb_themes_popover_anim"),
        if is_open { 1.0 } else { 0.0 },
        0.20,
    );
    if is_open || popover_t > 0.01 {
        show_themes_popover(
            app,
            ui.ctx(),
            &p,
            themes_trigger_rect,
            is_open,
            was_open,
            popover_t,
        );
    }
}
