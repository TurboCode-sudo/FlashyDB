use std::collections::HashMap;

use chrono::Local;
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};
use uuid::Uuid;

use crate::db::{DbBridge, DbCommand, DbEvent};
use crate::glass::{lerp_color, paint_accent_glow, paint_ambient_backdrop_rounded, show_glass_box};
use crate::icons::{Icon, IconCache};
use crate::model::{
    ActiveConnectionState, ConnectionConfig, DbEngine, GridState, LogEntry, LogLevel,
    QueryHistoryEntry, SavedTab, SessionState, SqlEditorState, TabContent, TableProperties,
    WorkspaceTab,
};
use crate::session::{config_dir, load_session, save_session};
use crate::sql_utils::{generate_ddl, generate_staging_sql};
use crate::theme::{ThemeId, apply_egui_theme, with_alpha};
use crate::ui::console::ConsoleTab;
use crate::ui::editor::save_export_dialog;
use crate::ui::{console, dialogs, editor, grid, navigator, topbar};
use crate::vault::Vault;

pub struct FlashyApp {
    pub palette: crate::theme::Palette,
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

    last_appearance: Option<(ThemeId, crate::style::StyleId)>,
    #[cfg(target_os = "windows")]
    last_win_corner_state: Option<(bool, i32, i32, u32)>,
}

impl FlashyApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.tessellation_options_mut(|o| {
            o.feathering = true;
            o.feathering_size_in_pixels = 1.25;
            o.bezier_tolerance = 0.08;
            o.round_rects_to_pixels = false;
        });

        if let Some(rs) = cc.wgpu_render_state.as_ref() {
            crate::water_shader::init(rs, 4);
        }

        let session = load_session();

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
            palette: session.theme.palette(),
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
            last_appearance: None,
            #[cfg(target_os = "windows")]
            last_win_corner_state: None,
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
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if cfg!(target_os = "windows") {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 0.0]
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_db_events();

        let appearance = (self.session.theme, self.session.style);
        if self.last_appearance != Some(appearance) {
            self.palette = self.session.style.resolve(self.session.theme);
            apply_egui_theme(&ctx, &self.palette);
            ui.set_style(ctx.global_style());
            self.last_appearance = Some(appearance);
        }
        let p = self.palette;

        // Paint live animated multi-hue liquid glass backdrop.
        // On Windows, DWM / window region clips native rounded corners cleanly with zero
        // uncomposited white corner artifacts, so paint the backdrop edge-to-edge (radius 0).
        // On non-Windows (Linux Wayland/X11), use alpha-transparent rounded corners.
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        #[cfg(target_os = "windows")]
        let win_radius = {
            let sz = ctx.content_rect().size();
            let ppp = ctx.pixels_per_point();
            self.apply_native_window_corners(maximized, sz, ppp, p.bg_base, !p.is_light);
            0u8
        };
        #[cfg(not(target_os = "windows"))]
        let win_radius = if maximized { 0u8 } else { 16u8 };

        let time = ctx.input(|i| i.time) as f32;

        // Rotate per-frame non-modal panel rect registry so every glass slab knows
        // its adjacent neighbors for seamless multi-panel liquid metaball bridges.
        let curr_key = egui::Id::unique("flashydb_panel_rects_curr");
        let prev_key = egui::Id::unique("flashydb_panel_rects_prev");
        ctx.data_mut(|d| {
            let prev = d.get_temp::<Vec<(egui::Rect, f32)>>(curr_key).unwrap_or_default();
            d.insert_temp(prev_key, prev);
            d.insert_temp(curr_key, Vec::<(egui::Rect, f32)>::with_capacity(8));
        });

        // Update smoothly interpolated cursor state for interactive water optics.
        let cur_key = egui::Id::unique("flashydb_cursor_state");
        let raw_cursor = ctx.input(|i| i.pointer.hover_pos());
        ctx.data_mut(|d| {
            let (mut smooth_pos, mut speed, _, last_time) = d
                .get_temp::<(egui::Pos2, f32, bool, f32)>(cur_key)
                .unwrap_or((raw_cursor.unwrap_or(egui::Pos2::ZERO), 0.0, false, time));
            let dt = (time - last_time).clamp(0.001, 0.1);
            let active = if let Some(raw) = raw_cursor {
                let raw_speed = ((raw - smooth_pos).length() / dt).min(2600.0);
                smooth_pos += (raw - smooth_pos) * 0.28;
                speed += (raw_speed - speed) * 0.22;
                true
            } else {
                speed *= 0.85;
                false
            };
            d.insert_temp(cur_key, (smooth_pos, speed, active, time));
        });

        let bg_layer = egui::LayerId::background();
        let bg_painter = ctx.layer_painter(bg_layer);
        let vp_rect = ctx.content_rect();
        paint_ambient_backdrop_rounded(&bg_painter, vp_rect, &p, time, win_radius);

        // Emit ONE unified `mode: 3` multi-panel water layer so adjacent slabs fuse
        // seamlessly with zero double borders or seams in the gutters.
        let mut prev_panels = ctx
            .data(|d| {
                d.get_temp::<Vec<(egui::Rect, f32)>>(egui::Id::unique("flashydb_panel_rects_prev"))
            })
            .unwrap_or_default();
        if !prev_panels.is_empty() {
            prev_panels.sort_by(|a, b| {
                let aa = a.0.width() * a.0.height();
                let ab = b.0.width() * b.0.height();
                ab.total_cmp(&aa)
            });
            prev_panels.truncate(5);

            let (panel_0, r_0) = prev_panels[0];
            let mut other_panels = [(egui::Rect::NOTHING, 0.0f32); 4];
            let mut other_panel_count = 0u32;
            for &(pr, prad) in prev_panels.iter().skip(1) {
                other_panels[other_panel_count as usize] = (pr, prad);
                other_panel_count += 1;
            }

            let (smooth_cursor, cursor_speed, cursor_active, _) = ctx
                .data(|d| {
                    d.get_temp::<(egui::Pos2, f32, bool, f32)>(egui::Id::unique(
                        "flashydb_cursor_state",
                    ))
                })
                .unwrap_or((vp_rect.center(), 0.0, false, time));

            // Unified exit-ripple & bulge state across all 5 main slabs.
            let inside_idx: i32 = if cursor_active {
                prev_panels
                    .iter()
                    .position(|(r, _)| r.contains(smooth_cursor))
                    .map(|i| i as i32)
                    .unwrap_or(-1)
            } else {
                -1
            };
            let uni_key = egui::Id::unique("flashydb_unified_droplet");
            let (ripple_origin, ripple_age, bulge_strength) = ctx.data_mut(|d| {
                let (mut last_idx, mut rip_pos, mut rip_time, mut s_strength) = d
                    .get_temp::<(i32, egui::Pos2, f32, f32)>(uni_key)
                    .unwrap_or((-1, vp_rect.center(), -10.0, 0.0));
                if inside_idx != last_idx && cursor_active {
                    rip_pos = smooth_cursor;
                    rip_time = time;
                }
                last_idx = inside_idx;
                let dt = time - rip_time;
                let target_strength = if dt >= 0.0 && dt < 1.1 {
                    (0.75 * (1.0 + (dt * 10.0).sin() * 0.22) * (-dt * 3.6).exp()).max(0.0)
                } else if cursor_active {
                    (cursor_speed / 1200.0).clamp(0.0, 0.45)
                } else {
                    0.0
                };
                s_strength += (target_strength - s_strength) * 0.22;
                d.insert_temp(uni_key, (last_idx, rip_pos, rip_time, s_strength));
                (rip_pos, if dt >= 0.0 { dt } else { 10.0 }, s_strength.clamp(0.0, 1.0))
            });

            let draw_vp = if win_radius > 0 { vp_rect.shrink(0.5) } else { vp_rect };
            bg_painter.add(crate::water_shader::make_paint_callback(
                crate::water_shader::WaterPanelParams {
                    vp_rect: draw_vp,
                    panel_rect: draw_vp,
                    draw_rect: panel_0,
                    corner_radius: r_0,
                    time,
                    mode: 3,
                    optics: p.optics(false),
                    is_light: p.is_light,
                    bg_base: p.bg_base,
                    mesh_a: p.mesh_a,
                    mesh_b: p.mesh_b,
                    mesh_c: p.mesh_c,
                    accent: p.accent,
                    bulge_pos: smooth_cursor,
                    bulge_strength,
                    ripple_origin,
                    ripple_age,
                    cursor_pos: smooth_cursor,
                    cursor_speed,
                    cursor_active,
                    other_panels,
                    other_panel_count,
                },
            ));
        }

        // Smooth ~40fps animation loop without pegging CPU
        ctx.request_repaint_after(std::time::Duration::from_millis(24));

        // Top bar
        egui::Panel::top("topbar_panel")
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 12,
                right: 12,
                top: 12,
                bottom: 6,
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
                    left: 12,
                    right: 12,
                    top: 6,
                    bottom: 12,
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
                left: 12,
                right: 6,
                top: 6,
                bottom: 12,
            }))
            .show_separator_line(false)
            .show(ui, |ui| {
                navigator::show(self, ui);
            });

        // Center unified workspace (SQL Editor + Data Grid tabs)
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 6,
                right: 12,
                top: 6,
                bottom: 12,
            }))
            .show(ui, |ui| {
                self.show_central_workspace(ui, &p);
            });

        // Modals
        dialogs::show_connection_dialog(self, &ctx);
        dialogs::show_preview_sql_dialog(self, &ctx);
        dialogs::show_vault_dialogs(self, &ctx);

        // Frameless window edge/corner resize handles (active when not maximized)
        handle_frameless_resize(&ctx);
        p.focus_ring(&ctx);
    }

    fn on_exit(&mut self) {
        self.save_session_quiet();
    }
}

#[cfg(target_os = "windows")]
impl FlashyApp {
    fn apply_native_window_corners(
        &mut self,
        maximized: bool,
        size: egui::Vec2,
        ppp: f32,
        bg_base: egui::Color32,
        is_dark: bool,
    ) {
        let pw = (size.x * ppp).round() as i32;
        let ph = (size.y * ppp).round() as i32;
        // Win32 COLORREF is 0x00BBGGRR.
        let colorref =
            ((bg_base.b() as u32) << 16) | ((bg_base.g() as u32) << 8) | (bg_base.r() as u32);
        let state = (maximized, pw, ph, colorref);
        if self.last_win_corner_state == Some(state) || pw <= 0 || ph <= 0 {
            return;
        }
        let ok = win_corners::apply_rounded_corners(
            maximized,
            pw,
            ph,
            (14.0 * ppp).round() as i32,
            colorref,
            is_dark,
        );
        if ok {
            self.last_win_corner_state = Some(state);
        }
    }
}

#[cfg(target_os = "windows")]
mod win_corners {
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct Margins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> *mut c_void;
        fn GetActiveWindow() -> *mut c_void;
        fn SetWindowRgn(hwnd: *mut c_void, hrgn: *mut c_void, redraw: i32) -> i32;
        fn GetWindowLongW(hwnd: *mut c_void, index: i32) -> i32;
        fn SetWindowLongW(hwnd: *mut c_void, index: i32, new_long: i32) -> i32;
        fn SetWindowPos(
            hwnd: *mut c_void,
            hwnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attr: u32,
            val: *const c_void,
            size: u32,
        ) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: *mut c_void, margins: *const Margins) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateRoundRectRgn(
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
            width_ellipse: i32,
            height_ellipse: i32,
        ) -> *mut c_void;
    }

    const GWL_STYLE: i32 = -16;
    const WS_BORDER: i32 = 0x0080_0000;
    const WS_DLGFRAME: i32 = 0x0040_0000;
    const WS_CAPTION: i32 = WS_BORDER | WS_DLGFRAME;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWCP_DONOTROUND: u32 = 1;
    const DWMWCP_ROUND: u32 = 2;

    pub fn apply_rounded_corners(
        maximized: bool,
        pw: i32,
        ph: i32,
        radius_px: i32,
        border_colorref: u32,
        is_dark: bool,
    ) -> bool {
        let title: Vec<u16> = "FlashyDB\0".encode_utf16().collect();
        // SAFETY: title is NUL-terminated UTF-16, pointers are valid for the duration of calls.
        let hwnd = unsafe {
            let h = FindWindowW(ptr::null(), title.as_ptr());
            if !h.is_null() { h } else { GetActiveWindow() }
        };
        if hwnd.is_null() {
            return false;
        }

        unsafe {
            // Strip WS_CAPTION / WS_BORDER / WS_DLGFRAME so Windows 11 does not draw the 1px white top bevel.
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            let stripped = style & !WS_CAPTION;
            if stripped != style {
                SetWindowLongW(hwnd, GWL_STYLE, stripped);
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }

            // Keep zero non-client frame margins so nothing peeks above y=0.
            let margins = Margins {
                cx_left_width: 0,
                cx_right_width: 0,
                cy_top_height: 0,
                cy_bottom_height: 0,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            let dark_val: u32 = if is_dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark_val as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );

            let pref: u32 = if maximized { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
            let hr = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&pref as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            // Match both border & caption color attributes to active theme's `bg_base`.
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&border_colorref as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                (&border_colorref as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );

            // Windows 10 fallback when DWMWA_WINDOW_CORNER_PREFERENCE is unsupported.
            if hr != 0 {
                if maximized {
                    SetWindowRgn(hwnd, ptr::null_mut(), 1);
                } else {
                    let diam = (radius_px.max(8)) * 2;
                    let rgn = CreateRoundRectRgn(0, 1, pw + 1, ph + 1, diam, diam);
                    if !rgn.is_null() {
                        // System takes ownership of rgn on success.
                        SetWindowRgn(hwnd, rgn, 1);
                    }
                }
            }
        }
        true
    }
}

fn handle_frameless_resize(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ctx.content_rect();
    let b = 5.0;
    let left = pos.x <= rect.left() + b;
    let right = pos.x >= rect.right() - b;
    let top = pos.y <= rect.top() + b;
    let bottom = pos.y >= rect.bottom() - b;

    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNorthWest)),
        (_, true, true, _) => Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNorthEast)),
        (true, _, _, true) => Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeSouthWest)),
        (_, true, _, true) => Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeSouthEast)),
        (true, _, _, _) => Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeWest)),
        (_, true, _, _) => Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeEast)),
        (_, _, true, _) => Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeNorth)),
        (_, _, _, true) => Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeSouth)),
        _ => None,
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}

impl FlashyApp {
    fn show_central_workspace(&mut self, ui: &mut egui::Ui, p: &crate::theme::Palette) {
        let mut close_idx: Option<usize> = None;

        show_glass_box(ui, Margin::same(14), p, false, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), ui.available_height()));

            // Unified tab strip with smooth hover/active/close animations
            let ctx = ui.ctx().clone();
            let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
            ui.horizontal_wrapped(|ui| {
                for idx in 0..self.tabs.len() {
                    let is_active = idx == self.active_tab;
                    let is_grid = matches!(self.tabs[idx].content, TabContent::TableGrid(_));
                    let icon = if is_grid { Icon::Table } else { Icon::SqlFile };
                    let title = self.tabs[idx].title.clone();
                    let tab_egui_id = ui.scope_id().with(("workspace_tab", self.tabs[idx].id));

                    let prev_rect = ctx.data(|d| d.get_temp::<egui::Rect>(tab_egui_id.with("rect")));
                    let is_hovered = prev_rect
                        .and_then(|r| pointer_pos.map(|pos| r.contains(pos)))
                        .unwrap_or(false);

                    let active_t = ctx.animate_value_with_time(
                        tab_egui_id.with("active"),
                        if is_active { 1.0 } else { 0.0 },
                        0.18,
                    );
                    let hover_t = ctx.animate_value_with_time(
                        tab_egui_id.with("hover"),
                        if is_hovered { 1.0 } else { 0.0 },
                        0.14,
                    );

                    let idle_bg = egui::Color32::TRANSPARENT;
                    let hover_bg = p.glass_fill_hover;
                    let bg = lerp_color(
                        lerp_color(idle_bg, hover_bg, hover_t * (1.0 - active_t)),
                        p.accent_soft,
                        active_t,
                    );
                    let border_col = lerp_color(
                        lerp_color(
                            p.glass_border,
                            with_alpha(p.accent, 110),
                            hover_t * 0.65,
                        ),
                        p.accent,
                        active_t,
                    );

                    if let Some(r) = prev_rect {
                        let glow_s = (active_t * 0.55 + hover_t * 0.20).clamp(0.0, 0.70);
                        if glow_s > 0.01 {
                            paint_accent_glow(
                                ui.painter(),
                                r,
                                p.style.tab_radius,
                                p.accent,
                                glow_s,
                            );
                        }
                    }

                    let icon_col = lerp_color(
                        lerp_color(p.text_secondary, p.text_primary, hover_t),
                        p.accent,
                        active_t,
                    );
                    let text_col = lerp_color(
                        p.text_secondary,
                        p.text_primary,
                        (active_t + hover_t * 0.75).min(1.0),
                    );

                    let close_alpha = (0.35 + active_t * 0.65 + hover_t * 0.65).clamp(0.0, 1.0);
                    let close_col = with_alpha(p.text_muted, (p.text_muted.a() as f32 * close_alpha).round() as u8);

                    let tab_resp = egui::Frame::NONE
                        .fill(bg)
                        .stroke(Stroke::new(1.0, border_col))
                        .corner_radius(CornerRadius::same(p.style.tab_radius))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                self.icons.show(ui, icon, 13.0, icon_col);
                                let lbl = ui.add(
                                    egui::Label::new(
                                        RichText::new(&title).size(12.0).color(text_col),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if lbl.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    self.active_tab = idx;
                                }
                                if self.tabs.len() > 1 {
                                    let btn = self.icons.button(
                                        ui,
                                        Icon::X,
                                        11.0,
                                        close_col,
                                        "Close tab",
                                    );
                                    if btn.clicked() {
                                        close_idx = Some(idx);
                                    }
                                }
                            });
                        })
                        .response;

                    let tab_rect = tab_resp.rect;
                    ctx.data_mut(|d| d.insert_temp(tab_egui_id.with("rect"), tab_rect));

                    // Allow clicking anywhere on the tab frame (not just label text)
                    if tab_resp.clicked() {
                        self.active_tab = idx;
                    }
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
                    let act = egui::ScrollArea::both()
                        .id_salt(("editor_workspace", tab_id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            editor::show(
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
                            )
                        })
                        .inner;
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
                    let act = egui::ScrollArea::both()
                        .id_salt(("grid_workspace", tab_id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| grid::show(ui, tab_id, g, &mut self.icons, p))
                        .inner;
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
