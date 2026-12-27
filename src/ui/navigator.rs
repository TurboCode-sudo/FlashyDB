use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, pos2, vec2};
use uuid::Uuid;

use crate::app::FlashyApp;
use crate::glass::{accent_button, show_glass_box};
use crate::icons::Icon;
use crate::model::{TableInfo, TableKind};
use crate::theme::{Palette, with_alpha};

enum NavAction {
    Connect(Uuid),
    Disconnect(Uuid),
    Refresh(Uuid),
    Edit(Uuid),
    Delete(Uuid),
    NewQuery(Uuid, String),
    OpenTable {
        conn_id: Uuid,
        schema: String,
        table: String,
    },
}

pub fn show(app: &mut FlashyApp, ui: &mut egui::Ui) {
    let p = app.theme.palette();
    let mut actions: Vec<NavAction> = Vec::new();
    let mut add_conn = false;

    let connected_ids: Vec<Uuid> = app
        .session
        .connections
        .iter()
        .filter(|c| app.conn_states.get(&c.id).map(|s| s.connected).unwrap_or(false))
        .map(|c| c.id)
        .collect();

    show_glass_box(ui, 14, Margin::same(10), &p, false, |ui| {
        ui.set_min_size(vec2(ui.available_width(), ui.available_height()));

        // Header
        ui.horizontal(|ui| {
            let icon_bg = with_alpha(p.accent, if p.is_light { 24 } else { 32 });
            let (ir, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            ui.painter().rect_filled(ir, CornerRadius::same(7), icon_bg);
            ui.painter().rect_stroke(
                ir,
                CornerRadius::same(7),
                Stroke::new(0.8, with_alpha(p.accent, if p.is_light { 60 } else { 70 })),
                StrokeKind::Inside,
            );
            let mut icon_ui = ui.new_child(egui::UiBuilder::new().max_rect(ir));
            icon_ui.centered_and_justified(|ui| {
                app.icons.show(ui, Icon::Database, 13.0, p.accent);
            });

            ui.add_space(2.0);
            ui.label(
                RichText::new("Navigator")
                    .strong()
                    .size(13.5)
                    .color(p.text_primary),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app
                    .icons
                    .button(ui, Icon::Plus, 14.5, p.text_secondary, "Add Connection")
                    .clicked()
                {
                    add_conn = true;
                }
                if !connected_ids.is_empty()
                    && app
                        .icons
                        .button(ui, Icon::Refresh, 13.5, p.text_secondary, "Refresh All Schemas")
                        .clicked()
                {
                    for id in &connected_ids {
                        actions.push(NavAction::Refresh(*id));
                    }
                }
            });
        });

        ui.add_space(6.0);
        paint_hairline(ui, p.divider);
        ui.add_space(6.0);

        if app.session.connections.is_empty() {
            ui.add_space(28.0);
            ui.vertical_centered(|ui| {
                let (hr, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                ui.painter()
                    .circle_filled(hr.center(), 24.0, with_alpha(p.accent, if p.is_light { 20 } else { 26 }));
                ui.painter().circle_stroke(
                    hr.center(),
                    24.0,
                    Stroke::new(1.0, with_alpha(p.accent, if p.is_light { 50 } else { 58 })),
                );
                let mut h_ui = ui.new_child(egui::UiBuilder::new().max_rect(hr));
                h_ui.centered_and_justified(|ui| {
                    app.icons.show(ui, Icon::Plug, 22.0, p.accent);
                });

                ui.add_space(10.0);
                ui.label(
                    RichText::new("No connections yet")
                        .strong()
                        .size(13.0)
                        .color(p.text_primary),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("Connect to PostgreSQL, MySQL, or SQLite")
                        .size(11.2)
                        .color(p.text_muted),
                );
                ui.add_space(12.0);
                if accent_button(ui, "Add Connection", &p).clicked() {
                    add_conn = true;
                }
            });
            return;
        }

        ScrollArea::vertical()
            .id_salt("navigator_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let conns = app.session.connections.clone();
                for conn in &conns {
                    let state = app.conn_states.get(&conn.id);
                    let connected = state.map(|s| s.connected).unwrap_or(false);
                    let connecting = state.map(|s| s.connecting).unwrap_or(false);
                    let refreshing = state.map(|s| s.refreshing_schema).unwrap_or(false);
                    let status_color = if connected {
                        p.success
                    } else if connecting {
                        p.warning
                    } else {
                        p.text_muted
                    };

                    let header_id = ui.make_persistent_id(("conn_node", conn.id));
                    let row_painter = ui.painter().clone();
                    let row_bg_idx = row_painter.add(egui::Shape::Noop);
                    let mut hdr_rect = egui::Rect::NOTHING;
                    let mut hdr_hovered = false;
                    let header_resp = egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        header_id,
                        connected,
                    )
                    .show_header(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;

                        // Status dot with subtle translucent glow halo when connected
                        let (dot_rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                        if connected || connecting {
                            ui.painter().circle_filled(
                                dot_rect.center(),
                                5.0,
                                with_alpha(status_color, if p.is_light { 42 } else { 52 }),
                            );
                        }
                        ui.painter().circle_filled(dot_rect.center(), 3.2, status_color);

                        micro_badge(ui, conn.engine.short(), p.accent, &p);

                        let resp = ui.add(
                            egui::Label::new(
                                RichText::new(&conn.name)
                                    .strong()
                                    .size(12.3)
                                    .color(p.text_primary),
                            )
                            .truncate()
                            .sense(Sense::click()),
                        );
                        if resp.double_clicked() {
                            if connected {
                                actions.push(NavAction::Refresh(conn.id));
                            } else {
                                actions.push(NavAction::Connect(conn.id));
                            }
                        }
                        resp.context_menu(|ui| {
                            if connected {
                                if ui.button("Refresh Schema").clicked() {
                                    actions.push(NavAction::Refresh(conn.id));
                                    ui.close();
                                }
                                if ui.button("New SQL Query").clicked() {
                                    actions.push(NavAction::NewQuery(conn.id, String::new()));
                                    ui.close();
                                }
                                if ui.button("Disconnect").clicked() {
                                    actions.push(NavAction::Disconnect(conn.id));
                                    ui.close();
                                }
                            } else if ui.button("Connect").clicked() {
                                actions.push(NavAction::Connect(conn.id));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Edit Connection").clicked() {
                                actions.push(NavAction::Edit(conn.id));
                                ui.close();
                            }
                            if ui.button("Delete Connection").clicked() {
                                actions.push(NavAction::Delete(conn.id));
                                ui.close();
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if connected {
                                let tip = if refreshing { "Refreshing..." } else { "Refresh Schema" };
                                if app
                                    .icons
                                    .button(ui, Icon::Refresh, 12.5, p.text_secondary, tip)
                                    .clicked()
                                {
                                    actions.push(NavAction::Refresh(conn.id));
                                }
                                if app
                                    .icons
                                    .button(ui, Icon::Unplug, 12.5, p.text_muted, "Disconnect")
                                    .clicked()
                                {
                                    actions.push(NavAction::Disconnect(conn.id));
                                }
                            } else if !connecting
                                && app
                                    .icons
                                    .button(ui, Icon::Plug, 12.5, p.accent, "Connect")
                                    .clicked()
                            {
                                actions.push(NavAction::Connect(conn.id));
                            }
                        });
                        hdr_rect = ui.min_rect().expand2(vec2(3.0, 2.0));
                        hdr_hovered = ui.rect_contains_pointer(hdr_rect);
                    });

                    // Subtle hover pill behind connection header row
                    if hdr_hovered || connected {
                        let bg = if hdr_hovered {
                            p.glass_fill_hover
                        } else {
                            with_alpha(p.accent, if p.is_light { 12 } else { 16 })
                        };
                        row_painter.set(
                            row_bg_idx,
                            egui::Shape::rect_filled(hdr_rect, CornerRadius::same(8), bg),
                        );
                    }

                    header_resp.body(|ui| {
                        ui.indent(("conn_body", conn.id), |ui| {
                            if connecting {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Connecting...")
                                            .size(11.3)
                                            .color(p.warning),
                                    );
                                });
                                return;
                            }
                            if let Some(err) = state.and_then(|s| s.last_error.as_deref()) {
                                tinted_note(ui, err, p.danger, &p);
                                ui.add_space(2.0);
                            }
                            if !connected {
                                ui.label(
                                    RichText::new(conn.endpoint_summary())
                                        .size(10.8)
                                        .color(p.text_muted),
                                );
                                ui.add_space(2.0);
                                if subtle_pill_button(ui, "Connect", p.accent, &p).clicked() {
                                    actions.push(NavAction::Connect(conn.id));
                                }
                                return;
                            }

                            let Some(tree) = state.and_then(|s| s.schema_tree.as_ref()) else {
                                ui.label(
                                    RichText::new("Loading schema...")
                                        .size(11.3)
                                        .color(p.text_muted),
                                );
                                return;
                            };

                            let db_id = ui.make_persistent_id(("db_node", conn.id, &tree.database_name));
                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                ui.ctx(),
                                db_id,
                                true,
                            )
                            .show_header(ui, |ui| {
                                app.icons.show(ui, Icon::Database, 12.5, p.info);
                                ui.label(
                                    RichText::new(if tree.database_name.is_empty() {
                                        "default"
                                    } else {
                                        &tree.database_name
                                    })
                                    .size(11.8)
                                    .color(p.text_primary),
                                );
                            })
                            .body(|ui| {
                                for schema in &tree.schemas {
                                    let schema_id = ui.make_persistent_id(("schema", conn.id, &schema.name));
                                    egui::collapsing_header::CollapsingState::load_with_default_open(
                                        ui.ctx(),
                                        schema_id,
                                        true,
                                    )
                                    .show_header(ui, |ui| {
                                        app.icons.show(ui, Icon::Folder, 12.5, p.warning);
                                        let sr = ui.add(
                                            egui::Label::new(
                                                RichText::new(&schema.name)
                                                    .size(11.8)
                                                    .color(p.text_primary),
                                            )
                                            .sense(Sense::click()),
                                        );
                                        sr.context_menu(|ui| {
                                            if ui.button("New SQL Query in Schema").clicked() {
                                                actions.push(NavAction::NewQuery(
                                                    conn.id,
                                                    schema.name.clone(),
                                                ));
                                                ui.close();
                                            }
                                        });
                                    })
                                    .body(|ui| {
                                        render_table_group(
                                            ui,
                                            &mut app.icons,
                                            conn.id,
                                            &schema.name,
                                            "Tables",
                                            Icon::Table,
                                            &schema.tables,
                                            &p,
                                            &mut actions,
                                        );
                                        if !schema.views.is_empty() {
                                            render_table_group(
                                                ui,
                                                &mut app.icons,
                                                conn.id,
                                                &schema.name,
                                                "Views",
                                                Icon::View,
                                                &schema.views,
                                                &p,
                                                &mut actions,
                                            );
                                        }
                                        if !schema.indexes.is_empty() {
                                            let idx_id = ui.make_persistent_id((
                                                "indexes",
                                                conn.id,
                                                &schema.name,
                                            ));
                                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                                ui.ctx(),
                                                idx_id,
                                                false,
                                            )
                                            .show_header(ui, |ui| {
                                                app.icons.show(ui, Icon::Index, 12.0, p.text_secondary);
                                                ui.label(
                                                    RichText::new("Indexes")
                                                        .size(11.3)
                                                        .color(p.text_secondary),
                                                );
                                                count_badge(ui, schema.indexes.len(), &p);
                                            })
                                            .body(|ui| {
                                                for idx in &schema.indexes {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 5.0;
                                                        app.icons.show(ui, Icon::Index, 11.0, p.accent);
                                                        ui.label(
                                                            RichText::new(&idx.name)
                                                                .size(11.0)
                                                                .color(p.text_secondary),
                                                        )
                                                        .on_hover_text(format!(
                                                            "Table: {}",
                                                            idx.table_name
                                                        ));
                                                        if idx.is_unique {
                                                            micro_badge(ui, "UQ", p.accent, &p);
                                                        }
                                                    });
                                                }
                                            });
                                        }
                                    });
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            });
    });

    if add_conn {
        app.open_new_connection_dialog();
    }

    for act in actions {
        match act {
            NavAction::Connect(id) => app.connect_by_id(id),
            NavAction::Disconnect(id) => app.disconnect_by_id(id),
            NavAction::Refresh(id) => app.refresh_schema(id),
            NavAction::Edit(id) => app.open_edit_connection_dialog(id),
            NavAction::Delete(id) => app.delete_connection(id),
            NavAction::NewQuery(id, schema) => app.new_sql_tab(Some(id), schema),
            NavAction::OpenTable {
                conn_id,
                schema,
                table,
            } => app.open_table_tab(conn_id, schema, table),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_table_group(
    ui: &mut egui::Ui,
    icons: &mut crate::icons::IconCache,
    conn_id: Uuid,
    schema_name: &str,
    label: &str,
    icon: Icon,
    tables: &[TableInfo],
    p: &Palette,
    actions: &mut Vec<NavAction>,
) {
    let gid = ui.make_persistent_id((label, conn_id, schema_name));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), gid, true)
        .show_header(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            icons.show(ui, icon, 12.0, p.accent);
            ui.label(
                RichText::new(label)
                    .size(11.3)
                    .color(p.text_secondary),
            );
            count_badge(ui, tables.len(), p);
        })
        .body(|ui| {
            for tbl in tables {
                let tid = ui.make_persistent_id(("tbl", conn_id, schema_name, &tbl.name));
                let tbl_painter = ui.painter().clone();
                let bg_idx = tbl_painter.add(egui::Shape::Noop);
                let mut open_table = false;
                let mut tbl_rect = egui::Rect::NOTHING;
                let mut tbl_hovered = false;
                let resp = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    tid,
                    false,
                )
                .show_header(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let ic = if tbl.kind == TableKind::View {
                        Icon::View
                    } else {
                        Icon::Table
                    };
                    icons.show(ui, ic, 11.8, p.info);
                    let lbl = ui.add(
                        egui::Label::new(
                            RichText::new(&tbl.name).size(11.6).color(p.text_primary),
                        )
                        .truncate()
                        .sense(Sense::click()),
                    );
                    if lbl.clicked() || lbl.double_clicked() {
                        open_table = true;
                    }
                    lbl.on_hover_text("Click to open Data Grid");
                    tbl_rect = ui.min_rect().expand2(vec2(3.0, 1.5));
                    tbl_hovered = ui.rect_contains_pointer(tbl_rect);
                });

                if tbl_hovered {
                    tbl_painter.set(
                        bg_idx,
                        egui::Shape::rect_filled(tbl_rect, CornerRadius::same(6), p.glass_fill_hover),
                    );
                }

                if open_table {
                    actions.push(NavAction::OpenTable {
                        conn_id,
                        schema: schema_name.to_owned(),
                        table: tbl.name.clone(),
                    });
                }

                resp.body(|ui| {
                    for col in &tbl.columns {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if col.is_pk {
                                icons.show(ui, Icon::Key, 10.5, p.warning);
                            } else if col.is_fk {
                                icons.show(ui, Icon::Link, 10.5, p.info);
                            } else {
                                icons.show(ui, Icon::Column, 10.5, p.text_muted);
                            }
                            ui.label(
                                RichText::new(&col.name).size(10.9).color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(&col.data_type)
                                    .monospace()
                                    .size(9.8)
                                    .color(p.text_muted),
                            );
                            if col.is_pk {
                                micro_badge(ui, "PK", p.warning, p);
                            }
                            if col.is_fk {
                                micro_badge(ui, "FK", p.info, p);
                            }
                            if col.nullable {
                                micro_badge(ui, "NULL", p.text_muted, p);
                            } else {
                                micro_badge(ui, "NN", p.text_secondary, p);
                            }
                        });
                    }
                });
            }
        });
}

fn paint_hairline(ui: &mut egui::Ui, color: Color32) {
    let w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter()
        .line_segment([pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)], Stroke::new(1.0, color));
}

fn micro_badge(ui: &mut egui::Ui, text: &str, color: Color32, p: &Palette) {
    let font = egui::FontId::monospace(8.8);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let pad = vec2(4.0, 1.2);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let cr = CornerRadius::same(4);
    let fill_a = if p.is_light { 24 } else { 32 };
    let border_a = if p.is_light { 62 } else { 70 };
    ui.painter().rect_filled(rect, cr, with_alpha(color, fill_a));
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(0.75, with_alpha(color, border_a)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, color);
}

fn count_badge(ui: &mut egui::Ui, count: usize, p: &Palette) {
    let font = egui::FontId::monospace(9.2);
    let galley = ui
        .painter()
        .layout_no_wrap(count.to_string(), font, p.text_muted);
    let pad = vec2(4.5, 0.8);
    let (rect, _) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(99),
        with_alpha(p.text_muted, if p.is_light { 22 } else { 28 }),
    );
    ui.painter().galley(rect.min + pad, galley, p.text_muted);
}

fn tinted_note(ui: &mut egui::Ui, msg: &str, color: Color32, p: &Palette) {
    let fill = with_alpha(color, if p.is_light { 20 } else { 28 });
    let stroke = with_alpha(color, if p.is_light { 70 } else { 84 });
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(0.8, stroke))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(7, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(msg).size(10.8).color(color));
        });
}

fn subtle_pill_button(ui: &mut egui::Ui, text: &str, color: Color32, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(11.2);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let pad = vec2(9.0, 3.0);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill_a = if resp.hovered() {
        if p.is_light { 42 } else { 52 }
    } else if p.is_light {
        24
    } else {
        32
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(99), with_alpha(color, fill_a));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(99),
        Stroke::new(0.85, with_alpha(color, 95)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, color);
    resp
}
