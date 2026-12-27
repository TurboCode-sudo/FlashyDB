use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Vec2, pos2, vec2,
};

use crate::app::FlashyApp;
use crate::glass::{accent_button, paint_accent_glow, show_glass_box};
use crate::icons::Icon;
use crate::theme::{Palette, ThemeId, with_alpha};

fn toolbar_divider(ui: &mut egui::Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0, p.divider),
    );
}

fn paint_soft_orb(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, alpha: u8) {
    let layers: &[(f32, f32)] = &[(1.0, 0.22), (0.68, 0.42), (0.38, 0.72)];
    for &(r_mul, a_mul) in layers {
        painter.circle_filled(
            center,
            radius * r_mul,
            with_alpha(color, (alpha as f32 * a_mul).round() as u8),
        );
    }
}

fn styles_trigger_button(
    ui: &mut egui::Ui,
    icons: &mut crate::icons::IconCache,
    p: &Palette,
    is_open: bool,
) -> egui::Response {
    let label_font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap("Styles".to_owned(), label_font, p.text_primary);
    let icon_size = 14.5;
    let dot_d = 7.0;
    let pad_x = 11.0;
    let pad_y = 6.0;
    let gap = 6.0;
    let width = pad_x + icon_size + gap + galley.size().x + gap + dot_d + pad_x;
    let height = (galley.size().y.max(icon_size) + pad_y * 2.0).max(28.0);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let resp = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Browse Liquid Glass styles");

    let painter = ui.painter();
    let cr = CornerRadius::same(10);

    if is_open {
        paint_accent_glow(painter, rect, 10, p.accent, 0.42);
    }

    let fill = if is_open {
        p.accent_soft
    } else if resp.is_pointer_button_down_on() {
        with_alpha(p.glass_fill_hover, 235)
    } else if resp.hovered() {
        p.glass_fill_hover
    } else {
        p.glass_fill
    };
    let border = if is_open {
        with_alpha(p.accent, 145)
    } else if resp.hovered() {
        with_alpha(p.accent, 95)
    } else {
        p.glass_border
    };

    painter.rect_filled(rect, cr, fill);
    if rect.width() > 20.0 {
        painter.line_segment(
            [
                pos2(rect.left() + 9.0, rect.top() + 0.8),
                pos2(rect.right() - 9.0, rect.top() + 0.8),
            ],
            Stroke::new(
                0.85,
                Color32::from_rgba_unmultiplied(
                    255,
                    255,
                    255,
                    if p.is_light { 165 } else { 42 },
                ),
            ),
        );
    }
    painter.rect_stroke(rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);

    let mut x = rect.left() + pad_x;
    let cy = rect.center().y;

    let icon_color = if is_open || resp.hovered() {
        p.accent
    } else {
        p.text_secondary
    };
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
    x += rect.right() - pad_x - dot_d - x;

    let dot_center = pos2(x + dot_d * 0.5, cy);
    painter.circle_filled(dot_center, dot_d * 0.5 + 2.0, with_alpha(p.accent, 68));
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

    // Subtle lift on hover for tactile feedback.
    let lift = if pressed {
        0.5
    } else if hovered {
        -1.5
    } else {
        0.0
    };
    let card_rect = rect.translate(vec2(0.0, lift));
    let cr = CornerRadius::same(12);
    let painter = ui.painter();

    if is_active {
        paint_accent_glow(painter, card_rect, 12, tp.accent, 0.58);
    } else if hovered {
        paint_accent_glow(painter, card_rect, 12, tp.accent, 0.28);
    }

    // Card surface backing.
    let card_bg = if is_active {
        with_alpha(tp.accent, if active_palette.is_light { 26 } else { 32 })
    } else if hovered {
        active_palette.glass_fill_hover
    } else {
        Color32::from_rgba_unmultiplied(
            if active_palette.is_light { 255 } else { 24 },
            if active_palette.is_light { 255 } else { 28 },
            if active_palette.is_light { 255 } else { 36 },
            if active_palette.is_light { 150 } else { 115 },
        )
    };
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
    let pw = preview_rect.width();
    let ph = preview_rect.height();
    let orb_alpha = if tp.is_light { 105 } else { 88 };
    paint_soft_orb(
        &clipped,
        pos2(preview_rect.left() + pw * 0.16, preview_rect.top() + ph * 0.18),
        pw * 0.50,
        tp.mesh_a,
        orb_alpha,
    );
    paint_soft_orb(
        &clipped,
        pos2(preview_rect.left() + pw * 0.86, preview_rect.top() + ph * 0.28),
        pw * 0.44,
        tp.mesh_b,
        orb_alpha,
    );
    paint_soft_orb(
        &clipped,
        pos2(preview_rect.left() + pw * 0.52, preview_rect.bottom() - ph * 0.08),
        pw * 0.42,
        tp.mesh_c,
        if tp.is_light { 82 } else { 66 },
    );

    // Mini translucent glass card floating inside the ambient backdrop.
    let mini_rect = preview_rect.shrink2(vec2(10.0, 9.0));
    let mini_cr = CornerRadius::same(6);
    clipped.rect_filled(
        mini_rect.translate(vec2(0.0, 1.5)),
        mini_cr,
        Color32::from_rgba_unmultiplied(0, 0, 0, if tp.is_light { 24 } else { 72 }),
    );
    let mini_glass = if tp.is_light {
        Color32::from_rgba_unmultiplied(255, 255, 255, 168)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    };
    clipped.rect_filled(mini_rect, mini_cr, mini_glass);
    clipped.line_segment(
        [
            pos2(mini_rect.left() + 5.0, mini_rect.top() + 0.8),
            pos2(mini_rect.right() - 5.0, mini_rect.top() + 0.8),
        ],
        Stroke::new(
            0.8,
            Color32::from_rgba_unmultiplied(255, 255, 255, if tp.is_light { 205 } else { 68 }),
        ),
    );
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
    clipped.line_segment(
        [
            pos2(btn_rect.left() + 3.0, btn_rect.top() + 1.0),
            pos2(btn_rect.right() - 3.0, btn_rect.top() + 1.0),
        ],
        Stroke::new(0.7, with_alpha(Color32::WHITE, 120)),
    );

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
    let mode_color = if is_active {
        tp.accent
    } else {
        active_palette.text_muted
    };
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
    let badge_fill = if is_active {
        with_alpha(tp.accent, if active_palette.is_light { 28 } else { 38 })
    } else {
        with_alpha(
            active_palette.text_muted,
            if active_palette.is_light { 24 } else { 28 },
        )
    };
    painter.rect_filled(badge_rect, CornerRadius::same(5), badge_fill);
    painter.galley(badge_rect.min + badge_pad, mode_galley, mode_color);

    let mut name_x = card_rect.left() + 8.0;
    if is_active {
        let dot_c = pos2(name_x + 3.0, strip_cy);
        painter.circle_filled(dot_c, 4.5, with_alpha(tp.accent, 64));
        painter.circle_filled(dot_c, 2.6, tp.accent);
        name_x += 10.0;
    }

    let max_name_w = (badge_rect.left() - name_x - 5.0).max(24.0);
    let name_font = FontId::proportional(11.0);
    let name_color = if is_active || hovered {
        active_palette.text_primary
    } else {
        active_palette.text_secondary
    };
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

    // Outer card rim (glowing accent border for active theme).
    let border_stroke = if is_active {
        Stroke::new(1.75, tp.accent)
    } else if hovered {
        Stroke::new(1.15, with_alpha(tp.accent, 145))
    } else {
        Stroke::new(1.0, active_palette.glass_border)
    };
    painter.rect_stroke(card_rect, cr, border_stroke, StrokeKind::Inside);

    resp
}

fn show_styles_popover(
    app: &mut FlashyApp,
    ctx: &egui::Context,
    p: &Palette,
    trigger_rect: Rect,
    was_open_before_click: bool,
) {
    let open_id = egui::Id::unique("flashydb_styles_popover_open");
    let popover_id = egui::Id::unique("flashydb_styles_popover");

    let cols = 3usize;
    let card_w = 158.0;
    let card_h = 98.0;
    let gap = 10.0;
    let inner_grid_w = card_w * cols as f32 + gap * (cols - 1) as f32;
    let scrollbar_allowance = 10.0;
    let content_w = inner_grid_w + scrollbar_allowance;
    let popover_total_w = content_w + 28.0;

    let screen = ctx.content_rect();
    let max_x = (screen.right() - popover_total_w - 12.0).max(screen.left() + 12.0);
    let anchor_x = (trigger_rect.right() - popover_total_w).clamp(screen.left() + 12.0, max_x);
    let anchor_y = (trigger_rect.bottom() + 10.0).min((screen.bottom() - 220.0).max(screen.top() + 12.0));
    let max_scroll_h = (screen.bottom() - anchor_y - 96.0).clamp(200.0, 440.0);

    let mut should_close = false;

    let area_resp = egui::Area::new(popover_id)
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(anchor_x, anchor_y))
        .show(ctx, |ui| {
            show_glass_box(ui, 18, Margin::same(14), p, true, |ui| {
                ui.set_width(content_w);

                // Popover header
                ui.horizontal(|ui| {
                    app.icons.show(ui, Icon::Palette, 15.5, p.accent);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Styles")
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
                    .id_salt("styles_preview_grid")
                    .max_height(max_scroll_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, gap);
                        for row in ThemeId::ALL.chunks(cols) {
                            ui.horizontal(|ui| {
                                for &t in row {
                                    let is_active = app.theme == t;
                                    if paint_theme_preview_card(
                                        ui,
                                        t,
                                        p,
                                        is_active,
                                        Vec2::new(card_w, card_h),
                                    )
                                    .clicked()
                                    {
                                        app.theme = t;
                                        app.session.theme = t;
                                        app.save_session_quiet();
                                    }
                                }
                            });
                        }
                        ui.add_space(2.0);
                    });
            });
        });

    if was_open_before_click && !should_close {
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
    let p = app.theme.palette();
    let open_id = egui::Id::unique("flashydb_styles_popover_open");
    let was_open = ui.ctx().data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let mut is_open = was_open;
    let mut styles_trigger_rect = Rect::NOTHING;

    show_glass_box(ui, 16, Margin::symmetric(14, 8), &p, false, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            // Brand lockup (SVG vector logo + wordmark)
            app.icons.show(ui, Icon::Logo, 24.0, p.accent);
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

            let new_query_btn = egui::Button::new(
                RichText::new("New Query")
                    .size(12.5)
                    .color(p.text_primary),
            )
            .fill(p.glass_fill)
            .stroke(Stroke::new(1.0, p.glass_border))
            .corner_radius(CornerRadius::same(9));
            if ui
                .add(new_query_btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                app.new_sql_tab(None, String::new());
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Console toggle with subtle active pill glow
                let console_active = app.session.console_open;
                let console_color = if console_active {
                    p.accent
                } else {
                    p.text_secondary
                };
                if console_active {
                    let preview = Rect::from_min_size(
                        ui.cursor().right_top() - Vec2::new(27.0, 0.0),
                        Vec2::splat(27.0),
                    );
                    paint_accent_glow(ui.painter(), preview, 8, p.accent, 0.35);
                    ui.painter()
                        .rect_filled(preview, CornerRadius::same(8), p.accent_soft);
                    ui.painter().rect_stroke(
                        preview,
                        CornerRadius::same(8),
                        Stroke::new(1.0, with_alpha(p.accent, 110)),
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

                // Visual Styles / Theme Preview Picker pill
                let resp = styles_trigger_button(ui, &mut app.icons, &p, is_open);
                styles_trigger_rect = resp.rect;
                if resp.clicked() {
                    is_open = !is_open;
                    ui.ctx().data_mut(|d| d.insert_temp(open_id, is_open));
                }
            });
        });
    });

    if is_open {
        let p = app.theme.palette();
        show_styles_popover(app, ui.ctx(), &p, styles_trigger_rect, was_open);
    }
}
