use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Mesh, Painter, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2, pos2, vec2,
};

use crate::theme::{Palette, with_alpha};

/// Draws the ambient multi-hue liquid glass backdrop mesh behind all panels.
/// Built 100% with epaint meshes so Windows 10/11 and Fedora Linux render identically.
pub fn paint_ambient_backdrop(painter: &Painter, rect: Rect, p: &Palette) {
    painter.rect_filled(rect, 0.0, p.bg_base);

    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    let span = w.max(h);

    let alpha_main = if p.is_light { 88 } else { 78 };
    let alpha_mid = if p.is_light { 66 } else { 56 };
    let alpha_soft = if p.is_light { 46 } else { 36 };
    let alpha_counter = if p.is_light { 34 } else { 28 };

    // Layered multi-ring Gaussian radial glows so colorless frosted glass picks up
    // rich, uneven ambient color in both light and dark themes.
    paint_radial_glow(
        painter,
        pos2(rect.left() + w * 0.10, rect.top() + h * 0.06),
        span * 0.60,
        with_alpha(p.mesh_a, alpha_main),
    );
    paint_radial_glow(
        painter,
        pos2(rect.left() + w * 0.90, rect.top() + h * 0.14),
        span * 0.54,
        with_alpha(p.mesh_b, alpha_main),
    );
    paint_radial_glow(
        painter,
        pos2(rect.left() + w * 0.58, rect.top() + h * 0.95),
        span * 0.62,
        with_alpha(p.mesh_c, alpha_mid),
    );
    paint_radial_glow(
        painter,
        pos2(rect.left() + w * 0.16, rect.top() + h * 0.84),
        span * 0.46,
        with_alpha(p.mesh_b, alpha_soft),
    );
    // Secondary counter-glow anchors for smooth cross-canvas depth behind side & center panels.
    paint_radial_glow(
        painter,
        pos2(rect.left() + w * 0.46, rect.top() + h * 0.24),
        span * 0.38,
        with_alpha(p.mesh_c, alpha_counter),
    );
    paint_radial_glow(
        painter,
        pos2(rect.left() + w * 0.86, rect.top() + h * 0.72),
        span * 0.40,
        with_alpha(p.mesh_a, alpha_counter),
    );

    // Subtle upper atmospheric catchlight for luminous floating topbar depth.
    paint_radial_glow(
        painter,
        pos2(rect.left() + w * 0.50, rect.top() - h * 0.06),
        span * 0.48,
        Color32::from_rgba_unmultiplied(255, 255, 255, if p.is_light { 72 } else { 14 }),
    );

    // Delicate diagonal satin sheen for depth without washing out contrast.
    let sheen_hi = if p.is_light {
        Color32::from_rgba_unmultiplied(255, 255, 255, 56)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 13)
    };
    let sheen_lo = if p.is_light {
        Color32::from_rgba_unmultiplied(15, 23, 42, 16)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 38)
    };
    let mut satin = Mesh::default();
    satin.colored_vertex(rect.left_top(), sheen_hi);
    satin.colored_vertex(rect.right_top(), Color32::TRANSPARENT);
    satin.colored_vertex(rect.right_bottom(), sheen_lo);
    satin.colored_vertex(rect.left_bottom(), Color32::TRANSPARENT);
    satin.add_triangle(0, 1, 2);
    satin.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(satin));
}

/// Smooth concentric multi-ring radial gradient mesh (zero banding, single draw call).
fn paint_radial_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    const SEGMENTS: usize = 48;
    const RINGS: &[(f32, f32)] = &[
        (0.20, 0.80),
        (0.40, 0.52),
        (0.62, 0.26),
        (0.82, 0.08),
        (1.00, 0.00),
    ];

    let mut mesh = Mesh::default();
    let ring_stride = SEGMENTS + 1;
    mesh.colored_vertex(center, color);

    let a0 = color.a() as f32;
    for &(r_fac, a_fac) in RINGS {
        let r = radius * r_fac;
        let ring_col = Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            (a0 * a_fac).round() as u8,
        );
        for i in 0..=SEGMENTS {
            let angle = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
            mesh.colored_vertex(center + vec2(angle.cos() * r, angle.sin() * r), ring_col);
        }
    }

    // Center fan to ring 0.
    for i in 0..SEGMENTS {
        let v1 = 1 + i as u32;
        mesh.add_triangle(0, v1, v1 + 1);
    }
    // Quads between consecutive rings.
    for r_idx in 0..(RINGS.len() - 1) {
        let inner_start = 1 + r_idx * ring_stride;
        let outer_start = inner_start + ring_stride;
        for i in 0..SEGMENTS {
            let i0 = (inner_start + i) as u32;
            let i1 = i0 + 1;
            let o0 = (outer_start + i) as u32;
            let o1 = o0 + 1;
            mesh.add_triangle(i0, o0, o1);
            mesh.add_triangle(i0, o1, i1);
        }
    }

    painter.add(egui::Shape::mesh(mesh));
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

/// Paints a small liquid glass pill/chip badge with subtle top specular rim.
pub fn glass_chip(ui: &mut egui::Ui, label: &str, color: Color32, p: &Palette) {
    let font = egui::FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let pad = Vec2::new(8.5, 3.0);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let cr = CornerRadius::same(99);
    let fill_alpha = if p.is_light { 30 } else { 38 };
    let border_alpha = if p.is_light { 88 } else { 96 };
    ui.painter().rect_filled(rect, cr, with_alpha(color, fill_alpha));
    if rect.width() > 14.0 {
        ui.painter().line_segment(
            [
                pos2(rect.left() + 7.0, rect.top() + 0.9),
                pos2(rect.right() - 7.0, rect.top() + 0.9),
            ],
            Stroke::new(
                0.8,
                Color32::from_rgba_unmultiplied(255, 255, 255, if p.is_light { 120 } else { 42 }),
            ),
        );
    }
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(1.0, with_alpha(color, border_alpha)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, color);
}

/// Paints the glass card background BEFORE drawing children so children remain crisp and readable.
pub fn show_glass_box<R>(
    ui: &mut egui::Ui,
    radius: u8,
    margin: egui::Margin,
    p: &Palette,
    modal: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let inner = egui::Frame::NONE
        .inner_margin(margin)
        .show(ui, add_contents);
    let rect = inner.response.rect;

    let mut shapes = Vec::with_capacity(12);
    if rect.width() >= 2.0 && rect.height() >= 2.0 {
        let cr = CornerRadius::same(radius);

        // Multi-layer soft outer drop shadow for natural elevation.
        let s_alpha = p.glass_shadow.a() as f32;
        let shadow_layers: &[(f32, f32, f32, f32)] = if modal {
            &[
                (8.0, 16.0, 0.22, 7.0),
                (4.5, 10.0, 0.38, 4.0),
                (1.5, 4.0, 0.56, 2.0),
            ]
        } else {
            &[
                (4.5, 8.0, 0.18, 4.0),
                (2.2, 4.0, 0.32, 2.0),
                (0.75, 2.0, 0.46, 1.0),
            ]
        };
        for &(exp, dy, a_mul, r_add) in shadow_layers {
            let sr = rect.expand2(vec2(exp, exp * 0.9)).translate(vec2(0.0, dy));
            let sc = Color32::from_rgba_unmultiplied(
                p.glass_shadow.r(),
                p.glass_shadow.g(),
                p.glass_shadow.b(),
                (s_alpha * a_mul).round() as u8,
            );
            shapes.push(egui::Shape::rect_filled(
                sr,
                CornerRadius::same(radius.saturating_add(r_add as u8)),
                sc,
            ));
        }

        // Core colorless translucent glass surface.
        shapes.push(egui::Shape::rect_filled(
            rect,
            cr,
            if modal { p.glass_fill_strong } else { p.glass_fill },
        ));

        // Top ambient frosting sheen (neutral white -> transparent for thick-glass depth).
        let sheen_h = (rect.height() * 0.36).clamp(14.0, 72.0);
        let sheen_top = if p.is_light {
            Color32::from_rgba_unmultiplied(255, 255, 255, 118)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 24)
        };
        let mut top_sheen = Mesh::default();
        top_sheen.colored_vertex(rect.left_top(), sheen_top);
        top_sheen.colored_vertex(rect.right_top(), sheen_top);
        top_sheen.colored_vertex(pos2(rect.right(), rect.top() + sheen_h), Color32::TRANSPARENT);
        top_sheen.colored_vertex(pos2(rect.left(), rect.top() + sheen_h), Color32::TRANSPARENT);
        top_sheen.add_triangle(0, 1, 2);
        top_sheen.add_triangle(0, 2, 3);
        shapes.push(egui::Shape::mesh(top_sheen));

        // Subtle lower-half grounding wash so panels feel like real curved glass, not flat planes.
        if !modal && rect.height() > 28.0 {
            let bot_h = (rect.height() * 0.28).clamp(12.0, 56.0);
            let bot_col = if p.is_light {
                Color32::from_rgba_unmultiplied(15, 23, 42, 8)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 18)
            };
            let mut bot_wash = Mesh::default();
            bot_wash.colored_vertex(pos2(rect.left(), rect.bottom() - bot_h), Color32::TRANSPARENT);
            bot_wash.colored_vertex(pos2(rect.right(), rect.bottom() - bot_h), Color32::TRANSPARENT);
            bot_wash.colored_vertex(rect.right_bottom(), bot_col);
            bot_wash.colored_vertex(rect.left_bottom(), bot_col);
            bot_wash.add_triangle(0, 1, 2);
            bot_wash.add_triangle(0, 2, 3);
            shapes.push(egui::Shape::mesh(bot_wash));
        }

        // Subtle inner rim and crisp outer rounded border.
        shapes.push(egui::Shape::rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(radius.saturating_sub(1)),
            Stroke::new(1.0, p.glass_rim_inner),
            StrokeKind::Inside,
        ));
        shapes.push(egui::Shape::rect_stroke(
            rect,
            cr,
            Stroke::new(1.0, p.glass_border),
            StrokeKind::Inside,
        ));

        // Bright 2-layer feathered top specular highlight hairline.
        let inset = (radius as f32).max(6.0);
        if rect.width() > inset * 2.4 {
            let x0 = rect.left() + inset;
            let x1 = rect.right() - inset;
            let halo = with_alpha(
                p.glass_rim_top,
                (p.glass_rim_top.a() as f32 * 0.36).round() as u8,
            );
            shapes.push(egui::Shape::line_segment(
                [pos2(x0, rect.top() + 1.15), pos2(x1, rect.top() + 1.15)],
                Stroke::new(2.2, halo),
            ));
            shapes.push(egui::Shape::line_segment(
                [pos2(x0, rect.top() + 0.65), pos2(x1, rect.top() + 0.65)],
                Stroke::new(1.0, p.glass_rim_top),
            ));

            // Delicate bottom inner reflection hairline.
            let b_alpha = if p.is_light { 132 } else { 28 };
            let b_col = Color32::from_rgba_unmultiplied(255, 255, 255, b_alpha);
            shapes.push(egui::Shape::line_segment(
                [pos2(x0, rect.bottom() - 1.15), pos2(x1, rect.bottom() - 1.15)],
                Stroke::new(0.85, b_col),
            ));
        }
    }
    ui.painter().set(bg_idx, egui::Shape::Vec(shapes));
    inner
}

/// Primary accent glass button with subtle hover glow and crisp specular rim.
pub fn accent_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let pad = Vec2::new(13.0, 6.0);
    let size = galley.size() + pad * 2.0;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let cr = CornerRadius::same(9);

    let painter = ui.painter();
    if resp.hovered() && !resp.is_pointer_button_down_on() {
        paint_accent_glow(painter, rect, 9, p.accent, 0.72);
    }

    let fill_alpha = if resp.is_pointer_button_down_on() {
        245
    } else if resp.hovered() {
        232
    } else {
        212
    };
    let fill = with_alpha(p.accent, fill_alpha);
    painter.rect_filled(rect, cr, fill);

    // Subtle top specular wash inside the accent pill.
    let sheen_h = (rect.height() * 0.45).max(8.0);
    let mut sheen = Mesh::default();
    let hi = Color32::from_rgba_unmultiplied(255, 255, 255, if resp.hovered() { 54 } else { 38 });
    sheen.colored_vertex(rect.left_top() + vec2(1.0, 0.0), hi);
    sheen.colored_vertex(rect.right_top() - vec2(1.0, 0.0), hi);
    sheen.colored_vertex(pos2(rect.right() - 1.0, rect.top() + sheen_h), Color32::TRANSPARENT);
    sheen.colored_vertex(pos2(rect.left() + 1.0, rect.top() + sheen_h), Color32::TRANSPARENT);
    sheen.add_triangle(0, 1, 2);
    sheen.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(sheen));

    let rim_alpha = if resp.hovered() { 130 } else { 88 };
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(1.0, with_alpha(Color32::WHITE, rim_alpha)),
        StrokeKind::Inside,
    );

    if rect.width() > 20.0 {
        painter.line_segment(
            [
                pos2(rect.left() + 8.0, rect.top() + 0.75),
                pos2(rect.right() - 8.0, rect.top() + 0.75),
            ],
            Stroke::new(0.9, with_alpha(Color32::WHITE, if resp.hovered() { 165 } else { 120 })),
        );
    }

    let text_pos = rect.center() - galley.size() * 0.5;
    painter.galley(text_pos, galley, Color32::WHITE);
    resp
}
