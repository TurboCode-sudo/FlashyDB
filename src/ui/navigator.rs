use eframe::egui::{self, Margin, RichText, ScrollArea, Sense};
use uuid::Uuid;

use crate::app::FlashyApp;
use crate::glass::{glass_chip, show_glass_box};
use crate::icons::Icon;
use crate::model::{TableInfo, TableKind};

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

    show_glass_box(ui, 14, Margin::same(10), &p, false, |ui| {
        ui.set_min_size(egui::vec2(ui.available_width(), ui.available_height()));
        ui.horizontal(|ui| {
            app.icons.show(ui, Icon::Database, 15.0, p.accent);
            ui.label(RichText::new("Navigator").strong().size(13.5).color(p.text_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app
                    .icons
                    .button(ui, Icon::Plus, 15.0, p.text_secondary, "Add Connection")
                    .clicked()
                {
                    app.open_new_connection_dialog();
                }
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        if app.session.connections.is_empty() {
            ui.add_space(16.0);
            ui.vertical_centered(|ui| {
                app.icons.show(ui, Icon::Plug, 28.0, p.text_muted);
                ui.add_space(6.0);
                ui.label(RichText::new("No connections yet").color(p.text_secondary));
                ui.label(
                    RichText::new("Add PostgreSQL, MySQL, or SQLite")
                        .size(11.5)
                        .color(p.text_muted),
                );
            });
            return;
        }

        ScrollArea::vertical()
            .id_salt("navigator_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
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
                    egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        header_id,
                        connected,
                    )
                    .show_header(ui, |ui| {
                        let dot_rect = ui.allocate_space(egui::vec2(8.0, 8.0)).1;
                        ui.painter().circle_filled(dot_rect.center(), 3.8, status_color);
                        glass_chip(ui, conn.engine.short(), p.accent, &p);
                        let resp = ui.add(
                            egui::Label::new(
                                RichText::new(&conn.name)
                                    .strong()
                                    .size(12.5)
                                    .color(p.text_primary),
                            )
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
                                let tip = if refreshing { "Refreshing..." } else { "Refresh" };
                                if app
                                    .icons
                                    .button(ui, Icon::Refresh, 13.0, p.text_secondary, tip)
                                    .clicked()
                                {
                                    actions.push(NavAction::Refresh(conn.id));
                                }
                                if app
                                    .icons
                                    .button(ui, Icon::Unplug, 13.0, p.text_muted, "Disconnect")
                                    .clicked()
                                {
                                    actions.push(NavAction::Disconnect(conn.id));
                                }
                            } else if !connecting
                                && app
                                    .icons
                                    .button(ui, Icon::Plug, 13.0, p.accent, "Connect")
                                    .clicked()
                            {
                                actions.push(NavAction::Connect(conn.id));
                            }
                        });
                    })
                    .body(|ui| {
                        ui.indent(("conn_body", conn.id), |ui| {
                            if connecting {
                                ui.label(RichText::new("Connecting...").size(11.5).color(p.warning));
                                return;
                            }
                            if let Some(err) = state.and_then(|s| s.last_error.as_deref()) {
                                ui.label(RichText::new(err).size(11.0).color(p.danger));
                            }
                            if !connected {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(conn.endpoint_summary())
                                            .size(11.0)
                                            .color(p.text_muted),
                                    );
                                });
                                if ui.small_button("Connect").clicked() {
                                    actions.push(NavAction::Connect(conn.id));
                                }
                                return;
                            }

                            let Some(tree) = state.and_then(|s| s.schema_tree.as_ref()) else {
                                ui.label(RichText::new("Loading schema...").size(11.5).color(p.text_muted));
                                return;
                            };

                            let db_id = ui.make_persistent_id(("db_node", conn.id, &tree.database_name));
                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                ui.ctx(),
                                db_id,
                                true,
                            )
                            .show_header(ui, |ui| {
                                app.icons.show(ui, Icon::Database, 13.0, p.info);
                                ui.label(
                                    RichText::new(if tree.database_name.is_empty() {
                                        "default"
                                    } else {
                                        &tree.database_name
                                    })
                                    .size(12.0)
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
                                        app.icons.show(ui, Icon::Folder, 13.0, p.warning);
                                        let sr = ui.add(
                                            egui::Label::new(
                                                RichText::new(&schema.name)
                                                    .size(12.0)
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
                                        // Tables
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
                                        // Views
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
                                        // Indexes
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
                                                app.icons.show(ui, Icon::Index, 12.5, p.text_secondary);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Indexes ({})",
                                                        schema.indexes.len()
                                                    ))
                                                    .size(11.5)
                                                    .color(p.text_secondary),
                                                );
                                            })
                                            .body(|ui| {
                                                for idx in &schema.indexes {
                                                    ui.horizontal(|ui| {
                                                        app.icons.show(ui, Icon::Index, 11.5, p.accent);
                                                        let label = if idx.is_unique {
                                                            format!("{} (UQ)", idx.name)
                                                        } else {
                                                            idx.name.clone()
                                                        };
                                                        ui.label(
                                                            RichText::new(label)
                                                                .size(11.0)
                                                                .color(p.text_secondary),
                                                        )
                                                        .on_hover_text(format!(
                                                            "Table: {}",
                                                            idx.table_name
                                                        ));
                                                    });
                                                }
                                            });
                                        }
                                    });
                                }
                            });
                        });
                    });
                    ui.add_space(3.0);
                }
            });
    });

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
    p: &crate::theme::Palette,
    actions: &mut Vec<NavAction>,
) {
    let gid = ui.make_persistent_id((label, conn_id, schema_name));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), gid, true)
        .show_header(ui, |ui| {
            icons.show(ui, icon, 12.5, p.accent);
            ui.label(
                RichText::new(format!("{label} ({})", tables.len()))
                    .size(11.5)
                    .color(p.text_secondary),
            );
        })
        .body(|ui| {
            for tbl in tables {
                let tid = ui.make_persistent_id(("tbl", conn_id, schema_name, &tbl.name));
                egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    tid,
                    false,
                )
                .show_header(ui, |ui| {
                    let ic = if tbl.kind == TableKind::View {
                        Icon::View
                    } else {
                        Icon::Table
                    };
                    icons.show(ui, ic, 12.0, p.info);
                    let resp = ui.add(
                        egui::Label::new(
                            RichText::new(&tbl.name).size(11.8).color(p.text_primary),
                        )
                        .sense(Sense::click()),
                    );
                    if resp.clicked() || resp.double_clicked() {
                        actions.push(NavAction::OpenTable {
                            conn_id,
                            schema: schema_name.to_owned(),
                            table: tbl.name.clone(),
                        });
                    }
                    resp.on_hover_text("Click to open Data Grid");
                })
                .body(|ui| {
                    for col in &tbl.columns {
                        ui.horizontal(|ui| {
                            if col.is_pk {
                                icons.show(ui, Icon::Key, 11.0, p.warning);
                            } else if col.is_fk {
                                icons.show(ui, Icon::Link, 11.0, p.info);
                            } else {
                                icons.show(ui, Icon::Column, 11.0, p.text_muted);
                            }
                            ui.label(
                                RichText::new(&col.name).size(11.0).color(p.text_primary),
                            );
                            let mut meta = col.data_type.clone();
                            if col.is_pk {
                                meta.push_str(" PK");
                            }
                            if col.is_fk {
                                meta.push_str(" FK");
                            }
                            if col.nullable {
                                meta.push_str(" NULL");
                            } else {
                                meta.push_str(" NN");
                            }
                            ui.label(RichText::new(meta).size(10.0).color(p.text_muted));
                        });
                    }
                });
            }
        });
}
