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

    show_glass_box(ui, 20, Margin::same(12), &p, false, |ui| {
        ui.set_min_size(vec2(ui.available_width(), ui.available_height()));

        // Header
        ui.horizontal(|ui| {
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

                        // Status dot with subtle animated halo when connected / connecting
                        let (dot_rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                        let t_conn = ui.ctx().animate_bool_with_time(
                            header_id.with("conn_dot"),
                            connected || connecting,
                            0.22,
                        );
                        if t_conn > 0.01 {
                            let pulse = if connecting {
                                0.5 + 0.5 * (ui.ctx().input(|i| i.time) as f32 * 5.0).sin()
                            } else {
                                1.0
                            };
                            let halo_r = 4.2 + t_conn * 1.1 * pulse;
                            let base_a = if p.is_light { 42.0 } else { 52.0 };
                            let halo_a = (base_a * t_conn * (0.65 + 0.35 * pulse)).clamp(0.0, 255.0) as u8;
                            ui.painter().circle_filled(
                                dot_rect.center(),
                                halo_r,
                                with_alpha(status_color, halo_a),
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

                    // Smooth hover / active pill behind connection header row
                    let base_bg = if connected {
                        with_alpha(p.accent, if p.is_light { 12 } else { 16 })
                    } else {
                        Color32::TRANSPARENT
                    };
                    paint_row_bg(
                        &row_painter,
                        row_bg_idx,
                        hdr_rect,
                        CornerRadius::same(8),
                        base_bg,
                        p.glass_fill_hover,
                        header_id.with("row_hov"),
                        hdr_hovered,
                    );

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
                            let db_painter = ui.painter().clone();
                            let db_bg_idx = db_painter.add(egui::Shape::Noop);
                            let mut db_rect = egui::Rect::NOTHING;
                            let mut db_hovered = false;
                            let db_resp = egui::collapsing_header::CollapsingState::load_with_default_open(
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
                                db_rect = ui.min_rect().expand2(vec2(3.0, 1.5));
                                db_hovered = ui.rect_contains_pointer(db_rect);
                            });
                            paint_row_bg(
                                &db_painter,
                                db_bg_idx,
                                db_rect,
                                CornerRadius::same(6),
                                Color32::TRANSPARENT,
                                p.glass_fill_hover,
                                db_id.with("row_hov"),
                                db_hovered,
                            );
                            db_resp.body(|ui| {
                                for schema in &tree.schemas {
                                    let schema_id = ui.make_persistent_id(("schema", conn.id, &schema.name));
                                    let sch_painter = ui.painter().clone();
                                    let sch_bg_idx = sch_painter.add(egui::Shape::Noop);
                                    let mut sch_rect = egui::Rect::NOTHING;
                                    let mut sch_hovered = false;
                                    let sch_resp = egui::collapsing_header::CollapsingState::load_with_default_open(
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
                                        sch_rect = ui.min_rect().expand2(vec2(3.0, 1.5));
                                        sch_hovered = ui.rect_contains_pointer(sch_rect);
                                    });
                                    paint_row_bg(
                                        &sch_painter,
                                        sch_bg_idx,
                                        sch_rect,
                                        CornerRadius::same(6),
                                        Color32::TRANSPARENT,
                                        p.glass_fill_hover,
                                        schema_id.with("row_hov"),
                                        sch_hovered,
                                    );
                                    sch_resp.body(|ui| {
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

                paint_row_bg(
                    &tbl_painter,
                    bg_idx,
                    tbl_rect,
                    CornerRadius::same(6),
                    Color32::TRANSPARENT,
                    p.glass_fill_hover,
                    tid.with("row_hov"),
                    tbl_hovered,
                );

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

#[allow(clippy::too_many_arguments)]
fn paint_row_bg(
    painter: &egui::Painter,
    idx: egui::layers::ShapeIdx,
    rect: egui::Rect,
    cr: CornerRadius,
    base_bg: Color32,
    hover_bg: Color32,
    id: egui::Id,
    hovered: bool,
) {
    let t = painter.ctx().animate_bool_with_time(id, hovered, 0.12);
    let bg = lerp_color(base_bg, hover_bg, t);
    if bg.a() > 0 && rect.is_positive() {
        painter.set(idx, egui::Shape::rect_filled(rect, cr, bg));
    }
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

fn subtle_pill_button(ui: &mut egui::Ui, text: &str, color: Color32, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(11.2);
    let pad = vec2(10.0, 4.0);
    let text_size = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), color)
        .size();
    let (base_rect, resp) = ui.allocate_exact_size(text_size + pad * 2.0, Sense::click());
    let enabled = ui.is_enabled();
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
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
            Stroke::new(2.0, with_alpha(color, (32.0 * t_hover) as u8)),
            StrokeKind::Outside,
        );
    }
    let fill_base = with_alpha(color, if p.is_light { 24 } else { 32 });
    let fill_hov = with_alpha(color, if p.is_light { 44 } else { 54 });
    let fill = lerp_color(fill_base, fill_hov, t_hover);
    let border = lerp_color(with_alpha(color, 88), with_alpha(color, 138), t_hover);
    ui.painter().rect_filled(rect, cr, fill);
    let gloss_a = if p.is_light { 62.0 } else { 28.0 } + t_hover * 20.0 - t_press * 14.0;
    paint_gloss_top(ui.painter(), rect, 12, gloss_a.clamp(0.0, 255.0) as u8);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(0.85, border), StrokeKind::Inside);
    let fg = if enabled { color } else { with_alpha(color, 120) };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}
