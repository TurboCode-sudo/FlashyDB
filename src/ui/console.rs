use eframe::egui::{self, Margin, RichText, ScrollArea};

use crate::app::FlashyApp;
use crate::glass::show_glass_box;
use crate::icons::Icon;
use crate::model::LogLevel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleTab {
    #[default]
    Logs,
    History,
}

pub fn show(app: &mut FlashyApp, ui: &mut egui::Ui) {
    let p = app.theme.palette();
    let mut run_from_history: Option<String> = None;

    show_glass_box(ui, 12, Margin::symmetric(10, 6), &p, false, |ui| {
        ui.set_min_size(egui::vec2(ui.available_width(), ui.available_height()));
        ui.horizontal(|ui| {
            let log_sel = app.console_tab == ConsoleTab::Logs;
            if ui
                .selectable_label(log_sel, RichText::new("Console").size(12.0).strong())
                .clicked()
            {
                app.console_tab = ConsoleTab::Logs;
            }
            let hist_sel = app.console_tab == ConsoleTab::History;
            if ui
                .selectable_label(
                    hist_sel,
                    RichText::new(format!("History ({})", app.session.history.len()))
                        .size(12.0)
                        .strong(),
                )
                .clicked()
            {
                app.console_tab = ConsoleTab::History;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app
                    .icons
                    .button(ui, Icon::X, 13.0, p.text_muted, "Close Console")
                    .clicked()
                {
                    app.session.console_open = false;
                    app.save_session_quiet();
                }
                if app.console_tab == ConsoleTab::Logs {
                    if app
                        .icons
                        .button(ui, Icon::Trash, 13.0, p.text_muted, "Clear Logs")
                        .clicked()
                    {
                        app.logs.clear();
                    }
                } else if app
                    .icons
                    .button(ui, Icon::Trash, 13.0, p.text_muted, "Clear History")
                    .clicked()
                {
                    app.session.history.clear();
                    app.save_session_quiet();
                }
            });
        });

        ui.separator();

        ScrollArea::vertical()
            .id_salt("console_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(app.console_tab == ConsoleTab::Logs)
            .show(ui, |ui| match app.console_tab {
                ConsoleTab::Logs => {
                    if app.logs.is_empty() {
                        ui.label(RichText::new("No log entries yet.").size(11.5).color(p.text_muted));
                    } else {
                        for entry in &app.logs {
                            let color = match entry.level {
                                LogLevel::Info => p.text_secondary,
                                LogLevel::Success => p.success,
                                LogLevel::Warning => p.warning,
                                LogLevel::Error => p.danger,
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(&entry.timestamp)
                                        .monospace()
                                        .size(11.0)
                                        .color(p.text_muted),
                                );
                                if !entry.connection_name.is_empty() {
                                    ui.label(
                                        RichText::new(format!("[{}]", entry.connection_name))
                                            .size(11.0)
                                            .color(p.info),
                                    );
                                }
                                ui.label(
                                    RichText::new(&entry.message)
                                        .monospace()
                                        .size(11.2)
                                        .color(color),
                                );
                                if let Some(ms) = entry.duration_ms {
                                    ui.label(
                                        RichText::new(format!("({ms} ms)"))
                                            .monospace()
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                }
                                if let Some(rc) = entry.row_count {
                                    ui.label(
                                        RichText::new(format!("{rc} rows"))
                                            .monospace()
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                }
                            });
                        }
                    }
                }
                ConsoleTab::History => {
                    if app.session.history.is_empty() {
                        ui.label(RichText::new("No query history yet.").size(11.5).color(p.text_muted));
                    } else {
                        for entry in app.session.history.iter().rev() {
                            ui.horizontal(|ui| {
                                let st_color = if entry.ok { p.success } else { p.danger };
                                ui.label(
                                    RichText::new(&entry.timestamp)
                                        .monospace()
                                        .size(10.8)
                                        .color(p.text_muted),
                                );
                                ui.label(
                                    RichText::new(format!("{} ms", entry.duration_ms))
                                        .monospace()
                                        .size(10.8)
                                        .color(st_color),
                                );
                                ui.label(
                                    RichText::new(format!("{} rows", entry.rows))
                                        .monospace()
                                        .size(10.8)
                                        .color(p.text_muted),
                                );
                                let preview: String = entry
                                    .sql
                                    .replace('\n', " ")
                                    .chars()
                                    .take(90)
                                    .collect();
                                ui.label(
                                    RichText::new(preview)
                                        .monospace()
                                        .size(11.2)
                                        .color(p.text_primary),
                                );
                                if ui.small_button("Load").clicked() {
                                    run_from_history = Some(entry.sql.clone());
                                }
                            });
                            if let Some(err) = &entry.error {
                                ui.label(
                                    RichText::new(format!("  Error: {err}"))
                                        .monospace()
                                        .size(10.5)
                                        .color(p.danger),
                                );
                            }
                        }
                    }
                }
            });
    });

    if let Some(sql) = run_from_history {
        app.load_sql_into_active_or_new(sql);
    }
}
