use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlRow, MySqlSslMode};
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions, PgRow, PgSslMode};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::{AssertSqlSafe, Column, Row, TypeInfo, ValueRef};
use uuid::Uuid;

use crate::model::{
    CellValue, ColumnInfo, ConnectionConfig, DatabaseSchemaTree, DbEngine, IndexInfo, QueryResult,
    SchemaInfo, SortDir, SslMode, TableInfo, TableKind,
};
use crate::sql_utils::{
    build_select_page_sql, generate_ddl, qualified_table, split_statements_for_engine,
};

pub enum DbCommand {
    TestConnection {
        config: ConnectionConfig,
        password: String,
    },
    Connect {
        config: ConnectionConfig,
        password: String,
    },
    Disconnect {
        conn_id: Uuid,
    },
    RefreshSchema {
        conn_id: Uuid,
    },
    ExecuteQuery {
        conn_id: Uuid,
        tab_id: Uuid,
        sql: String,
        schema: String,
    },
    LoadTablePage {
        conn_id: Uuid,
        tab_id: Uuid,
        schema: String,
        table: String,
        where_filter: String,
        sort_col: Option<String>,
        sort_dir: SortDir,
        limit: u32,
        offset: u32,
        include_sqlite_rowid: bool,
    },
    LoadTableMeta {
        conn_id: Uuid,
        tab_id: Uuid,
        schema: String,
        table: String,
    },
    ExecuteTransaction {
        conn_id: Uuid,
        tab_id: Uuid,
        statements: Vec<String>,
    },
}

pub enum DbEvent {
    TestResult {
        ok: bool,
        message: String,
        duration_ms: u128,
    },
    Connected {
        conn_id: Uuid,
        version: String,
        schema_tree: DatabaseSchemaTree,
        duration_ms: u128,
    },
    ConnectFailed {
        conn_id: Uuid,
        error: String,
    },
    Disconnected {
        conn_id: Uuid,
    },
    SchemaRefreshed {
        conn_id: Uuid,
        schema_tree: DatabaseSchemaTree,
        duration_ms: u128,
    },
    SchemaFailed {
        conn_id: Uuid,
        error: String,
    },
    QueryFinished {
        conn_id: Uuid,
        tab_id: Uuid,
        sql: String,
        result: Result<QueryResult, String>,
    },
    TablePageLoaded {
        conn_id: Uuid,
        tab_id: Uuid,
        result: Result<QueryResult, String>,
    },
    TableMetaLoaded {
        tab_id: Uuid,
        ddl: Option<String>,
        row_count: Option<i64>,
        size_bytes: Option<i64>,
    },
    TransactionFinished {
        conn_id: Uuid,
        tab_id: Uuid,
        ok: bool,
        message: String,
        duration_ms: u128,
        statements_count: usize,
    },
}

#[derive(Clone)]
enum DbPool {
    Postgres(PgPool),
    MySql(MySqlPool),
    Sqlite(SqlitePool),
}

pub struct DbBridge {
    cmd_tx: Sender<DbCommand>,
    evt_rx: Receiver<DbEvent>,
}

impl DbBridge {
    pub fn spawn(ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<DbCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<DbEvent>();

        thread::Builder::new()
            .name("flashydb-db-worker".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .expect("Failed to create Tokio runtime");

                rt.block_on(async move {
                    let mut pools: HashMap<Uuid, DbPool> = HashMap::new();
                    while let Ok(cmd) = cmd_rx.recv() {
                        match cmd {
                            DbCommand::TestConnection { config, password } => {
                                let evt_tx = evt_tx.clone();
                                let ctx = ctx.clone();
                                tokio::spawn(async move {
                                    let t0 = Instant::now();
                                    let res = test_connection(&config, &password).await;
                                    let duration_ms = t0.elapsed().as_millis();
                                    let evt = match res {
                                        Ok(ver) => DbEvent::TestResult {
                                            ok: true,
                                            message: format!("Connected ({ver})"),
                                            duration_ms,
                                        },
                                        Err(e) => DbEvent::TestResult {
                                            ok: false,
                                            message: e,
                                            duration_ms,
                                        },
                                    };
                                    let _ = evt_tx.send(evt);
                                    ctx.request_repaint();
                                });
                            }
                            DbCommand::Connect { config, password } => {
                                let t0 = Instant::now();
                                let id = config.id;
                                match open_pool(&config, &password).await {
                                    Ok((pool, version)) => {
                                        let schema_tree =
                                            inspect_schema(&pool, &config.database).await.unwrap_or_else(|_| {
                                                DatabaseSchemaTree {
                                                    database_name: config.database.clone(),
                                                    schemas: Vec::new(),
                                                }
                                            });
                                        pools.insert(id, pool);
                                        let _ = evt_tx.send(DbEvent::Connected {
                                            conn_id: id,
                                            version,
                                            schema_tree,
                                            duration_ms: t0.elapsed().as_millis(),
                                        });
                                    }
                                    Err(e) => {
                                        let _ = evt_tx.send(DbEvent::ConnectFailed {
                                            conn_id: id,
                                            error: e,
                                        });
                                    }
                                }
                                ctx.request_repaint();
                            }
                            DbCommand::Disconnect { conn_id } => {
                                if let Some(pool) = pools.remove(&conn_id) {
                                    close_pool(pool).await;
                                }
                                let _ = evt_tx.send(DbEvent::Disconnected { conn_id });
                                ctx.request_repaint();
                            }
                            DbCommand::RefreshSchema { conn_id } => {
                                let Some(pool) = pools.get(&conn_id).cloned() else {
                                    continue;
                                };
                                let evt_tx = evt_tx.clone();
                                let ctx = ctx.clone();
                                tokio::spawn(async move {
                                    let t0 = Instant::now();
                                    let evt = match inspect_schema(&pool, "").await {
                                        Ok(schema_tree) => DbEvent::SchemaRefreshed {
                                            conn_id,
                                            schema_tree,
                                            duration_ms: t0.elapsed().as_millis(),
                                        },
                                        Err(error) => DbEvent::SchemaFailed { conn_id, error },
                                    };
                                    let _ = evt_tx.send(evt);
                                    ctx.request_repaint();
                                });
                            }
                            DbCommand::ExecuteQuery {
                                conn_id,
                                tab_id,
                                sql,
                                schema,
                            } => {
                                let Some(pool) = pools.get(&conn_id).cloned() else {
                                    let _ = evt_tx.send(DbEvent::QueryFinished {
                                        conn_id,
                                        tab_id,
                                        sql,
                                        result: Err("Connection is not active.".into()),
                                    });
                                    ctx.request_repaint();
                                    continue;
                                };
                                let evt_tx = evt_tx.clone();
                                let ctx = ctx.clone();
                                tokio::spawn(async move {
                                    let result = execute_script(&pool, &sql, &schema).await;
                                    let _ = evt_tx.send(DbEvent::QueryFinished {
                                        conn_id,
                                        tab_id,
                                        sql,
                                        result,
                                    });
                                    ctx.request_repaint();
                                });
                            }
                            DbCommand::LoadTablePage {
                                conn_id,
                                tab_id,
                                schema,
                                table,
                                where_filter,
                                sort_col,
                                sort_dir,
                                limit,
                                offset,
                                include_sqlite_rowid,
                            } => {
                                let Some(pool) = pools.get(&conn_id).cloned() else {
                                    let _ = evt_tx.send(DbEvent::TablePageLoaded {
                                        conn_id,
                                        tab_id,
                                        result: Err("Connection is not active.".into()),
                                    });
                                    ctx.request_repaint();
                                    continue;
                                };
                                let evt_tx = evt_tx.clone();
                                let ctx = ctx.clone();
                                tokio::spawn(async move {
                                    let engine = pool_engine(&pool);
                                    let sql = build_select_page_sql(
                                        engine,
                                        &schema,
                                        &table,
                                        &where_filter,
                                        sort_col.as_deref(),
                                        sort_dir,
                                        limit,
                                        offset,
                                        include_sqlite_rowid,
                                    );
                                    let result =
                                        execute_single_query(&pool, &sql, include_sqlite_rowid)
                                            .await;
                                    let _ = evt_tx.send(DbEvent::TablePageLoaded {
                                        conn_id,
                                        tab_id,
                                        result,
                                    });
                                    ctx.request_repaint();
                                });
                            }
                            DbCommand::LoadTableMeta {
                                conn_id,
                                tab_id,
                                schema,
                                table,
                            } => {
                                let Some(pool) = pools.get(&conn_id).cloned() else {
                                    continue;
                                };
                                let evt_tx = evt_tx.clone();
                                let ctx = ctx.clone();
                                tokio::spawn(async move {
                                    let (ddl, row_count, size_bytes) =
                                        load_table_meta(&pool, &schema, &table).await;
                                    let _ = evt_tx.send(DbEvent::TableMetaLoaded {
                                        tab_id,
                                        ddl,
                                        row_count,
                                        size_bytes,
                                    });
                                    ctx.request_repaint();
                                });
                            }
                            DbCommand::ExecuteTransaction {
                                conn_id,
                                tab_id,
                                statements,
                            } => {
                                let Some(pool) = pools.get(&conn_id).cloned() else {
                                    let _ = evt_tx.send(DbEvent::TransactionFinished {
                                        conn_id,
                                        tab_id,
                                        ok: false,
                                        message: "Connection is not active.".into(),
                                        duration_ms: 0,
                                        statements_count: 0,
                                    });
                                    ctx.request_repaint();
                                    continue;
                                };
                                let evt_tx = evt_tx.clone();
                                let ctx = ctx.clone();
                                tokio::spawn(async move {
                                    let t0 = Instant::now();
                                    let count = statements.len();
                                    let evt = match execute_tx(&pool, &statements).await {
                                        Ok(()) => DbEvent::TransactionFinished {
                                            conn_id,
                                            tab_id,
                                            ok: true,
                                            message: format!("Committed {count} statement(s)."),
                                            duration_ms: t0.elapsed().as_millis(),
                                            statements_count: count,
                                        },
                                        Err(e) => DbEvent::TransactionFinished {
                                            conn_id,
                                            tab_id,
                                            ok: false,
                                            message: format!("Rolled back: {e}"),
                                            duration_ms: t0.elapsed().as_millis(),
                                            statements_count: count,
                                        },
                                    };
                                    let _ = evt_tx.send(evt);
                                    ctx.request_repaint();
                                });
                            }
                        }
                    }
                });
            })
            .expect("Failed to spawn DB worker thread");

        Self { cmd_tx, evt_rx }
    }

    pub fn send(&self, cmd: DbCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<DbEvent> {
        self.evt_rx.try_recv().ok()
    }
}

fn pool_engine(pool: &DbPool) -> DbEngine {
    match pool {
        DbPool::Postgres(_) => DbEngine::PostgreSQL,
        DbPool::MySql(_) => DbEngine::MySQL,
        DbPool::Sqlite(_) => DbEngine::SQLite,
    }
}

async fn close_pool(pool: DbPool) {
    match pool {
        DbPool::Postgres(p) => p.close().await,
        DbPool::MySql(p) => p.close().await,
        DbPool::Sqlite(p) => p.close().await,
    }
}

async fn test_connection(config: &ConnectionConfig, password: &str) -> Result<String, String> {
    let (pool, ver) = open_pool(config, password).await?;
    close_pool(pool).await;
    Ok(ver)
}

async fn open_pool(config: &ConnectionConfig, password: &str) -> Result<(DbPool, String), String> {
    match config.engine {
        DbEngine::PostgreSQL => {
            let ssl_mode = match config.ssl_mode {
                SslMode::Disable => PgSslMode::Disable,
                SslMode::Prefer => PgSslMode::Prefer,
                SslMode::Require => PgSslMode::Require,
                SslMode::VerifyCa => PgSslMode::VerifyCa,
                SslMode::VerifyFull => PgSslMode::VerifyFull,
            };
            let mut opts = PgConnectOptions::new()
                .host(&config.host)
                .port(config.port)
                .username(&config.username)
                .password(password)
                .database(&config.database)
                .ssl_mode(ssl_mode);
            if let Some(ca) = &config.ca_cert_path
                && !ca.trim().is_empty()
            {
                opts = opts.ssl_root_cert(ca);
            }
            let pool = PgPoolOptions::new()
                .max_connections(4)
                .acquire_timeout(Duration::from_secs(10))
                .connect_with(opts)
                .await
                .map_err(|e| e.to_string())?;
            let ver: String = sqlx::query_scalar("SELECT version()")
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|_| "PostgreSQL".into());
            let short = ver.split(',').next().unwrap_or(&ver).to_owned();
            Ok((DbPool::Postgres(pool), short))
        }
        DbEngine::MySQL => {
            let ssl_mode = match config.ssl_mode {
                SslMode::Disable => MySqlSslMode::Disabled,
                SslMode::Prefer => MySqlSslMode::Preferred,
                SslMode::Require => MySqlSslMode::Required,
                SslMode::VerifyCa => MySqlSslMode::VerifyCa,
                SslMode::VerifyFull => MySqlSslMode::VerifyIdentity,
            };
            let mut opts = MySqlConnectOptions::new()
                .host(&config.host)
                .port(config.port)
                .username(&config.username)
                .password(password)
                .database(&config.database)
                .ssl_mode(ssl_mode);
            if let Some(ca) = &config.ca_cert_path
                && !ca.trim().is_empty()
            {
                opts = opts.ssl_ca(ca);
            }
            let pool = MySqlPoolOptions::new()
                .max_connections(4)
                .acquire_timeout(Duration::from_secs(10))
                .connect_with(opts)
                .await
                .map_err(|e| e.to_string())?;
            let ver: String = sqlx::query_scalar("SELECT VERSION()")
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|_| "MySQL".into());
            Ok((DbPool::MySql(pool), format!("MySQL {ver}")))
        }
        DbEngine::SQLite => {
            let path = config.file_path.trim();
            if path.is_empty() {
                return Err("Please select a SQLite database file path or ':memory:'.".into());
            }
            let opts = if path == ":memory:" {
                SqliteConnectOptions::from_str("sqlite::memory:").map_err(|e| e.to_string())?
            } else {
                SqliteConnectOptions::new()
                    .filename(path)
                    .create_if_missing(true)
            };
            let pool = SqlitePoolOptions::new()
                .max_connections(if path == ":memory:" { 1 } else { 4 })
                .acquire_timeout(Duration::from_secs(10))
                .connect_with(opts)
                .await
                .map_err(|e| e.to_string())?;
            let ver: String = sqlx::query_scalar("SELECT sqlite_version()")
                .fetch_one(&pool)
                .await
                .unwrap_or_else(|_| "SQLite".into());
            Ok((DbPool::Sqlite(pool), format!("SQLite {ver}")))
        }
    }
}

async fn execute_script(pool: &DbPool, script: &str, schema: &str) -> Result<QueryResult, String> {
    let engine = match pool {
        DbPool::Postgres(_) => DbEngine::PostgreSQL,
        DbPool::MySql(_) => DbEngine::MySQL,
        DbPool::Sqlite(_) => DbEngine::SQLite,
    };
    let stmts = split_statements_for_engine(engine, script);
    if stmts.is_empty() {
        return Err("No SQL statement to execute.".into());
    }
    let mut last_result = None;
    let mut total_ms = 0u128;
    let mut total_affected = 0u64;

    for (idx, stmt) in stmts.iter().enumerate() {
        // Optional search_path / USE schema when executing scripts
        if !schema.is_empty() && idx == 0 {
            match pool {
                DbPool::Postgres(p) => {
                    let q = format!("SET search_path TO {}", quote_ident_pg(schema));
                    let _ = sqlx::query(AssertSqlSafe(q)).execute(p).await;
                }
                DbPool::MySql(p) => {
                    let q = format!("USE `{}`", schema.replace('`', "``"));
                    let _ = sqlx::query(AssertSqlSafe(q)).execute(p).await;
                }
                DbPool::Sqlite(_) => {}
            }
        }
        let res = execute_single_query(pool, stmt, false).await?;
        total_ms += res.duration_ms;
        total_affected += res.rows_affected;
        last_result = Some(res);
    }

    let mut out = last_result.unwrap();
    out.duration_ms = total_ms;
    if stmts.len() > 1 && !out.is_rowset {
        out.rows_affected = total_affected;
        out.status_message = format!(
            "Executed {} statement(s), {total_affected} row(s) affected in {total_ms} ms.",
            stmts.len()
        );
    }
    Ok(out)
}

fn quote_ident_pg(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn looks_like_rowset(sql: &str) -> bool {
    let first = sql
        .trim_start()
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("--"))
        .unwrap_or("")
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    matches!(
        first.as_str(),
        "SELECT" | "WITH" | "SHOW" | "DESCRIBE" | "DESC" | "EXPLAIN" | "PRAGMA" | "VALUES"
    )
}

async fn execute_single_query(
    pool: &DbPool,
    sql: &str,
    extract_sqlite_rowid: bool,
) -> Result<QueryResult, String> {
    let t0 = Instant::now();
    let expect_rows = looks_like_rowset(sql)
        || sql.to_ascii_uppercase().contains(" RETURNING ");
    let safe_sql = sql.to_owned();

    match pool {
        DbPool::Postgres(p) => {
            if expect_rows {
                let rows = sqlx::query(AssertSqlSafe(safe_sql)).fetch_all(p).await.map_err(|e| e.to_string())?;
                let (columns, data) = decode_pg_rows(&rows);
                let ms = t0.elapsed().as_millis();
                let count = data.len();
                Ok(QueryResult {
                    columns,
                    rows: data,
                    rows_affected: count as u64,
                    duration_ms: ms,
                    is_rowset: true,
                    rowids: None,
                    status_message: format!("{count} row(s) returned in {ms} ms."),
                })
            } else {
                let done = sqlx::query(AssertSqlSafe(safe_sql)).execute(p).await.map_err(|e| e.to_string())?;
                let ms = t0.elapsed().as_millis();
                let aff = done.rows_affected();
                Ok(QueryResult {
                    columns: Vec::new(),
                    rows: Vec::new(),
                    rows_affected: aff,
                    duration_ms: ms,
                    is_rowset: false,
                    rowids: None,
                    status_message: format!("{aff} row(s) affected in {ms} ms."),
                })
            }
        }
        DbPool::MySql(p) => {
            if expect_rows {
                let rows = sqlx::query(AssertSqlSafe(safe_sql)).fetch_all(p).await.map_err(|e| e.to_string())?;
                let (columns, data) = decode_mysql_rows(&rows);
                let ms = t0.elapsed().as_millis();
                let count = data.len();
                Ok(QueryResult {
                    columns,
                    rows: data,
                    rows_affected: count as u64,
                    duration_ms: ms,
                    is_rowset: true,
                    rowids: None,
                    status_message: format!("{count} row(s) returned in {ms} ms."),
                })
            } else {
                let done = sqlx::query(AssertSqlSafe(safe_sql)).execute(p).await.map_err(|e| e.to_string())?;
                let ms = t0.elapsed().as_millis();
                let aff = done.rows_affected();
                Ok(QueryResult {
                    columns: Vec::new(),
                    rows: Vec::new(),
                    rows_affected: aff,
                    duration_ms: ms,
                    is_rowset: false,
                    rowids: None,
                    status_message: format!("{aff} row(s) affected in {ms} ms."),
                })
            }
        }
        DbPool::Sqlite(p) => {
            if expect_rows {
                let rows = sqlx::query(AssertSqlSafe(safe_sql)).fetch_all(p).await.map_err(|e| e.to_string())?;
                let (columns, data, rowids) = decode_sqlite_rows(&rows, extract_sqlite_rowid);
                let ms = t0.elapsed().as_millis();
                let count = data.len();
                Ok(QueryResult {
                    columns,
                    rows: data,
                    rows_affected: count as u64,
                    duration_ms: ms,
                    is_rowset: true,
                    rowids,
                    status_message: format!("{count} row(s) returned in {ms} ms."),
                })
            } else {
                let done = sqlx::query(AssertSqlSafe(safe_sql)).execute(p).await.map_err(|e| e.to_string())?;
                let ms = t0.elapsed().as_millis();
                let aff = done.rows_affected();
                Ok(QueryResult {
                    columns: Vec::new(),
                    rows: Vec::new(),
                    rows_affected: aff,
                    duration_ms: ms,
                    is_rowset: false,
                    rowids: None,
                    status_message: format!("{aff} row(s) affected in {ms} ms."),
                })
            }
        }
    }
}

async fn execute_tx(pool: &DbPool, statements: &[String]) -> Result<(), String> {
    if statements.is_empty() {
        return Ok(());
    }
    match pool {
        DbPool::Postgres(p) => {
            let mut tx = p.begin().await.map_err(|e| e.to_string())?;
            for stmt in statements {
                if let Err(e) = sqlx::query(AssertSqlSafe(stmt.clone())).execute(&mut *tx).await {
                    let _ = tx.rollback().await;
                    return Err(e.to_string());
                }
            }
            tx.commit().await.map_err(|e| e.to_string())
        }
        DbPool::MySql(p) => {
            let mut tx = p.begin().await.map_err(|e| e.to_string())?;
            for stmt in statements {
                if let Err(e) = sqlx::query(AssertSqlSafe(stmt.clone())).execute(&mut *tx).await {
                    let _ = tx.rollback().await;
                    return Err(e.to_string());
                }
            }
            tx.commit().await.map_err(|e| e.to_string())
        }
        DbPool::Sqlite(p) => {
            let mut tx = p.begin().await.map_err(|e| e.to_string())?;
            for stmt in statements {
                if let Err(e) = sqlx::query(AssertSqlSafe(stmt.clone())).execute(&mut *tx).await {
                    let _ = tx.rollback().await;
                    return Err(e.to_string());
                }
            }
            tx.commit().await.map_err(|e| e.to_string())
        }
    }
}

fn decode_pg_rows(rows: &[PgRow]) -> (Vec<String>, Vec<Vec<CellValue>>) {
    let Some(first) = rows.first() else {
        return (Vec::new(), Vec::new());
    };
    let columns: Vec<String> = first.columns().iter().map(|c| c.name().to_owned()).collect();
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        let mut vals = Vec::with_capacity(columns.len());
        for i in 0..columns.len() {
            vals.push(decode_pg_cell(row, i));
        }
        data.push(vals);
    }
    (columns, data)
}

fn decode_pg_cell(row: &PgRow, idx: usize) -> CellValue {
    let Ok(raw) = row.try_get_raw(idx) else {
        return CellValue::Null;
    };
    if raw.is_null() {
        return CellValue::Null;
    }
    let tname = row.column(idx).type_info().name();
    match tname {
        "BOOL" => row.try_get::<bool, _>(idx).map(CellValue::Bool).unwrap_or(CellValue::Null),
        "INT2" => row.try_get::<i16, _>(idx).map(|v| CellValue::Int(v as i64)).unwrap_or(CellValue::Null),
        "INT4" => row.try_get::<i32, _>(idx).map(|v| CellValue::Int(v as i64)).unwrap_or(CellValue::Null),
        "INT8" => row.try_get::<i64, _>(idx).map(CellValue::Int).unwrap_or(CellValue::Null),
        "FLOAT4" => row.try_get::<f32, _>(idx).map(|v| CellValue::Float(v.to_string())).unwrap_or(CellValue::Null),
        "FLOAT8" => row.try_get::<f64, _>(idx).map(|v| CellValue::Float(v.to_string())).unwrap_or(CellValue::Null),
        "NUMERIC" => row.try_get::<rust_decimal::Decimal, _>(idx).map(|v| CellValue::Float(v.to_string())).unwrap_or(CellValue::Null),
        "UUID" => row.try_get::<Uuid, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "JSON" | "JSONB" => row.try_get::<serde_json::Value, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "TIMESTAMP" => row.try_get::<chrono::NaiveDateTime, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "TIMESTAMPTZ" => row.try_get::<chrono::DateTime<chrono::Utc>, _>(idx).map(|v| CellValue::Text(v.to_rfc3339())).unwrap_or(CellValue::Null),
        "DATE" => row.try_get::<chrono::NaiveDate, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "TIME" => row.try_get::<chrono::NaiveTime, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "BYTEA" => row.try_get::<Vec<u8>, _>(idx).map(|b| CellValue::Bytes(format!("<{} bytes>", b.len()))).unwrap_or(CellValue::Null),
        _ => row
            .try_get::<String, _>(idx)
            .map(CellValue::Text)
            .or_else(|_| row.try_get::<Vec<u8>, _>(idx).map(|b| CellValue::Text(String::from_utf8_lossy(&b).into_owned())))
            .unwrap_or_else(|_| CellValue::Text(format!("<{tname}>"))),
    }
}

fn decode_mysql_rows(rows: &[MySqlRow]) -> (Vec<String>, Vec<Vec<CellValue>>) {
    let Some(first) = rows.first() else {
        return (Vec::new(), Vec::new());
    };
    let columns: Vec<String> = first.columns().iter().map(|c| c.name().to_owned()).collect();
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        let mut vals = Vec::with_capacity(columns.len());
        for i in 0..columns.len() {
            vals.push(decode_mysql_cell(row, i));
        }
        data.push(vals);
    }
    (columns, data)
}

fn decode_mysql_cell(row: &MySqlRow, idx: usize) -> CellValue {
    let Ok(raw) = row.try_get_raw(idx) else {
        return CellValue::Null;
    };
    if raw.is_null() {
        return CellValue::Null;
    }
    let tname = row.column(idx).type_info().name();
    match tname {
        "BOOLEAN" | "BOOL" => row.try_get::<bool, _>(idx).map(CellValue::Bool).unwrap_or(CellValue::Null),
        "TINYINT" | "SMALLINT" | "INT" | "MEDIUMINT" | "BIGINT" => row
            .try_get::<i64, _>(idx)
            .map(CellValue::Int)
            .or_else(|_| row.try_get::<u64, _>(idx).map(|v| CellValue::Text(v.to_string())))
            .unwrap_or(CellValue::Null),
        "TINYINT UNSIGNED" | "SMALLINT UNSIGNED" | "INT UNSIGNED" | "MEDIUMINT UNSIGNED" | "BIGINT UNSIGNED" => row
            .try_get::<u64, _>(idx)
            .map(|v| CellValue::Text(v.to_string()))
            .unwrap_or(CellValue::Null),
        "FLOAT" => row.try_get::<f32, _>(idx).map(|v| CellValue::Float(v.to_string())).unwrap_or(CellValue::Null),
        "DOUBLE" => row.try_get::<f64, _>(idx).map(|v| CellValue::Float(v.to_string())).unwrap_or(CellValue::Null),
        "DECIMAL" => row.try_get::<rust_decimal::Decimal, _>(idx).map(|v| CellValue::Float(v.to_string())).unwrap_or(CellValue::Null),
        "DATETIME" => row.try_get::<chrono::NaiveDateTime, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "TIMESTAMP" => row.try_get::<chrono::DateTime<chrono::Utc>, _>(idx).map(|v| CellValue::Text(v.to_rfc3339())).unwrap_or(CellValue::Null),
        "DATE" => row.try_get::<chrono::NaiveDate, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "TIME" => row.try_get::<chrono::NaiveTime, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "JSON" => row.try_get::<serde_json::Value, _>(idx).map(|v| CellValue::Text(v.to_string())).unwrap_or(CellValue::Null),
        "BLOB" | "LONGBLOB" | "MEDIUMBLOB" | "TINYBLOB" | "BINARY" | "VARBINARY" => row
            .try_get::<Vec<u8>, _>(idx)
            .map(|b| CellValue::Bytes(format!("<{} bytes>", b.len())))
            .unwrap_or(CellValue::Null),
        _ => row
            .try_get::<String, _>(idx)
            .map(CellValue::Text)
            .unwrap_or_else(|_| CellValue::Text(format!("<{tname}>"))),
    }
}

fn decode_sqlite_rows(
    rows: &[SqliteRow],
    extract_rowid: bool,
) -> (Vec<String>, Vec<Vec<CellValue>>, Option<Vec<i64>>) {
    let Some(first) = rows.first() else {
        return (Vec::new(), Vec::new(), None);
    };
    let all_cols: Vec<String> = first.columns().iter().map(|c| c.name().to_owned()).collect();
    let skip_first = extract_rowid && all_cols.first().map(String::as_str) == Some("__flashy_rowid__");
    let start_idx = if skip_first { 1 } else { 0 };
    let columns = all_cols[start_idx..].to_vec();
    let mut rowids = if skip_first {
        Some(Vec::with_capacity(rows.len()))
    } else {
        None
    };

    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        if let Some(rids) = &mut rowids {
            rids.push(row.try_get::<i64, _>(0).unwrap_or(0));
        }
        let mut vals = Vec::with_capacity(columns.len());
        for i in start_idx..all_cols.len() {
            vals.push(decode_sqlite_cell(row, i));
        }
        data.push(vals);
    }
    (columns, data, rowids)
}

fn decode_sqlite_cell(row: &SqliteRow, idx: usize) -> CellValue {
    let Ok(raw) = row.try_get_raw(idx) else {
        return CellValue::Null;
    };
    if raw.is_null() {
        return CellValue::Null;
    }
    let type_info = raw.type_info();
    let tname = type_info.name();
    match tname {
        "INTEGER" => row.try_get::<i64, _>(idx).map(CellValue::Int).unwrap_or(CellValue::Null),
        "REAL" => row.try_get::<f64, _>(idx).map(|v| CellValue::Float(v.to_string())).unwrap_or(CellValue::Null),
        "BOOLEAN" => row.try_get::<bool, _>(idx).map(CellValue::Bool).unwrap_or(CellValue::Null),
        "BLOB" => row.try_get::<Vec<u8>, _>(idx).map(|b| CellValue::Bytes(format!("<{} bytes>", b.len()))).unwrap_or(CellValue::Null),
        _ => row
            .try_get::<String, _>(idx)
            .map(CellValue::Text)
            .or_else(|_| row.try_get::<i64, _>(idx).map(CellValue::Int))
            .or_else(|_| row.try_get::<f64, _>(idx).map(|v| CellValue::Float(v.to_string())))
            .unwrap_or(CellValue::Null),
    }
}

async fn inspect_schema(pool: &DbPool, fallback_db: &str) -> Result<DatabaseSchemaTree, String> {
    match pool {
        DbPool::Postgres(p) => inspect_pg_schema(p, fallback_db).await,
        DbPool::MySql(p) => inspect_mysql_schema(p, fallback_db).await,
        DbPool::Sqlite(p) => inspect_sqlite_schema(p, fallback_db).await,
    }
}

async fn inspect_pg_schema(pool: &PgPool, fallback_db: &str) -> Result<DatabaseSchemaTree, String> {
    let db_name: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(pool)
        .await
        .unwrap_or_else(|_| fallback_db.to_owned());

    let table_rows = sqlx::query(
        r#"SELECT table_schema, table_name, table_type
           FROM information_schema.tables
           WHERE table_schema NOT IN ('pg_catalog', 'information_schema')
           ORDER BY table_schema, table_name"#,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let col_rows = sqlx::query(
        r#"SELECT table_schema, table_name, column_name, data_type, is_nullable, column_default
           FROM information_schema.columns
           WHERE table_schema NOT IN ('pg_catalog', 'information_schema')
           ORDER BY table_schema, table_name, ordinal_position"#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let key_rows = sqlx::query(
        r#"SELECT tc.table_schema, tc.table_name, kcu.column_name, tc.constraint_type
           FROM information_schema.table_constraints tc
           JOIN information_schema.key_column_usage kcu
             ON tc.constraint_name = kcu.constraint_name
            AND tc.table_schema = kcu.table_schema
           WHERE tc.constraint_type IN ('PRIMARY KEY', 'FOREIGN KEY')
             AND tc.table_schema NOT IN ('pg_catalog', 'information_schema')"#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let idx_rows = sqlx::query(
        r#"SELECT schemaname, tablename, indexname, indexdef
           FROM pg_indexes
           WHERE schemaname NOT IN ('pg_catalog', 'information_schema')
           ORDER BY schemaname, tablename, indexname"#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let mut pks = std::collections::HashSet::new();
    let mut fks = std::collections::HashSet::new();
    for r in key_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let c: String = r.try_get(2).unwrap_or_default();
        let ct: String = r.try_get(3).unwrap_or_default();
        if ct == "PRIMARY KEY" {
            pks.insert((s, t, c));
        } else {
            fks.insert((s, t, c));
        }
    }

    let mut cols_map: HashMap<(String, String), Vec<ColumnInfo>> = HashMap::new();
    for r in col_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let c: String = r.try_get(2).unwrap_or_default();
        let dt: String = r.try_get(3).unwrap_or_default();
        let nul: String = r.try_get(4).unwrap_or_default();
        let def: Option<String> = r.try_get(5).ok();
        let is_pk = pks.contains(&(s.clone(), t.clone(), c.clone()));
        let is_fk = fks.contains(&(s.clone(), t.clone(), c.clone()));
        cols_map.entry((s, t)).or_default().push(ColumnInfo {
            name: c,
            data_type: dt,
            nullable: nul.eq_ignore_ascii_case("YES"),
            is_pk,
            is_fk,
            default_value: def,
        });
    }

    let mut schemas_map: BTreeMap<String, SchemaInfo> = BTreeMap::new();
    for r in table_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let tt: String = r.try_get(2).unwrap_or_default();
        let entry = schemas_map.entry(s.clone()).or_insert_with(|| SchemaInfo {
            name: s.clone(),
            ..Default::default()
        });
        let columns = cols_map.remove(&(s.clone(), t.clone())).unwrap_or_default();
        let info = TableInfo {
            name: t,
            schema: s,
            kind: if tt.contains("VIEW") {
                TableKind::View
            } else {
                TableKind::Table
            },
            columns,
            row_count_estimate: None,
            size_bytes: None,
        };
        if info.kind == TableKind::View {
            entry.views.push(info);
        } else {
            entry.tables.push(info);
        }
    }

    for r in idx_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let idx_name: String = r.try_get(2).unwrap_or_default();
        let def: String = r.try_get(3).unwrap_or_default();
        let is_unique = def.to_ascii_uppercase().contains("CREATE UNIQUE INDEX");
        let entry = schemas_map.entry(s.clone()).or_insert_with(|| SchemaInfo {
            name: s.clone(),
            ..Default::default()
        });
        entry.indexes.push(IndexInfo {
            name: idx_name,
            table_name: t,
            columns: Vec::new(),
            is_unique,
        });
    }

    Ok(DatabaseSchemaTree {
        database_name: db_name,
        schemas: schemas_map.into_values().collect(),
    })
}

async fn inspect_mysql_schema(pool: &MySqlPool, fallback_db: &str) -> Result<DatabaseSchemaTree, String> {
    let db_name: String = sqlx::query_scalar("SELECT DATABASE()")
        .fetch_one(pool)
        .await
        .unwrap_or_else(|_| fallback_db.to_owned());

    let table_rows = sqlx::query(
        r#"SELECT TABLE_SCHEMA, TABLE_NAME, TABLE_TYPE, TABLE_ROWS, DATA_LENGTH + INDEX_LENGTH
           FROM information_schema.TABLES
           WHERE TABLE_SCHEMA = DATABASE()
           ORDER BY TABLE_SCHEMA, TABLE_NAME"#,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let col_rows = sqlx::query(
        r#"SELECT TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_KEY, COLUMN_DEFAULT
           FROM information_schema.COLUMNS
           WHERE TABLE_SCHEMA = DATABASE()
           ORDER BY TABLE_SCHEMA, TABLE_NAME, ORDINAL_POSITION"#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let fk_rows = sqlx::query(
        r#"SELECT TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME
           FROM information_schema.KEY_COLUMN_USAGE
           WHERE TABLE_SCHEMA = DATABASE() AND REFERENCED_TABLE_NAME IS NOT NULL"#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let idx_rows = sqlx::query(
        r#"SELECT TABLE_SCHEMA, TABLE_NAME, INDEX_NAME, NON_UNIQUE, COLUMN_NAME
           FROM information_schema.STATISTICS
           WHERE TABLE_SCHEMA = DATABASE()
           ORDER BY TABLE_NAME, INDEX_NAME, SEQ_IN_INDEX"#,
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let mut fks = std::collections::HashSet::new();
    for r in fk_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let c: String = r.try_get(2).unwrap_or_default();
        fks.insert((s, t, c));
    }

    let mut cols_map: HashMap<(String, String), Vec<ColumnInfo>> = HashMap::new();
    for r in col_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let c: String = r.try_get(2).unwrap_or_default();
        let dt: String = r.try_get(3).unwrap_or_default();
        let nul: String = r.try_get(4).unwrap_or_default();
        let ck: String = r.try_get(5).unwrap_or_default();
        let def: Option<String> = r.try_get(6).ok();
        let is_fk = fks.contains(&(s.clone(), t.clone(), c.clone()));
        cols_map.entry((s, t)).or_default().push(ColumnInfo {
            name: c,
            data_type: dt,
            nullable: nul.eq_ignore_ascii_case("YES"),
            is_pk: ck == "PRI",
            is_fk,
            default_value: def,
        });
    }

    let mut schemas_map: BTreeMap<String, SchemaInfo> = BTreeMap::new();
    for r in table_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let tt: String = r.try_get(2).unwrap_or_default();
        let rc: Option<i64> = r.try_get::<u64, _>(3).ok().map(|v| v as i64).or_else(|| r.try_get(3).ok());
        let sz: Option<i64> = r.try_get::<u64, _>(4).ok().map(|v| v as i64).or_else(|| r.try_get(4).ok());
        let entry = schemas_map.entry(s.clone()).or_insert_with(|| SchemaInfo {
            name: s.clone(),
            ..Default::default()
        });
        let columns = cols_map.remove(&(s.clone(), t.clone())).unwrap_or_default();
        let info = TableInfo {
            name: t,
            schema: s,
            kind: if tt.contains("VIEW") {
                TableKind::View
            } else {
                TableKind::Table
            },
            columns,
            row_count_estimate: rc,
            size_bytes: sz,
        };
        if info.kind == TableKind::View {
            entry.views.push(info);
        } else {
            entry.tables.push(info);
        }
    }

    let mut idx_map: BTreeMap<(String, String, String), IndexInfo> = BTreeMap::new();
    for r in idx_rows {
        let s: String = r.try_get(0).unwrap_or_default();
        let t: String = r.try_get(1).unwrap_or_default();
        let iname: String = r.try_get(2).unwrap_or_default();
        let non_unique: i64 = r.try_get(3).unwrap_or(1);
        let col: String = r.try_get(4).unwrap_or_default();
        let entry = idx_map
            .entry((s, t.clone(), iname.clone()))
            .or_insert_with(|| IndexInfo {
                name: iname,
                table_name: t,
                columns: Vec::new(),
                is_unique: non_unique == 0,
            });
        entry.columns.push(col);
    }
    for ((s, _, _), info) in idx_map {
        let entry = schemas_map.entry(s.clone()).or_insert_with(|| SchemaInfo {
            name: s,
            ..Default::default()
        });
        entry.indexes.push(info);
    }

    Ok(DatabaseSchemaTree {
        database_name: db_name,
        schemas: schemas_map.into_values().collect(),
    })
}

async fn inspect_sqlite_schema(pool: &SqlitePool, fallback_db: &str) -> Result<DatabaseSchemaTree, String> {
    let rows = sqlx::query(
        r#"SELECT type, name, tbl_name
           FROM sqlite_master
           WHERE name NOT LIKE 'sqlite_%' AND type IN ('table', 'view', 'index')
           ORDER BY type, name"#,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut schema = SchemaInfo {
        name: "main".into(),
        ..Default::default()
    };

    for r in rows {
        let kind: String = r.try_get(0).unwrap_or_default();
        let name: String = r.try_get(1).unwrap_or_default();
        let tbl_name: String = r.try_get(2).unwrap_or_default();
        match kind.as_str() {
            "table" | "view" => {
                let mut fks = std::collections::HashSet::new();
                if kind == "table" {
                    let fk_sql = format!("PRAGMA foreign_key_list(\"{}\")", name.replace('"', "\"\""));
                    if let Ok(fk_rows) = sqlx::query(AssertSqlSafe(fk_sql)).fetch_all(pool).await {
                        for fr in fk_rows {
                            if let Ok(from_col) = fr.try_get::<String, _>("from") {
                                fks.insert(from_col);
                            }
                        }
                    }
                }
                let info_sql = format!("PRAGMA table_info(\"{}\")", name.replace('"', "\"\""));
                let mut columns = Vec::new();
                if let Ok(col_rows) = sqlx::query(AssertSqlSafe(info_sql)).fetch_all(pool).await {
                    for cr in col_rows {
                        let cname: String = cr.try_get("name").unwrap_or_default();
                        let ctype: String = cr.try_get("type").unwrap_or_default();
                        let notnull: i64 = cr.try_get("notnull").unwrap_or(0);
                        let pk: i64 = cr.try_get("pk").unwrap_or(0);
                        let dflt: Option<String> = cr.try_get("dflt_value").ok();
                        columns.push(ColumnInfo {
                            is_fk: fks.contains(&cname),
                            name: cname,
                            data_type: if ctype.is_empty() { "TEXT".into() } else { ctype },
                            nullable: notnull == 0 && pk == 0,
                            is_pk: pk > 0,
                            default_value: dflt,
                        });
                    }
                }
                let tbl = TableInfo {
                    name,
                    schema: "main".into(),
                    kind: if kind == "view" {
                        TableKind::View
                    } else {
                        TableKind::Table
                    },
                    columns,
                    row_count_estimate: None,
                    size_bytes: None,
                };
                if tbl.kind == TableKind::View {
                    schema.views.push(tbl);
                } else {
                    schema.tables.push(tbl);
                }
            }
            "index" => {
                schema.indexes.push(IndexInfo {
                    name,
                    table_name: tbl_name,
                    columns: Vec::new(),
                    is_unique: false,
                });
            }
            _ => {}
        }
    }

    let db_name = if fallback_db.is_empty() {
        "main".into()
    } else {
        fallback_db.to_owned()
    };
    Ok(DatabaseSchemaTree {
        database_name: db_name,
        schemas: vec![schema],
    })
}

async fn load_table_meta(
    pool: &DbPool,
    schema: &str,
    table: &str,
) -> (Option<String>, Option<i64>, Option<i64>) {
    let engine = pool_engine(pool);
    let qtbl = qualified_table(engine, schema, table);
    match pool {
        DbPool::Sqlite(p) => {
            let ddl: Option<String> = sqlx::query_scalar(
                "SELECT sql FROM sqlite_master WHERE name = ? AND type IN ('table', 'view')",
            )
            .bind(table)
            .fetch_optional(p)
            .await
            .ok()
            .flatten();
            let count_sql = format!("SELECT COUNT(*) FROM {qtbl}");
            let row_count: Option<i64> = sqlx::query_scalar(AssertSqlSafe(count_sql)).fetch_one(p).await.ok();
            let size_bytes: Option<i64> = sqlx::query_scalar(
                "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
            )
            .fetch_one(p)
            .await
            .ok();
            (ddl, row_count, size_bytes)
        }
        DbPool::Postgres(p) => {
            let count_sql = format!("SELECT COUNT(*) FROM {qtbl}");
            let row_count: Option<i64> = sqlx::query_scalar(AssertSqlSafe(count_sql)).fetch_one(p).await.ok();
            let size_bytes: Option<i64> =
                sqlx::query_scalar("SELECT pg_total_relation_size($1)")
                    .bind(&qtbl)
                    .fetch_one(p)
                    .await
                    .ok();
            let ddl = inspect_pg_schema(p, "").await.ok().and_then(|t| {
                t.find_table(schema, table)
                    .map(|ti| generate_ddl(DbEngine::PostgreSQL, ti))
            });
            (ddl, row_count, size_bytes)
        }
        DbPool::MySql(p) => {
            let count_sql = format!("SELECT COUNT(*) FROM {qtbl}");
            let row_count: Option<i64> = sqlx::query_scalar(AssertSqlSafe(count_sql)).fetch_one(p).await.ok();
            let size_bytes: Option<i64> = sqlx::query_scalar(
                "SELECT DATA_LENGTH + INDEX_LENGTH FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = ?",
            )
            .bind(table)
            .fetch_one(p)
            .await
            .ok();
            let ddl: Option<String> = sqlx::query(AssertSqlSafe(format!("SHOW CREATE TABLE {qtbl}")))
                .fetch_optional(p)
                .await
                .ok()
                .flatten()
                .and_then(|r| r.try_get::<String, _>(1).ok());
            (ddl, row_count, size_bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_end_to_end_inspect_and_transaction() {
        let cfg = ConnectionConfig {
            name: "Mem".into(),
            engine: DbEngine::SQLite,
            file_path: ":memory:".into(),
            ..Default::default()
        };
        let (pool, ver) = open_pool(&cfg, "").await.unwrap();
        assert!(ver.contains("SQLite"));

        execute_script(
            &pool,
            "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
             INSERT INTO items (id, name) VALUES (1, 'alpha'), (2, 'beta');",
            "main",
        )
        .await
        .unwrap();

        let tree = inspect_schema(&pool, "mem").await.unwrap();
        let tbl = tree.find_table("main", "items").unwrap();
        assert_eq!(tbl.primary_keys(), vec!["id".to_string()]);

        let page = execute_single_query(
            &pool,
            "SELECT rowid AS __flashy_rowid__, * FROM \"items\" ORDER BY \"id\" ASC LIMIT 100 OFFSET 0",
            true,
        )
        .await
        .unwrap();
        assert_eq!(page.columns, vec!["id", "name"]);
        assert_eq!(page.rows.len(), 2);
        assert_eq!(page.rowids, Some(vec![1, 2]));

        // Transaction rollback on constraint error leaves data unchanged
        let bad = execute_tx(
            &pool,
            &[
                "INSERT INTO \"items\" (id, name) VALUES (3, 'gamma');".into(),
                "INSERT INTO \"items\" (id, name) VALUES (1, 'duplicate');".into(),
            ],
        )
        .await;
        assert!(bad.is_err());

        let count: i64 = match &pool {
            DbPool::Sqlite(p) => sqlx::query_scalar("SELECT COUNT(*) FROM items")
                .fetch_one(p)
                .await
                .unwrap(),
            _ => unreachable!(),
        };
        assert_eq!(count, 2);

        // Valid commit applies
        execute_tx(
            &pool,
            &[
                "UPDATE \"items\" SET \"name\" = 'ALPHA' WHERE \"id\" = 1;".into(),
                "INSERT INTO \"items\" (id, name) VALUES (3, 'gamma');".into(),
            ],
        )
        .await
        .unwrap();

        let (ddl, rc, _) = load_table_meta(&pool, "main", "items").await;
        assert!(ddl.unwrap_or_default().contains("CREATE TABLE items"));
        assert_eq!(rc, Some(3));
        close_pool(pool).await;
    }
}
