use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Margin, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, pos2, vec2,
};

use crate::app::FlashyApp;
use crate::glass::show_glass_box;
use crate::icons::Icon;
use crate::model::LogLevel;
use crate::theme::{Palette, with_alpha};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleTab {
    #[default]
    Logs,
    History,
}

pub fn show(app: &mut FlashyApp, ui: &mut egui::Ui) {
    let p = app.theme.palette();
    let mut run_from_history: Option<String> = None;

    show_glass_box(ui, 20, Margin::symmetric(12, 9), &p, false, |ui| {
        ui.set_min_size(vec2(ui.available_width(), ui.available_height()));

        // Sleek Log | History segmented pill bar
        ui.horizontal(|ui| {
            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0, p.glass_border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if segment_pill(ui, "Log", app.console_tab == ConsoleTab::Logs, &p).clicked() {
                        app.console_tab = ConsoleTab::Logs;
                    }
                    let hist_label = format!("History ({})", app.session.history.len());
                    if segment_pill(ui, &hist_label, app.console_tab == ConsoleTab::History, &p)
                        .clicked()
                    {
                        app.console_tab = ConsoleTab::History;
                    }
                });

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

        ui.add_space(5.0);
        let w = ui.available_width().max(1.0);
        let (lr, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
        ui.painter().line_segment(
            [pos2(lr.left(), lr.center().y), pos2(lr.right(), lr.center().y)],
            Stroke::new(1.0, p.divider),
        );
        ui.add_space(4.0);

        ScrollArea::vertical()
            .id_salt("console_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(app.console_tab == ConsoleTab::Logs)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                match app.console_tab {
                    ConsoleTab::Logs => {
                        if app.logs.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("No log entries yet.")
                                    .size(11.4)
                                    .color(p.text_muted),
                            );
                        } else {
                            for (i, entry) in app.logs.iter().enumerate() {
                                let (sev_text, color) = match entry.level {
                                    LogLevel::Info => ("INFO", p.info),
                                    LogLevel::Success => ("OK", p.success),
                                    LogLevel::Warning => ("WARN", p.warning),
                                    LogLevel::Error => ("ERR", p.danger),
                                };
                                let base_bg = if i % 2 == 1 {
                                    p.row_odd
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let row_painter = ui.painter().clone();
                                let bg_idx = row_painter.add(egui::Shape::Noop);
                                let fr = egui::Frame::NONE
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            let (dr, _) = ui.allocate_exact_size(
                                                vec2(6.0, 10.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dr.center(), 2.8, color);
                                            severity_pill(ui, sev_text, color, &p);
                                            ui.label(
                                                RichText::new(&entry.timestamp)
                                                    .monospace()
                                                    .size(10.6)
                                                    .color(p.text_muted),
                                            );
                                            if !entry.connection_name.is_empty() {
                                                ui.label(
                                                    RichText::new(format!("[{}]", entry.connection_name))
                                                        .monospace()
                                                        .size(10.6)
                                                        .color(p.accent),
                                                );
                                            }
                                            ui.label(
                                                RichText::new(&entry.message)
                                                    .monospace()
                                                    .size(11.1)
                                                    .color(if entry.level == LogLevel::Error {
                                                        p.danger
                                                    } else if entry.level == LogLevel::Warning {
                                                        p.warning
                                                    } else {
                                                        p.text_primary
                                                    }),
                                            );
                                            if let Some(ms) = entry.duration_ms {
                                                ui.label(
                                                    RichText::new(format!("{ms} ms"))
                                                        .monospace()
                                                        .size(10.4)
                                                        .color(p.text_muted),
                                                );
                                            }
                                            if let Some(rc) = entry.row_count {
                                                ui.label(
                                                    RichText::new(format!("{rc} rows"))
                                                        .monospace()
                                                        .size(10.4)
                                                        .color(p.text_muted),
                                                );
                                            }
                                        });
                                    });
                                let t_hov = ui.ctx().animate_bool_with_time(
                                    ui.make_persistent_id(("log_row_hov", i)),
                                    ui.rect_contains_pointer(fr.response.rect),
                                    0.11,
                                );
                                let bg = lerp_color(base_bg, p.glass_fill_hover, t_hov);
                                if bg.a() > 0 {
                                    row_painter.set(
                                        bg_idx,
                                        egui::Shape::rect_filled(
                                            fr.response.rect,
                                            CornerRadius::same(5),
                                            bg,
                                        ),
                                    );
                                }
                            }
                        }
                    }
                    ConsoleTab::History => {
                        if app.session.history.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("No query history yet.")
                                    .size(11.4)
                                    .color(p.text_muted),
                            );
                        } else {
                            for (i, entry) in app.session.history.iter().rev().enumerate() {
                                let st_color = if entry.ok { p.success } else { p.danger };
                                let base_bg = if i % 2 == 1 {
                                    p.row_odd
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let row_painter = ui.painter().clone();
                                let bg_idx = row_painter.add(egui::Shape::Noop);
                                let fr = egui::Frame::NONE
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(6, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 7.0;
                                            let (dr, _) = ui.allocate_exact_size(
                                                vec2(6.0, 10.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dr.center(), 2.8, st_color);
                                            ui.label(
                                                RichText::new(&entry.timestamp)
                                                    .monospace()
                                                    .size(10.6)
                                                    .color(p.text_muted),
                                            );
                                            ui.add_sized(
                                                [52.0, 14.0],
                                                egui::Label::new(
                                                    RichText::new(format!("{} ms", entry.duration_ms))
                                                        .monospace()
                                                        .size(10.6)
                                                        .color(st_color),
                                                ),
                                            );
                                            ui.add_sized(
                                                [56.0, 14.0],
                                                egui::Label::new(
                                                    RichText::new(format!("{} rows", entry.rows))
                                                        .monospace()
                                                        .size(10.6)
                                                        .color(p.text_muted),
                                                ),
                                            );
                                            let preview: String = entry
                                                .sql
                                                .replace('\n', " ")
                                                .chars()
                                                .take(92)
                                                .collect();
                                            ui.label(
                                                RichText::new(preview)
                                                    .monospace()
                                                    .size(11.1)
                                                    .color(p.text_primary),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if load_pill(ui, "Load", &p).clicked() {
                                                        run_from_history = Some(entry.sql.clone());
                                                    }
                                                },
                                            );
                                        });
                                        if let Some(err) = &entry.error {
                                            ui.label(
                                                RichText::new(format!("    Error: {err}"))
                                                    .monospace()
                                                    .size(10.4)
                                                    .color(p.danger),
                                            );
                                        }
                                    });
                                let t_hov = ui.ctx().animate_bool_with_time(
                                    ui.make_persistent_id(("hist_row_hov", i)),
                                    ui.rect_contains_pointer(fr.response.rect),
                                    0.11,
                                );
                                let bg = lerp_color(base_bg, p.glass_fill_hover, t_hov);
                                if bg.a() > 0 {
                                    row_painter.set(
                                        bg_idx,
                                        egui::Shape::rect_filled(
                                            fr.response.rect,
                                            CornerRadius::same(5),
                                            bg,
                                        ),
                                    );
                                }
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
    let font = egui::FontId::proportional(11.5);
    let pad = vec2(12.0, 4.0);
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
            Stroke::new(0.85, with_alpha(p.accent, (115.0 * t_act) as u8)),
            StrokeKind::Inside,
        );
    }
    let fg = lerp_color(p.text_secondary, p.text_primary, t_act.max(t_hov * 0.6));
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    ui.painter().galley(rect.min + pad, galley, fg);
    resp
}

fn severity_pill(ui: &mut egui::Ui, text: &str, color: Color32, p: &Palette) {
    let font = egui::FontId::monospace(8.8);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let pad = vec2(4.2, 1.0);
    let (rect, _) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(4),
        with_alpha(color, if p.is_light { 24 } else { 32 }),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(0.75, with_alpha(color, 85)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, color);
}

fn load_pill(ui: &mut egui::Ui, label: &str, p: &Palette) -> egui::Response {
    let font = egui::FontId::proportional(10.8);
    let pad = vec2(9.5, 2.8);
    let text_size = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), p.accent)
        .size();
    let (base_rect, resp) = ui.allocate_exact_size(text_size + pad * 2.0, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let t_hov = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let t_prs = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("prs"), resp.is_pointer_button_down_on(), 0.08);
    let rect = base_rect.translate(vec2(0.0, t_prs * 1.0));
    let cr = CornerRadius::same(12);
    if t_hov > 0.02 {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(13),
            Stroke::new(2.0, with_alpha(p.accent, (30.0 * t_hov) as u8)),
            StrokeKind::Outside,
        );
    }
    let fill = lerp_color(
        with_alpha(p.accent, if p.is_light { 22 } else { 26 }),
        with_alpha(p.accent, if p.is_light { 42 } else { 48 }),
        t_hov,
    );
    let border = lerp_color(with_alpha(p.accent, 90), with_alpha(p.accent, 145), t_hov);
    ui.painter().rect_filled(rect, cr, fill);
    let gloss_a = if p.is_light { 58.0 } else { 24.0 } + t_hov * 18.0 - t_prs * 12.0;
    paint_gloss_top(ui.painter(), rect, 12, gloss_a.clamp(0.0, 255.0) as u8);
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(0.8, border), StrokeKind::Inside);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, p.accent);
    ui.painter().galley(rect.min + pad, galley, p.accent);
    resp
}
