use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::theme::ThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DbEngine {
    #[default]
    PostgreSQL,
    MySQL,
    SQLite,
}

impl DbEngine {
    pub const ALL: &'static [DbEngine] = &[DbEngine::PostgreSQL, DbEngine::MySQL, DbEngine::SQLite];

    pub fn label(self) -> &'static str {
        match self {
            DbEngine::PostgreSQL => "PostgreSQL",
            DbEngine::MySQL => "MySQL",
            DbEngine::SQLite => "SQLite",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            DbEngine::PostgreSQL => "PG",
            DbEngine::MySQL => "MY",
            DbEngine::SQLite => "SL",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            DbEngine::PostgreSQL => 5432,
            DbEngine::MySQL => 3306,
            DbEngine::SQLite => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SslMode {
    Disable,
    #[default]
    Prefer,
    Require,
    VerifyCa,
    VerifyFull,
}

impl SslMode {
    pub const ALL: &'static [SslMode] = &[
        SslMode::Disable,
        SslMode::Prefer,
        SslMode::Require,
        SslMode::VerifyCa,
        SslMode::VerifyFull,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SslMode::Disable => "Disable",
            SslMode::Prefer => "Prefer",
            SslMode::Require => "Require",
            SslMode::VerifyCa => "Verify CA",
            SslMode::VerifyFull => "Verify Full",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub id: Uuid,
    pub name: String,
    pub engine: DbEngine,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub ssl_mode: SslMode,
    pub ca_cert_path: Option<String>,
    /// SQLite file path (or `:memory:`).
    pub file_path: String,
    #[serde(default)]
    pub has_saved_password: bool,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: "New Connection".into(),
            engine: DbEngine::PostgreSQL,
            host: "127.0.0.1".into(),
            port: 5432,
            database: "postgres".into(),
            username: "postgres".into(),
            ssl_mode: SslMode::Prefer,
            ca_cert_path: None,
            file_path: String::new(),
            has_saved_password: false,
        }
    }
}

impl ConnectionConfig {
    pub fn endpoint_summary(&self) -> String {
        match self.engine {
            DbEngine::SQLite => {
                if self.file_path.is_empty() {
                    "(no file)".into()
                } else {
                    self.file_path.clone()
                }
            }
            _ => format!("{}:{}/{}", self.host, self.port, self.database),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub is_pk: bool,
    pub is_fk: bool,
    pub default_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexInfo {
    pub name: String,
    pub table_name: String,
    pub columns: Vec<String>,
    pub is_unique: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableKind {
    Table,
    View,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableInfo {
    pub name: String,
    pub schema: String,
    pub kind: TableKind,
    pub columns: Vec<ColumnInfo>,
    pub row_count_estimate: Option<i64>,
    pub size_bytes: Option<i64>,
}

impl TableInfo {
    pub fn primary_keys(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|c| c.is_pk)
            .map(|c| c.name.clone())
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SchemaInfo {
    pub name: String,
    pub tables: Vec<TableInfo>,
    pub views: Vec<TableInfo>,
    pub indexes: Vec<IndexInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DatabaseSchemaTree {
    pub database_name: String,
    pub schemas: Vec<SchemaInfo>,
}

impl DatabaseSchemaTree {
    pub fn find_table(&self, schema: &str, table: &str) -> Option<&TableInfo> {
        self.schemas.iter().find(|s| s.name == schema).and_then(|s| {
            s.tables
                .iter()
                .chain(s.views.iter())
                .find(|t| t.name == table)
        })
    }

    pub fn schema_names(&self) -> Vec<String> {
        self.schemas.iter().map(|s| s.name.clone()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(String),
    Text(String),
    Bytes(String),
}

impl CellValue {
    pub fn to_owned_string(&self) -> String {
        match self {
            CellValue::Null => "NULL".into(),
            CellValue::Bool(b) => b.to_string(),
            CellValue::Int(i) => i.to_string(),
            CellValue::Float(s) | CellValue::Text(s) | CellValue::Bytes(s) => s.clone(),
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, CellValue::Null)
    }

    pub fn from_user_input(raw: &str) -> Self {
        if raw.eq_ignore_ascii_case("NULL") {
            CellValue::Null
        } else {
            CellValue::Text(raw.to_owned())
        }
    }
}

#[derive(Debug, Clone)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<CellValue>>,
    pub rows_affected: u64,
    pub duration_ms: u128,
    pub is_rowset: bool,
    pub rowids: Option<Vec<i64>>,
    pub status_message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub connection_name: String,
    pub message: String,
    pub duration_ms: Option<u128>,
    pub row_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryHistoryEntry {
    pub timestamp: String,
    pub connection_name: String,
    pub schema: String,
    pub sql: String,
    pub duration_ms: u128,
    pub rows: u64,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridSubTab {
    #[default]
    Data,
    Ddl,
    Properties,
}

#[derive(Debug, Clone)]
pub struct GridState {
    pub table_schema: String,
    pub table_name: String,
    pub is_editable: bool,
    pub pk_columns: Vec<String>,
    pub uses_sqlite_rowid: bool,
    pub page_size: u32,
    pub page_index: u32,
    pub sort_col: Option<String>,
    pub sort_dir: SortDir,
    pub where_filter: String,
    pub result: Option<QueryResult>,
    pub loading: bool,
    pub error: Option<String>,
    pub sub_tab: GridSubTab,
    pub ddl_text: Option<String>,
    pub properties: Option<TableProperties>,
    /// Row index -> (col index -> new value)
    pub edits: BTreeMap<usize, BTreeMap<usize, CellValue>>,
    /// New rows added locally (not yet committed)
    pub inserted_rows: Vec<Vec<CellValue>>,
    /// Existing row indices marked for deletion
    pub deleted_rows: Vec<usize>,
    /// Active inline cell editor: (is_inserted, row_idx, col_idx)
    pub editing_cell: Option<(bool, usize, usize)>,
    pub edit_buffer: String,
    pub selected_row: Option<(bool, usize)>,
}

impl GridState {
    pub fn new(schema: String, table: String, page_size: u32) -> Self {
        Self {
            table_schema: schema,
            table_name: table,
            is_editable: false,
            pk_columns: Vec::new(),
            uses_sqlite_rowid: false,
            page_size,
            page_index: 0,
            sort_col: None,
            sort_dir: SortDir::Asc,
            where_filter: String::new(),
            result: None,
            loading: false,
            error: None,
            sub_tab: GridSubTab::Data,
            ddl_text: None,
            properties: None,
            edits: BTreeMap::new(),
            inserted_rows: Vec::new(),
            deleted_rows: Vec::new(),
            editing_cell: None,
            edit_buffer: String::new(),
            selected_row: None,
        }
    }

    pub fn pending_count(&self) -> usize {
        self.edits.len() + self.inserted_rows.len() + self.deleted_rows.len()
    }

    pub fn clear_pending(&mut self) {
        self.edits.clear();
        self.inserted_rows.clear();
        self.deleted_rows.clear();
        self.editing_cell = None;
        self.edit_buffer.clear();
    }
}

#[derive(Debug, Clone)]
pub struct TableProperties {
    pub schema: String,
    pub name: String,
    pub kind: TableKind,
    pub row_count: Option<i64>,
    pub size_bytes: Option<i64>,
    pub column_count: usize,
    pub index_count: usize,
    pub pk_columns: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SqlEditorState {
    pub sql: String,
    pub result: Option<QueryResult>,
    pub error: Option<String>,
    pub running: bool,
    pub selected_range: Option<(usize, usize)>,
    pub cursor_byte: usize,
    pub show_autocomplete: bool,
    pub autocomplete_items: Vec<String>,
    pub autocomplete_selected: usize,
    pub autocomplete_prefix: String,
}

impl Default for SqlEditorState {
    fn default() -> Self {
        Self {
            sql: "SELECT 1 AS hello;\n".into(),
            result: None,
            error: None,
            running: false,
            selected_range: None,
            cursor_byte: 0,
            show_autocomplete: false,
            autocomplete_items: Vec::new(),
            autocomplete_selected: 0,
            autocomplete_prefix: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum TabContent {
    SqlEditor(SqlEditorState),
    TableGrid(GridState),
}

#[derive(Debug, Clone)]
pub struct WorkspaceTab {
    pub id: Uuid,
    pub title: String,
    pub connection_id: Option<Uuid>,
    pub schema: String,
    pub content: TabContent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub title: String,
    pub connection_id: Option<Uuid>,
    pub schema: String,
    pub sql: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub theme: ThemeId,
    #[serde(default)]
    pub style: crate::style::StyleId,
    pub connections: Vec<ConnectionConfig>,
    pub tabs: Vec<SavedTab>,
    pub active_tab: usize,
    pub history: Vec<QueryHistoryEntry>,
    pub default_page_size: u32,
    pub sidebar_width: f32,
    pub console_height: f32,
    pub console_open: bool,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            theme: ThemeId::Dark,
            style: Default::default(),
            connections: Vec::new(),
            tabs: vec![SavedTab {
                title: "Query 1".into(),
                connection_id: None,
                schema: String::new(),
                sql: "-- FlashyDB SQL Editor\n-- Press Ctrl+Enter to run selection or full script.\nSELECT 1 AS ready;\n".into(),
            }],
            active_tab: 0,
            history: Vec::new(),
            default_page_size: 100,
            sidebar_width: 270.0,
            console_height: 190.0,
            console_open: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct ActiveConnectionState {
    pub connected: bool,
    pub connecting: bool,
    pub server_version: String,
    pub last_error: Option<String>,
    pub schema_tree: Option<DatabaseSchemaTree>,
    pub refreshing_schema: bool,
}
