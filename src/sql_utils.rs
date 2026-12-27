use std::collections::BTreeSet;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::FontId;

use crate::model::{
    CellValue, DatabaseSchemaTree, DbEngine, GridState, QueryResult, SortDir, TableInfo,
};
use crate::theme::Palette;

const SQL_KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE",
    "TABLE", "VIEW", "INDEX", "DROP", "ALTER", "ADD", "COLUMN", "PRIMARY", "KEY", "FOREIGN",
    "REFERENCES", "UNIQUE", "NOT", "NULL", "DEFAULT", "JOIN", "INNER", "LEFT", "RIGHT", "FULL",
    "OUTER", "CROSS", "ON", "AS", "AND", "OR", "IN", "IS", "LIKE", "ILIKE", "BETWEEN", "ORDER",
    "BY", "ASC", "DESC", "GROUP", "HAVING", "LIMIT", "OFFSET", "DISTINCT", "UNION", "ALL", "CASE",
    "WHEN", "THEN", "ELSE", "END", "EXISTS", "BEGIN", "COMMIT", "ROLLBACK", "TRANSACTION", "WITH",
    "EXPLAIN", "ANALYZE", "TRUNCATE", "PRAGMA", "SHOW", "DESCRIBE", "USE",
];

const SQL_TYPES: &[&str] = &[
    "INT", "INTEGER", "BIGINT", "SMALLINT", "SERIAL", "BIGSERIAL", "REAL", "FLOAT", "DOUBLE",
    "NUMERIC", "DECIMAL", "TEXT", "VARCHAR", "CHAR", "BOOLEAN", "BOOL", "DATE", "TIME",
    "TIMESTAMP", "TIMESTAMPTZ", "DATETIME", "UUID", "JSON", "JSONB", "BLOB", "BYTEA",
];

const SQL_FUNCS: &[&str] = &[
    "COUNT", "SUM", "AVG", "MIN", "MAX", "COALESCE", "NULLIF", "LOWER", "UPPER", "LENGTH", "TRIM",
    "SUBSTRING", "CONCAT", "NOW", "CURRENT_TIMESTAMP", "CURRENT_DATE", "CAST", "ROUND", "ABS",
];

pub fn quote_ident(engine: DbEngine, name: &str) -> String {
    match engine {
        DbEngine::MySQL => format!("`{}`", name.replace('`', "``")),
        DbEngine::PostgreSQL | DbEngine::SQLite => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

pub fn qualified_table(engine: DbEngine, schema: &str, table: &str) -> String {
    if schema.is_empty() || (engine == DbEngine::SQLite && schema == "main") {
        quote_ident(engine, table)
    } else {
        format!("{}.{}", quote_ident(engine, schema), quote_ident(engine, table))
    }
}

pub fn sql_literal(engine: DbEngine, val: &CellValue) -> String {
    let escape_str = |s: &str| match engine {
        DbEngine::MySQL => s
            .replace('\\', "\\\\")
            .replace('\0', "\\0")
            .replace('\'', "''"),
        DbEngine::PostgreSQL | DbEngine::SQLite => s.replace('\'', "''"),
    };
    match val {
        CellValue::Null => "NULL".into(),
        CellValue::Bool(true) => "TRUE".into(),
        CellValue::Bool(false) => "FALSE".into(),
        CellValue::Int(i) => i.to_string(),
        CellValue::Float(f) => {
            if f.parse::<f64>().is_ok_and(|v| v.is_finite()) {
                f.clone()
            } else {
                format!("'{}'", escape_str(f))
            }
        }
        CellValue::Text(s) | CellValue::Bytes(s) => format!("'{}'", escape_str(s)),
    }
}

pub fn build_select_page_sql(
    engine: DbEngine,
    schema: &str,
    table: &str,
    where_filter: &str,
    sort_col: Option<&str>,
    sort_dir: SortDir,
    limit: u32,
    offset: u32,
    include_sqlite_rowid: bool,
) -> String {
    let target = qualified_table(engine, schema, table);
    let cols = if include_sqlite_rowid && engine == DbEngine::SQLite {
        "rowid AS __flashy_rowid__, *"
    } else {
        "*"
    };
    let mut sql = format!("SELECT {cols} FROM {target}");
    let filter = extract_where_condition(where_filter.trim());
    if !filter.is_empty() && looks_like_sql_where(filter) {
        let first_stmt = split_statements_for_engine(engine, filter)
            .into_iter()
            .next()
            .unwrap_or_default();
        if !first_stmt.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&first_stmt);
        }
    }
    if let Some(sc) = sort_col {
        let dir = match sort_dir {
            SortDir::Asc => "ASC",
            SortDir::Desc => "DESC",
        };
        sql.push_str(&format!(" ORDER BY {} {dir}", quote_ident(engine, sc)));
    }
    sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}"));
    sql
}

/// If the user accidentally pastes a full `SELECT ... FROM ... WHERE <cond>`, extract `<cond>`.
pub fn extract_where_condition(input: &str) -> &str {
    let trimmed = input.trim();
    let upper = trimmed.to_ascii_uppercase();
    if upper.starts_with("SELECT ")
        && let Some(pos) = upper.find(" WHERE ")
    {
        return trimmed[pos + 7..].trim();
    }
    trimmed
}

/// Returns true if the filter looks like a SQL WHERE expression (vs plain text search like `Antos`
/// or numeric shorthand like `>10`).
pub fn looks_like_sql_where(input: &str) -> bool {
    let t = input.trim();
    if t.is_empty() {
        return false;
    }
    // Numeric comparison shorthand (`>10`, `<= 5`, `!=3`, `=42`) is handled smartly across all columns.
    if parse_numeric_filter(t).is_some() {
        return false;
    }
    let upper = t.to_ascii_uppercase();
    const SQL_MARKERS: &[&str] = &[
        " LIKE ", " ILIKE ", " AND ", " OR ", " IS NULL", " IS NOT ", " IN (", " IN(", " BETWEEN ",
        " NOT ", " REGEXP ", " SIMILAR ",
    ];
    if SQL_MARKERS.iter().any(|m| upper.contains(m)) {
        return true;
    }
    t.contains('=') || t.contains('<') || t.contains('>') || t.contains('\'')
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumCmp {
    Gt(f64),
    Gte(f64),
    Lt(f64),
    Lte(f64),
    Eq(f64),
    Neq(f64),
}

/// Parses shorthand like `>10`, `>= 25.5`, `<100`, `<=0`, `=42`, `!=7`, `<>7`.
pub fn parse_numeric_filter(input: &str) -> Option<NumCmp> {
    let t = input.trim();
    let (op, rest) = if let Some(r) = t.strip_prefix(">=") {
        (">=", r)
    } else if let Some(r) = t.strip_prefix("<=") {
        ("<=", r)
    } else if let Some(r) = t.strip_prefix("!=") {
        ("!=", r)
    } else if let Some(r) = t.strip_prefix("<>") {
        ("!=", r)
    } else if let Some(r) = t.strip_prefix('>') {
        (">", r)
    } else if let Some(r) = t.strip_prefix('<') {
        ("<", r)
    } else if let Some(r) = t.strip_prefix('=') {
        ("=", r)
    } else {
        return None;
    };
    let val: f64 = rest.trim().parse().ok()?;
    if !val.is_finite() {
        return None;
    }
    Some(match op {
        ">=" => NumCmp::Gte(val),
        "<=" => NumCmp::Lte(val),
        "!=" => NumCmp::Neq(val),
        ">" => NumCmp::Gt(val),
        "<" => NumCmp::Lt(val),
        _ => NumCmp::Eq(val),
    })
}

/// Matches a row against plain text (case-insensitive substring across all columns)
/// or numeric shorthand (`>10`, `<5`, etc.) across all numeric columns.
pub fn row_matches_smart_filter(row: &[CellValue], filter: &str) -> bool {
    let t = filter.trim();
    if t.is_empty() {
        return true;
    }
    if let Some(cmp) = parse_numeric_filter(t) {
        return row.iter().any(|cell| {
            let num = match cell {
                CellValue::Int(i) => Some(*i as f64),
                CellValue::Float(s) | CellValue::Text(s) => {
                    s.trim().parse::<f64>().ok().filter(|f| f.is_finite())
                }
                _ => None,
            };
            let Some(v) = num else {
                return false;
            };
            match cmp {
                NumCmp::Gt(x) => v > x,
                NumCmp::Gte(x) => v >= x,
                NumCmp::Lt(x) => v < x,
                NumCmp::Lte(x) => v <= x,
                NumCmp::Eq(x) => (v - x).abs() < 1e-9,
                NumCmp::Neq(x) => (v - x).abs() >= 1e-9,
            }
        });
    }
    let needle = t.to_lowercase();
    row.iter().any(|cell| match cell {
        CellValue::Null => false,
        other => other.to_owned_string().to_lowercase().contains(&needle),
    })
}

/// Truncates very long cell strings for table display so giant blobs never stall or crash egui.
pub fn truncate_cell_display(s: &str, max_chars: usize) -> std::borrow::Cow<'_, str> {
    if s.chars().count() <= max_chars {
        std::borrow::Cow::Borrowed(s)
    } else {
        let mut out: String = s.chars().take(max_chars).collect();
        out.push_str("...");
        std::borrow::Cow::Owned(out)
    }
}

/// Splits a SQL script into individual statements while respecting quotes and comments.
pub fn split_statements(script: &str) -> Vec<String> {
    split_statements_for_engine(DbEngine::PostgreSQL, script)
}

/// Engine-aware SQL statement splitter handling MySQL backslash escapes, doubled backticks,
/// and PostgreSQL dollar-quoted strings.
pub fn split_statements_for_engine(engine: DbEngine, script: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = script.chars().collect();
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut dollar_tag: Option<String> = None;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    let parse_dollar_tag = |pos: usize| -> Option<String> {
        if chars.get(pos) != Some(&'$') {
            return None;
        }
        let mut j = pos + 1;
        while j < chars.len() {
            let c = chars[j];
            if c == '$' {
                return Some(chars[pos..=j].iter().collect());
            }
            if !(c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
            j += 1;
        }
        None
    };

    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();

        if in_line_comment {
            current.push(ch);
            if ch == '\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_block_comment {
            current.push(ch);
            if ch == '*' && next == Some('/') {
                current.push('/');
                in_block_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(tag) = &dollar_tag {
            if ch == '$' && i + tag.len() <= chars.len() {
                let candidate: String = chars[i..i + tag.len()].iter().collect();
                if &candidate == tag {
                    current.push_str(&candidate);
                    i += tag.len();
                    dollar_tag = None;
                    continue;
                }
            }
            current.push(ch);
            i += 1;
            continue;
        }
        if in_single {
            current.push(ch);
            if engine == DbEngine::MySQL && ch == '\\' {
                if let Some(escaped) = next {
                    current.push(escaped);
                    i += 2;
                    continue;
                }
            }
            if ch == '\'' {
                if next == Some('\'') {
                    current.push('\'');
                    i += 2;
                    continue;
                }
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            current.push(ch);
            if ch == '"' {
                if next == Some('"') {
                    current.push('"');
                    i += 2;
                    continue;
                }
                in_double = false;
            }
            i += 1;
            continue;
        }
        if in_backtick {
            current.push(ch);
            if ch == '`' {
                if next == Some('`') {
                    current.push('`');
                    i += 2;
                    continue;
                }
                in_backtick = false;
            }
            i += 1;
            continue;
        }

        if ch == '-' && next == Some('-') {
            in_line_comment = true;
            current.push(ch);
            current.push('-');
            i += 2;
            continue;
        }
        if ch == '/' && next == Some('*') {
            in_block_comment = true;
            current.push(ch);
            current.push('*');
            i += 2;
            continue;
        }
        if engine == DbEngine::PostgreSQL && ch == '$'
            && let Some(tag) = parse_dollar_tag(i)
        {
            current.push_str(&tag);
            i += tag.len();
            dollar_tag = Some(tag);
            continue;
        }
        match ch {
            '\'' => {
                in_single = true;
                current.push(ch);
            }
            '"' => {
                in_double = true;
                current.push(ch);
            }
            '`' => {
                in_backtick = true;
                current.push(ch);
            }
            ';' => {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    out.push(trimmed.to_owned());
                }
                current.clear();
            }
            _ => current.push(ch),
        }
        i += 1;
    }

    let trimmed = current.trim();
    if !trimmed.is_empty() {
        out.push(trimmed.to_owned());
    }
    out
}

pub fn generate_ddl(engine: DbEngine, table: &TableInfo) -> String {
    let qname = qualified_table(engine, &table.schema, &table.name);
    let mut lines = Vec::new();
    for col in &table.columns {
        let mut line = format!("    {} {}", quote_ident(engine, &col.name), col.data_type);
        if !col.nullable {
            line.push_str(" NOT NULL");
        }
        if let Some(def) = &col.default_value
            && !def.trim().is_empty()
        {
            line.push_str(&format!(" DEFAULT {}", def.trim()));
        }
        lines.push(line);
    }
    let pks = table.primary_keys();
    if !pks.is_empty() {
        let pk_list = pks
            .iter()
            .map(|c| quote_ident(engine, c))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("    PRIMARY KEY ({pk_list})"));
    }
    format!("CREATE TABLE {qname} (\n{}\n);", lines.join(",\n"))
}

/// Generates transactional DML statements for all staged edits, inserts, and deletes in the grid.
pub fn generate_staging_sql(engine: DbEngine, grid: &GridState) -> Result<Vec<String>, String> {
    let Some(result) = &grid.result else {
        return Ok(Vec::new());
    };
    let table = qualified_table(engine, &grid.table_schema, &grid.table_name);
    let mut stmts = Vec::new();

    // Helper to build WHERE clause targeting an existing row
    let row_where = |row_idx: usize| -> Result<String, String> {
        let row = result
            .rows
            .get(row_idx)
            .ok_or_else(|| format!("Row index {row_idx} out of range"))?;
        if grid.uses_sqlite_rowid && engine == DbEngine::SQLite {
            let rid = result
                .rowids
                .as_ref()
                .and_then(|v| v.get(row_idx))
                .ok_or_else(|| "Missing SQLite rowid for row update".to_string())?;
            return Ok(format!("rowid = {rid}"));
        }
        if grid.pk_columns.is_empty() {
            return Err("Table has no primary key; cannot safely update or delete rows.".into());
        }
        let mut parts = Vec::new();
        for pk in &grid.pk_columns {
            let col_idx = result
                .columns
                .iter()
                .position(|c| c == pk)
                .ok_or_else(|| format!("Primary key column '{pk}' is not present in result set"))?;
            let val = &row[col_idx];
            if val.is_null() {
                parts.push(format!("{} IS NULL", quote_ident(engine, pk)));
            } else {
                parts.push(format!("{} = {}", quote_ident(engine, pk), sql_literal(engine, val)));
            }
        }
        Ok(parts.join(" AND "))
    };

    // Deletes first
    for &row_idx in &grid.deleted_rows {
        let w = row_where(row_idx)?;
        stmts.push(format!("DELETE FROM {table} WHERE {w};"));
    }

    // Updates (skip rows marked deleted)
    for (&row_idx, col_changes) in &grid.edits {
        if grid.deleted_rows.contains(&row_idx) || col_changes.is_empty() {
            continue;
        }
        let sets = col_changes
            .iter()
            .filter_map(|(&cidx, val)| {
                let cname = result.columns.get(cidx)?;
                Some(format!("{} = {}", quote_ident(engine, cname), sql_literal(engine, val)))
            })
            .collect::<Vec<_>>();
        if sets.is_empty() {
            continue;
        }
        let w = row_where(row_idx)?;
        stmts.push(format!("UPDATE {table} SET {} WHERE {w};", sets.join(", ")));
    }

    // Inserts
    for new_row in &grid.inserted_rows {
        let cols = result
            .columns
            .iter()
            .map(|c| quote_ident(engine, c))
            .collect::<Vec<_>>()
            .join(", ");
        let vals = new_row
            .iter()
            .map(|v| sql_literal(engine, v))
            .collect::<Vec<_>>()
            .join(", ");
        stmts.push(format!("INSERT INTO {table} ({cols}) VALUES ({vals});"));
    }

    Ok(stmts)
}

pub fn export_csv(result: &QueryResult) -> String {
    let mut out = String::new();
    let escape = |s: &str| {
        if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_owned()
        }
    };
    out.push_str(
        &result
            .columns
            .iter()
            .map(|c| escape(c))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in &result.rows {
        let line = row
            .iter()
            .map(|v| match v {
                CellValue::Null => String::new(),
                other => escape(&other.to_owned_string()),
            })
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

pub fn export_json(result: &QueryResult) -> String {
    let mut rows = Vec::with_capacity(result.rows.len());
    for row in &result.rows {
        let mut obj = serde_json::Map::with_capacity(result.columns.len());
        for (idx, col) in result.columns.iter().enumerate() {
            let val = match row.get(idx).unwrap_or(&CellValue::Null) {
                CellValue::Null => serde_json::Value::Null,
                CellValue::Bool(b) => serde_json::Value::Bool(*b),
                CellValue::Int(i) => serde_json::Value::Number((*i).into()),
                CellValue::Float(f) => f
                    .parse::<f64>()
                    .ok()
                    .and_then(serde_json::Number::from_f64)
                    .map(serde_json::Value::Number)
                    .unwrap_or_else(|| serde_json::Value::String(f.clone())),
                CellValue::Text(s) | CellValue::Bytes(s) => serde_json::Value::String(s.clone()),
            };
            obj.insert(col.clone(), val);
        }
        rows.push(serde_json::Value::Object(obj));
    }
    serde_json::to_string_pretty(&rows).unwrap_or_else(|_| "[]".into())
}

pub fn current_word_prefix(sql: &str, cursor_byte: usize) -> String {
    let clamped = cursor_byte.min(sql.len());
    let before = &sql[..clamped];
    let start = before
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .map(|idx| idx + 1)
        .unwrap_or(0);
    before[start..].to_owned()
}

pub fn autocomplete_suggestions(
    prefix: &str,
    active_schema: &str,
    tree: Option<&DatabaseSchemaTree>,
) -> Vec<String> {
    let lower = prefix.to_ascii_lowercase();
    let needle = lower.rsplit('.').next().unwrap_or(&lower);
    if needle.is_empty() {
        return Vec::new();
    }

    let mut items = BTreeSet::new();
    if let Some(t) = tree {
        for schema in &t.schemas {
            let boost_schema = active_schema.is_empty() || schema.name == active_schema;
            if boost_schema {
                for tbl in schema.tables.iter().chain(schema.views.iter()) {
                    if tbl.name.to_ascii_lowercase().starts_with(needle) {
                        items.insert(tbl.name.clone());
                    }
                    for col in &tbl.columns {
                        if col.name.to_ascii_lowercase().starts_with(needle) {
                            items.insert(col.name.clone());
                        }
                    }
                }
            }
        }
    }
    for &kw in SQL_KEYWORDS {
        if kw.to_ascii_lowercase().starts_with(needle) {
            items.insert(kw.to_owned());
        }
    }
    for &ft in SQL_FUNCS {
        if ft.to_ascii_lowercase().starts_with(needle) {
            items.insert(ft.to_owned());
        }
    }
    items.into_iter().take(12).collect()
}

pub fn highlight_sql(text: &str, p: &Palette, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(font_size);
    let fmt = |color| TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };

    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        // Line comment --
        if ch == b'-' && bytes.get(i + 1) == Some(&b'-') {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt(p.sql_comment));
            continue;
        }
        // Block comment /* ... */
        if ch == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let start = i;
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            job.append(&text[start..i], 0.0, fmt(p.sql_comment));
            continue;
        }
        // Single-quoted string
        if ch == b'\'' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    if bytes.get(i + 1) == Some(&b'\'') {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt(p.sql_str));
            continue;
        }
        // Double-quoted or backtick identifier
        if ch == b'"' || ch == b'`' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt(p.info));
            continue;
        }
        // Numbers
        if ch.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt(p.sql_num));
            continue;
        }
        // Identifiers / keywords
        if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let upper = word.to_ascii_uppercase();
            let color = if SQL_KEYWORDS.contains(&upper.as_str()) {
                p.sql_kw
            } else if SQL_TYPES.contains(&upper.as_str()) {
                p.sql_type
            } else if SQL_FUNCS.contains(&upper.as_str()) {
                p.sql_func
            } else {
                p.text_primary
            };
            job.append(word, 0.0, fmt(color));
            continue;
        }
        // UTF-8 safe single char fallback
        let next = text[i..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(1);
        job.append(&text[i..i + next], 0.0, fmt(p.text_secondary));
        i += next;
    }

    job
}

pub fn format_bytes(bytes: i64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes.max(0) as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ColumnInfo, SchemaInfo, TableKind};

    #[test]
    fn split_statements_respects_quotes_and_comments() {
        let s = "SELECT 'a;b' FROM t; -- semi ; here\n/* ; */ UPDATE t SET x = 1; SELECT 2";
        let stmts = split_statements(s);
        assert_eq!(stmts.len(), 3);
        assert_eq!(stmts[0], "SELECT 'a;b' FROM t");
        assert!(stmts[1].contains("UPDATE t SET x = 1"));
        assert_eq!(stmts[2], "SELECT 2");
    }

    #[test]
    fn staging_sql_generates_delete_update_insert() {
        let mut grid = GridState::new("public".into(), "users".into(), 100);
        grid.is_editable = true;
        grid.pk_columns = vec!["id".into()];
        grid.result = Some(QueryResult {
            columns: vec!["id".into(), "name".into()],
            rows: vec![
                vec![CellValue::Int(1), CellValue::Text("Alice".into())],
                vec![CellValue::Int(2), CellValue::Text("Bob".into())],
            ],
            rows_affected: 0,
            duration_ms: 1,
            is_rowset: true,
            rowids: None,
            status_message: String::new(),
        });
        grid.deleted_rows.push(1);
        grid.edits
            .entry(0)
            .or_default()
            .insert(1, CellValue::Text("O'Brien".into()));
        grid.inserted_rows
            .push(vec![CellValue::Int(3), CellValue::Text("Charlie".into())]);

        let sqls = generate_staging_sql(DbEngine::PostgreSQL, &grid).unwrap();
        assert_eq!(sqls.len(), 3);
        assert_eq!(sqls[0], "DELETE FROM \"public\".\"users\" WHERE \"id\" = 2;");
        assert_eq!(
            sqls[1],
            "UPDATE \"public\".\"users\" SET \"name\" = 'O''Brien' WHERE \"id\" = 1;"
        );
        assert_eq!(
            sqls[2],
            "INSERT INTO \"public\".\"users\" (\"id\", \"name\") VALUES (3, 'Charlie');"
        );
    }

    #[test]
    fn csv_and_json_export_escape_properly() {
        let res = QueryResult {
            columns: vec!["id".into(), "note".into()],
            rows: vec![vec![
                CellValue::Int(1),
                CellValue::Text("hello, \"world\"".into()),
            ]],
            rows_affected: 0,
            duration_ms: 0,
            is_rowset: true,
            rowids: None,
            status_message: String::new(),
        };
        let csv = export_csv(&res);
        assert!(csv.contains("\"hello, \"\"world\"\"\""));
        let json = export_json(&res);
        assert!(json.contains("\"id\": 1"));
    }

    #[test]
    fn ddl_and_autocomplete_work() {
        let tbl = TableInfo {
            name: "users".into(),
            schema: "public".into(),
            kind: TableKind::Table,
            columns: vec![
                ColumnInfo {
                    name: "id".into(),
                    data_type: "INTEGER".into(),
                    nullable: false,
                    is_pk: true,
                    is_fk: false,
                    default_value: None,
                },
                ColumnInfo {
                    name: "email".into(),
                    data_type: "TEXT".into(),
                    nullable: true,
                    is_pk: false,
                    is_fk: false,
                    default_value: None,
                },
            ],
            row_count_estimate: Some(10),
            size_bytes: Some(4096),
        };
        let ddl = generate_ddl(DbEngine::PostgreSQL, &tbl);
        assert!(ddl.contains("PRIMARY KEY (\"id\")"));

        let tree = DatabaseSchemaTree {
            database_name: "app".into(),
            schemas: vec![SchemaInfo {
                name: "public".into(),
                tables: vec![tbl],
                views: Vec::new(),
                indexes: Vec::new(),
            }],
        };
        let sug = autocomplete_suggestions("em", "public", Some(&tree));
        assert!(sug.contains(&"email".to_string()));
    }

    #[test]
    fn mysql_escaping_and_splitter_prevent_breakout() {
        let lit = sql_literal(DbEngine::MySQL, &CellValue::Text("a\\'b\0c".into()));
        assert_eq!(lit, "'a\\\\''b\\0c'");
        assert_eq!(
            sql_literal(DbEngine::PostgreSQL, &CellValue::Float("NaN".into())),
            "'NaN'"
        );
        let stmts = split_statements_for_engine(
            DbEngine::MySQL,
            "SELECT 'foo\\'; DROP TABLE t; -- '",
        );
        assert_eq!(stmts.len(), 1);
        let pg_stmts = split_statements_for_engine(
            DbEngine::PostgreSQL,
            "CREATE FUNCTION f() AS $$ BEGIN SELECT 1; END; $$ LANGUAGE plpgsql; SELECT 2",
        );
        assert_eq!(pg_stmts.len(), 2);
    }
}
