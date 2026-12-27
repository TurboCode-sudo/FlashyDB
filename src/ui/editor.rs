use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Margin, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, pos2, vec2,
};
use uuid::Uuid;

use crate::glass::{accent_button, glass_chip};
use crate::icons::{Icon, IconCache};
use crate::model::{ConnectionConfig, DatabaseSchemaTree, QueryResult, SqlEditorState};
use crate::sql_utils::{
    autocomplete_suggestions, current_word_prefix, export_csv, export_json, highlight_sql,
};
use crate::theme::{Palette, with_alpha};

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
            if glass_pill_button(ui, "Run Selection", p).clicked() {
                let text = selected_slice(&editor.sql, editor.selected_range)
                    .unwrap_or_else(|| editor.sql.clone());
                action.run_sql = Some(text);
            }
        });

        if editor.running {
            ui.spinner();
            ui.label(RichText::new("Running...").size(11.5).color(p.warning));
        }

        vertical_hairline(ui, p.divider);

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
                if glass_pill_button(ui, "CSV", p).clicked() {
                    action.export_csv = true;
                }
                vertical_hairline(ui, p.divider);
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
            key_hint(ui, "Ctrl+Enter", p);
        });
    });

    ui.add_space(6.0);

    // Editor surface (single crisp translucent layer, no nested opaque glass box)
    let total_h = ui.available_height();
    let editor_h = (total_h * 0.44).clamp(130.0, (total_h - 110.0).max(130.0));
    let font_size = 13.0;
    let p_copy = *p;

    let mut apply_autocomplete: Option<String> = None;
    let te_id = egui::Id::unique(("sql_input_id", tab_id));

    // Intercept autocomplete navigation/accept keys BEFORE TextEdit processes them
    if editor.show_autocomplete
        && !editor.autocomplete_items.is_empty()
        && ui.ctx().memory(|m| m.has_focus(te_id))
    {
        let len = editor.autocomplete_items.len();
        editor.autocomplete_selected = editor.autocomplete_selected.min(len - 1);
        ui.ctx().input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)
            {
                editor.autocomplete_selected = (editor.autocomplete_selected + 1) % len;
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)
            {
                editor.autocomplete_selected = (editor.autocomplete_selected + len - 1) % len;
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
            {
                apply_autocomplete = Some(editor.autocomplete_items[editor.autocomplete_selected].clone());
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                editor.show_autocomplete = false;
            }
        });
    }

    egui::Frame::NONE
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.glass_border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), editor_h));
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
                        let gutter_resp = ui.add(
                            egui::Label::new(
                                RichText::new(gutter_text)
                                    .monospace()
                                    .size(font_size)
                                    .color(with_alpha(p.text_muted, 195)),
                            )
                            .selectable(false),
                        );

                        // Subtle vertical hairline separator between gutter and SQL text
                        let sep_h = gutter_resp.rect.height().max(editor_h - 16.0);
                        let (sr, _) = ui.allocate_exact_size(vec2(7.0, sep_h), Sense::hover());
                        ui.painter().line_segment(
                            [
                                pos2(sr.center().x, sr.top()),
                                pos2(sr.center().x, sr.bottom()),
                            ],
                            Stroke::new(1.0, p.divider),
                        );

                        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                            let s = buf.as_str();
                            // Skip expensive syntax highlighting for very large SQL dumps to avoid UI stalls.
                            let mut job = if s.len() > 25_000 {
                                egui::text::LayoutJob::simple(
                                    s.to_owned(),
                                    egui::FontId::monospace(font_size),
                                    p_copy.text_primary,
                                    wrap_width,
                                )
                            } else {
                                highlight_sql(s, &p_copy, font_size)
                            };
                            job.wrap.max_width = wrap_width;
                            ui.fonts_mut(|f| f.layout_job(job))
                        };

                        let te = TextEdit::multiline(&mut editor.sql)
                            .id(te_id)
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

    // Frosted glass autocomplete suggestion strip (never fights caret focus)
    if editor.show_autocomplete && !editor.autocomplete_items.is_empty() {
        ui.add_space(4.0);
        egui::Frame::NONE
            .fill(p.glass_fill_strong)
            .stroke(Stroke::new(1.0, p.glass_border))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    icons.show(ui, Icon::Code, 12.0, p.accent);
                    ui.label(RichText::new("Suggestions").size(10.8).color(p.text_muted));
                    for (idx, item) in editor.autocomplete_items.iter().enumerate() {
                        let is_sel = idx == editor.autocomplete_selected;
                        if autocomplete_pill(ui, item, is_sel, p).clicked() {
                            apply_autocomplete = Some(item.clone());
                        }
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Tab accept · Arrows navigate · Esc close")
                            .size(10.0)
                            .color(p.text_muted),
                    );
                    if icons
                        .button(ui, Icon::X, 11.0, p.text_muted, "Hide suggestions")
                        .clicked()
                    {
                        editor.show_autocomplete = false;
                    }
                });
            });
    }

    if let Some(chosen) = apply_autocomplete {
        let new_byte = replace_prefix(
            &mut editor.sql,
            editor.cursor_byte,
            &editor.autocomplete_prefix,
            &chosen,
        );
        editor.cursor_byte = new_byte;
        editor.selected_range = None;
        editor.show_autocomplete = false;
        action.changed = true;
        let new_char = byte_to_char(&editor.sql, new_byte);
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), te_id) {
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(new_char),
                )));
            egui::TextEdit::store_state(ui.ctx(), te_id, state);
        }
        ui.ctx().memory_mut(|m| m.request_focus(te_id));
    }

    ui.add_space(8.0);

    // Results area
    if let Some(err) = &editor.error {
        egui::Frame::NONE
            .fill(with_alpha(p.danger, if p.is_light { 20 } else { 28 }))
            .stroke(Stroke::new(1.0, with_alpha(p.danger, if p.is_light { 76 } else { 90 })))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    glass_chip(ui, "SQL ERROR", p.danger, p);
                    ui.label(RichText::new(err).monospace().size(12.0).color(p.danger));
                });
            });
    } else if let Some(res) = &editor.result {
        render_result_table(ui, tab_id, res, p);
    } else {
        ui.vertical_centered(|ui| {
            ui.add_space(28.0);
            icons.show(ui, Icon::Code, 22.0, with_alpha(p.text_muted, 160));
            ui.add_space(6.0);
            ui.label(
                RichText::new("Run a query with Ctrl+Enter or the Run button")
                    .size(12.2)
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
    ui.add_space(5.0);
    if !res.is_rowset || res.columns.is_empty() {
        return;
    }

    // Virtualized result table: only renders visible rows so huge query outputs stay silky fast.
    let col_count = res.columns.len();
    let col_w = compute_col_widths(&res.columns, &res.rows, 96.0, 260.0);
    let total_w: f32 = col_w.iter().sum();
    let row_h = 24.0;
    let hdr_h = 28.0;
    let total_rows = res.rows.len();

    egui::Frame::NONE
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.glass_border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            let avail_h = ui.available_height().max(80.0);
            ui.set_min_size(vec2(ui.available_width(), avail_h));
            ui.set_max_height(avail_h);
            ScrollArea::horizontal()
                .id_salt(("sql_res_hscroll", tab_id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_width(total_w);
                    // Header row
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(vec2(total_w, hdr_h), Sense::hover());
                    ui.painter().rect_filled(
                        hdr_rect,
                        CornerRadius {
                            nw: 8,
                            ne: 8,
                            sw: 0,
                            se: 0,
                        },
                        with_alpha(p.text_primary, if p.is_light { 8 } else { 10 }),
                    );
                    let mut x = hdr_rect.left();
                    for cidx in 0..col_count {
                        let cw = col_w[cidx];
                        let cell_r = Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(cw, hdr_h));
                        ui.painter()
                            .with_clip_rect(cell_r.shrink2(vec2(6.0, 0.0)))
                            .text(
                                pos2(cell_r.left() + 8.0, cell_r.center().y),
                                egui::Align2::LEFT_CENTER,
                                &res.columns[cidx],
                                egui::FontId::proportional(11.6),
                                p.text_primary,
                            );
                        x += cw;
                    }

                    // Virtualized vertical body
                    ScrollArea::vertical()
                        .id_salt(("sql_res_vscroll", tab_id))
                        .max_height((avail_h - hdr_h - 14.0).max(40.0))
                        .auto_shrink([false, false])
                        .show_rows(ui, row_h, total_rows, |ui, row_range| {
                            for ridx in row_range {
                                let row = &res.rows[ridx];
                                let (rr, _) =
                                    ui.allocate_exact_size(vec2(total_w, row_h), Sense::hover());
                                if ridx % 2 == 1 {
                                    ui.painter().rect_filled(rr, 0.0, p.row_odd);
                                }
                                let mut cx = rr.left();
                                for cidx in 0..col_count {
                                    let cw = col_w[cidx];
                                    let cell_r =
                                        Rect::from_min_size(pos2(cx, rr.top()), vec2(cw, row_h));
                                    if let Some(cell) = row.get(cidx) {
                                        let clipped = ui
                                            .painter()
                                            .with_clip_rect(cell_r.shrink2(vec2(6.0, 0.0)));
                                        if cell.is_null() {
                                            clipped.text(
                                                pos2(cell_r.left() + 8.0, cell_r.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                "NULL",
                                                egui::FontId::monospace(11.2),
                                                p.text_muted,
                                            );
                                        } else {
                                            let raw = cell.to_owned_string();
                                            let disp = crate::sql_utils::truncate_cell_display(&raw, 180);
                                            clipped.text(
                                                pos2(cell_r.left() + 8.0, cell_r.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                disp.as_ref(),
                                                egui::FontId::monospace(11.2),
                                                p.text_secondary,
                                            );
                                        }
                                    }
                                    cx += cw;
                                }
                            }
                        });
                });
        });
}

fn compute_col_widths(
    columns: &[String],
    rows: &[Vec<crate::model::CellValue>],
    min_w: f32,
    max_w: f32,
) -> Vec<f32> {
    columns
        .iter()
        .enumerate()
        .map(|(cidx, name)| {
            let mut max_len = name.chars().count();
            for row in rows.iter().take(60) {
                if let Some(cell) = row.get(cidx) {
                    let l = if cell.is_null() {
                        4
                    } else {
                        cell.to_owned_string().chars().count().min(36)
                    };
                    if l > max_len {
                        max_len = l;
                    }
                }
            }
            (max_len as f32 * 7.6 + 24.0).clamp(min_w, max_w)
        })
        .collect()
}

fn vertical_hairline(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(5.0, 18.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.center().x, rect.top() + 1.0),
            pos2(rect.center().x, rect.bottom() - 1.0),
        ],
        Stroke::new(1.0, color),
    );
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t) as u8,
        (a.g() as f32 * inv + b.g() as f32 * t) as u8,
        (a.b() as f32 * inv + b.b() as f32 * t) as u8,
        (a.a() as f32 * inv + b.a() as f32 * t) as u8,
    )
}

fn paint_gloss_top(painter: &egui::Painter, rect: egui::Rect, r: u8, alpha: u8) {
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
    painter.rect_filled(top_rect, cr, Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
}

fn glass_pill_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(11.8);
    let pad = vec2(11.0, 5.5);
    let text_size = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), p.text_primary)
        .size();
    let (base_rect, resp) = ui.allocate_exact_size(text_size + pad * 2.0, Sense::click());
    let enabled = ui.is_enabled();
    let resp = if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    };
    let t_hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), enabled && resp.hovered(), 0.13);
    let t_press = ui
        .ctx()
        .animate_bool_with_time(
            resp.id.with("prs"),
            enabled && resp.is_pointer_button_down_on(),
            0.08,
        );
    let rect = base_rect.translate(vec2(0.0, t_press * 1.0));
    let cr = CornerRadius::same(12);
    if t_hover > 0.02 {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(13),
            Stroke::new(2.0, with_alpha(p.accent, (26.0 * t_hover) as u8)),
            StrokeKind::Outside,
        );
    }
    let fill = lerp_color(
        lerp_color(p.glass_fill, p.glass_fill_hover, t_hover),
        p.accent_soft,
        t_press,
    );
    let border = lerp_color(p.glass_border, p.glass_rim_top, t_hover);
    ui.painter().rect_filled(rect, cr, fill);
    let gloss_a = if p.is_light { 72.0 } else { 26.0 } + t_hover * 20.0 - t_press * 14.0;
    paint_gloss_top(ui.painter(), rect, 12, gloss_a.clamp(0.0, 255.0) as u8);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);
    let fg = if enabled {
        lerp_color(p.text_primary, p.accent, t_hover * 0.25)
    } else {
        p.text_muted
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

fn autocomplete_pill(
    ui: &mut egui::Ui,
    text: &str,
    selected: bool,
    p: &Palette,
) -> egui::Response {
    let font = egui::FontId::monospace(11.0);
    let pad = vec2(9.0, 3.2);
    let (rect, resp) = ui.allocate_exact_size(
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), p.text_primary)
            .size()
            + pad * 2.0,
        Sense::click(),
    );
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let t_sel = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("sel"), selected, 0.12);
    let t_hov = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.11);
    let cr = CornerRadius::same(12);
    if t_sel > 0.02 {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(13),
            Stroke::new(2.0, with_alpha(p.accent, (48.0 * t_sel) as u8)),
            StrokeKind::Outside,
        );
    }
    let fill = lerp_color(
        lerp_color(Color32::TRANSPARENT, p.accent_soft, t_hov),
        p.accent,
        t_sel,
    );
    let border = lerp_color(
        lerp_color(p.divider, with_alpha(p.accent, 115), t_hov),
        with_alpha(p.accent, 220),
        t_sel,
    );
    ui.painter().rect_filled(rect, cr, fill);
    if t_sel > 0.02 || t_hov > 0.02 {
        let gloss_a = (if p.is_light { 62.0 } else { 36.0 } * t_sel.max(t_hov * 0.7))
            .clamp(0.0, 255.0) as u8;
        paint_gloss_top(ui.painter(), rect, 12, gloss_a);
    }
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(0.9, border), StrokeKind::Inside);
    let sel_fg = crate::theme::contrast_text(p.accent);
    let base_fg = lerp_color(p.text_primary, p.accent, t_hov * 0.85);
    let fg = lerp_color(base_fg, sel_fg, t_sel);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

fn key_hint(ui: &mut egui::Ui, text: &str, p: &Palette) {
    let font = egui::FontId::monospace(10.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, p.text_muted);
    let pad = vec2(6.0, 2.5);
    let (rect, _) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(5), with_alpha(p.text_muted, if p.is_light { 20 } else { 26 }));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(0.75, p.divider),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, p.text_muted);
}

fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

fn byte_to_char(s: &str, byte_idx: usize) -> usize {
    let clamped = byte_idx.min(s.len());
    let mut i = clamped;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    s[..i].chars().count()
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

fn replace_prefix(sql: &mut String, cursor_byte: usize, prefix: &str, chosen: &str) -> usize {
    let needle = prefix.rsplit('.').next().unwrap_or(prefix);
    let end = cursor_byte.min(sql.len());
    let start = end.saturating_sub(needle.len());
    if start <= end && sql.is_char_boundary(start) && sql.is_char_boundary(end) {
        sql.replace_range(start..end, chosen);
        start + chosen.len()
    } else {
        end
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
