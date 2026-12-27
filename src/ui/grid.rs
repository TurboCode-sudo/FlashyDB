use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Margin, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, pos2, vec2,
};
use uuid::Uuid;

use crate::glass::{accent_button, glass_chip};
use crate::icons::{Icon, IconCache};
use crate::model::{CellValue, GridState, GridSubTab, SortDir};
use crate::sql_utils::format_bytes;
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
            .corner_radius(CornerRadius::same(10))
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
        let resp = ui.add(
            TextEdit::singleline(&mut grid.where_filter)
                .hint_text("WHERE condition (e.g. id > 10 AND active = true)")
                .desired_width(290.0),
        );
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

    // Reserve height for sleek pagination footer
    let footer_h = 34.0;
    let table_h = (ui.available_height() - footer_h - 6.0).max(110.0);

    egui::Frame::NONE
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.glass_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), table_h));
            ui.set_max_height(table_h);
            ScrollArea::both()
                .id_salt(("grid_scroll", tab_id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new(("data_grid_tbl", tab_id))
                        .striped(false)
                        .min_col_width(92.0)
                        .spacing([0.0, 0.0])
                        .show(ui, |ui| {
                            // Header row with clickable sort & painted geometric sort triangles
                            egui::Frame::NONE
                                .fill(with_alpha(p.text_primary, if p.is_light { 8 } else { 10 }))
                                .inner_margin(Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("#").size(10.5).color(p.text_muted));
                                });
                            for col in &res.columns {
                                let is_sorted = grid.sort_col.as_deref() == Some(col.as_str());
                                let hdr_resp = egui::Frame::NONE
                                    .fill(with_alpha(
                                        if is_sorted { p.accent } else { p.text_primary },
                                        if is_sorted {
                                            if p.is_light { 18 } else { 24 }
                                        } else if p.is_light {
                                            8
                                        } else {
                                            10
                                        },
                                    ))
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let label = RichText::new(col)
                                                .strong()
                                                .size(11.6)
                                                .color(if is_sorted { p.accent } else { p.text_primary });
                                            let resp = ui.add(egui::Label::new(label).sense(Sense::click()));
                                            if is_sorted {
                                                paint_sort_arrow(ui, grid.sort_dir, p.accent);
                                            }
                                            resp
                                        })
                                        .inner
                                    })
                                    .inner;
                                if hdr_resp.clicked() {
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
                            }
                            ui.end_row();

                            // Existing rows
                            for (ridx, row) in res.rows.iter().enumerate() {
                                let is_deleted = grid.deleted_rows.contains(&ridx);
                                let is_dirty = grid.edits.contains_key(&ridx);
                                let is_selected = grid.selected_row == Some((false, ridx));
                                let row_bg = if is_deleted {
                                    with_alpha(p.danger, if p.is_light { 22 } else { 26 })
                                } else if is_dirty {
                                    with_alpha(p.warning, if p.is_light { 20 } else { 24 })
                                } else if is_selected {
                                    p.accent_soft
                                } else if ridx % 2 == 1 {
                                    p.row_odd
                                } else {
                                    Color32::TRANSPARENT
                                };

                                egui::Frame::NONE
                                    .fill(row_bg)
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        let clicked = if is_deleted {
                                            row_marker_badge(ui, "DEL", p.danger, p).clicked()
                                        } else if is_dirty {
                                            row_marker_badge(ui, "MOD", p.warning, p).clicked()
                                        } else {
                                            let num = format!(
                                                "{}",
                                                grid.page_index * grid.page_size + ridx as u32 + 1
                                            );
                                            ui.add(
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
                                    });

                                for (cidx, orig_cell) in row.iter().enumerate() {
                                    let cell = grid
                                        .edits
                                        .get(&ridx)
                                        .and_then(|m| m.get(&cidx))
                                        .unwrap_or(orig_cell)
                                        .clone();
                                    egui::Frame::NONE
                                        .fill(row_bg)
                                        .inner_margin(Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            render_editable_cell(
                                                ui, grid, false, ridx, cidx, &cell, is_deleted, is_dirty, p,
                                            );
                                        });
                                }
                                ui.end_row();
                            }

                            // Locally inserted rows
                            for ridx in 0..grid.inserted_rows.len() {
                                let is_selected = grid.selected_row == Some((true, ridx));
                                let row_bg = if is_selected {
                                    p.accent_soft
                                } else {
                                    with_alpha(p.success, if p.is_light { 18 } else { 22 })
                                };
                                egui::Frame::NONE
                                    .fill(row_bg)
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        if row_marker_badge(ui, "NEW", p.success, p).clicked() {
                                            grid.selected_row = Some((true, ridx));
                                        }
                                    });
                                let cols = grid.inserted_rows[ridx].len();
                                for cidx in 0..cols {
                                    let cell = grid.inserted_rows[ridx][cidx].clone();
                                    egui::Frame::NONE
                                        .fill(row_bg)
                                        .inner_margin(Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            render_editable_cell(
                                                ui, grid, true, ridx, cidx, &cell, false, false, p,
                                            );
                                        });
                                }
                                ui.end_row();
                            }
                        });
                });
        });

    // Sleek pagination footer
    ui.add_space(5.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} rows on page", res.rows.len()))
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
    if is_editing {
        let te = ui.add(
            TextEdit::singleline(&mut grid.edit_buffer)
                .desired_width(140.0)
                .font(egui::FontId::monospace(11.3)),
        );
        te.request_focus();
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if esc {
            grid.editing_cell = None;
        } else if enter || te.lost_focus() {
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
        }
        return;
    }

    let text = if cell.is_null() {
        "NULL".to_owned()
    } else {
        cell.to_owned_string()
    };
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
    if resp.hovered() {
        ui.painter().rect_filled(
            resp.rect.expand2(vec2(3.0, 1.5)),
            CornerRadius::same(4),
            with_alpha(p.accent, if p.is_light { 16 } else { 20 }),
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
        .corner_radius(CornerRadius::same(10))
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
        .corner_radius(CornerRadius::same(10))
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

fn segment_pill(ui: &mut egui::Ui, label: &str, active: bool, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(11.8);
    let fg = if active { p.text_primary } else { p.text_secondary };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let pad = vec2(12.0, 4.5);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let cr = CornerRadius::same(7);
    if active {
        ui.painter().rect_filled(rect, cr, p.accent_soft);
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(0.9, with_alpha(p.accent, 115)),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, cr, p.glass_fill_hover);
    }
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

fn compact_pill_button(ui: &mut egui::Ui, label: &str, tint: Color32, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(11.3);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, tint);
    let pad = vec2(9.0, 3.8);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let cr = CornerRadius::same(7);
    let fill = if resp.hovered() {
        with_alpha(tint, if p.is_light { 34 } else { 42 })
    } else {
        with_alpha(tint, if p.is_light { 16 } else { 22 })
    };
    let border = if resp.hovered() {
        with_alpha(tint, 110)
    } else {
        with_alpha(tint, 56)
    };
    ui.painter().rect_filled(rect, cr, fill);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(0.85, border), StrokeKind::Inside);
    ui.painter().galley(rect.min + pad, galley, tint);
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
