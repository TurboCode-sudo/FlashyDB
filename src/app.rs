use std::collections::HashMap;

use chrono::Local;
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};
use uuid::Uuid;

use crate::db::{DbBridge, DbCommand, DbEvent};
use crate::glass::{paint_ambient_backdrop, show_glass_box};
use crate::icons::{Icon, IconCache};
use crate::model::{
    ActiveConnectionState, ConnectionConfig, DbEngine, GridState, LogEntry, LogLevel,
    QueryHistoryEntry, SavedTab, SessionState, SqlEditorState, TabContent, TableProperties,
    WorkspaceTab,
};
use crate::session::{config_dir, load_session, save_session};
use crate::sql_utils::{generate_ddl, generate_staging_sql};
use crate::theme::{ThemeId, apply_egui_theme};
use crate::ui::console::ConsoleTab;
use crate::ui::editor::save_export_dialog;
use crate::ui::{console, dialogs, editor, grid, navigator, topbar};
use crate::vault::Vault;

pub struct FlashyApp {
    pub theme: ThemeId,
    pub session: SessionState,
    pub vault: Vault,
    pub icons: IconCache,
    pub db: DbBridge,
    pub conn_states: HashMap<Uuid, ActiveConnectionState>,
    pub tabs: Vec<WorkspaceTab>,
    pub active_tab: usize,
    pub logs: Vec<LogEntry>,
    pub console_tab: ConsoleTab,

    // Connection manager dialog state
    pub conn_dialog_open: bool,
    pub conn_editing_existing: bool,
    pub conn_draft: ConnectionConfig,
    pub conn_password_draft: String,
    pub conn_testing: bool,
    pub conn_test_status: Option<(bool, String)>,

    // Preview SQL modal state
    pub preview_sql_open: bool,
    pub preview_sql_lines: Vec<String>,
    pub preview_sql_tab_id: Option<Uuid>,

    // Vault dialogs
    pub vault_settings_open: bool,
    pub vault_pw_input: String,
    pub vault_pw_confirm: String,
    pub vault_error: Option<String>,

    last_applied_theme: Option<ThemeId>,
}

impl FlashyApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let session = load_session();
        let theme = session.theme;
        let cfg_dir = config_dir();
        let mut vault = Vault::new(&cfg_dir);
        let _ = vault.auto_unlock_if_possible();

        let tabs = if session.tabs.is_empty() {
            vec![WorkspaceTab {
                id: Uuid::new_v4(),
                title: "Query 1".into(),
                connection_id: None,
                schema: String::new(),
                content: TabContent::SqlEditor(SqlEditorState::default()),
            }]
        } else {
            session
                .tabs
                .iter()
                .map(|st| WorkspaceTab {
                    id: Uuid::new_v4(),
                    title: st.title.clone(),
                    connection_id: st.connection_id,
                    schema: st.schema.clone(),
                    content: TabContent::SqlEditor(SqlEditorState {
                        sql: st.sql.clone(),
                        ..Default::default()
                    }),
                })
                .collect()
        };
        let active_tab = session.active_tab.min(tabs.len().saturating_sub(1));

        let db = DbBridge::spawn(cc.egui_ctx.clone());
        let mut app = Self {
            theme,
            session,
            vault,
            icons: IconCache::new(),
            db,
            conn_states: HashMap::new(),
            tabs,
            active_tab,
            logs: Vec::new(),
            console_tab: ConsoleTab::Logs,
            conn_dialog_open: false,
            conn_editing_existing: false,
            conn_draft: ConnectionConfig::default(),
            conn_password_draft: String::new(),
            conn_testing: false,
            conn_test_status: None,
            preview_sql_open: false,
            preview_sql_lines: Vec::new(),
            preview_sql_tab_id: None,
            vault_settings_open: false,
            vault_pw_input: String::new(),
            vault_pw_confirm: String::new(),
            vault_error: None,
            last_applied_theme: None,
        };
        app.push_log(LogLevel::Info, "", "FlashyDB initialized.", None, None);
        app
    }

    pub fn push_log(
        &mut self,
        level: LogLevel,
        conn_name: &str,
        message: &str,
        duration_ms: Option<u128>,
        row_count: Option<u64>,
    ) {
        self.logs.push(LogEntry {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            level,
            connection_name: conn_name.to_owned(),
            message: message.to_owned(),
            duration_ms,
            row_count,
        });
        if self.logs.len() > 500 {
            self.logs.drain(0..self.logs.len() - 500);
        }
    }

    fn conn_name(&self, id: Uuid) -> String {
        self.session
            .connections
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    }

    fn conn_engine(&self, id: Uuid) -> DbEngine {
        self.session
            .connections
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.engine)
            .unwrap_or(DbEngine::PostgreSQL)
    }

    pub fn save_session_quiet(&mut self) {
        self.session.theme = self.theme;
        self.session.active_tab = self.active_tab;
        self.session.tabs = self
            .tabs
            .iter()
            .filter_map(|t| match &t.content {
                TabContent::SqlEditor(ed) => Some(SavedTab {
                    title: t.title.clone(),
                    connection_id: t.connection_id,
                    schema: t.schema.clone(),
                    sql: ed.sql.clone(),
                }),
                TabContent::TableGrid(_) => None,
            })
            .collect();
        if let Err(e) = save_session(&self.session) {
            self.push_log(LogLevel::Error, "", &e, None, None);
        }
    }

    pub fn open_new_connection_dialog(&mut self) {
        self.conn_draft = ConnectionConfig::default();
        self.conn_password_draft.clear();
        self.conn_editing_existing = false;
        self.conn_testing = false;
        self.conn_test_status = None;
        self.conn_dialog_open = true;
    }

    pub fn open_edit_connection_dialog(&mut self, id: Uuid) {
        if let Some(cfg) = self.session.connections.iter().find(|c| c.id == id).cloned() {
            self.conn_draft = cfg;
            self.conn_password_draft.clear();
            self.conn_editing_existing = true;
            self.conn_testing = false;
            self.conn_test_status = None;
            self.conn_dialog_open = true;
        }
    }

    pub fn test_draft_connection(&mut self) {
        let password = if self.conn_password_draft.is_empty() && self.conn_editing_existing {
            self.vault
                .passwords
                .get(&self.conn_draft.id)
                .cloned()
                .unwrap_or_default()
        } else {
            self.conn_password_draft.clone()
        };
        self.conn_testing = true;
        self.conn_test_status = None;
        self.db.send(DbCommand::TestConnection {
            config: self.conn_draft.clone(),
            password,
        });
    }

    pub fn save_draft_connection(&mut self) {
        let mut cfg = self.conn_draft.clone();
        if !self.conn_password_draft.is_empty() {
            if let Err(e) = self
                .vault
                .set_password(cfg.id, self.conn_password_draft.clone())
            {
                self.push_log(LogLevel::Error, &cfg.name, &e, None, None);
            } else {
                cfg.has_saved_password = true;
            }
        }
        if let Some(pos) = self
            .session
            .connections
            .iter()
            .position(|c| c.id == cfg.id)
        {
            self.session.connections[pos] = cfg.clone();
        } else {
            self.session.connections.push(cfg.clone());
        }
        self.conn_dialog_open = false;
        self.conn_password_draft.clear();
        self.save_session_quiet();
        self.push_log(
            LogLevel::Success,
            &cfg.name,
            "Connection saved.",
            None,
            None,
        );
    }

    pub fn delete_connection(&mut self, id: Uuid) {
        let name = self.conn_name(id);
        self.disconnect_by_id(id);
        self.session.connections.retain(|c| c.id != id);
        let _ = self.vault.remove_password(&id);
        self.conn_states.remove(&id);
        self.save_session_quiet();
        self.push_log(LogLevel::Info, &name, "Connection deleted.", None, None);
    }

    pub fn connect_by_id(&mut self, id: Uuid) {
        let Some(cfg) = self.session.connections.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        let password = self.vault.passwords.get(&id).cloned().unwrap_or_default();
        let st = self.conn_states.entry(id).or_default();
        st.connecting = true;
        st.last_error = None;
        self.push_log(LogLevel::Info, &cfg.name, "Connecting...", None, None);
        self.db.send(DbCommand::Connect {
            config: cfg,
            password,
        });
    }

    pub fn disconnect_by_id(&mut self, id: Uuid) {
        if self
            .conn_states
            .get(&id)
            .map(|s| s.connected)
            .unwrap_or(false)
        {
            self.db.send(DbCommand::Disconnect { conn_id: id });
        }
    }

    pub fn refresh_schema(&mut self, id: Uuid) {
        if let Some(st) = self.conn_states.get_mut(&id) {
            st.refreshing_schema = true;
        }
        self.db.send(DbCommand::RefreshSchema { conn_id: id });
    }

    pub fn new_sql_tab(&mut self, conn_id: Option<Uuid>, schema: String) {
        let next_num = self
            .tabs
            .iter()
            .filter(|t| matches!(t.content, TabContent::SqlEditor(_)))
            .count()
            + 1;
        let fallback_conn = conn_id.or_else(|| {
            self.conn_states
                .iter()
                .find(|(_, s)| s.connected)
                .map(|(&id, _)| id)
        });
        self.tabs.push(WorkspaceTab {
            id: Uuid::new_v4(),
            title: format!("Query {next_num}"),
            connection_id: fallback_conn,
            schema,
            content: TabContent::SqlEditor(SqlEditorState::default()),
        });
        self.active_tab = self.tabs.len() - 1;
        self.save_session_quiet();
    }

    pub fn load_sql_into_active_or_new(&mut self, sql: String) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab)
            && let TabContent::SqlEditor(ed) = &mut tab.content
        {
            ed.sql = sql;
            self.save_session_quiet();
            return;
        }
        self.new_sql_tab(None, String::new());
        if let Some(tab) = self.tabs.last_mut()
            && let TabContent::SqlEditor(ed) = &mut tab.content
        {
            ed.sql = sql;
        }
        self.save_session_quiet();
    }

    pub fn open_table_tab(&mut self, conn_id: Uuid, schema: String, table: String) {
        // Reuse already open tab for same table
        if let Some(idx) = self.tabs.iter().position(|t| {
            t.connection_id == Some(conn_id)
                && matches!(
                    &t.content,
                    TabContent::TableGrid(g) if g.table_schema == schema && g.table_name == table
                )
        }) {
            self.active_tab = idx;
            return;
        }

        let engine = self.conn_engine(conn_id);
        let tbl_info = self
            .conn_states
            .get(&conn_id)
            .and_then(|s| s.schema_tree.as_ref())
            .and_then(|tr| tr.find_table(&schema, &table))
            .cloned();
        let idx_count = self
            .conn_states
            .get(&conn_id)
            .and_then(|s| s.schema_tree.as_ref())
            .and_then(|tr| tr.schemas.iter().find(|sc| sc.name == schema))
            .map(|sc| {
                sc.indexes
                    .iter()
                    .filter(|ix| ix.table_name == table)
                    .count()
            })
            .unwrap_or(0);

        let mut grid = GridState::new(schema.clone(), table.clone(), self.session.default_page_size);
        if let Some(ti) = tbl_info {
            let pks = ti.primary_keys();
            let is_table = ti.kind == crate::model::TableKind::Table;
            grid.pk_columns = pks.clone();
            grid.uses_sqlite_rowid = is_table && engine == DbEngine::SQLite && pks.is_empty();
            grid.is_editable = is_table && (!pks.is_empty() || grid.uses_sqlite_rowid);
            grid.ddl_text = Some(generate_ddl(engine, &ti));
            grid.properties = Some(TableProperties {
                schema: ti.schema,
                name: ti.name,
                kind: ti.kind,
                row_count: ti.row_count_estimate,
                size_bytes: ti.size_bytes,
                column_count: ti.columns.len(),
                index_count: idx_count,
                pk_columns: pks,
            });
        }

        let tab_id = Uuid::new_v4();
        let include_sqlite_rowid = grid.uses_sqlite_rowid;
        let limit = grid.page_size;
        grid.loading = true;
        self.tabs.push(WorkspaceTab {
            id: tab_id,
            title: table.clone(),
            connection_id: Some(conn_id),
            schema: schema.clone(),
            content: TabContent::TableGrid(grid),
        });
        self.active_tab = self.tabs.len() - 1;

        self.db.send(DbCommand::LoadTablePage {
            conn_id,
            tab_id,
            schema,
            table,
            where_filter: String::new(),
            sort_col: None,
            sort_dir: crate::model::SortDir::Asc,
            limit,
            offset: 0,
            include_sqlite_rowid,
        });
    }

    pub fn commit_previewed_tab(&mut self) {
        let Some(tab_id) = self.preview_sql_tab_id else {
            return;
        };
        let Some(tab) = self.tabs.iter().find(|t| t.id == tab_id) else {
            return;
        };
        let Some(conn_id) = tab.connection_id else {
            return;
        };
        self.db.send(DbCommand::ExecuteTransaction {
            conn_id,
            tab_id,
            statements: self.preview_sql_lines.clone(),
        });
    }

    fn drain_db_events(&mut self) {
        while let Some(evt) = self.db.try_recv() {
            match evt {
                DbEvent::TestResult {
                    ok,
                    message,
                    duration_ms,
                } => {
                    self.conn_testing = false;
                    self.conn_test_status = Some((ok, format!("{message} ({duration_ms} ms)")));
                }
                DbEvent::Connected {
                    conn_id,
                    version,
                    schema_tree,
                    duration_ms,
                } => {
                    let st = self.conn_states.entry(conn_id).or_default();
                    st.connected = true;
                    st.connecting = false;
                    st.server_version = version.clone();
                    st.last_error = None;
                    st.schema_tree = Some(schema_tree);
                    let cname = self.conn_name(conn_id);
                    self.push_log(
                        LogLevel::Success,
                        &cname,
                        &format!("Connected: {version}"),
                        Some(duration_ms),
                        None,
                    );
                }
                DbEvent::ConnectFailed { conn_id, error } => {
                    let st = self.conn_states.entry(conn_id).or_default();
                    st.connected = false;
                    st.connecting = false;
                    st.last_error = Some(error.clone());
                    let cname = self.conn_name(conn_id);
                    self.push_log(LogLevel::Error, &cname, &error, None, None);
                }
                DbEvent::Disconnected { conn_id } => {
                    let st = self.conn_states.entry(conn_id).or_default();
                    st.connected = false;
                    st.connecting = false;
                    st.schema_tree = None;
                    let cname = self.conn_name(conn_id);
                    self.push_log(LogLevel::Info, &cname, "Disconnected.", None, None);
                }
                DbEvent::SchemaRefreshed {
                    conn_id,
                    schema_tree,
                    duration_ms,
                } => {
                    if let Some(st) = self.conn_states.get_mut(&conn_id) {
                        st.refreshing_schema = false;
                        st.schema_tree = Some(schema_tree);
                    }
                    let cname = self.conn_name(conn_id);
                    self.push_log(
                        LogLevel::Info,
                        &cname,
                        "Schema refreshed.",
                        Some(duration_ms),
                        None,
                    );
                }
                DbEvent::SchemaFailed { conn_id, error } => {
                    if let Some(st) = self.conn_states.get_mut(&conn_id) {
                        st.refreshing_schema = false;
                    }
                    let cname = self.conn_name(conn_id);
                    self.push_log(LogLevel::Error, &cname, &error, None, None);
                }
                DbEvent::QueryFinished {
                    conn_id,
                    tab_id,
                    sql,
                    result,
                } => {
                    let cname = self.conn_name(conn_id);
                    let schema = self
                        .tabs
                        .iter()
                        .find(|t| t.id == tab_id)
                        .map(|t| t.schema.clone())
                        .unwrap_or_default();
                    match result {
                        Ok(res) => {
                            let ms = res.duration_ms;
                            let rc = res.rows_affected;
                            let msg = res.status_message.clone();
                            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id)
                                && let TabContent::SqlEditor(ed) = &mut tab.content
                            {
                                ed.running = false;
                                ed.error = None;
                                ed.result = Some(res);
                            }
                            self.push_log(LogLevel::Success, &cname, &msg, Some(ms), Some(rc));
                            self.session.history.push(QueryHistoryEntry {
                                timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                                connection_name: cname,
                                schema,
                                sql,
                                duration_ms: ms,
                                rows: rc,
                                ok: true,
                                error: None,
                            });
                        }
                        Err(err) => {
                            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id)
                                && let TabContent::SqlEditor(ed) = &mut tab.content
                            {
                                ed.running = false;
                                ed.error = Some(err.clone());
                            }
                            self.push_log(LogLevel::Error, &cname, &err, None, None);
                            self.session.history.push(QueryHistoryEntry {
                                timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                                connection_name: cname,
                                schema,
                                sql,
                                duration_ms: 0,
                                rows: 0,
                                ok: false,
                                error: Some(err),
                            });
                        }
                    }
                    if self.session.history.len() > 200 {
                        let extra = self.session.history.len() - 200;
                        self.session.history.drain(0..extra);
                    }
                    self.save_session_quiet();
                }
                DbEvent::TablePageLoaded {
                    conn_id,
                    tab_id,
                    result,
                } => {
                    let cname = self.conn_name(conn_id);
                    match result {
                        Ok(res) => {
                            let ms = res.duration_ms;
                            let rc = res.rows_affected;
                            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id)
                                && let TabContent::TableGrid(g) = &mut tab.content
                            {
                                g.loading = false;
                                g.error = None;
                                g.result = Some(res);
                            }
                            self.push_log(
                                LogLevel::Info,
                                &cname,
                                "Loaded table page.",
                                Some(ms),
                                Some(rc),
                            );
                        }
                        Err(err) => {
                            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id)
                                && let TabContent::TableGrid(g) = &mut tab.content
                            {
                                g.loading = false;
                                g.error = Some(err.clone());
                            }
                            self.push_log(LogLevel::Error, &cname, &err, None, None);
                        }
                    }
                }
                DbEvent::TableMetaLoaded {
                    tab_id,
                    ddl,
                    row_count,
                    size_bytes,
                } => {
                    if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id)
                        && let TabContent::TableGrid(g) = &mut tab.content
                    {
                        if let Some(d) = ddl {
                            g.ddl_text = Some(d);
                        }
                        if let Some(props) = &mut g.properties {
                            if row_count.is_some() {
                                props.row_count = row_count;
                            }
                            if size_bytes.is_some() {
                                props.size_bytes = size_bytes;
                            }
                        }
                    }
                }
                DbEvent::TransactionFinished {
                    conn_id,
                    tab_id,
                    ok,
                    message,
                    duration_ms,
                    statements_count,
                } => {
                    let cname = self.conn_name(conn_id);
                    if ok {
                        self.push_log(
                            LogLevel::Success,
                            &cname,
                            &message,
                            Some(duration_ms),
                            Some(statements_count as u64),
                        );
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id)
                            && let TabContent::TableGrid(g) = &mut tab.content
                        {
                            g.clear_pending();
                            g.loading = true;
                            let cmd = DbCommand::LoadTablePage {
                                conn_id,
                                tab_id,
                                schema: g.table_schema.clone(),
                                table: g.table_name.clone(),
                                where_filter: g.where_filter.clone(),
                                sort_col: g.sort_col.clone(),
                                sort_dir: g.sort_dir,
                                limit: g.page_size,
                                offset: g.page_index * g.page_size,
                                include_sqlite_rowid: g.uses_sqlite_rowid,
                            };
                            self.db.send(cmd);
                        }
                    } else {
                        self.push_log(
                            LogLevel::Error,
                            &cname,
                            &message,
                            Some(duration_ms),
                            None,
                        );
                    }
                }
            }
        }
    }
}

impl eframe::App for FlashyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_db_events();

        let p = self.theme.palette();
        if self.last_applied_theme != Some(self.theme) {
            apply_egui_theme(&ctx, &p);
            self.last_applied_theme = Some(self.theme);
        }

        // Paint ambient multi-hue liquid glass backdrop across the entire window
        let bg_layer = egui::LayerId::background();
        let bg_painter = ctx.layer_painter(bg_layer);
        paint_ambient_backdrop(&bg_painter, ctx.content_rect(), &p);

        // Top bar
        egui::Panel::top("topbar_panel")
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 10,
                right: 10,
                top: 10,
                bottom: 4,
            }))
            .show_separator_line(false)
            .show(ui, |ui| {
                topbar::show(self, ui);
            });

        // Bottom collapsible Console / History panel
        if self.session.console_open {
            egui::Panel::bottom("console_panel")
                .resizable(true)
                .default_size(self.session.console_height)
                .min_size(100.0)
                .max_size(380.0)
                .frame(egui::Frame::NONE.inner_margin(Margin {
                    left: 10,
                    right: 10,
                    top: 4,
                    bottom: 10,
                }))
                .show_separator_line(false)
                .show(ui, |ui| {
                    console::show(self, ui);
                });
        }

        // Left Database Navigator sidebar
        egui::Panel::left("navigator_panel")
            .resizable(true)
            .default_size(self.session.sidebar_width)
            .min_size(210.0)
            .max_size(480.0)
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 10,
                right: 4,
                top: 4,
                bottom: 8,
            }))
            .show_separator_line(false)
            .show(ui, |ui| {
                navigator::show(self, ui);
            });

        // Center unified workspace (SQL Editor + Data Grid tabs)
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 4,
                right: 10,
                top: 4,
                bottom: 8,
            }))
            .show(ui, |ui| {
                self.show_central_workspace(ui, &p);
            });

        // Modals
        dialogs::show_connection_dialog(self, &ctx);
        dialogs::show_preview_sql_dialog(self, &ctx);
        dialogs::show_vault_dialogs(self, &ctx);
    }

    fn on_exit(&mut self) {
        self.save_session_quiet();
    }
}

impl FlashyApp {
    fn show_central_workspace(&mut self, ui: &mut egui::Ui, p: &crate::theme::Palette) {
        let mut close_idx: Option<usize> = None;

        show_glass_box(ui, 14, Margin::same(10), p, false, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), ui.available_height()));

            // Unified tab strip
            ui.horizontal_wrapped(|ui| {
                for idx in 0..self.tabs.len() {
                    let is_active = idx == self.active_tab;
                    let is_grid = matches!(self.tabs[idx].content, TabContent::TableGrid(_));
                    let icon = if is_grid { Icon::Table } else { Icon::SqlFile };
                    let title = self.tabs[idx].title.clone();

                    let bg = if is_active {
                        p.accent_soft
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    let stroke = if is_active {
                        Stroke::new(1.0, p.accent)
                    } else {
                        Stroke::new(1.0, p.glass_border)
                    };
                    egui::Frame::NONE
                        .fill(bg)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                self.icons.show(
                                    ui,
                                    icon,
                                    13.0,
                                    if is_active { p.accent } else { p.text_secondary },
                                );
                                let lbl = ui.add(
                                    egui::Label::new(
                                        RichText::new(&title)
                                            .size(12.0)
                                            .color(if is_active {
                                                p.text_primary
                                            } else {
                                                p.text_secondary
                                            }),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if lbl.clicked() {
                                    self.active_tab = idx;
                                }
                                if self.tabs.len() > 1
                                    && self
                                        .icons
                                        .button(ui, Icon::X, 11.0, p.text_muted, "Close tab")
                                        .clicked()
                                {
                                    close_idx = Some(idx);
                                }
                            });
                        });
                }

                if self
                    .icons
                    .button(ui, Icon::Plus, 14.0, p.text_secondary, "New SQL Tab")
                    .clicked()
                {
                    self.new_sql_tab(None, String::new());
                }
            });

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            if self.tabs.is_empty() {
                return;
            }
            if self.active_tab >= self.tabs.len() {
                self.active_tab = self.tabs.len() - 1;
            }

            let active_conn_ids: Vec<Uuid> = self
                .conn_states
                .iter()
                .filter(|(_, s)| s.connected)
                .map(|(&id, _)| id)
                .collect();

            let tab_id = self.tabs[self.active_tab].id;
            let tab_conn = self.tabs[self.active_tab].connection_id;
            let tab_schema = self.tabs[self.active_tab].schema.clone();
            let active_tree = tab_conn
                .and_then(|cid| self.conn_states.get(&cid))
                .and_then(|s| s.schema_tree.as_ref())
                .cloned();

            let mut pending_cmd: Option<DbCommand> = None;
            let mut log_msg: Option<(LogLevel, String)> = None;
            let mut preview_request: Option<(Uuid, Vec<String>)> = None;
            let mut should_save_session = false;

            let tab = &mut self.tabs[self.active_tab];
            match &mut tab.content {
                TabContent::SqlEditor(ed) => {
                    let act = editor::show(
                        ui,
                        tab_id,
                        ed,
                        tab_conn,
                        &tab_schema,
                        &self.session.connections,
                        &active_conn_ids,
                        active_tree.as_ref(),
                        &mut self.icons,
                        p,
                    );
                    if let Some(new_c) = act.new_connection {
                        tab.connection_id = Some(new_c);
                        should_save_session = true;
                    }
                    if let Some(new_s) = act.new_schema {
                        tab.schema = new_s;
                        should_save_session = true;
                    }
                    if act.open_file
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("SQL", &["sql", "txt"])
                            .pick_file()
                        && let Ok(contents) = std::fs::read_to_string(&path)
                    {
                        ed.sql = contents;
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            tab.title = name.to_owned();
                        }
                        should_save_session = true;
                    }
                    if act.save_file
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("SQL", &["sql"])
                            .set_file_name(format!("{}.sql", tab.title))
                            .save_file()
                    {
                        match std::fs::write(&path, &ed.sql) {
                            Ok(()) => {
                                log_msg = Some((
                                    LogLevel::Success,
                                    format!("Saved script to {}", path.display()),
                                ));
                            }
                            Err(e) => {
                                log_msg = Some((LogLevel::Error, format!("Save failed: {e}")));
                            }
                        }
                    }
                    if (act.export_csv || act.export_json)
                        && let Some(res) = &ed.result
                        && let Some(r) = save_export_dialog(res, act.export_json)
                    {
                        match r {
                            Ok(m) => log_msg = Some((LogLevel::Success, m)),
                            Err(e) => log_msg = Some((LogLevel::Error, e)),
                        }
                    }
                    if let Some(sql) = act.run_sql
                        && let Some(cid) = tab.connection_id
                    {
                        ed.running = true;
                        ed.error = None;
                        pending_cmd = Some(DbCommand::ExecuteQuery {
                            conn_id: cid,
                            tab_id,
                            sql,
                            schema: tab.schema.clone(),
                        });
                    }
                }
                TabContent::TableGrid(g) => {
                    let act = grid::show(ui, tab_id, g, &mut self.icons, p);
                    if let Some(ps) = act.page_size_changed {
                        self.session.default_page_size = ps;
                        should_save_session = true;
                    }
                    if act.copy_ddl
                        && let Some(ddl) = &g.ddl_text
                    {
                        ui.ctx().copy_text(ddl.clone());
                        log_msg = Some((LogLevel::Info, "DDL copied to clipboard.".into()));
                    }
                    if (act.export_csv || act.export_json)
                        && let Some(res) = &g.result
                        && let Some(r) = save_export_dialog(res, act.export_json)
                    {
                        match r {
                            Ok(m) => log_msg = Some((LogLevel::Success, m)),
                            Err(e) => log_msg = Some((LogLevel::Error, e)),
                        }
                    }
                    if act.discard {
                        g.clear_pending();
                        log_msg = Some((LogLevel::Info, "Pending grid changes discarded.".into()));
                    }
                    if act.load_meta
                        && let Some(cid) = tab_conn
                    {
                        pending_cmd = Some(DbCommand::LoadTableMeta {
                            conn_id: cid,
                            tab_id,
                            schema: g.table_schema.clone(),
                            table: g.table_name.clone(),
                        });
                    }
                    if (act.preview_sql || act.commit)
                        && let Some(cid) = tab_conn
                    {
                        let eng = self
                            .session
                            .connections
                            .iter()
                            .find(|c| c.id == cid)
                            .map(|c| c.engine)
                            .unwrap_or(DbEngine::PostgreSQL);
                        match generate_staging_sql(eng, g) {
                            Ok(lines) if !lines.is_empty() => {
                                if act.preview_sql {
                                    preview_request = Some((tab_id, lines));
                                } else {
                                    pending_cmd = Some(DbCommand::ExecuteTransaction {
                                        conn_id: cid,
                                        tab_id,
                                        statements: lines,
                                    });
                                }
                            }
                            Ok(_) => {}
                            Err(e) => {
                                log_msg = Some((LogLevel::Error, e));
                            }
                        }
                    }
                    if act.reload
                        && let Some(cid) = tab_conn
                    {
                        g.loading = true;
                        pending_cmd = Some(DbCommand::LoadTablePage {
                            conn_id: cid,
                            tab_id,
                            schema: g.table_schema.clone(),
                            table: g.table_name.clone(),
                            where_filter: g.where_filter.clone(),
                            sort_col: g.sort_col.clone(),
                            sort_dir: g.sort_dir,
                            limit: g.page_size,
                            offset: g.page_index * g.page_size,
                            include_sqlite_rowid: g.uses_sqlite_rowid,
                        });
                    }
                }
            }

            if let Some(cmd) = pending_cmd {
                self.db.send(cmd);
            }
            if let Some((lvl, msg)) = log_msg {
                self.push_log(lvl, "", &msg, None, None);
            }
            if let Some((tid, lines)) = preview_request {
                self.preview_sql_tab_id = Some(tid);
                self.preview_sql_lines = lines;
                self.preview_sql_open = true;
            }
            if should_save_session {
                self.save_session_quiet();
            }
        });

        if let Some(idx) = close_idx
            && self.tabs.len() > 1
        {
            self.tabs.remove(idx);
            if self.active_tab >= self.tabs.len() {
                self.active_tab = self.tabs.len() - 1;
            }
            self.save_session_quiet();
        }
    }
}
