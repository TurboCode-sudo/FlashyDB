use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke, StrokeKind, Vec2};

use crate::app::FlashyApp;
use crate::glass::{accent_button, glass_chip, paint_accent_glow, show_glass_box};
use crate::icons::Icon;
use crate::theme::{Palette, ThemeId, with_alpha};

fn toolbar_divider(ui: &mut egui::Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 18.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0, p.divider),
    );
}

fn status_dot(ui: &mut egui::Ui, color: egui::Color32, active: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
    let center = rect.center();
    if active {
        ui.painter().circle_filled(center, 5.0, with_alpha(color, 52));
    }
    ui.painter().circle_filled(center, 3.0, color);
}

pub fn show(app: &mut FlashyApp, ui: &mut egui::Ui) {
    let p = app.theme.palette();
    show_glass_box(ui, 16, Margin::symmetric(14, 8), &p, false, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            // Brand lockup (SVG vector logo + wordmark)
            app.icons.show(ui, Icon::Logo, 24.0, p.accent);
            ui.add_space(2.0);
            ui.label(
                RichText::new("FlashyDB")
                    .size(16.0)
                    .strong()
                    .color(p.text_primary),
            );

            ui.add_space(6.0);
            toolbar_divider(ui, &p);
            ui.add_space(6.0);

            // Connection status pill with live indicator dot
            let active_count = app
                .conn_states
                .values()
                .filter(|s| s.connected)
                .count();
            let chip_color = if active_count > 0 { p.success } else { p.text_muted };
            let chip_text = if active_count == 1 {
                "1 connected".to_owned()
            } else {
                format!("{active_count} connected")
            };
            status_dot(ui, chip_color, active_count > 0);
            glass_chip(ui, &chip_text, chip_color, &p);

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
                .on_hover_cursor(egui::CursorIcon::PointingHand)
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
                    let preview = egui::Rect::from_min_size(
                        ui.cursor().right_top() - Vec2::new(27.0, 0.0),
                        Vec2::splat(27.0),
                    );
                    paint_accent_glow(ui.painter(), preview, 8, p.accent, 0.35);
                    ui.painter().rect_filled(preview, CornerRadius::same(8), p.accent_soft);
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

                // Theme selector pill (16 themes)
                let bg_idx = ui.painter().add(egui::Shape::Noop);
                let pill_inner = egui::Frame::NONE
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            egui::ComboBox::from_id_salt("theme_picker")
                                .selected_text(
                                    RichText::new(app.theme.name())
                                        .size(12.0)
                                        .color(p.text_primary),
                                )
                                .width(136.0)
                                .show_ui(ui, |ui| {
                                    for &t in ThemeId::ALL {
                                        if ui
                                            .selectable_value(&mut app.theme, t, t.name())
                                            .changed()
                                        {
                                            app.session.theme = t;
                                            app.save_session_quiet();
                                        }
                                    }
                                });
                            app.icons.show(ui, Icon::Palette, 14.5, p.text_secondary);
                        });
                    });
                let pill_rect = pill_inner.response.rect;
                ui.painter().set(
                    bg_idx,
                    egui::Shape::Vec(vec![
                        egui::Shape::rect_filled(pill_rect, CornerRadius::same(10), p.glass_fill),
                        egui::Shape::rect_stroke(
                            pill_rect,
                            CornerRadius::same(10),
                            Stroke::new(1.0, p.glass_border),
                            StrokeKind::Inside,
                        ),
                    ]),
                );
            });
        });
    });
}
