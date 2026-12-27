use eframe::egui::{self, Align2, CornerRadius, Margin, RichText, ScrollArea, Stroke, TextEdit};

use crate::app::FlashyApp;
use crate::glass::{accent_button, glass_chip, show_glass_box};
use crate::icons::Icon;
use crate::model::{DbEngine, SslMode};
use crate::sql_utils::highlight_sql;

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

    egui::Window::new(if app.conn_editing_existing {
        "Edit Connection"
    } else {
        "New Connection"
    })
    .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .collapsible(false)
    .resizable(false)
    .default_width(470.0)
    .order(egui::Order::Foreground)
    .show(ctx, |ui| {
        let cfg = &mut app.conn_draft;
        egui::Grid::new("conn_form_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Name");
                ui.add(TextEdit::singleline(&mut cfg.name).desired_width(290.0));
                ui.end_row();

                ui.label("Engine");
                egui::ComboBox::from_id_salt("conn_engine_cb")
                    .selected_text(cfg.engine.label())
                    .width(290.0)
                    .show_ui(ui, |ui| {
                        for &eng in DbEngine::ALL {
                            if ui.selectable_value(&mut cfg.engine, eng, eng.label()).changed() {
                                cfg.port = eng.default_port();
                                if eng == DbEngine::PostgreSQL && cfg.database.is_empty() {
                                    cfg.database = "postgres".into();
                                }
                            }
                        }
                    });
                ui.end_row();

                if cfg.engine == DbEngine::SQLite {
                    ui.label("File Path");
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut cfg.file_path)
                                .hint_text("path/to/database.db or :memory:")
                                .desired_width(225.0),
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
                    ui.label("Host");
                    ui.add(TextEdit::singleline(&mut cfg.host).desired_width(290.0));
                    ui.end_row();

                    ui.label("Port");
                    let mut port_str = cfg.port.to_string();
                    if ui
                        .add(TextEdit::singleline(&mut port_str).desired_width(110.0))
                        .changed()
                        && let Ok(parsed) = port_str.parse::<u16>()
                    {
                        cfg.port = parsed;
                    }
                    ui.end_row();

                    ui.label("Database");
                    ui.add(TextEdit::singleline(&mut cfg.database).desired_width(290.0));
                    ui.end_row();

                    ui.label("Username");
                    ui.add(TextEdit::singleline(&mut cfg.username).desired_width(290.0));
                    ui.end_row();

                    ui.label("Password");
                    ui.add(
                        TextEdit::singleline(&mut app.conn_password_draft)
                            .password(true)
                            .hint_text(if cfg.has_saved_password && app.conn_editing_existing {
                                "(unchanged)"
                            } else {
                                "Stored encrypted in .vault"
                            })
                            .desired_width(290.0),
                    );
                    ui.end_row();

                    ui.label("SSL Mode");
                    egui::ComboBox::from_id_salt("conn_ssl_cb")
                        .selected_text(cfg.ssl_mode.label())
                        .width(290.0)
                        .show_ui(ui, |ui| {
                            for &mode in SslMode::ALL {
                                ui.selectable_value(&mut cfg.ssl_mode, mode, mode.label());
                            }
                        });
                    ui.end_row();

                    ui.label("CA Cert");
                    let mut ca_str = cfg.ca_cert_path.clone().unwrap_or_default();
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                TextEdit::singleline(&mut ca_str)
                                    .hint_text("Optional PEM certificate path")
                                    .desired_width(225.0),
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
            ui.add_space(4.0);
            ui.label(
                RichText::new("CA certificate is ignored unless SSL Mode is VerifyCa or VerifyFull.")
                    .size(11.0)
                    .color(p.warning),
            );
        }

        ui.add_space(8.0);
        if app.conn_testing {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Testing connection...").color(p.warning));
            });
        } else if let Some((ok, msg)) = &app.conn_test_status {
            let color = if *ok { p.success } else { p.danger };
            glass_chip(ui, if *ok { "OK" } else { "FAILED" }, color, &p);
            ui.label(RichText::new(msg).size(11.5).color(color));
        }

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
}

pub fn show_preview_sql_dialog(app: &mut FlashyApp, ctx: &egui::Context) {
    if !app.preview_sql_open {
        return;
    }
    let p = app.theme.palette();

    egui::Window::new("Preview Transaction SQL")
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(true)
        .default_width(580.0)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("These statements will run inside a single BEGIN ... COMMIT transaction.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
            ui.add_space(6.0);
            let sql_text = format!(
                "BEGIN;\n{}\nCOMMIT;",
                app.preview_sql_lines.join("\n")
            );
            show_glass_box(ui, 8, Margin::same(8), &p, false, |ui| {
                ScrollArea::both().max_height(260.0).show(ui, |ui| {
                    let job = highlight_sql(&sql_text, &p, 12.0);
                    ui.add(egui::Label::new(job).selectable(true));
                });
            });
            ui.add_space(8.0);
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

        egui::Window::new("Unlock FlashyDB Vault")
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    app.icons.show(ui, Icon::Lock, 18.0, p.accent);
                    ui.label("Enter your master password to decrypt saved credentials.");
                });
                ui.add_space(6.0);
                let resp = ui.add(
                    TextEdit::singleline(&mut app.vault_pw_input)
                        .password(true)
                        .desired_width(f32::INFINITY)
                        .hint_text("Master password"),
                );
                if let Some(err) = &app.vault_error {
                    ui.label(RichText::new(err).size(11.5).color(p.danger));
                }
                ui.add_space(8.0);
                let submit = accent_button(ui, "Unlock", &p).clicked()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if submit {
                    match app.vault.unlock_with_password(&app.vault_pw_input) {
                        Ok(()) => {
                            app.vault_pw_input.clear();
                            app.vault_error = None;
                        }
                        Err(e) => app.vault_error = Some(e),
                    }
                }
            });
        return;
    }

    if !app.vault_settings_open {
        return;
    }

    egui::Window::new("Vault Security")
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(false)
        .default_width(400.0)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let status = if app.vault.has_master_password() {
                "Protected with Master Password (Argon2id + XChaCha20-Poly1305)"
            } else {
                "Protected with local random keyfile (XChaCha20-Poly1305)"
            };
            ui.label(RichText::new(status).size(11.8).color(p.text_secondary));
            ui.add_space(8.0);
            ui.label("Set or change Master Password (leave blank to use keyfile):");
            ui.add(
                TextEdit::singleline(&mut app.vault_pw_input)
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .hint_text("New master password"),
            );
            ui.add(
                TextEdit::singleline(&mut app.vault_pw_confirm)
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .hint_text("Confirm password"),
            );
            if let Some(err) = &app.vault_error {
                ui.label(RichText::new(err).size(11.5).color(p.danger));
            }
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
                            app.vault_error = Some("Enter a password or click Use Local Keyfile.".into());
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
            let _ = (CornerRadius::same(8), Stroke::NONE);
        });
}
