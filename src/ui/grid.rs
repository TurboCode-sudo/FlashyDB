use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Margin, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, pos2, vec2,
};
use uuid::Uuid;

use crate::glass::{accent_button, glass_chip};
use crate::icons::{Icon, IconCache};
use crate::model::{CellValue, GridState, GridSubTab, SortDir};
use crate::sql_utils::{
    format_bytes, looks_like_sql_where, row_matches_smart_filter, truncate_cell_display,
};
use crate::theme::{Palette, with_alpha};

pub struct GridAction {
    pub reload: bool,
    pub preview_sql: bool,
    pub commit: bool,
    pub discard: bool,
    pub export_csv: bool,
    pub export_json: bool,
    pub copy_ddl: bool,
    pub load_meta: bool,
    pub page_size_changed: Option<u32>,
}

pub fn show(
    ui: &mut egui::Ui,
    tab_id: Uuid,
    grid: &mut GridState,
    icons: &mut IconCache,
    p: &Palette,
) -> GridAction {
    let mut action = GridAction {
        reload: false,
        preview_sql: false,
        commit: false,
        discard: false,
        export_csv: false,
        export_json: false,
        copy_ddl: false,
        load_meta: false,
        page_size_changed: None,
    };

    // Sub-tabs: Data | DDL | Properties segmented pill bar
    ui.horizontal(|ui| {
        egui::Frame::NONE
            .fill(p.input_bg)
            .stroke(Stroke::new(1.0, p.glass_border))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if segment_pill(ui, "Data", grid.sub_tab == GridSubTab::Data, p).clicked() {
                    grid.sub_tab = GridSubTab::Data;
                }
                if segment_pill(ui, "DDL", grid.sub_tab == GridSubTab::Ddl, p).clicked() {
                    grid.sub_tab = GridSubTab::Ddl;
                    if grid.ddl_text.is_none() {
                        action.load_meta = true;
                    }
                }
                if segment_pill(ui, "Properties", grid.sub_tab == GridSubTab::Properties, p).clicked() {
                    grid.sub_tab = GridSubTab::Properties;
                    if grid.properties.is_none() {
                        action.load_meta = true;
                    }
                }
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if grid.table_schema.is_empty() {
                grid.table_name.clone()
            } else {
                format!("{}.{}", grid.table_schema, grid.table_name)
            };
            glass_chip(ui, &label, p.info, p);
        });
    });

    ui.add_space(6.0);

    match grid.sub_tab {
        GridSubTab::Ddl => {
            show_ddl_view(ui, tab_id, grid, icons, p, &mut action);
            return action;
        }
        GridSubTab::Properties => {
            show_properties_view(ui, grid, p, &mut action);
            return action;
        }
        GridSubTab::Data => {}
    }

    // Read-only warning banner when table lacks PK (and not SQLite rowid)
    if !grid.is_editable {
        egui::Frame::NONE
            .fill(with_alpha(p.warning, if p.is_light { 22 } else { 26 }))
            .stroke(Stroke::new(0.9, with_alpha(p.warning, if p.is_light { 78 } else { 88 })))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    icons.show(ui, Icon::Info, 13.5, p.warning);
                    ui.label(
                        RichText::new(
                            "Read-only: this table has no primary key (editing disabled to prevent unintended row updates).",
                        )
                        .size(11.3)
                        .color(p.warning),
                    );
                });
            });
        ui.add_space(5.0);
    }

    // Filter + Refresh + Export bar
    ui.horizontal(|ui| {
        icons.show(ui, Icon::Filter, 13.5, p.text_secondary);
        let where_id = egui::Id::unique(("grid_where_filter", tab_id));
        let resp = ui.add(
            TextEdit::singleline(&mut grid.where_filter)
                .id(where_id)
                .hint_text("Search all columns (Antos, >10) or SQL WHERE...")
                .desired_width(300.0),
        );
        if resp.clicked() {
            // Clear any active cell edit so the filter bar keeps focus immediately.
            grid.editing_cell = None;
            ui.ctx().memory_mut(|m| m.request_focus(where_id));
        }
        let is_sql_filter = looks_like_sql_where(&grid.where_filter);
        if !grid.where_filter.trim().is_empty() && !is_sql_filter {
            glass_chip(ui, "Smart", p.accent, p);
        }
        if !grid.where_filter.is_empty()
            && icons
                .button(ui, Icon::X, 12.0, p.text_muted, "Clear filter")
                .clicked()
        {
            grid.where_filter.clear();
            grid.page_index = 0;
            action.reload = true;
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            grid.page_index = 0;
            action.reload = true;
        }
        if compact_pill_button(ui, "Apply", p.accent, p).clicked() {
            grid.page_index = 0;
            action.reload = true;
        }
        if icons
            .button(ui, Icon::Refresh, 14.0, p.text_secondary, "Refresh")
            .clicked()
        {
            action.reload = true;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons
                .button(ui, Icon::Export, 14.0, p.text_secondary, "Export JSON")
                .clicked()
            {
                action.export_json = true;
            }
            if compact_pill_button(ui, "CSV", p.text_secondary, p).clicked() {
                action.export_csv = true;
            }
        });
    });

    // Editing & Transaction staging toolbar
    if grid.is_editable {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if compact_pill_button(ui, "+ Add Row", p.success, p).clicked()
                && let Some(res) = &grid.result
            {
                let empty_row = vec![CellValue::Null; res.columns.len()];
                grid.inserted_rows.push(empty_row);
                let new_idx = grid.inserted_rows.len() - 1;
                grid.selected_row = Some((true, new_idx));
                if !res.columns.is_empty() {
                    grid.editing_cell = Some((true, new_idx, 0));
                    grid.edit_buffer.clear();
                }
            }
            let can_del = grid.selected_row.is_some();
            ui.add_enabled_ui(can_del, |ui| {
                if compact_pill_button(ui, "Delete Row", p.danger, p).clicked()
                    && let Some((is_ins, ridx)) = grid.selected_row
                {
                    if is_ins {
                        if ridx < grid.inserted_rows.len() {
                            grid.inserted_rows.remove(ridx);
                        }
                        grid.selected_row = None;
                    } else if let Some(pos) = grid.deleted_rows.iter().position(|&x| x == ridx) {
                        grid.deleted_rows.remove(pos);
                    } else {
                        grid.deleted_rows.push(ridx);
                    }
                }
            });

            let pending = grid.pending_count();
            if pending > 0 {
                vertical_hairline(ui, p.divider);
                glass_chip(ui, &format!("{pending} pending"), p.warning, p);
                if compact_pill_button(ui, "Preview SQL", p.info, p).clicked() {
                    action.preview_sql = true;
                }
                if accent_button(ui, "Save / Commit", p).clicked() {
                    action.commit = true;
                }
                if compact_pill_button(ui, "Discard / Rollback", p.text_secondary, p).clicked() {
                    action.discard = true;
                }
            }
        });
    }

    ui.add_space(6.0);

    if grid.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Loading table rows...").color(p.text_secondary));
        });
        return action;
    }

    if let Some(err) = &grid.error {
        egui::Frame::NONE
            .fill(with_alpha(p.danger, if p.is_light { 20 } else { 28 }))
            .stroke(Stroke::new(1.0, with_alpha(p.danger, if p.is_light { 76 } else { 90 })))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.label(RichText::new(err).monospace().color(p.danger));
            });
        return action;
    }

    let Some(res) = grid.result.clone() else {
        return action;
    };

    // Apply instant client-side smart filter (plain text across all columns or >10/<10 shorthand)
    let smart_filter = if !grid.where_filter.trim().is_empty() && !looks_like_sql_where(&grid.where_filter) {
        Some(grid.where_filter.clone())
    } else {
        None
    };
    let visible_indices: Vec<usize> = match &smart_filter {
        Some(f) => res
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| row_matches_smart_filter(row, f).then_some(i))
            .collect(),
        None => (0..res.rows.len()).collect(),
    };
    let vis_total = visible_indices.len();
    let ins_total = grid.inserted_rows.len();
    let combined_total = vis_total + ins_total;

    // Reserve height for sleek pagination footer
    let footer_h = 34.0;
    let table_h = (ui.available_height() - footer_h - 6.0).max(110.0);
    let row_h = 25.0;
    let hdr_h = 28.0;
    let idx_w = 54.0;
    let col_w: Vec<f32> = res
        .columns
        .iter()
        .enumerate()
        .map(|(cidx, name)| {
            let mut max_len = name.chars().count();
            for row in res.rows.iter().take(60) {
                if let Some(cell) = row.get(cidx) {
                    let l = if cell.is_null() {
                        4
                    } else {
                        cell.to_owned_string().chars().count().min(34)
                    };
                    if l > max_len {
                        max_len = l;
                    }
                }
            }
            (max_len as f32 * 7.6 + 26.0).clamp(96.0, 260.0)
        })
        .collect();
    let total_w: f32 = idx_w + col_w.iter().sum::<f32>();

    egui::Frame::NONE
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.glass_border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), table_h));
            ui.set_max_height(table_h);
            ScrollArea::horizontal()
                .id_salt(("grid_hscroll", tab_id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_width(total_w);
                    // Header row
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(vec2(total_w, hdr_h), Sense::hover());
                    ui.painter().rect_filled(
                        hdr_rect,
                        CornerRadius {
                            nw: 10,
                            ne: 10,
                            sw: 0,
                            se: 0,
                        },
                        with_alpha(p.text_primary, if p.is_light { 8 } else { 10 }),
                    );
                    ui.painter().text(
                        pos2(hdr_rect.left() + 10.0, hdr_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        "#",
                        egui::FontId::proportional(10.5),
                        p.text_muted,
                    );
                    let mut hx = hdr_rect.left() + idx_w;
                    for (cidx, col) in res.columns.iter().enumerate() {
                        let cw = col_w[cidx];
                        let cell_r = egui::Rect::from_min_size(pos2(hx, hdr_rect.top()), vec2(cw, hdr_h));
                        let is_sorted = grid.sort_col.as_deref() == Some(col.as_str());
                        if is_sorted {
                            ui.painter().rect_filled(
                                cell_r,
                                0.0,
                                with_alpha(p.accent, if p.is_light { 18 } else { 24 }),
                            );
                        }
                        let mut cell_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(cell_r)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        cell_ui.add_space(8.0);
                        let label = RichText::new(col)
                            .strong()
                            .size(11.6)
                            .color(if is_sorted { p.accent } else { p.text_primary });
                        let resp = cell_ui
                            .add(egui::Label::new(label).truncate().sense(Sense::click()))
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if is_sorted {
                            paint_sort_arrow(&mut cell_ui, grid.sort_dir, p.accent);
                        }
                        if resp.clicked() {
                            if is_sorted {
                                grid.sort_dir = match grid.sort_dir {
                                    SortDir::Asc => SortDir::Desc,
                                    SortDir::Desc => SortDir::Asc,
                                };
                            } else {
                                grid.sort_col = Some(col.clone());
                                grid.sort_dir = SortDir::Asc;
                            }
                            grid.page_index = 0;
                            action.reload = true;
                        }
                        hx += cw;
                    }

                    // Virtualized rows — only paints visible rows so huge tables stay blazingly fast!
                    ScrollArea::vertical()
                        .id_salt(("grid_vscroll", tab_id))
                        .max_height((table_h - hdr_h - 10.0).max(50.0))
                        .auto_shrink([false, false])
                        .show_rows(ui, row_h, combined_total, |ui, row_range| {
                            for v_idx in row_range {
                                let (rr, _) =
                                    ui.allocate_exact_size(vec2(total_w, row_h), Sense::hover());
                                if v_idx < vis_total {
                                    let ridx = visible_indices[v_idx];
                                    let row = &res.rows[ridx];
                                    let is_deleted = grid.deleted_rows.contains(&ridx);
                                    let is_dirty = grid.edits.contains_key(&ridx);
                                    let is_selected = grid.selected_row == Some((false, ridx));
                                    let base_bg = if is_deleted {
                                        with_alpha(p.danger, if p.is_light { 22 } else { 26 })
                                    } else if is_dirty {
                                        with_alpha(p.warning, if p.is_light { 20 } else { 24 })
                                    } else if is_selected {
                                        p.accent_soft
                                    } else if v_idx % 2 == 1 {
                                        p.row_odd
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let hover_id =
                                        ui.make_persistent_id(("grid_row_hov", tab_id, ridx));
                                    let hovered = ui.rect_contains_pointer(rr);
                                    let t_row_hov =
                                        ui.ctx().animate_bool_with_time(hover_id, hovered, 0.10);
                                    let row_bg = if is_selected || is_deleted || is_dirty {
                                        base_bg
                                    } else {
                                        lerp_color(
                                            base_bg,
                                            with_alpha(p.accent, if p.is_light { 14 } else { 18 }),
                                            t_row_hov,
                                        )
                                    };
                                    if row_bg != Color32::TRANSPARENT {
                                        ui.painter().rect_filled(rr, 0.0, row_bg);
                                    }

                                    let marker_r = egui::Rect::from_min_size(rr.min, vec2(idx_w, row_h));
                                    let mut mui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(marker_r)
                                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                    );
                                    mui.add_space(8.0);
                                    let clicked = if is_deleted {
                                        row_marker_badge(&mut mui, "DEL", p.danger, p).clicked()
                                    } else if is_dirty {
                                        row_marker_badge(&mut mui, "MOD", p.warning, p).clicked()
                                    } else {
                                        let num = format!(
                                            "{}",
                                            grid.page_index * grid.page_size + ridx as u32 + 1
                                        );
                                        mui.add(
                                            egui::Label::new(
                                                RichText::new(num)
                                                    .monospace()
                                                    .size(10.5)
                                                    .color(if is_selected { p.accent } else { p.text_muted }),
                                            )
                                            .sense(Sense::click()),
                                        )
                                        .clicked()
                                    };
                                    if clicked {
                                        grid.selected_row = Some((false, ridx));
                                    }

                                    let mut cx = rr.left() + idx_w;
                                    for (cidx, orig_cell) in row.iter().enumerate() {
                                        let cw = col_w[cidx];
                                        let cell = grid
                                            .edits
                                            .get(&ridx)
                                            .and_then(|m| m.get(&cidx))
                                            .unwrap_or(orig_cell)
                                            .clone();
                                        let cr = egui::Rect::from_min_size(
                                            pos2(cx, rr.top()),
                                            vec2(cw, row_h),
                                        );
                                        let mut cui = ui.new_child(
                                            egui::UiBuilder::new()
                                                .max_rect(cr.shrink2(vec2(6.0, 0.0)))
                                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                        );
                                        render_editable_cell(
                                            &mut cui, tab_id, grid, false, ridx, cidx, &cell, is_deleted, is_dirty, p,
                                        );
                                        cx += cw;
                                    }
                                } else {
                                    let ridx = v_idx - vis_total;
                                    let is_selected = grid.selected_row == Some((true, ridx));
                                    let row_bg = if is_selected {
                                        p.accent_soft
                                    } else {
                                        with_alpha(p.success, if p.is_light { 18 } else { 22 })
                                    };
                                    ui.painter().rect_filled(rr, 0.0, row_bg);
                                    let marker_r = egui::Rect::from_min_size(rr.min, vec2(idx_w, row_h));
                                    let mut mui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(marker_r)
                                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                    );
                                    mui.add_space(6.0);
                                    if row_marker_badge(&mut mui, "NEW", p.success, p).clicked() {
                                        grid.selected_row = Some((true, ridx));
                                    }
                                    let mut cx = rr.left() + idx_w;
                                    let cols = grid.inserted_rows[ridx].len();
                                    for cidx in 0..cols {
                                        let cw = col_w.get(cidx).copied().unwrap_or(110.0);
                                        let cell = grid.inserted_rows[ridx][cidx].clone();
                                        let cr = egui::Rect::from_min_size(
                                            pos2(cx, rr.top()),
                                            vec2(cw, row_h),
                                        );
                                        let mut cui = ui.new_child(
                                            egui::UiBuilder::new()
                                                .max_rect(cr.shrink2(vec2(6.0, 0.0)))
                                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                        );
                                        render_editable_cell(
                                            &mut cui, tab_id, grid, true, ridx, cidx, &cell, false, false, p,
                                        );
                                        cx += cw;
                                    }
                                }
                            }
                        });
                });
        });

    // Sleek pagination footer
    ui.add_space(5.0);
    ui.horizontal(|ui| {
        let count_msg = if smart_filter.is_some() {
            format!("{} / {} rows match", vis_total, res.rows.len())
        } else {
            format!("{} rows on page", res.rows.len())
        };
        ui.label(
            RichText::new(count_msg)
                .monospace()
                .size(10.8)
                .color(p.text_muted),
        );
        if grid.inserted_rows.len() > 0 {
            ui.label(
                RichText::new(format!("+{} staged", grid.inserted_rows.len()))
                    .monospace()
                    .size(10.8)
                    .color(p.success),
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let has_more = res.rows.len() as u32 >= grid.page_size;
            ui.add_enabled_ui(has_more, |ui| {
                if compact_pill_button(ui, "Next", p.text_primary, p).clicked() {
                    grid.page_index += 1;
                    action.reload = true;
                }
            });
            ui.label(
                RichText::new(format!("Page {}", grid.page_index + 1))
                    .monospace()
                    .size(11.2)
                    .color(p.text_secondary),
            );
            ui.add_enabled_ui(grid.page_index > 0, |ui| {
                if compact_pill_button(ui, "Prev", p.text_primary, p).clicked() {
                    grid.page_index = grid.page_index.saturating_sub(1);
                    action.reload = true;
                }
            });

            vertical_hairline(ui, p.divider);

            let mut ps = grid.page_size;
            egui::ComboBox::from_id_salt(("page_size", tab_id))
                .selected_text(format!("{ps}/pg"))
                .width(74.0)
                .show_ui(ui, |ui| {
                    for opt in [100u32, 500, 1000] {
                        if ui.selectable_value(&mut ps, opt, format!("{opt}")).changed() {
                            grid.page_size = opt;
                            grid.page_index = 0;
                            action.page_size_changed = Some(opt);
                            action.reload = true;
                        }
                    }
                });
        });
    });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_editable_cell(
    ui: &mut egui::Ui,
    tab_id: Uuid,
    grid: &mut GridState,
    is_inserted: bool,
    ridx: usize,
    cidx: usize,
    cell: &CellValue,
    is_deleted: bool,
    is_dirty: bool,
    p: &Palette,
) {
    let is_editing = grid.editing_cell == Some((is_inserted, ridx, cidx));
    let focus_track_id = egui::Id::unique(("grid_last_focused_edit", tab_id));
    if is_editing {
        let cell_id = egui::Id::unique(("grid_cell_edit", tab_id, is_inserted, ridx, cidx));
        let te = ui.add(
            TextEdit::singleline(&mut grid.edit_buffer)
                .id(cell_id)
                .desired_width(140.0)
                .font(egui::FontId::monospace(11.3)),
        );
        let already_focused = ui
            .ctx()
            .data(|d| d.get_temp::<Option<(bool, usize, usize)>>(focus_track_id).flatten())
            == Some((is_inserted, ridx, cidx));
        if !already_focused {
            te.request_focus();
            ui.ctx().data_mut(|d| {
                d.insert_temp(focus_track_id, Some((is_inserted, ridx, cidx)));
            });
        }
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if esc {
            grid.editing_cell = None;
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<(bool, usize, usize)>>(focus_track_id, None));
        } else if enter || (already_focused && te.lost_focus()) {
            let new_val = CellValue::from_user_input(&grid.edit_buffer);
            if is_inserted {
                if let Some(row) = grid.inserted_rows.get_mut(ridx)
                    && let Some(slot) = row.get_mut(cidx)
                {
                    *slot = new_val;
                }
            } else {
                grid.edits.entry(ridx).or_default().insert(cidx, new_val);
            }
            grid.editing_cell = None;
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<(bool, usize, usize)>>(focus_track_id, None));
        }
        return;
    }

    let raw_text = if cell.is_null() {
        "NULL".to_owned()
    } else {
        cell.to_owned_string()
    };
    let text = truncate_cell_display(&raw_text, 180).into_owned();
    let color = if is_deleted {
        p.danger
    } else if is_inserted {
        p.success
    } else if is_dirty {
        p.warning
    } else if cell.is_null() {
        p.text_muted
    } else {
        p.text_secondary
    };
    let mut rt = RichText::new(text).monospace().size(11.3).color(color);
    if cell.is_null() {
        rt = rt.italics();
    }
    if is_deleted {
        rt = rt.strikethrough();
    }
    let resp = ui.add(egui::Label::new(rt).sense(Sense::click()));
    let t_hov = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("cell_hov"), resp.hovered(), 0.11);
    if t_hov > 0.01 {
        let base_a = if p.is_light { 16.0 } else { 20.0 };
        ui.painter().rect_filled(
            resp.rect.expand2(vec2(3.0, 1.5)),
            CornerRadius::same(4),
            with_alpha(p.accent, (base_a * t_hov) as u8),
        );
    }
    if resp.clicked() {
        grid.selected_row = Some((is_inserted, ridx));
    }
    if resp.double_clicked() && grid.is_editable && !is_deleted {
        grid.selected_row = Some((is_inserted, ridx));
        grid.editing_cell = Some((is_inserted, ridx, cidx));
        grid.edit_buffer = if cell.is_null() {
            String::new()
        } else {
            cell.to_owned_string()
        };
    }
}

fn show_ddl_view(
    ui: &mut egui::Ui,
    tab_id: Uuid,
    grid: &mut GridState,
    icons: &mut IconCache,
    p: &Palette,
    action: &mut GridAction,
) {
    ui.horizontal(|ui| {
        if icons
            .button(ui, Icon::Copy, 14.0, p.text_secondary, "Copy DDL")
            .clicked()
        {
            action.copy_ddl = true;
        }
        if compact_pill_button(ui, "Refresh DDL", p.text_secondary, p).clicked() {
            action.load_meta = true;
        }
    });
    ui.add_space(6.0);
    let text = grid.ddl_text.as_deref().unwrap_or("-- Loading DDL...");
    egui::Frame::NONE
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.glass_border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), ui.available_height().max(120.0)));
            ScrollArea::both()
                .id_salt(("ddl_scroll", tab_id))
                .show(ui, |ui| {
                    let job = crate::sql_utils::highlight_sql(text, p, 12.5);
                    ui.add(egui::Label::new(job).selectable(true));
                });
        });
}

fn show_properties_view(
    ui: &mut egui::Ui,
    grid: &mut GridState,
    p: &Palette,
    action: &mut GridAction,
) {
    ui.horizontal(|ui| {
        if compact_pill_button(ui, "Refresh Properties", p.text_secondary, p).clicked() {
            action.load_meta = true;
        }
    });
    ui.add_space(6.0);
    egui::Frame::NONE
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.glass_border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), 120.0));
            let Some(props) = &grid.properties else {
                ui.label(RichText::new("Loading table properties...").color(p.text_muted));
                return;
            };
            let rows = vec![
                ("Schema", props.schema.clone()),
                ("Name", props.name.clone()),
                ("Kind", format!("{:?}", props.kind)),
                (
                    "Row Count",
                    props
                        .row_count
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "Unknown".into()),
                ),
                (
                    "Size",
                    props
                        .size_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "Unknown".into()),
                ),
                ("Columns", props.column_count.to_string()),
                ("Indexes", props.index_count.to_string()),
                (
                    "Primary Key",
                    if props.pk_columns.is_empty() {
                        "(none)".into()
                    } else {
                        props.pk_columns.join(", ")
                    },
                ),
            ];
            for (i, (k, v)) in rows.into_iter().enumerate() {
                if i > 0 {
                    let w = ui.available_width().max(1.0);
                    let (lr, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [pos2(lr.left(), lr.center().y), pos2(lr.right(), lr.center().y)],
                        Stroke::new(0.8, p.divider),
                    );
                }
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [130.0, 26.0],
                        egui::Label::new(
                            RichText::new(k).strong().size(12.0).color(p.text_secondary),
                        ),
                    );
                    ui.label(RichText::new(v).monospace().size(12.0).color(p.text_primary));
                });
            }
        });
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

fn segment_pill(ui: &mut egui::Ui, label: &str, active: bool, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(11.8);
    let pad = vec2(12.5, 4.8);
    let size = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), p.text_primary)
        .size()
        + pad * 2.0;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let t_act = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("act"), active, 0.16);
    let t_hov = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let cr = CornerRadius::same(12);
    let fill = lerp_color(
        lerp_color(Color32::TRANSPARENT, p.glass_fill_hover, t_hov),
        p.accent_soft,
        t_act,
    );
    if fill.a() > 0 {
        ui.painter().rect_filled(rect, cr, fill);
    }
    if t_act > 0.01 {
        let gloss_a = (if p.is_light { 62.0 } else { 26.0 } * t_act).clamp(0.0, 255.0) as u8;
        paint_gloss_top(ui.painter(), rect, 12, gloss_a);
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(0.9, with_alpha(p.accent, (115.0 * t_act) as u8)),
            StrokeKind::Inside,
        );
    }
    let fg = lerp_color(p.text_secondary, p.text_primary, t_act.max(t_hov * 0.6));
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

fn compact_pill_button(ui: &mut egui::Ui, label: &str, tint: Color32, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(11.3);
    let pad = vec2(10.0, 4.2);
    let text_size = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), tint)
        .size();
    let (base_rect, resp) = ui.allocate_exact_size(text_size + pad * 2.0, Sense::click());
    let enabled = ui.is_enabled();
    let resp = if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    };
    let t_hov = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), enabled && resp.hovered(), 0.13);
    let t_prs = ui
        .ctx()
        .animate_bool_with_time(
            resp.id.with("prs"),
            enabled && resp.is_pointer_button_down_on(),
            0.08,
        );
    let rect = base_rect.translate(vec2(0.0, t_prs * 1.0));
    let cr = CornerRadius::same(12);
    if t_hov > 0.02 {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(13),
            Stroke::new(2.0, with_alpha(tint, (32.0 * t_hov) as u8)),
            StrokeKind::Outside,
        );
    }
    let fill_base = with_alpha(tint, if p.is_light { 16 } else { 22 });
    let fill_hov = with_alpha(tint, if p.is_light { 36 } else { 44 });
    let fill = lerp_color(
        lerp_color(fill_base, fill_hov, t_hov),
        with_alpha(tint, if p.is_light { 48 } else { 58 }),
        t_prs,
    );
    let border = lerp_color(with_alpha(tint, 56), with_alpha(tint, 128), t_hov);
    ui.painter().rect_filled(rect, cr, fill);
    let gloss_a = if p.is_light { 58.0 } else { 24.0 } + t_hov * 20.0 - t_prs * 12.0;
    paint_gloss_top(ui.painter(), rect, 12, gloss_a.clamp(0.0, 255.0) as u8);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(0.85, border), StrokeKind::Inside);
    let fg = if enabled { tint } else { with_alpha(tint, 110) };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

fn row_marker_badge(ui: &mut egui::Ui, label: &str, color: Color32, p: &Palette) -> egui::Response {
    let font = egui::FontId::monospace(9.0);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let pad = vec2(4.5, 1.5);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(4),
        with_alpha(color, if p.is_light { 28 } else { 38 }),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(0.75, with_alpha(color, 95)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, color);
    resp
}

fn paint_sort_arrow(ui: &mut egui::Ui, dir: SortDir, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    let c = rect.center();
    let pts = match dir {
        SortDir::Asc => vec![
            pos2(c.x, c.y - 2.6),
            pos2(c.x - 3.2, c.y + 2.2),
            pos2(c.x + 3.2, c.y + 2.2),
        ],
        SortDir::Desc => vec![
            pos2(c.x - 3.2, c.y - 2.2),
            pos2(c.x + 3.2, c.y - 2.2),
            pos2(c.x, c.y + 2.6),
        ],
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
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
