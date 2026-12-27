use eframe::egui::{self, Margin, RichText, ScrollArea, Sense, TextEdit};
use uuid::Uuid;

use crate::glass::{accent_button, glass_chip, show_glass_box};
use crate::icons::{Icon, IconCache};
use crate::model::{CellValue, GridState, GridSubTab, SortDir};
use crate::sql_utils::format_bytes;
use crate::theme::Palette;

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

    // Sub-tabs: Data | DDL | Properties
    ui.horizontal(|ui| {
        if ui
            .selectable_label(
                grid.sub_tab == GridSubTab::Data,
                RichText::new("Data").strong().size(12.2),
            )
            .clicked()
        {
            grid.sub_tab = GridSubTab::Data;
        }
        if ui
            .selectable_label(
                grid.sub_tab == GridSubTab::Ddl,
                RichText::new("DDL").strong().size(12.2),
            )
            .clicked()
        {
            grid.sub_tab = GridSubTab::Ddl;
            if grid.ddl_text.is_none() {
                action.load_meta = true;
            }
        }
        if ui
            .selectable_label(
                grid.sub_tab == GridSubTab::Properties,
                RichText::new("Properties").strong().size(12.2),
            )
            .clicked()
        {
            grid.sub_tab = GridSubTab::Properties;
            if grid.properties.is_none() {
                action.load_meta = true;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if grid.table_schema.is_empty() {
                grid.table_name.clone()
            } else {
                format!("{}.{}", grid.table_schema, grid.table_name)
            };
            glass_chip(ui, &label, p.info, p);
        });
    });

    ui.add_space(4.0);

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
        show_glass_box(ui, 8, Margin::symmetric(10, 5), p, false, |ui| {
            ui.horizontal(|ui| {
                icons.show(ui, Icon::Info, 13.5, p.warning);
                ui.label(
                    RichText::new("Read-only: this table has no primary key (editing disabled to prevent unintended row updates).")
                        .size(11.5)
                        .color(p.warning),
                );
            });
        });
        ui.add_space(4.0);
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
        if ui.button("Apply").clicked() {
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
            if ui.small_button("CSV").clicked() {
                action.export_csv = true;
            }
            ui.separator();

            // Pagination controls
            let has_more = grid
                .result
                .as_ref()
                .map(|r| r.rows.len() as u32 >= grid.page_size)
                .unwrap_or(false);
            if ui
                .add_enabled(has_more, egui::Button::new("Next"))
                .clicked()
            {
                grid.page_index += 1;
                action.reload = true;
            }
            ui.label(
                RichText::new(format!("Page {}", grid.page_index + 1))
                    .size(11.5)
                    .color(p.text_secondary),
            );
            if ui
                .add_enabled(grid.page_index > 0, egui::Button::new("Prev"))
                .clicked()
            {
                grid.page_index = grid.page_index.saturating_sub(1);
                action.reload = true;
            }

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

    // Editing & Transaction staging toolbar
    if grid.is_editable {
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            if ui.small_button("+ Add Row").clicked()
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
            if ui
                .add_enabled(can_del, egui::Button::new("Delete Row").small())
                .clicked()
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

            let pending = grid.pending_count();
            if pending > 0 {
                ui.separator();
                glass_chip(ui, &format!("{pending} pending"), p.warning, p);
                if ui.small_button("Preview SQL").clicked() {
                    action.preview_sql = true;
                }
                if accent_button(ui, "Save / Commit", p).clicked() {
                    action.commit = true;
                }
                if ui.small_button("Discard / Rollback").clicked() {
                    action.discard = true;
                }
            }
        });
    }

    ui.add_space(4.0);

    if grid.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Loading table rows...").color(p.text_secondary));
        });
        return action;
    }

    if let Some(err) = &grid.error {
        show_glass_box(ui, 8, Margin::same(10), p, false, |ui| {
            ui.label(RichText::new(err).monospace().color(p.danger));
        });
        return action;
    }

    let Some(res) = grid.result.clone() else {
        return action;
    };

    show_glass_box(ui, 10, Margin::same(6), p, false, |ui| {
        ui.set_min_size(egui::vec2(ui.available_width(), ui.available_height().max(120.0)));
        ScrollArea::both()
            .id_salt(("grid_scroll", tab_id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new(("data_grid_tbl", tab_id))
                    .striped(false)
                    .min_col_width(96.0)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        // Header row with clickable sort
                        ui.label(RichText::new("#").size(11.0).color(p.text_muted));
                        for col in &res.columns {
                            let is_sorted = grid.sort_col.as_deref() == Some(col.as_str());
                            let suffix = if is_sorted {
                                match grid.sort_dir {
                                    SortDir::Asc => " [ASC]",
                                    SortDir::Desc => " [DESC]",
                                }
                            } else {
                                ""
                            };
                            let label = RichText::new(format!("{col}{suffix}"))
                                .strong()
                                .size(12.0)
                                .color(if is_sorted { p.accent } else { p.text_primary });
                            let resp = ui.add(egui::Label::new(label).sense(Sense::click()));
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
                        }
                        ui.end_row();

                        // Existing rows
                        for (ridx, row) in res.rows.iter().enumerate() {
                            let is_deleted = grid.deleted_rows.contains(&ridx);
                            let is_dirty = grid.edits.contains_key(&ridx);
                            let is_selected = grid.selected_row == Some((false, ridx));
                            let marker = if is_deleted {
                                "DEL"
                            } else if is_dirty {
                                "MOD"
                            } else {
                                ""
                            };
                            let row_text_color = if is_deleted {
                                p.danger
                            } else if is_dirty {
                                p.warning
                            } else if is_selected {
                                p.accent
                            } else {
                                p.text_muted
                            };
                            let num_text = if marker.is_empty() {
                                format!("{}", grid.page_index * grid.page_size + ridx as u32 + 1)
                            } else {
                                marker.to_owned()
                            };
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(num_text)
                                            .monospace()
                                            .size(10.5)
                                            .color(row_text_color),
                                    )
                                    .sense(Sense::click()),
                                )
                                .clicked()
                            {
                                grid.selected_row = Some((false, ridx));
                            }

                            for (cidx, orig_cell) in row.iter().enumerate() {
                                let cell = grid
                                    .edits
                                    .get(&ridx)
                                    .and_then(|m| m.get(&cidx))
                                    .unwrap_or(orig_cell)
                                    .clone();
                                render_editable_cell(
                                    ui, grid, false, ridx, cidx, &cell, is_deleted, is_dirty, p,
                                );
                            }
                            ui.end_row();
                        }

                        // Locally inserted rows
                        for ridx in 0..grid.inserted_rows.len() {
                            let is_selected = grid.selected_row == Some((true, ridx));
                            let c = if is_selected { p.accent } else { p.success };
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new("NEW").monospace().size(10.5).color(c),
                                    )
                                    .sense(Sense::click()),
                                )
                                .clicked()
                            {
                                grid.selected_row = Some((true, ridx));
                            }
                            let cols = grid.inserted_rows[ridx].len();
                            for cidx in 0..cols {
                                let cell = grid.inserted_rows[ridx][cidx].clone();
                                render_editable_cell(
                                    ui, grid, true, ridx, cidx, &cell, false, false, p,
                                );
                            }
                            ui.end_row();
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
                .font(egui::FontId::monospace(11.5)),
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
    let mut rt = RichText::new(text).monospace().size(11.5).color(color);
    if cell.is_null() {
        rt = rt.italics();
    }
    if is_deleted {
        rt = rt.strikethrough();
    }
    let resp = ui.add(egui::Label::new(rt).sense(Sense::click()));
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
        if ui.small_button("Refresh DDL").clicked() {
            action.load_meta = true;
        }
    });
    ui.add_space(4.0);
    let text = grid
        .ddl_text
        .as_deref()
        .unwrap_or("-- Loading DDL...");
    show_glass_box(ui, 10, Margin::same(10), p, false, |ui| {
        ui.set_min_size(egui::vec2(ui.available_width(), ui.available_height().max(120.0)));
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
        if ui.small_button("Refresh Properties").clicked() {
            action.load_meta = true;
        }
    });
    ui.add_space(4.0);
    show_glass_box(ui, 10, Margin::same(14), p, false, |ui| {
        let Some(props) = &grid.properties else {
            ui.label(RichText::new("Loading table properties...").color(p.text_muted));
            return;
        };
        egui::Grid::new("tbl_props_grid")
            .spacing([22.0, 8.0])
            .show(ui, |ui| {
                let row = |ui: &mut egui::Ui, k: &str, v: String| {
                    ui.label(RichText::new(k).strong().color(p.text_secondary));
                    ui.label(RichText::new(v).monospace().color(p.text_primary));
                    ui.end_row();
                };
                row(ui, "Schema", props.schema.clone());
                row(ui, "Name", props.name.clone());
                row(ui, "Kind", format!("{:?}", props.kind));
                row(
                    ui,
                    "Row Count",
                    props
                        .row_count
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "Unknown".into()),
                );
                row(
                    ui,
                    "Size",
                    props
                        .size_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "Unknown".into()),
                );
                row(ui, "Columns", props.column_count.to_string());
                row(ui, "Indexes", props.index_count.to_string());
                row(
                    ui,
                    "Primary Key",
                    if props.pk_columns.is_empty() {
                        "(none)".into()
                    } else {
                        props.pk_columns.join(", ")
                    },
                );
            });
    });
}
