use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, TextEdit, pos2, vec2,
};

use crate::app::FlashyApp;
use crate::glass::{glass_chip, paint_accent_glow, show_glass_box};
use crate::icons::Icon;
use crate::model::{DbEngine, SslMode};
use crate::sql_utils::highlight_sql;
use crate::theme::{Palette, contrast_text, with_alpha};

#[inline]
fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[inline]
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

#[inline]
fn scale_alpha(c: Color32, factor: f32) -> Color32 {
    with_alpha(c, ((c.a() as f32) * factor.clamp(0.0, 1.0)).round() as u8)
}

#[inline]
fn paint_pill_gloss(painter: &egui::Painter, rect: Rect, is_light: bool, boost: f32) {
    let inner = rect.shrink(1.2);
    let top_h = (inner.height() * 0.52).max(5.0);
    let top_rect = Rect::from_min_size(inner.left_top(), vec2(inner.width(), top_h));
    let top_cr = CornerRadius {
        nw: 11,
        ne: 11,
        sw: 4,
        se: 4,
    };
    let top_alpha = if is_light {
        (78.0 + 30.0 * boost).round() as u8
    } else {
        (24.0 + 18.0 * boost).round() as u8
    };
    painter.rect_filled(
        top_rect,
        top_cr,
        Color32::from_rgba_unmultiplied(255, 255, 255, top_alpha),
    );

    let bot_h = (inner.height() * 0.34).max(4.0);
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
    let bot_alpha = if is_light { 12 } else { 30 };
    painter.rect_filled(
        bot_rect,
        bot_cr,
        Color32::from_rgba_unmultiplied(0, 0, 0, bot_alpha),
    );
}

#[derive(Clone, Copy)]
enum PillTone {
    Accent,
    Success,
    Danger,
    Neutral,
}

fn modal_pill_button(
    ui: &mut egui::Ui,
    id_salt: &str,
    text: &str,
    tone: PillTone,
    p: &Palette,
) -> egui::Response {
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, p.text_primary);
    let pad_x = 14.0;
    let pad_y = 6.5;
    let size = vec2(galley.size().x + pad_x * 2.0, (galley.size().y + pad_y * 2.0).max(30.0));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let id = ui.scope_id().with(("modal_pill", id_salt));
    let hover_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.16);
    let press_t =
        ui.ctx()
            .animate_bool_with_time(id.with("p"), resp.is_pointer_button_down_on(), 0.09);

    let draw_rect = rect.translate(vec2(0.0, press_t));
    let cr = CornerRadius::same(12);
    let painter = ui.painter();

    let (base_fill, hover_fill, press_fill, base_border, hover_border, fixed_text, glow_col, glow_a) =
        match tone {
            PillTone::Accent => (
                p.accent,
                lerp_color(p.accent, Color32::WHITE, 0.14),
                lerp_color(p.accent, Color32::BLACK, 0.14),
                with_alpha(Color32::WHITE, if p.is_light { 90 } else { 64 }),
                with_alpha(Color32::WHITE, if p.is_light { 150 } else { 112 }),
                None,
                p.accent,
                0.38,
            ),
            PillTone::Success => (
                p.success,
                lerp_color(p.success, Color32::WHITE, 0.14),
                lerp_color(p.success, Color32::BLACK, 0.14),
                with_alpha(Color32::WHITE, if p.is_light { 90 } else { 60 }),
                with_alpha(Color32::WHITE, if p.is_light { 145 } else { 105 }),
                None,
                p.success,
                0.36,
            ),
            PillTone::Danger => (
                with_alpha(p.danger, if p.is_light { 28 } else { 42 }),
                with_alpha(p.danger, if p.is_light { 50 } else { 70 }),
                with_alpha(p.danger, if p.is_light { 74 } else { 94 }),
                with_alpha(p.danger, 95),
                with_alpha(p.danger, 175),
                Some(p.danger),
                p.danger,
                0.28,
            ),
            PillTone::Neutral => (
                p.glass_fill,
                p.glass_fill_hover,
                with_alpha(p.glass_fill_hover, 235),
                p.glass_border,
                with_alpha(p.accent, 110),
                Some(p.text_primary),
                p.accent,
                0.18,
            ),
        };

    let glow = glow_a * hover_t;
    if glow > 0.01 {
        paint_accent_glow(painter, draw_rect, 12, glow_col, glow);
    }

    let fill = lerp_color(lerp_color(base_fill, hover_fill, hover_t), press_fill, press_t);
    let border = lerp_color(base_border, hover_border, hover_t.max(press_t * 0.8));
    let text_col = fixed_text.unwrap_or_else(|| contrast_text(fill));

    painter.rect_filled(draw_rect, cr, fill);
    paint_pill_gloss(painter, draw_rect, p.is_light, hover_t);
    painter.rect_stroke(draw_rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);

    let text_pos = pos2(
        draw_rect.center().x - galley.size().x * 0.5,
        draw_rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, text_col);

    resp
}

fn modal_scrim(ctx: &egui::Context, id_salt: &str, color: Color32, eased: f32) {
    egui::Area::new(egui::Id::unique(id_salt))
        .fixed_pos(egui::pos2(0.0, 0.0))
        .order(egui::Order::Middle)
        .interactable(false)
        .show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.painter()
                .rect_filled(screen, 0.0, scale_alpha(color, eased));
        });
}

pub fn show_connection_dialog(app: &mut FlashyApp, ctx: &egui::Context) {
    let is_open = app.conn_dialog_open;
    let t = ctx.animate_value_with_time(
        egui::Id::unique("conn_dialog_anim"),
        if is_open { 1.0 } else { 0.0 },
        0.20,
    );
    if !is_open && t <= 0.01 {
        return;
    }
    let eased = ease_out_cubic(t);
    let slide_y = 14.0 * (1.0 - eased);
    let p = app.theme.palette();

    modal_scrim(ctx, "conn_dialog_scrim", p.modal_scrim, eased);

    egui::Window::new("conn_dialog_modal")
        .title_bar(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, slide_y))
        .collapsible(false)
        .resizable(false)
        .default_width(480.0)
        .order(egui::Order::Foreground)
        .interactable(is_open)
        .show(ctx, |ui| {
            ui.multiply_opacity(eased);
            show_glass_box(ui, 20, Margin::same(20), &p, true, |ui| {
                ui.set_min_width(440.0);

                // Modal header
                let title = if app.conn_editing_existing {
                    "Edit Connection"
                } else {
                    "New Connection"
                };
                ui.horizontal(|ui| {
                    icon_badge(ui, &mut app.icons, Icon::Database, p.accent, &p);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(title)
                                .strong()
                                .size(15.5)
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new("Credentials are encrypted at rest in .vault")
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                });

                ui.add_space(10.0);
                modal_hairline(ui, p.divider);
                ui.add_space(12.0);

                let cfg = &mut app.conn_draft;
                egui::Grid::new("conn_form_grid")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .show(ui, |ui| {
                        form_label(ui, "Name", &p);
                        ui.add(TextEdit::singleline(&mut cfg.name).desired_width(300.0));
                        ui.end_row();

                        form_label(ui, "Engine", &p);
                        egui::ComboBox::from_id_salt("conn_engine_cb")
                            .selected_text(cfg.engine.label())
                            .width(300.0)
                            .show_ui(ui, |ui| {
                                for &eng in DbEngine::ALL {
                                    if ui
                                        .selectable_value(&mut cfg.engine, eng, eng.label())
                                        .changed()
                                    {
                                        cfg.port = eng.default_port();
                                        if eng == DbEngine::PostgreSQL && cfg.database.is_empty() {
                                            cfg.database = "postgres".into();
                                        }
                                    }
                                }
                            });
                        ui.end_row();

                        if cfg.engine == DbEngine::SQLite {
                            form_label(ui, "File Path", &p);
                            ui.horizontal(|ui| {
                                ui.add(
                                    TextEdit::singleline(&mut cfg.file_path)
                                        .hint_text("path/to/database.db or :memory:")
                                        .desired_width(214.0),
                                );
                                if modal_pill_button(
                                    ui,
                                    "sqlite_browse",
                                    "Browse",
                                    PillTone::Neutral,
                                    &p,
                                )
                                .clicked()
                                    && let Some(path) = rfd::FileDialog::new()
                                        .add_filter("SQLite", &["db", "sqlite", "sqlite3"])
                                        .pick_file()
                                {
                                    cfg.file_path = path.display().to_string();
                                }
                            });
                            ui.end_row();
                        } else {
                            form_label(ui, "Host", &p);
                            ui.add(TextEdit::singleline(&mut cfg.host).desired_width(300.0));
                            ui.end_row();

                            form_label(ui, "Port", &p);
                            let mut port_str = cfg.port.to_string();
                            if ui
                                .add(TextEdit::singleline(&mut port_str).desired_width(110.0))
                                .changed()
                                && let Ok(parsed) = port_str.parse::<u16>()
                            {
                                cfg.port = parsed;
                            }
                            ui.end_row();

                            form_label(ui, "Database", &p);
                            ui.add(TextEdit::singleline(&mut cfg.database).desired_width(300.0));
                            ui.end_row();

                            form_label(ui, "Username", &p);
                            ui.add(TextEdit::singleline(&mut cfg.username).desired_width(300.0));
                            ui.end_row();

                            form_label(ui, "Password", &p);
                            ui.add(
                                TextEdit::singleline(&mut app.conn_password_draft)
                                    .password(true)
                                    .hint_text(if cfg.has_saved_password && app.conn_editing_existing {
                                        "(unchanged)"
                                    } else {
                                        "Stored encrypted in .vault"
                                    })
                                    .desired_width(300.0),
                            );
                            ui.end_row();

                            form_label(ui, "SSL Mode", &p);
                            egui::ComboBox::from_id_salt("conn_ssl_cb")
                                .selected_text(cfg.ssl_mode.label())
                                .width(300.0)
                                .show_ui(ui, |ui| {
                                    for &mode in SslMode::ALL {
                                        ui.selectable_value(&mut cfg.ssl_mode, mode, mode.label());
                                    }
                                });
                            ui.end_row();

                            form_label(ui, "CA Cert", &p);
                            let mut ca_str = cfg.ca_cert_path.clone().unwrap_or_default();
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        TextEdit::singleline(&mut ca_str)
                                            .hint_text("Optional PEM certificate path")
                                            .desired_width(214.0),
                                    )
                                    .changed()
                                {
                                    cfg.ca_cert_path = if ca_str.trim().is_empty() {
                                        None
                                    } else {
                                        Some(ca_str)
                                    };
                                }
                                if modal_pill_button(
                                    ui,
                                    "ca_browse",
                                    "Browse",
                                    PillTone::Neutral,
                                    &p,
                                )
                                .clicked()
                                    && let Some(path) = rfd::FileDialog::new()
                                        .add_filter("Certificate", &["pem", "crt", "cer"])
                                        .pick_file()
                                {
                                    cfg.ca_cert_path = Some(path.display().to_string());
                                }
                            });
                            ui.end_row();
                        }
                    });

                if cfg.engine != DbEngine::SQLite
                    && cfg.ca_cert_path.is_some()
                    && !matches!(cfg.ssl_mode, SslMode::VerifyCa | SslMode::VerifyFull)
                {
                    ui.add_space(10.0);
                    warning_banner(
                        ui,
                        &mut app.icons,
                        "CA certificate is ignored unless SSL Mode is VerifyCa or VerifyFull.",
                        p.warning,
                        &p,
                    );
                }

                ui.add_space(10.0);
                if app.conn_testing {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Testing connection...")
                                .size(11.8)
                                .color(p.warning),
                        );
                    });
                } else if let Some((ok, msg)) = &app.conn_test_status {
                    let color = if *ok { p.success } else { p.danger };
                    ui.horizontal_wrapped(|ui| {
                        glass_chip(ui, if *ok { "OK" } else { "FAILED" }, color, &p);
                        ui.label(RichText::new(msg).size(11.5).color(color));
                    });
                }

                ui.add_space(12.0);
                modal_hairline(ui, p.divider);
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if modal_pill_button(
                        ui,
                        "conn_test",
                        "Test Connection",
                        PillTone::Neutral,
                        &p,
                    )
                    .clicked()
                    {
                        app.test_draft_connection();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if modal_pill_button(ui, "conn_save", "Save", PillTone::Accent, &p)
                            .clicked()
                        {
                            app.save_draft_connection();
                        }
                        if modal_pill_button(ui, "conn_cancel", "Cancel", PillTone::Neutral, &p)
                            .clicked()
                        {
                            app.conn_dialog_open = false;
                        }
                    });
                });
            });
        });
}

pub fn show_preview_sql_dialog(app: &mut FlashyApp, ctx: &egui::Context) {
    let is_open = app.preview_sql_open;
    let t = ctx.animate_value_with_time(
        egui::Id::unique("preview_sql_anim"),
        if is_open { 1.0 } else { 0.0 },
        0.20,
    );
    if !is_open && t <= 0.01 {
        return;
    }
    let eased = ease_out_cubic(t);
    let slide_y = 14.0 * (1.0 - eased);
    let p = app.theme.palette();

    modal_scrim(ctx, "preview_sql_scrim", p.modal_scrim, eased);

    egui::Window::new("preview_sql_modal")
        .title_bar(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, slide_y))
        .collapsible(false)
        .resizable(true)
        .default_width(600.0)
        .order(egui::Order::Foreground)
        .interactable(is_open)
        .show(ctx, |ui| {
            ui.multiply_opacity(eased);
            show_glass_box(ui, 20, Margin::same(20), &p, true, |ui| {
                ui.set_min_width(540.0);
                ui.horizontal(|ui| {
                    icon_badge(ui, &mut app.icons, Icon::Code, p.info, &p);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Preview Transaction SQL")
                                .strong()
                                .size(15.0)
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new("These statements will run inside a single BEGIN ... COMMIT transaction.")
                                .size(11.3)
                                .color(p.text_secondary),
                        );
                    });
                });

                ui.add_space(10.0);
                let sql_text = format!("BEGIN;\n{}\nCOMMIT;", app.preview_sql_lines.join("\n"));
                egui::Frame::NONE
                    .fill(p.input_bg)
                    .stroke(Stroke::new(1.0, p.glass_border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ScrollArea::both().max_height(260.0).show(ui, |ui| {
                            let job = highlight_sql(&sql_text, &p, 12.2);
                            ui.add(egui::Label::new(job).selectable(true));
                        });
                    });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if modal_pill_button(
                            ui,
                            "preview_commit",
                            "Commit Transaction",
                            PillTone::Success,
                            &p,
                        )
                        .clicked()
                        {
                            app.commit_previewed_tab();
                            app.preview_sql_open = false;
                        }
                        if modal_pill_button(ui, "preview_close", "Close", PillTone::Neutral, &p)
                            .clicked()
                        {
                            app.preview_sql_open = false;
                        }
                    });
                });
            });
        });
}

pub fn show_vault_dialogs(app: &mut FlashyApp, ctx: &egui::Context) {
    let p = app.theme.palette();

    // Unlock modal when vault requires master password at startup
    let is_locked = app.vault.is_locked();
    let lock_t = ctx.animate_value_with_time(
        egui::Id::unique("vault_lock_anim"),
        if is_locked { 1.0 } else { 0.0 },
        0.20,
    );
    if is_locked || lock_t > 0.01 {
        let eased = ease_out_cubic(lock_t);
        let slide_y = 14.0 * (1.0 - eased);
        modal_scrim(ctx, "vault_lock_scrim", p.modal_scrim, eased);

        egui::Window::new("vault_unlock_modal")
            .title_bar(false)
            .frame(egui::Frame::NONE)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, slide_y))
            .collapsible(false)
            .resizable(false)
            .default_width(390.0)
            .order(egui::Order::Foreground)
            .interactable(is_locked)
            .show(ctx, |ui| {
                ui.multiply_opacity(eased);
                show_glass_box(ui, 20, Margin::same(24), &p, true, |ui| {
                    ui.set_min_width(340.0);
                    ui.vertical_centered(|ui| {
                        let (hr, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                        ui.painter().circle_filled(
                            hr.center(),
                            24.0,
                            with_alpha(p.accent, if p.is_light { 24 } else { 34 }),
                        );
                        ui.painter().circle_stroke(
                            hr.center(),
                            24.0,
                            Stroke::new(1.0, with_alpha(p.accent, 80)),
                        );
                        let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(hr));
                        hui.centered_and_justified(|ui| {
                            app.icons.show(ui, Icon::Lock, 20.0, p.accent);
                        });

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Unlock FlashyDB Vault")
                                .strong()
                                .size(16.0)
                                .color(p.text_primary),
                        );
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new("Enter your master password to decrypt saved credentials.")
                                .size(11.6)
                                .color(p.text_secondary),
                        );
                    });

                    ui.add_space(14.0);
                    let resp = ui.add(
                        TextEdit::singleline(&mut app.vault_pw_input)
                            .password(true)
                            .desired_width(f32::INFINITY)
                            .hint_text("Master password"),
                    );
                    if let Some(err) = &app.vault_error {
                        ui.add_space(6.0);
                        warning_banner(ui, &mut app.icons, err, p.danger, &p);
                    }
                    ui.add_space(12.0);
                    let mut enter_submit = false;
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        enter_submit = true;
                    }
                    let btn_clicked = ui
                        .vertical_centered(|ui| {
                            modal_pill_button(ui, "vault_unlock", "Unlock", PillTone::Accent, &p)
                                .clicked()
                        })
                        .inner;
                    if is_locked && (btn_clicked || enter_submit) {
                        match app.vault.unlock_with_password(&app.vault_pw_input) {
                            Ok(()) => {
                                app.vault_pw_input.clear();
                                app.vault_error = None;
                            }
                            Err(e) => app.vault_error = Some(e),
                        }
                    }
                });
            });
        if is_locked {
            return;
        }
    }

    let settings_open = app.vault_settings_open;
    let settings_t = ctx.animate_value_with_time(
        egui::Id::unique("vault_settings_anim"),
        if settings_open { 1.0 } else { 0.0 },
        0.20,
    );
    if !settings_open && settings_t <= 0.01 {
        return;
    }
    let eased = ease_out_cubic(settings_t);
    let slide_y = 14.0 * (1.0 - eased);

    modal_scrim(ctx, "vault_settings_scrim", p.modal_scrim, eased);

    egui::Window::new("vault_security_modal")
        .title_bar(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, slide_y))
        .collapsible(false)
        .resizable(false)
        .default_width(430.0)
        .order(egui::Order::Foreground)
        .interactable(settings_open)
        .show(ctx, |ui| {
            ui.multiply_opacity(eased);
            show_glass_box(ui, 20, Margin::same(22), &p, true, |ui| {
                ui.set_min_width(386.0);
                ui.horizontal(|ui| {
                    let is_pw = app.vault.has_master_password();
                    icon_badge(
                        ui,
                        &mut app.icons,
                        if is_pw { Icon::Lock } else { Icon::Unlock },
                        if is_pw { p.success } else { p.info },
                        &p,
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Vault Security")
                                .strong()
                                .size(15.5)
                                .color(p.text_primary),
                        );
                        let status = if is_pw {
                            "Master Password (Argon2id + XChaCha20-Poly1305)"
                        } else {
                            "Local random keyfile (XChaCha20-Poly1305)"
                        };
                        ui.label(RichText::new(status).size(11.0).color(p.text_secondary));
                    });
                });

                ui.add_space(10.0);
                modal_hairline(ui, p.divider);
                ui.add_space(12.0);

                ui.label(
                    RichText::new("Set or change Master Password (leave blank to use keyfile):")
                        .size(11.8)
                        .color(p.text_secondary),
                );
                ui.add_space(6.0);
                ui.add(
                    TextEdit::singleline(&mut app.vault_pw_input)
                        .password(true)
                        .desired_width(f32::INFINITY)
                        .hint_text("New master password"),
                );
                ui.add_space(4.0);
                ui.add(
                    TextEdit::singleline(&mut app.vault_pw_confirm)
                        .password(true)
                        .desired_width(f32::INFINITY)
                        .hint_text("Confirm password"),
                );
                if let Some(err) = &app.vault_error {
                    ui.add_space(8.0);
                    warning_banner(ui, &mut app.icons, err, p.danger, &p);
                }

                ui.add_space(14.0);
                modal_hairline(ui, p.divider);
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if modal_pill_button(
                        ui,
                        "vault_keyfile",
                        "Use Local Keyfile",
                        PillTone::Danger,
                        &p,
                    )
                    .clicked()
                    {
                        match app.vault.set_master_password(None) {
                            Ok(()) => {
                                app.vault_pw_input.clear();
                                app.vault_pw_confirm.clear();
                                app.vault_settings_open = false;
                                app.vault_error = None;
                            }
                            Err(e) => app.vault_error = Some(e),
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if modal_pill_button(ui, "vault_apply", "Apply", PillTone::Accent, &p)
                            .clicked()
                        {
                            if app.vault_pw_input != app.vault_pw_confirm {
                                app.vault_error = Some("Passwords do not match.".into());
                            } else if app.vault_pw_input.is_empty() {
                                app.vault_error =
                                    Some("Enter a password or click Use Local Keyfile.".into());
                            } else {
                                match app.vault.set_master_password(Some(&app.vault_pw_input)) {
                                    Ok(()) => {
                                        app.vault_pw_input.clear();
                                        app.vault_pw_confirm.clear();
                                        app.vault_error = None;
                                        app.vault_settings_open = false;
                                    }
                                    Err(e) => app.vault_error = Some(e),
                                }
                            }
                        }
                        if modal_pill_button(ui, "vault_close", "Close", PillTone::Neutral, &p)
                            .clicked()
                        {
                            app.vault_pw_input.clear();
                            app.vault_pw_confirm.clear();
                            app.vault_error = None;
                            app.vault_settings_open = false;
                        }
                    });
                });
            });
        });
}

fn form_label(ui: &mut egui::Ui, text: &str, p: &Palette) {
    ui.label(RichText::new(text).size(12.2).color(p.text_secondary));
}

fn modal_hairline(ui: &mut egui::Ui, color: Color32) {
    let w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)],
        Stroke::new(1.0, color),
    );
}

fn icon_badge(
    ui: &mut egui::Ui,
    icons: &mut crate::icons::IconCache,
    icon: Icon,
    color: Color32,
    p: &Palette,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
    let cr = CornerRadius::same(10);
    ui.painter()
        .rect_filled(rect, cr, with_alpha(color, if p.is_light { 24 } else { 32 }));
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(1.0, with_alpha(color, 72)),
        StrokeKind::Inside,
    );
    let mut iui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    iui.centered_and_justified(|ui| {
        icons.show(ui, icon, 17.0, color);
    });
}

fn warning_banner(
    ui: &mut egui::Ui,
    icons: &mut crate::icons::IconCache,
    msg: &str,
    color: Color32,
    p: &Palette,
) {
    egui::Frame::NONE
        .fill(with_alpha(color, if p.is_light { 22 } else { 28 }))
        .stroke(Stroke::new(0.9, with_alpha(color, if p.is_light { 80 } else { 90 })))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                icons.show(ui, Icon::Info, 13.5, color);
                ui.label(RichText::new(msg).size(11.2).color(color));
            });
        });
}
