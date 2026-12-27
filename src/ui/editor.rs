use eframe::egui::{self, CornerRadius, Margin, RichText, ScrollArea, Stroke, TextEdit};
use uuid::Uuid;

use crate::glass::{accent_button, glass_chip, show_glass_box};
use crate::icons::{Icon, IconCache};
use crate::model::{ConnectionConfig, DatabaseSchemaTree, QueryResult, SqlEditorState};
use crate::sql_utils::{
    autocomplete_suggestions, current_word_prefix, export_csv, export_json, highlight_sql,
};
use crate::theme::Palette;

pub struct EditorAction {
    pub run_sql: Option<String>,
    pub new_connection: Option<Uuid>,
    pub new_schema: Option<String>,
    pub export_csv: bool,
    pub export_json: bool,
    pub open_file: bool,
    pub save_file: bool,
    pub changed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    tab_id: Uuid,
    editor: &mut SqlEditorState,
    selected_conn: Option<Uuid>,
    selected_schema: &str,
    connections: &[ConnectionConfig],
    active_conn_ids: &[Uuid],
    active_schema_tree: Option<&DatabaseSchemaTree>,
    icons: &mut IconCache,
    p: &Palette,
) -> EditorAction {
    let mut action = EditorAction {
        run_sql: None,
        new_connection: None,
        new_schema: None,
        export_csv: false,
        export_json: false,
        open_file: false,
        save_file: false,
        changed: false,
    };

    // Toolbar
    ui.horizontal(|ui| {
        let can_run = selected_conn
            .map(|id| active_conn_ids.contains(&id))
            .unwrap_or(false)
            && !editor.running;

        ui.add_enabled_ui(can_run, |ui| {
            if accent_button(ui, "Run", p).clicked() {
                action.run_sql = Some(editor.sql.clone());
            }
            if ui.button("Run Selection").clicked() {
                let text = selected_slice(&editor.sql, editor.selected_range)
                    .unwrap_or_else(|| editor.sql.clone());
                action.run_sql = Some(text);
            }
        });

        if editor.running {
            ui.spinner();
            ui.label(RichText::new("Running...").size(11.5).color(p.warning));
        }

        ui.separator();

        // Connection picker
        let mut conn_val = selected_conn;
        let conn_label = conn_val
            .and_then(|id| connections.iter().find(|c| c.id == id))
            .map(|c| {
                if active_conn_ids.contains(&c.id) {
                    c.name.clone()
                } else {
                    format!("{} (offline)", c.name)
                }
            })
            .unwrap_or_else(|| "Select Connection".into());

        egui::ComboBox::from_id_salt(("tab_conn", tab_id))
            .selected_text(RichText::new(conn_label).size(12.0).color(p.text_primary))
            .width(175.0)
            .show_ui(ui, |ui| {
                for c in connections {
                    let label = if active_conn_ids.contains(&c.id) {
                        format!("[{}] {}", c.engine.short(), c.name)
                    } else {
                        format!("[{}] {} (offline)", c.engine.short(), c.name)
                    };
                    if ui.selectable_value(&mut conn_val, Some(c.id), label).changed() {
                        action.new_connection = conn_val;
                    }
                }
            });

        // Schema picker
        if let Some(tree) = active_schema_tree {
            let mut schema_val = selected_schema.to_owned();
            let s_label = if schema_val.is_empty() {
                "Default Schema".into()
            } else {
                schema_val.clone()
            };
            egui::ComboBox::from_id_salt(("tab_schema", tab_id))
                .selected_text(RichText::new(s_label).size(12.0).color(p.text_secondary))
                .width(130.0)
                .show_ui(ui, |ui| {
                    for s in tree.schema_names() {
                        if ui.selectable_value(&mut schema_val, s.clone(), &s).changed() {
                            action.new_schema = Some(s);
                        }
                    }
                });
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(res) = &editor.result
                && res.is_rowset
            {
                if icons
                    .button(ui, Icon::Export, 14.0, p.text_secondary, "Export JSON")
                    .clicked()
                {
                    action.export_json = true;
                }
                if ui.small_button("CSV").clicked() {
                    action.export_csv = true;
                }
            }
            if icons
                .button(ui, Icon::Save, 14.0, p.text_secondary, "Save SQL File")
                .clicked()
            {
                action.save_file = true;
            }
            if icons
                .button(ui, Icon::SqlFile, 14.0, p.text_secondary, "Open SQL File")
                .clicked()
            {
                action.open_file = true;
            }
            ui.label(
                RichText::new("Ctrl+Enter: Run")
                    .size(11.0)
                    .color(p.text_muted),
            );
        });
    });

    ui.add_space(4.0);

    // Editor area with line numbers gutter and syntax highlighting
    let total_h = ui.available_height();
    let editor_h = (total_h * 0.44).clamp(130.0, (total_h - 110.0).max(130.0));
    let font_size = 13.0;
    let p_copy = *p;

    let mut apply_autocomplete: Option<String> = None;

    show_glass_box(ui, 10, Margin::same(6), p, false, |ui| {
        ui.set_min_size(egui::vec2(ui.available_width(), editor_h));
        ScrollArea::vertical()
            .id_salt(("sql_ed_scroll", tab_id))
            .max_height(editor_h)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    // Line numbers gutter
                    let line_count = editor.sql.lines().count().max(1)
                        + usize::from(editor.sql.ends_with('\n'));
                    let gutter_text: String = (1..=line_count)
                        .map(|n| format!("{n:>3}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.add(
                        egui::Label::new(
                            RichText::new(gutter_text)
                                .monospace()
                                .size(font_size)
                                .color(p.text_muted),
                        )
                        .selectable(false),
                    );
                    ui.separator();

                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                        let mut job = highlight_sql(buf.as_str(), &p_copy, font_size);
                        job.wrap.max_width = wrap_width;
                        ui.fonts_mut(|f| f.layout_job(job))
                    };

                    let te = TextEdit::multiline(&mut editor.sql)
                        .id_salt(("sql_input", tab_id))
                        .font(egui::FontId::monospace(font_size))
                        .code_editor()
                        .lock_focus(true)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .desired_rows((editor_h / 18.0) as usize)
                        .layouter(&mut layouter);

                    let output = te.show(ui);
                    if output.response.changed() {
                        action.changed = true;
                    }

                    if let Some(range) = output.cursor_range {
                        let a = range.primary.index;
                        let b = range.secondary.index;
                        let byte_a = char_to_byte(&editor.sql, a.into());
                        let byte_b = char_to_byte(&editor.sql, b.into());
                        editor.cursor_byte = byte_a;
                        editor.selected_range = if a != b {
                            Some((byte_a.min(byte_b), byte_a.max(byte_b)))
                        } else {
                            None
                        };

                        // Ctrl+Enter runs selection or full script
                        if output.response.has_focus()
                            && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter))
                        {
                            let run_text = selected_slice(&editor.sql, editor.selected_range)
                                .unwrap_or_else(|| editor.sql.clone());
                            action.run_sql = Some(run_text);
                        }

                        // Refresh autocomplete on edit or Ctrl+Space
                        let trigger_ac = output.response.changed()
                            || (output.response.has_focus()
                                && ui.input(|i| {
                                    i.modifiers.ctrl && i.key_pressed(egui::Key::Space)
                                }));
                        if trigger_ac {
                            let prefix = current_word_prefix(&editor.sql, editor.cursor_byte);
                            let items = autocomplete_suggestions(
                                &prefix,
                                selected_schema,
                                active_schema_tree,
                            );
                            editor.autocomplete_prefix = prefix;
                            editor.autocomplete_items = items;
                            editor.autocomplete_selected = 0;
                            editor.show_autocomplete = !editor.autocomplete_items.is_empty();
                        }
                    }

                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        editor.show_autocomplete = false;
                    }
                });
            });
    });

    // Autocomplete suggestion bar (inline liquid glass pill strip, never fights caret focus)
    if editor.show_autocomplete && !editor.autocomplete_items.is_empty() {
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            icons.show(ui, Icon::Code, 12.0, p.accent);
            ui.label(RichText::new("Suggestions:").size(11.0).color(p.text_muted));
            for item in &editor.autocomplete_items {
                if ui
                    .add(
                        egui::Button::new(RichText::new(item).monospace().size(11.2))
                            .corner_radius(CornerRadius::same(6))
                            .stroke(Stroke::new(1.0, p.glass_border)),
                    )
                    .clicked()
                {
                    apply_autocomplete = Some(item.clone());
                }
            }
            if icons
                .button(ui, Icon::X, 11.0, p.text_muted, "Hide suggestions")
                .clicked()
            {
                editor.show_autocomplete = false;
            }
        });
    }

    if let Some(chosen) = apply_autocomplete {
        replace_prefix(&mut editor.sql, editor.cursor_byte, &editor.autocomplete_prefix, &chosen);
        editor.show_autocomplete = false;
        action.changed = true;
    }

    ui.add_space(6.0);

    // Results area
    if let Some(err) = &editor.error {
        show_glass_box(ui, 10, Margin::same(10), p, false, |ui| {
            ui.horizontal(|ui| {
                glass_chip(ui, "SQL ERROR", p.danger, p);
                ui.label(RichText::new(err).monospace().size(12.0).color(p.danger));
            });
        });
    } else if let Some(res) = &editor.result {
        render_result_table(ui, tab_id, res, p);
    } else {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(
                RichText::new("Run a query with Ctrl+Enter or the Run button")
                    .size(12.5)
                    .color(p.text_muted),
            );
        });
    }

    action
}

fn render_result_table(ui: &mut egui::Ui, tab_id: Uuid, res: &QueryResult, p: &Palette) {
    ui.horizontal(|ui| {
        glass_chip(ui, &res.status_message, p.success, p);
    });
    ui.add_space(4.0);
    if !res.is_rowset || res.columns.is_empty() {
        return;
    }

    show_glass_box(ui, 10, Margin::same(6), p, false, |ui| {
        ScrollArea::both()
            .id_salt(("sql_res_scroll", tab_id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new(("sql_res_grid", tab_id))
                    .striped(true)
                    .min_col_width(80.0)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for col in &res.columns {
                            ui.label(
                                RichText::new(col)
                                    .strong()
                                    .size(12.0)
                                    .color(p.text_primary),
                            );
                        }
                        ui.end_row();
                        for row in res.rows.iter().take(1000) {
                            for cell in row {
                                if cell.is_null() {
                                    ui.label(
                                        RichText::new("NULL")
                                            .monospace()
                                            .italics()
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(cell.to_owned_string())
                                            .monospace()
                                            .size(11.5)
                                            .color(p.text_secondary),
                                    );
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
    });
}

fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

fn selected_slice(s: &str, range: Option<(usize, usize)>) -> Option<String> {
    let (a, b) = range?;
    if b <= s.len() && a < b {
        let slice = s[a..b].trim();
        if !slice.is_empty() {
            return Some(slice.to_owned());
        }
    }
    None
}

fn replace_prefix(sql: &mut String, cursor_byte: usize, prefix: &str, chosen: &str) {
    let needle = prefix.rsplit('.').next().unwrap_or(prefix);
    let end = cursor_byte.min(sql.len());
    let start = end.saturating_sub(needle.len());
    if start <= end && sql.is_char_boundary(start) && sql.is_char_boundary(end) {
        sql.replace_range(start..end, chosen);
    }
}

pub fn save_export_dialog(result: &QueryResult, as_json: bool) -> Option<Result<String, String>> {
    let ext = if as_json { "json" } else { "csv" };
    let path = rfd::FileDialog::new()
        .add_filter(ext.to_uppercase(), &[ext])
        .set_file_name(format!("flashydb_export.{ext}"))
        .save_file()?;
    let data = if as_json {
        export_json(result)
    } else {
        export_csv(result)
    };
    Some(
        std::fs::write(&path, data)
            .map(|_| format!("Exported to {}", path.display()))
            .map_err(|e| format!("Export failed: {e}")),
    )
}
