use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
    pos2, vec2,
};

use crate::theme::{Palette, contrast_text, with_alpha};
use crate::water_shader::{WaterPanelParams, make_paint_callback};

/// Draws the live GPU-rendered liquid silk-wave backdrop across `rect`.
/// Calls [`paint_ambient_backdrop_rounded`] with `corner_radius = 0`.
#[allow(dead_code)]
pub fn paint_ambient_backdrop(painter: &Painter, rect: Rect, p: &Palette, time: f32) {
    paint_ambient_backdrop_rounded(painter, rect, p, time, 0);
}

/// Draws the live WGSL GPU liquid silk-wave backdrop inside `rect` (rounded by `corner_radius` px).
pub fn paint_ambient_backdrop_rounded(
    painter: &Painter,
    rect: Rect,
    p: &Palette,
    time: f32,
    corner_radius: u8,
) {
    let draw_rect = if corner_radius > 0 {
        rect.shrink(0.5)
    } else {
        rect
    };

    // Stash viewport rect and time so `show_glass_box` aligns refracted waves seamlessly.
    let (cursor_pos, cursor_speed, cursor_active, _) = painter.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::unique("flashydb_backdrop_state"), (draw_rect, time));
        d.get_temp::<(Pos2, f32, bool, f32)>(egui::Id::unique("flashydb_cursor_state"))
            .unwrap_or((draw_rect.center(), 0.0, false, time))
    });

    painter.add(make_paint_callback(WaterPanelParams {
        vp_rect: draw_rect,
        panel_rect: draw_rect,
        draw_rect,
        corner_radius: corner_radius as f32,
        time,
        mode: 0,
        optics: p.optics(false),
        is_light: p.is_light,
        bg_base: p.bg_base,
        mesh_a: p.mesh_a,
        mesh_b: p.mesh_b,
        mesh_c: p.mesh_c,
        accent: p.accent,
        bulge_pos: draw_rect.center(),
        bulge_strength: 0.0,
        ripple_origin: draw_rect.center(),
        ripple_age: 10.0,
        cursor_pos,
        cursor_speed,
        cursor_active,
        other_panels: [(Rect::NOTHING, 0.0); 4],
        other_panel_count: 0,
    }));
}

#[derive(Clone, Copy)]
struct DropletState {
    was_hovered: bool,
    last_hover_pos: Pos2,
    exit_time: f32,
    exit_pos: Pos2,
    smooth_bulge_pos: Pos2,
    smooth_strength: f32,
}

/// Computes the closest point on a rounded-rect boundary and its outward unit normal.
fn nearest_edge_point_and_normal(pos: Pos2, rect: Rect, r: f32) -> (Pos2, Vec2) {
    let r = r.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let inner = rect.shrink(r);
    let cx = pos.x.clamp(inner.left(), inner.right());
    let cy = pos.y.clamp(inner.top(), inner.bottom());
    let dx = pos.x - cx;
    let dy = pos.y - cy;
    let len = (dx * dx + dy * dy).sqrt();

    if len > 0.001 {
        let n = vec2(dx / len, dy / len);
        (pos2(cx, cy) + n * r, n)
    } else {
        let dl = pos.x - rect.left();
        let dr = rect.right() - pos.x;
        let dt = pos.y - rect.top();
        let db = rect.bottom() - pos.y;
        let m = dl.min(dr).min(dt).min(db);
        if (m - dl).abs() < 0.01 {
            (pos2(rect.left(), pos.y), vec2(-1.0, 0.0))
        } else if (m - dr).abs() < 0.01 {
            (pos2(rect.right(), pos.y), vec2(1.0, 0.0))
        } else if (m - dt).abs() < 0.01 {
            (pos2(pos.x, rect.top()), vec2(0.0, -1.0))
        } else {
            (pos2(pos.x, rect.bottom()), vec2(0.0, 1.0))
        }
    }
}


/// Paints a true 3D WGSL GPU water-drop / Apple Liquid Glass panel surface BEFORE drawing children.
/// - Non-modal panels register their rect/radius into the unified `mode: 3` multi-panel pass
///   rendered by `app.rs` so adjacent slabs fuse seamlessly with zero double borders or seams.
/// - Modal panels emit their own elevated `mode: 2` shader callback above everything.
pub fn show_glass_box<R>(
    ui: &mut egui::Ui,
    margin: egui::Margin,
    p: &Palette,
    modal: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let radius = p.style.panel_radius;
    let bg_idx = if modal {
        Some(ui.painter().add(egui::Shape::Noop))
    } else {
        None
    };
    let inner = egui::Frame::NONE
        .inner_margin(margin)
        .show(ui, add_contents);
    let rect = inner.response.rect;

    if rect.width() >= 2.0 && rect.height() >= 2.0 {
        let ctx = ui.ctx();
        if !modal {
            // Register this non-modal glass slab for the unified `mode: 3` shader pass.
            ctx.data_mut(|d| {
                let curr_key = egui::Id::unique("flashydb_panel_rects_curr");
                let mut curr = d
                    .get_temp::<Vec<(Rect, f32)>>(curr_key)
                    .unwrap_or_default();
                curr.push((rect, radius as f32));
                d.insert_temp(curr_key, curr);
            });
            return inner;
        }

        let (vp_rect, time) = ctx
            .data(|d| d.get_temp::<(Rect, f32)>(egui::Id::unique("flashydb_backdrop_state")))
            .unwrap_or_else(|| {
                let r = ctx.content_rect();
                let t = ctx.input(|i| i.time) as f32;
                (r, t)
            });

        let (cursor_pos, cursor_speed, cursor_active, _) = ctx
            .data(|d| {
                d.get_temp::<(Pos2, f32, bool, f32)>(egui::Id::unique("flashydb_cursor_state"))
            })
            .unwrap_or((vp_rect.center(), 0.0, false, time));

        // Interactive cursor droplet physics state (modal).
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let is_hovered = pointer_pos.is_some_and(|pos| rect.contains(pos));
        let drop_id = egui::Id::unique((
            "flashydb_drop",
            (rect.left().round() as i32) / 24,
            (rect.top().round() as i32) / 24,
            modal,
        ));
        let mut dstate = ctx
            .data(|d| d.get_temp::<DropletState>(drop_id))
            .unwrap_or(DropletState {
                was_hovered: is_hovered,
                last_hover_pos: rect.center(),
                exit_time: -10.0,
                exit_pos: rect.center(),
                smooth_bulge_pos: rect.center(),
                smooth_strength: 0.0,
            });

        if dstate.was_hovered && !is_hovered {
            let (edge_pt, _) =
                nearest_edge_point_and_normal(dstate.last_hover_pos, rect, radius as f32);
            dstate.exit_time = time;
            dstate.exit_pos = edge_pt;
        }
        if let Some(pos) = pointer_pos
            && is_hovered
        {
            dstate.last_hover_pos = pos;
        }

        let dt = time - dstate.exit_time;
        let (target_pos, target_strength, ripple_age) = if dt >= 0.0 && dt < 1.1 {
            let spring = (0.72 * (1.0 + (dt * 10.0).sin() * 0.22) * (-dt * 3.8).exp()).max(0.0);
            (dstate.exit_pos, spring, dt)
        } else if let Some(cur) = pointer_pos {
            let (edge_pt, _) = nearest_edge_point_and_normal(cur, rect, radius as f32);
            let dist = (cur - edge_pt).length();
            let max_d = if is_hovered { 22.0 } else { 26.0 };
            if dist < max_d {
                let s = (1.0 - dist / max_d).powi(2);
                (edge_pt, 0.18 + s * 0.34, 10.0)
            } else {
                (edge_pt, 0.0, 10.0)
            }
        } else {
            (dstate.smooth_bulge_pos, 0.0, 10.0)
        };

        let lerp_rate = 0.22;
        dstate.smooth_bulge_pos += (target_pos - dstate.smooth_bulge_pos) * lerp_rate;
        dstate.smooth_strength += (target_strength - dstate.smooth_strength) * lerp_rate;
        dstate.was_hovered = is_hovered;
        ctx.data_mut(|d| d.insert_temp(drop_id, dstate));

        let panel_rect = rect.expand(30.0).intersect(vp_rect);
        if panel_rect.width() >= 2.0
            && panel_rect.height() >= 2.0
            && let Some(idx) = bg_idx
        {
            let cb = make_paint_callback(WaterPanelParams {
                vp_rect,
                panel_rect,
                draw_rect: rect,
                corner_radius: radius as f32,
                time,
                mode: 2,
                optics: p.optics(true),
                is_light: p.is_light,
                bg_base: p.bg_base,
                mesh_a: p.mesh_a,
                mesh_b: p.mesh_b,
                mesh_c: p.mesh_c,
                accent: p.accent,
                bulge_pos: dstate.smooth_bulge_pos,
                bulge_strength: dstate.smooth_strength.clamp(0.0, 1.0),
                ripple_origin: dstate.exit_pos,
                ripple_age,
                cursor_pos,
                cursor_speed,
                cursor_active,
                other_panels: [(Rect::NOTHING, 0.0); 4],
                other_panel_count: 0,
            });
            // The window clips its contents to the panel, but its shadow extends past it.
            let mut painter = ui.painter().clone();
            painter.set_clip_rect(panel_rect);
            painter.set(idx, cb);
        }
    }

    inner
}

/// Optional soft outer glow halo for active/accented floating surfaces or controls.
pub fn paint_accent_glow(painter: &Painter, rect: Rect, radius: u8, color: Color32, strength: f32) {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.01 || rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    let layers: &[(f32, u8)] = &[(6.0, 14), (3.5, 22), (1.5, 32)];
    for &(expand, base_a) in layers {
        let a = (base_a as f32 * s).round() as u8;
        if a == 0 {
            continue;
        }
        painter.rect_filled(
            rect.expand(expand),
            CornerRadius::same(radius.saturating_add(expand.round() as u8)),
            with_alpha(color, a),
        );
    }
}

/// Paints a small Apple Liquid Glass pill/chip badge.
pub fn glass_chip(ui: &mut egui::Ui, label: &str, color: Color32, p: &Palette) {
    let font = egui::FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let pad = Vec2::new(8.5, 3.0);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let cr = CornerRadius::same(99);
    let fill_alpha = if p.liquid() {
        20
    } else if p.is_light {
        30
    } else {
        38
    };
    let border_alpha = if p.is_light { 86 } else { 92 };
    let inner_rim_alpha = if p.is_light { 96 } else { 30 };
    ui.painter().rect_filled(rect, cr, with_alpha(color, fill_alpha));
    ui.painter().rect_stroke(
        rect.shrink(1.0),
        cr,
        Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, inner_rim_alpha),
        ),
        StrokeKind::Inside,
    );
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(1.0, with_alpha(color, border_alpha)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, color);
}

/// Primary glossy accent pill button (12px rounded corners, smooth animated hover glow & press feedback).
pub fn accent_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    if p.liquid() {
        return liquid_button(
            ui,
            p,
            text,
            egui::FontId::proportional(13.0),
            vec2(15.0, 6.5),
            ButtonFace::Primary(p.accent),
        );
    }
    glossy_pill_button(ui, text, p.accent, "accent_btn")
}

/// Antagonistic/destructive glossy pill button (12px rounded corners, using `p.danger`).
#[allow(dead_code)]
pub fn danger_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    if p.liquid() {
        return liquid_button(
            ui,
            p,
            text,
            egui::FontId::proportional(13.0),
            vec2(15.0, 6.5),
            ButtonFace::Primary(p.danger),
        );
    }
    glossy_pill_button(ui, text, p.danger, "danger_btn")
}

/// Neutral frosted Apple Liquid Glass pill button (12px rounded corners, smooth hover/press feedback).
#[allow(dead_code)]
pub fn glass_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, p.text_primary);
    let pad = Vec2::new(14.0, 6.5);
    let size = galley.size() + pad * 2.0;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, resp.enabled(), text));
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    const RADIUS: u8 = 12;
    let cr = CornerRadius::same(RADIUS);

    let ctx = ui.ctx();
    let hover = ctx.animate_value_with_time(
        resp.id.with("glass_btn_hover"),
        if resp.hovered() { 1.0 } else { 0.0 },
        0.16,
    );
    let press = ctx.animate_value_with_time(
        resp.id.with("glass_btn_press"),
        if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
        0.08,
    );

    let draw_rect = rect.shrink(press * 0.6).translate(vec2(0.0, press * 0.8));
    let painter = ui.painter();

    let fill = lerp_color(
        p.glass_fill,
        p.glass_fill_hover,
        (hover * 0.9 + press * 0.25).min(1.0),
    );
    painter.rect_filled(draw_rect, cr, fill);

    let border_col = lerp_color(p.glass_border, p.glass_rim_top, hover * 0.75);
    painter.rect_stroke(draw_rect, cr, Stroke::new(1.0, border_col), StrokeKind::Inside);

    let inner_rim_a = if p.is_light { 120.0 } else { 36.0 } * (0.85 + hover * 0.35);
    painter.rect_stroke(
        draw_rect.shrink(1.0),
        CornerRadius::same(RADIUS.saturating_sub(1)),
        Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(
                255,
                255,
                255,
                inner_rim_a.clamp(0.0, 255.0).round() as u8,
            ),
        ),
        StrokeKind::Inside,
    );

    let text_pos = draw_rect.center() - galley.size() * 0.5;
    painter.galley(text_pos, galley, p.text_primary);
    resp
}

fn glossy_pill_button(
    ui: &mut egui::Ui,
    text: &str,
    base_color: Color32,
    id_tag: &str,
) -> egui::Response {
    let fg = contrast_text(base_color);
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let pad = Vec2::new(15.0, 6.5);
    let size = galley.size() + pad * 2.0;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, resp.enabled(), text));
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    const RADIUS: u8 = 12;
    let cr = CornerRadius::same(RADIUS);

    let ctx = ui.ctx();
    let hover = ctx.animate_value_with_time(
        resp.id.with((id_tag, "hover")),
        if resp.hovered() { 1.0 } else { 0.0 },
        0.16,
    );
    let press = ctx.animate_value_with_time(
        resp.id.with((id_tag, "press")),
        if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
        0.08,
    );

    let draw_rect = rect.shrink(press * 0.7).translate(vec2(0.0, press * 0.8));
    let painter = ui.painter();

    let glow_strength = (hover * (1.0 - press * 0.55) * 0.84).clamp(0.0, 1.0);
    if glow_strength > 0.01 {
        paint_accent_glow(painter, draw_rect, RADIUS, base_color, glow_strength);
    }

    let deep_col = lerp_color(base_color, Color32::BLACK, 0.12);
    let base_fill = with_alpha(deep_col, 232);
    let hover_fill = with_alpha(lerp_color(base_color, Color32::WHITE, 0.06), 244);
    let press_fill = with_alpha(lerp_color(deep_col, Color32::BLACK, 0.08), 252);
    let fill = lerp_color(lerp_color(base_fill, hover_fill, hover), press_fill, press);
    painter.rect_filled(draw_rect, cr, fill);

    let rim_col = if fg == Color32::WHITE {
        Color32::WHITE
    } else {
        Color32::from_rgb(15, 23, 42)
    };
    let rim_alpha = (60.0 + hover * 44.0 - press * 18.0)
        .clamp(0.0, 255.0)
        .round() as u8;
    painter.rect_stroke(
        draw_rect,
        cr,
        Stroke::new(1.0, with_alpha(rim_col, rim_alpha)),
        StrokeKind::Inside,
    );

    let text_pos = draw_rect.center() - galley.size() * 0.5;
    painter.galley(text_pos, galley, fg);
    resp
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub fn paint_gloss_top(painter: &egui::Painter, rect: egui::Rect, r: u8, alpha: u8) {
    if alpha == 0 || rect.height() < 6.0 || rect.width() < 6.0 {
        return;
    }
    let inner = rect.shrink(1.0);
    let top_rect = egui::Rect::from_min_max(inner.min, pos2(inner.max.x, inner.center().y + 1.0));
    let cr = CornerRadius {
        nw: r.saturating_sub(1),
        ne: r.saturating_sub(1),
        sw: 3,
        se: 3,
    };
    painter.rect_filled(
        top_rect,
        cr,
        Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
    );
}

pub enum ButtonFace {
    Neutral,
    Tinted(Color32),
    Primary(Color32),
    Segment(bool),
}

/// Shared by the custom controls. Animate only the paint, keeping hit boxes stable.
pub fn liquid_button(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    font: egui::FontId,
    pad: Vec2,
    face: ButtonFace,
) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, p.text_primary);
    let (rect, response) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    response.widget_info(|| match face {
        ButtonFace::Segment(active) => {
            egui::WidgetInfo::selected(egui::Role::RadioButton, response.enabled(), active, label)
        }
        _ => egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), label),
    });
    let rect = liquid_surface(ui, p, &response, rect, &face);
    let fg = match face {
        ButtonFace::Primary(color) => contrast_text(color),
        ButtonFace::Tinted(color) => color,
        ButtonFace::Segment(false) => p.text_secondary,
        _ => p.text_primary,
    };
    ui.painter()
        .galley_with_override_text_color(rect.center() - galley.size() * 0.5, galley, fg);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn liquid_surface(
    ui: &egui::Ui,
    p: &Palette,
    response: &egui::Response,
    rect: Rect,
    face: &ButtonFace,
) -> Rect {
    let ctx = ui.ctx();
    let hover = ctx.animate_bool_with_time(
        response.id.with("light"),
        response.hovered() || response.has_focus(),
        p.style.hover_time,
    );
    let press = ctx.animate_bool_with_time(
        response.id.with("pressure"),
        response.is_pointer_button_down_on(),
        crate::style::StyleTokens::PRESS_TIME,
    );
    let rect = rect.shrink(press * 0.65).translate(vec2(0.0, press * 0.7));
    let radius = p
        .style
        .control_radius
        .min((rect.height() / 2.0).round() as u8)
        .max(1);
    let painter = ui.painter();
    let mut strength = 1.0;
    let fill = match *face {
        ButtonFace::Neutral => p
            .glass_fill
            .lerp_to_gamma(p.glass_fill_hover, hover)
            .lerp_to_gamma(p.accent_soft, press),
        ButtonFace::Tinted(color) => with_alpha(color, (19.0 + 13.0 * hover + 8.0 * press) as u8),
        ButtonFace::Primary(color) => color,
        ButtonFace::Segment(active) => {
            let t = ctx.animate_bool(response.id.with("selected"), active);
            strength = t.max(hover * 0.65);
            p.glass_fill_hover
                .lerp_to_gamma(p.accent_soft, t)
                .gamma_multiply(strength)
        }
    };
    if strength < 0.01 {
        return rect;
    }
    let mut shadow = p.shadow(2, 6);
    shadow.color = shadow
        .color
        .gamma_multiply(strength * (0.46 + 0.24 * hover) * (1.0 - press));
    painter.add(shadow.as_shape(rect, radius));
    painter.rect_filled(rect, radius, fill);
    let edge = p
        .glass_border
        .lerp_to_gamma(with_alpha(p.accent, 160), hover);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, edge.gamma_multiply(strength)),
        StrokeKind::Inside,
    );
    let inset = rect.shrink(1.0);
    let inner = p.glass_rim_inner.gamma_multiply(strength);
    painter.rect_stroke(
        inset,
        radius - 1,
        Stroke::new(1.0, inner),
        StrokeKind::Inside,
    );
    let top = Rect::from_min_max(
        rect.min,
        pos2(rect.right(), rect.top() + rect.height() * 0.32),
    );
    let glint = p
        .glass_rim_top
        .gamma_multiply(strength * (0.72 + 0.24 * hover - 0.36 * press));
    painter.with_clip_rect(top).rect_stroke(
        inset,
        radius - 1,
        Stroke::new(1.0, glint),
        StrokeKind::Inside,
    );
    rect
}
