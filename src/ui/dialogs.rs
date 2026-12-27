use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextEdit, pos2, vec2,
};

use crate::app::FlashyApp;
use crate::glass::{accent_button, glass_chip, show_glass_box};
use crate::icons::Icon;
use crate::model::{DbEngine, SslMode};
use crate::sql_utils::highlight_sql;
use crate::theme::{Palette, with_alpha};

pub fn show_connection_dialog(app: &mut FlashyApp, ctx: &egui::Context) {
    if !app.conn_dialog_open {
        return;
    }
    let p = app.theme.palette();

    // Scrim
    egui::Area::new(egui::Id::unique("conn_dialog_scrim"))
        .fixed_pos(egui::pos2(0.0, 0.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.painter().rect_filled(screen, 0.0, p.modal_scrim);
        });

    egui::Window::new("conn_dialog_modal")
        .title_bar(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(false)
        .default_width(480.0)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            show_glass_box(ui, 16, Margin::same(20), &p, true, |ui| {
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
                                        .desired_width(226.0),
                                );
                                if ui.button("Browse").clicked()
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
                                            .desired_width(226.0),
                                    )
                                    .changed()
                                {
                                    cfg.ca_cert_path = if ca_str.trim().is_empty() {
                                        None
                                    } else {
                                        Some(ca_str)
                                    };
                                }
                                if ui.button("Browse").clicked()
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
                    if ui.button("Test Connection").clicked() {
                        app.test_draft_connection();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if accent_button(ui, "Save", &p).clicked() {
                            app.save_draft_connection();
                        }
                        if ui.button("Cancel").clicked() {
                            app.conn_dialog_open = false;
                        }
                    });
                });
            });
        });
}

pub fn show_preview_sql_dialog(app: &mut FlashyApp, ctx: &egui::Context) {
    if !app.preview_sql_open {
        return;
    }
    let p = app.theme.palette();

    egui::Area::new(egui::Id::unique("preview_sql_scrim"))
        .fixed_pos(egui::pos2(0.0, 0.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.painter().rect_filled(ctx.content_rect(), 0.0, p.modal_scrim);
        });

    egui::Window::new("preview_sql_modal")
        .title_bar(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(true)
        .default_width(600.0)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            show_glass_box(ui, 16, Margin::same(20), &p, true, |ui| {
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
                    .corner_radius(CornerRadius::same(10))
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
                        if accent_button(ui, "Commit Transaction", &p).clicked() {
                            app.commit_previewed_tab();
                            app.preview_sql_open = false;
                        }
                        if ui.button("Close").clicked() {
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
    if app.vault.is_locked() {
        egui::Area::new(egui::Id::unique("vault_lock_scrim"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.painter().rect_filled(ctx.content_rect(), 0.0, p.modal_scrim);
            });

        egui::Window::new("vault_unlock_modal")
            .title_bar(false)
            .frame(egui::Frame::NONE)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .default_width(390.0)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                show_glass_box(ui, 16, Margin::same(24), &p, true, |ui| {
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
                        .vertical_centered(|ui| accent_button(ui, "Unlock", &p).clicked())
                        .inner;
                    if btn_clicked || enter_submit {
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
        return;
    }

    if !app.vault_settings_open {
        return;
    }

    egui::Area::new(egui::Id::unique("vault_settings_scrim"))
        .fixed_pos(egui::pos2(0.0, 0.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.painter().rect_filled(ctx.content_rect(), 0.0, p.modal_scrim);
        });

    egui::Window::new("vault_security_modal")
        .title_bar(false)
        .frame(egui::Frame::NONE)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(false)
        .default_width(430.0)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            show_glass_box(ui, 16, Margin::same(22), &p, true, |ui| {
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
                    if ui.button("Use Local Keyfile").clicked() {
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
                        if accent_button(ui, "Apply", &p).clicked() {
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
                        if ui.button("Close").clicked() {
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
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                icons.show(ui, Icon::Info, 13.5, color);
                ui.label(RichText::new(msg).size(11.2).color(color));
            });
        });
}
