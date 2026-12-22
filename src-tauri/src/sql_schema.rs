//! The tables of a service's database, for the AI to look things up and to check its own SQL.
//!
//! A service's `SQL` folder may hold, next to the table descriptions (`JOB.md`), a schema export:
//! a `.jsonl` file with one table per line (`{"table": "PS_JOB", "record": "JOB", "description",
//! "keys", "effective_dated", "columns": [{"name", "label", "key", "type", "length"}]}`). It is
//! not indexed as a document (it is far too big and too regular for that) but read here, once
//! per change of the file, and used to:
//! - open a table: its description file, or a list rendered from the schema (`open_table`)
//! - find tables by name or English description (`find_by_words`)
//! - guess how tables join, from key columns of the same name (`related`)
//! - check a SELECT: tables and columns exist, read-only, one statement (`check_sql`)

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// A whole description file sent for `open_table` (characters).
pub const OPEN_CAP: usize = 20_000;
/// Lines of a table list sent back to the AI.
const LIST_CAP: usize = 15;

#[derive(Debug, Clone, Deserialize)]
pub struct Column {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub key: bool,
    #[serde(default, rename = "type")]
    pub typ: String,
    #[serde(default)]
    pub length: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Table {
    pub table: String,
    #[serde(default)]
    pub record: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub effective_dated: bool,
    /// the organisation's own table (not delivered by the vendor)
    #[serde(default)]
    pub custom: bool,
    #[serde(default)]
    pub keys: Vec<String>,
    #[serde(default)]
    pub columns: Vec<Column>,
}

impl Table {
    pub fn has_column(&self, name: &str) -> bool {
        self.columns.iter().any(|c| c.name.eq_ignore_ascii_case(name))
    }
}

#[derive(Debug, Default)]
pub struct Schema {
    pub path: PathBuf,
    pub tables: Vec<Table>,
    by_name: HashMap<String, usize>,
}

impl Schema {
    pub fn parse(path: &Path, text: &str) -> Schema {
        let mut s = Schema { path: path.to_path_buf(), ..Default::default() };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(mut t) = serde_json::from_str::<Table>(line) else { continue };
            t.table = t.table.to_uppercase();
            t.record = t.record.to_uppercase();
            let i = s.tables.len();
            s.by_name.entry(t.table.clone()).or_insert(i);
            if !t.record.is_empty() {
                s.by_name.entry(t.record.clone()).or_insert(i);
            }
            s.tables.push(t);
        }
        s
    }

    /// `PS_JOB`, `ps_job`, `JOB` or `SYSADM.PS_JOB`.
    pub fn get(&self, name: &str) -> Option<&Table> {
        let n = name.trim().trim_matches('"').to_uppercase();
        let n = n.rsplit('.').next().unwrap_or(&n).trim_matches('"');
        self.by_name.get(n).or_else(|| self.by_name.get(&format!("PS_{n}"))).map(|&i| &self.tables[i])
    }

    /// Names close to `name` (for "did you mean"): the same name without/with words around it.
    pub fn similar(&self, name: &str) -> Vec<String> {
        let n = name.trim().to_uppercase();
        let n = n.strip_prefix("PS_").unwrap_or(&n).to_string();
        if n.len() < 3 {
            return Vec::new();
        }
        let mut out: Vec<&Table> = self.tables.iter().filter(|t| t.record.contains(&n) || n.contains(&t.record) && t.record.len() >= 4).collect();
        out.sort_by_key(|t| t.record.len().abs_diff(n.len()));
        out.into_iter().take(6).map(|t| t.table.clone()).collect()
    }

    /// Tables whose name or (English) description has every word of `words`.
    pub fn find_by_words(&self, words: &str) -> Vec<&Table> {
        let terms: Vec<String> = words
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|w| w.len() >= 2)
            .map(|w| w.to_lowercase())
            .collect();
        if terms.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(usize, &Table)> = self
            .tables
            .iter()
            .filter_map(|t| {
                let name = t.table.to_lowercase();
                let desc = t.description.to_lowercase();
                let all = terms.iter().all(|w| name.contains(w.as_str()) || desc.contains(w.as_str()));
                let named = terms.iter().filter(|w| name.contains(w.as_str())).count();
                all.then_some((named, t))
            })
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.table.len().cmp(&b.1.table.len())));
        hits.into_iter().map(|(_, t)| t).collect()
    }
}

static CACHE: Lazy<Mutex<HashMap<PathBuf, (SystemTime, Arc<Schema>)>>> = Lazy::new(|| Mutex::new(HashMap::new()));

/// Does this file look like a schema export (first line has `table` and `columns`)?
fn is_schema_file(path: &Path) -> bool {
    use std::io::BufRead;
    let Ok(f) = std::fs::File::open(path) else { return false };
    let mut first = String::new();
    if std::io::BufReader::new(f).read_line(&mut first).is_err() {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(first.trim()).is_ok_and(|v| v.get("table").is_some() && v.get("columns").is_some_and(|c| c.is_array()))
}

/// The schema export in one of `folders` (the service's `SQL` folders), loaded once per change.
pub fn load(folders: &[String]) -> Option<Arc<Schema>> {
    for folder in folders {
        let Ok(dir) = std::fs::read_dir(folder) else { continue };
        let mut files: Vec<PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jsonl")))
            .collect();
        files.sort();
        for path in files {
            let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else { continue };
            if let Some((when, s)) = CACHE.lock().get(&path) {
                if *when == modified {
                    return Some(s.clone());
                }
            }
            if !is_schema_file(&path) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let schema = Arc::new(Schema::parse(&path, &text));
            if schema.tables.is_empty() {
                continue;
            }
            log::info!("sql schema loaded: {} tables", schema.tables.len());
            CACHE.lock().insert(path, (modified, schema.clone()));
            return Some(schema);
        }
    }
    None
}

/// The description file of `name` (`JOB.md` or `PS_JOB.md`) in `folders`.
pub fn table_file(folders: &[String], name: &str) -> Option<PathBuf> {
    let n = name.trim().trim_matches('"').to_uppercase();
    let n = n.rsplit('.').next().unwrap_or(&n).to_string();
    let bare = n.strip_prefix("PS_").unwrap_or(&n).to_string();
    if bare.is_empty() || !bare.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    for f in folders {
        for stem in [bare.clone(), format!("PS_{bare}")] {
            let p = Path::new(f).join(format!("{stem}.md"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn cut(s: &str, max: usize) -> (String, bool) {
    if s.chars().count() <= max {
        return (s.to_string(), false);
    }
    (s.chars().take(max).collect(), true)
}

/// One table for the AI: its description file (only `columns` rows when asked), with the full
/// column list from the schema whenever something was left out. `None` when there is neither.
pub fn open_table(folders: &[String], schema: Option<&Schema>, name: &str, columns: &[String]) -> Option<(String, String)> {
    let table = schema.and_then(|s| s.get(name));
    let file = table_file(folders, name).or_else(|| table.and_then(|t| table_file(folders, &t.record)));
    let display = table.map(|t| t.table.clone()).unwrap_or_else(|| name.trim().to_uppercase());
    let wanted: Vec<String> = columns.iter().map(|c| c.trim().to_uppercase()).filter(|c| !c.is_empty()).collect();
    let mut out = String::new();
    let partial;
    let path;
    if let Some(p) = file {
        let text = std::fs::read_to_string(&p).ok()?;
        path = p.to_string_lossy().into_owned();
        if wanted.is_empty() {
            let (t, cut_off) = cut(&text, OPEN_CAP);
            out.push_str(&t);
            partial = cut_off;
        } else {
            // the head (front matter, title, description) and the matching column rows
            let head_end = text.find("## ตัวอย่างคำถาม").or_else(|| text.find("## คอลัมน์")).unwrap_or(text.len());
            let (head, _) = cut(&text[..head_end], 2500);
            out.push_str(head.trim_end());
            out.push_str("\n\n## คอลัมน์ (เฉพาะที่ขอ)\n| คอลัมน์ | ความหมาย | ชนิด | ความยาว | Key |\n|---|---|---|---|---|\n");
            let mut found = HashSet::new();
            for line in text.lines().filter(|l| l.starts_with('|')) {
                let first = line.trim_matches('|').split('|').next().unwrap_or("").trim().to_uppercase();
                if wanted.contains(&first) {
                    found.insert(first);
                    out.push_str(line);
                    out.push('\n');
                }
            }
            let missing: Vec<&String> = wanted.iter().filter(|w| !found.contains(*w)).collect();
            if !missing.is_empty() {
                let names: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
                out.push_str(&format!("\nไม่มีคอลัมน์เหล่านี้ในไฟล์: {}\n", names.join(", ")));
            }
            partial = true;
        }
    } else {
        let t = table?;
        path = schema.map(|s| s.path.to_string_lossy().into_owned()).unwrap_or_default();
        out.push_str(&format!("# {} — {}\n(จากไฟล์ schema ไม่มีไฟล์คำอธิบายของตารางนี้)\n\n| คอลัมน์ | ความหมาย | ชนิด | ความยาว | Key |\n|---|---|---|---|---|\n", t.table, t.description));
        let rows = t.columns.iter().filter(|c| wanted.is_empty() || wanted.contains(&c.name.to_uppercase()));
        for c in rows {
            let len = c.length.map(|l| l.to_string()).unwrap_or_default();
            out.push_str(&format!("| {} | {} | {} | {len} | {} |\n", c.name, c.label, c.typ.to_uppercase(), if c.key { "Y" } else { "N" }));
        }
        let (t2, cut_off) = cut(&out, OPEN_CAP);
        out = t2;
        partial = cut_off || !wanted.is_empty();
    }
    if let Some(t) = table {
        out.push_str(&format!("\n\nคีย์ของ {}: {}", t.table, t.keys.join(", ")));
        if t.effective_dated {
            out.push_str(" · เป็นตารางแบบ effective-dated (ข้อมูลปัจจุบัน = แถวที่ EFFDT ล่าสุดที่ไม่เกินวันที่ต้องการ)");
        }
        if partial {
            let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
            out.push_str(&format!("\nคอลัมน์ทั้งหมดของ {} ({} คอลัมน์): {}", t.table, names.len(), names.join(", ")));
        }
    }
    Some((display, path)).map(|(d, p)| (format!("{d}\n{out}"), p))
}

/// Keys that say nothing about which table is meant (dates, sequence, language, audit stamps).
const GENERIC_KEYS: [&str; 8] = ["EFFDT", "EFFSEQ", "LANGUAGE_CD", "SETID", "SEQNUM", "LASTUPDDTTM", "LASTUPDOPRID", "PROCESS_INSTANCE"];

/// The column of `from` that holds `key` of another table: the same name, or for `SETID` the
/// PeopleSoft `SETID_<x>` column whose `<x>` starts the table's own key (`SETID_DEPT` for DEPTID).
fn holder(from: &Table, key: &str, main_key: &str) -> Option<String> {
    if from.has_column(key) {
        return Some(key.to_string());
    }
    if key == "SETID" {
        return from
            .columns
            .iter()
            .map(|c| c.name.to_uppercase())
            .find(|c| c.strip_prefix("SETID_").is_some_and(|x| !x.is_empty() && main_key.starts_with(x)));
    }
    None
}

/// How `name` probably joins other tables, from key columns of the same name. Tables that have a
/// description file come first: the ones this organisation uses.
pub fn related(schema: &Schema, folders: &[String], name: &str) -> Option<String> {
    let t = schema.get(name)?;
    // documented here, then vendor tables with a description, then fewer keys
    type Rank = (bool, bool, bool, std::cmp::Reverse<usize>);
    let rank = |x: &Table| -> Rank { (table_file(folders, &x.record).is_some(), !x.custom, !x.description.trim().is_empty(), std::cmp::Reverse(x.keys.len())) };
    // lookups: every key of the other table is a column here, at least one of them specific
    let mut lookups: Vec<(Rank, String)> = Vec::new();
    for o in schema.tables.iter().filter(|o| o.table != t.table && !o.keys.is_empty()) {
        let Some(main) = o.keys.iter().find(|k| !GENERIC_KEYS.contains(&k.as_str())) else { continue };
        // keyed only by this table's own keys (EMPLID): the same person or job, listed below
        if o.keys.iter().filter(|k| !GENERIC_KEYS.contains(&k.as_str())).all(|k| t.keys.contains(k)) {
            continue;
        }
        let mut on = Vec::new();
        let mut ok = true;
        for k in &o.keys {
            if k == "EFFDT" || k == "EFFSEQ" {
                continue;
            }
            match holder(t, k, main) {
                Some(c) => on.push(format!("{}.{c} = {}.{k}", t.table, o.table)),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok && !on.is_empty() {
            let dated = if o.effective_dated { " · เลือก EFFDT ล่าสุดที่ไม่เกินวันที่ของแถว" } else { "" };
            lookups.push((rank(o), format!("- {} ({}): {}{dated}", o.table, o.description, on.join(" AND "))));
        }
    }
    // tables keyed by this table's first specific key (EMPLID): child and person-level data
    let own: Vec<&String> = t.keys.iter().filter(|k| !GENERIC_KEYS.contains(&k.as_str())).collect();
    let mut children: Vec<(Rank, String)> = Vec::new();
    if let Some(first) = own.first() {
        for o in schema.tables.iter().filter(|o| o.table != t.table && o.keys.contains(first)) {
            let on: Vec<String> = own.iter().filter(|k| o.has_column(k)).map(|k| format!("{}.{k} = {}.{k}", t.table, o.table)).collect();
            children.push((rank(o), format!("- {} ({}): {}", o.table, o.description, on.join(" AND "))));
        }
    }
    let pick = |mut v: Vec<(Rank, String)>| -> (Vec<String>, usize) {
        let total = v.len();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())));
        (v.into_iter().take(LIST_CAP).map(|x| x.1).collect(), total)
    };
    let (l, lt) = pick(lookups);
    let (c, ct) = pick(children);
    let mut out = format!("ความสัมพันธ์ของ {} ({}) คีย์: {} — เดาจากชื่อคอลัมน์คีย์ที่ตรงกัน ต้องตรวจก่อนใช้\n", t.table, t.description, t.keys.join(", "));
    out.push_str(&format!("\nตารางที่ {} อ้างถึง (lookup) {lt} ตาราง แสดง {}:\n", t.table, l.len()));
    out.push_str(if l.is_empty() { "- (ไม่พบ)\n" } else { "" });
    for x in l {
        out.push_str(&x);
        out.push('\n');
    }
    out.push_str(&format!("\nตารางที่มีคีย์ของ {} (ข้อมูลลูก/ข้อมูลประกอบ) {ct} ตาราง แสดง {}:\n", t.table, c.len()));
    out.push_str(if c.is_empty() { "- (ไม่พบ)\n" } else { "" });
    for x in c {
        out.push_str(&x);
        out.push('\n');
    }
    Some(out)
}

/// A line per table for the AI: `PS_JOB — EE Job History (keys …)`.
pub fn list_line(t: &Table) -> String {
    format!("- {} — {} (คีย์: {})", t.table, t.description, t.keys.join(", "))
}

pub fn list_cap() -> usize {
    LIST_CAP
}

// ---------------------------------------------------------------------------------------------
// checking a SELECT

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SqlCheck {
    /// parsed as exactly one SELECT / WITH … SELECT
    pub select_only: bool,
    /// tables or columns that do not exist, a write, several statements
    pub errors: Vec<String>,
    /// what could not be checked, values still to fill in
    pub notes: Vec<String>,
    /// the tables it reads, as the schema names them
    pub tables: Vec<String>,
}

impl SqlCheck {
    pub fn passed(&self) -> bool {
        self.select_only && self.errors.is_empty()
    }
}

/// Words that look like columns but are not.
const PSEUDO: [&str; 14] = ["SYSDATE", "SYSTIMESTAMP", "ROWNUM", "ROWID", "LEVEL", "USER", "CURRENT_DATE", "CURRENT_TIMESTAMP", "NULL", "TRUE", "FALSE", "DUAL", "UID", "SESSIONTIMEZONE"];

static FILL_QUOTED: Lazy<regex::Regex> = Lazy::new(|| regex::Regex::new(r"'\{[^{}'\n]{1,80}\}'").unwrap());
static FILL_BARE: Lazy<regex::Regex> = Lazy::new(|| regex::Regex::new(r"\{[^{}\n]{1,80}\}|&&?[A-Za-z_][A-Za-z0-9_]*").unwrap());
static SQL_BLOCK: Lazy<regex::Regex> = Lazy::new(|| regex::Regex::new(r"(?s)```[ \t]*(?i:sql|oracle|plsql|pl/sql)[ \t]*\r?\n(.*?)```").unwrap());

/// The ```sql blocks of an answer, in order.
pub fn sql_blocks(answer: &str) -> Vec<String> {
    SQL_BLOCK.captures_iter(answer).map(|c| c[1].trim().to_string()).filter(|s| !s.is_empty()).collect()
}

#[derive(Default)]
struct Collect {
    /// (schema name of the table, alias or name used in the query)
    tables: Vec<(String, Option<String>)>,
    unknown: Vec<String>,
    /// names a query defines itself: CTEs, derived tables, select aliases
    virtual_names: HashSet<String>,
    /// (qualifier, column)
    columns: Vec<(Option<String>, String)>,
}

fn ident_up(s: &str) -> String {
    s.trim_matches('"').to_uppercase()
}

/// Check `sql` (one statement, Oracle) against `schema`. `{EMPLID}`, `'{YYYY-MM-DD}'` and
/// `&NAME` count as values still to fill in, not as errors.
pub fn check_sql(schema: &Schema, sql: &str) -> SqlCheck {
    use sqlparser::ast::{Expr, Query, SelectItem, SetExpr, Statement, TableFactor, Visit, Visitor};
    use sqlparser::dialect::OracleDialect;
    use sqlparser::parser::Parser;
    use std::ops::ControlFlow;

    let mut r = SqlCheck::default();
    let fills = FILL_QUOTED.find_iter(sql).count() + FILL_BARE.find_iter(&FILL_QUOTED.replace_all(sql, "'?'")).count();
    let cleaned = FILL_QUOTED.replace_all(sql, "'?'");
    let cleaned = FILL_BARE.replace_all(&cleaned, "0").to_string();
    if fills > 0 {
        r.notes.push(format!("มีค่าที่ต้องกรอกก่อนรัน {fills} จุด"));
    }
    let statements = match Parser::parse_sql(&OracleDialect {}, &cleaned) {
        Ok(s) => s,
        Err(e) => {
            r.notes.push(format!("อ่านไวยากรณ์ไม่ออก จึงตรวจชื่อตาราง/คอลัมน์ไม่ได้ ({e})"));
            return r;
        }
    };
    if statements.len() != 1 {
        r.errors.push(format!("มี {} คำสั่งในบล็อกเดียว ควรแยกเป็นครั้งละ 1 คำสั่ง", statements.len()));
    }
    let Some(stmt) = statements.first() else { return r };
    let Statement::Query(q) = stmt else {
        let kind = stmt.to_string().split_whitespace().next().unwrap_or("").to_uppercase();
        r.errors.push(format!("เป็นคำสั่ง {kind} ซึ่งเปลี่ยนข้อมูลหรือโครงสร้าง ไม่ใช่ SELECT"));
        return r;
    };
    let locking = !q.locks.is_empty();
    let into = matches!(q.body.as_ref(), SetExpr::Select(s) if s.into.is_some());
    if locking {
        r.errors.push("มี FOR UPDATE ซึ่งล็อกแถวไว้".into());
    }
    if into {
        r.errors.push("มี SELECT INTO ซึ่งเขียนลงตาราง".into());
    }
    r.select_only = statements.len() == 1 && !locking && !into;

    struct V<'a> {
        schema: &'a Schema,
        c: Collect,
    }
    impl Visitor for V<'_> {
        type Break = ();
        fn pre_visit_query(&mut self, q: &Query) -> ControlFlow<()> {
            if let Some(with) = &q.with {
                for cte in &with.cte_tables {
                    self.c.virtual_names.insert(ident_up(&cte.alias.name.value));
                }
            }
            if let SetExpr::Select(s) = q.body.as_ref() {
                for item in &s.projection {
                    if let SelectItem::ExprWithAlias { alias, .. } = item {
                        self.c.virtual_names.insert(ident_up(&alias.value));
                    }
                }
            }
            ControlFlow::Continue(())
        }
        fn pre_visit_table_factor(&mut self, f: &TableFactor) -> ControlFlow<()> {
            match f {
                TableFactor::Table { name, alias, .. } => {
                    let last = name.0.last().map(|p| ident_up(&p.to_string())).unwrap_or_default();
                    let alias = alias.as_ref().map(|a| ident_up(&a.name.value));
                    if self.c.virtual_names.contains(&last) || last == "DUAL" {
                        if let Some(a) = alias {
                            self.c.virtual_names.insert(a);
                        }
                    } else if let Some(t) = self.schema.get(&last) {
                        self.c.tables.push((t.table.clone(), alias));
                    } else {
                        self.c.unknown.push(last);
                        if let Some(a) = alias {
                            self.c.virtual_names.insert(a);
                        }
                    }
                }
                TableFactor::Derived { alias: Some(a), .. } => {
                    self.c.virtual_names.insert(ident_up(&a.name.value));
                }
                _ => {}
            }
            ControlFlow::Continue(())
        }
        fn pre_visit_expr(&mut self, e: &Expr) -> ControlFlow<()> {
            match e {
                Expr::Identifier(i) if i.quote_style != Some('\'') => self.c.columns.push((None, ident_up(&i.value))),
                Expr::CompoundIdentifier(parts) if parts.len() >= 2 => {
                    let col = ident_up(&parts[parts.len() - 1].value);
                    let q = ident_up(&parts[parts.len() - 2].value);
                    self.c.columns.push((Some(q), col));
                }
                _ => {}
            }
            ControlFlow::Continue(())
        }
    }
    let mut v = V { schema, c: Collect::default() };
    let _ = stmt.visit(&mut v);
    let c = v.c;

    for u in &c.unknown {
        let near = schema.similar(u);
        let hint = if near.is_empty() { String::new() } else { format!(" (ใกล้เคียง: {})", near.join(", ")) };
        r.errors.push(format!("ไม่มีตาราง {u} ใน schema{hint}"));
    }
    let mut seen = HashSet::new();
    r.tables = c.tables.iter().filter(|(t, _)| seen.insert(t.clone())).map(|(t, _)| t.clone()).collect();
    let table_of = |q: &str| -> Option<&Table> {
        c.tables
            .iter()
            .find(|(t, a)| a.as_deref() == Some(q) || (a.is_none() && (t == q || t.strip_prefix("PS_") == Some(q))))
            .or_else(|| c.tables.iter().find(|(t, _)| t == q || t.strip_prefix("PS_") == Some(q)))
            .and_then(|(t, _)| schema.get(t))
    };
    let has_virtual = !c.virtual_names.is_empty() || !c.unknown.is_empty();
    let mut reported = HashSet::new();
    for (q, col) in &c.columns {
        if PSEUDO.contains(&col.as_str()) || col == "*" {
            continue;
        }
        let problem = match q {
            Some(q) if c.virtual_names.contains(q) => None,
            Some(q) => match table_of(q) {
                Some(t) if !t.has_column(col) => Some(format!("ไม่มีคอลัมน์ {col} ในตาราง {}", t.table)),
                Some(_) => None,
                // a qualifier we do not know: a schema name (SYSADM.X) or an alias we could not see
                None => None,
            },
            None => {
                let anywhere = c.tables.iter().filter_map(|(t, _)| schema.get(t)).any(|t| t.has_column(col));
                (!anywhere && !c.virtual_names.contains(col) && !has_virtual && !c.tables.is_empty()).then(|| {
                    let names: Vec<&str> = r.tables.iter().map(|s| s.as_str()).collect();
                    format!("ไม่มีคอลัมน์ {col} ในตารางที่ใช้ ({})", names.join(", "))
                })
            }
        };
        if let Some(p) = problem {
            if reported.insert(p.clone()) {
                r.errors.push(p);
            }
        }
    }
    r
}

/// What the answer's SQL check found: a note to add when all is well, or the problems to fix.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub blocks: usize,
    pub passed: usize,
    /// added under the answer when nothing is wrong
    pub note: String,
    /// "- บล็อกที่ N: …" lines, when something is wrong
    pub problems: Option<String>,
    /// the real columns of the tables the wrong blocks use, for the fix
    pub columns: String,
}

/// Check every ```sql block of `answer`. None when it has none.
pub fn review(schema: &Schema, answer: &str) -> Option<Review> {
    let blocks = sql_blocks(answer);
    if blocks.is_empty() {
        return None;
    }
    let checks: Vec<SqlCheck> = blocks.iter().map(|b| check_sql(schema, b)).collect();
    let passed = checks.iter().filter(|c| c.passed()).count();
    let bad: Vec<(usize, &SqlCheck)> = checks.iter().enumerate().filter(|(_, c)| !c.errors.is_empty()).collect();
    let unread: Vec<String> = checks.iter().enumerate().filter(|(_, c)| c.errors.is_empty() && !c.select_only).map(|(i, _)| (i + 1).to_string()).collect();
    let fills = checks.iter().any(|c| c.notes.iter().any(|n| n.starts_with("มีค่าที่ต้องกรอก")));
    let mut note = format!("\n\n> ✔ ตรวจ SQL กับโครงสร้างตารางแล้ว {passed} บล็อก: ตารางและคอลัมน์มีอยู่จริง และเป็นคำสั่งอ่านอย่างเดียว");
    if !unread.is_empty() {
        note.push_str(&format!(" · บล็อกที่ {} ตรวจไม่ได้ (ตัวตรวจอ่านไวยากรณ์ไม่ออก) ให้ตรวจเอง", unread.join(", ")));
    }
    if fills {
        note.push_str(" · มีค่าที่ต้องกรอกก่อนรัน");
    }
    note.push_str(" · ยังต้องดูผลลัพธ์เองว่าตรงกับที่ต้องการ");
    if passed == 0 && unread.len() == blocks.len() {
        note = format!("\n\n> ตรวจ SQL อัตโนมัติไม่ได้ (ตัวตรวจอ่านไวยากรณ์ไม่ออก) ให้ตรวจชื่อตารางและคอลัมน์เองก่อนรัน");
    }
    if bad.is_empty() {
        return Some(Review { blocks: blocks.len(), passed, note, problems: None, columns: String::new() });
    }
    let mut problems = String::new();
    let mut tables: Vec<String> = Vec::new();
    for (i, c) in &bad {
        problems.push_str(&format!("- บล็อกที่ {}: {}\n", i + 1, c.errors.join(" · ")));
        for t in &c.tables {
            if !tables.contains(t) {
                tables.push(t.clone());
            }
        }
    }
    let mut columns = String::new();
    for t in tables.iter().filter_map(|t| schema.get(t)).take(6) {
        let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
        let list: String = names.join(", ").chars().take(3000).collect();
        columns.push_str(&format!("- {} (คีย์ {}): {list}\n", t.table, t.keys.join(", ")));
    }
    Some(Review { blocks: blocks.len(), passed, note, problems: Some(problems), columns })
}

/// The message asking the model to rewrite only the blocks that failed.
pub fn fix_request(problems: &str, columns: &str) -> String {
    let columns = if columns.is_empty() { "(ไม่มี: ตารางที่ใช้ไม่อยู่ใน schema)\n" } else { columns };
    format!(
        "ระบบตรวจ SQL ในคำตอบข้างบนกับโครงสร้างตารางจริง (schema) แล้วพบปัญหา:\n{problems}\n\
         คอลัมน์ที่มีจริงของตารางที่ใช้:\n{columns}\n\
         เขียนใหม่เฉพาะบล็อกที่มีปัญหา: ขึ้นต้นแต่ละบล็อกด้วยบรรทัด **บล็อกที่ N (แก้แล้ว)** บอกสั้น ๆ ว่าแก้อะไร แล้วตามด้วยบล็อก ```sql \
         · ใช้เฉพาะตารางและคอลัมน์ที่มีจริง ถ้าไม่มีตารางหรือคอลัมน์ที่ต้องใช้จริง ให้บอกตรง ๆ แทนการเดา \
         · บล็อกที่เป็นคำสั่งแก้ข้อมูล ให้เปลี่ยนเป็น SELECT ที่ตรวจแถวที่เกี่ยวข้อง · ห้ามเขียนคำตอบเดิมซ้ำ"
    )
}

/// What goes under the answer after the fix round: the problems, the rewrite, and its own check.
pub fn fixed_appendix(schema: &Schema, problems: &str, fixed: Option<&str>) -> String {
    let mut add = format!("\n\n---\n**ตรวจ SQL อัตโนมัติ** เทียบกับโครงสร้างตารางจริง พบปัญหา:\n{problems}");
    match fixed.map(str::trim).filter(|f| !f.is_empty()) {
        Some(f) => {
            let again: Vec<SqlCheck> = sql_blocks(f).iter().map(|b| check_sql(schema, b)).collect();
            add.push_str(&format!("\n{f}\n"));
            let still: Vec<String> = again.iter().enumerate().filter(|(_, c)| !c.errors.is_empty()).map(|(i, c)| format!("บล็อกแก้ลำดับที่ {}: {}", i + 1, c.errors.join(" · "))).collect();
            if again.is_empty() {
                add.push_str("\n> ไม่ได้ SQL ฉบับแก้ อย่ารันบล็อกที่มีปัญหาข้างบน");
            } else if still.is_empty() {
                add.push_str("\n> ✔ ตรวจฉบับแก้แล้ว: ตารางและคอลัมน์มีอยู่จริง และเป็นคำสั่งอ่านอย่างเดียว · ใช้ฉบับแก้แทนบล็อกเดิม");
            } else {
                add.push_str(&format!("\n> ⚠ ฉบับแก้ยังมีปัญหา: {} · ตรวจก่อนรัน", still.join(" / ")));
            }
        }
        None => add.push_str("\n> แก้อัตโนมัติไม่สำเร็จ อย่ารันบล็อกที่มีปัญหาจนกว่าจะแก้"),
    }
    add
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Schema {
        let lines = [
            r#"{"record":"JOB","table":"PS_JOB","description":"EE Job History","effective_dated":true,"keys":["EMPLID","EMPL_RCD","EFFDT","EFFSEQ"],"columns":[{"name":"EMPLID","key":true},{"name":"EMPL_RCD","key":true},{"name":"EFFDT","key":true},{"name":"EFFSEQ","key":true},{"name":"DEPTID"},{"name":"SETID_DEPT"},{"name":"JOBCODE"},{"name":"SETID_JOBCODE"},{"name":"HR_STATUS"}]}"#,
            r#"{"record":"DEPT_TBL","table":"PS_DEPT_TBL","description":"Departments","effective_dated":true,"keys":["SETID","DEPTID","EFFDT"],"columns":[{"name":"SETID","key":true},{"name":"DEPTID","key":true},{"name":"EFFDT","key":true},{"name":"DESCR"}]}"#,
            r#"{"record":"JOBCODE_TBL","table":"PS_JOBCODE_TBL","description":"Job Codes","effective_dated":true,"keys":["SETID","JOBCODE","EFFDT"],"columns":[{"name":"SETID","key":true},{"name":"JOBCODE","key":true},{"name":"EFFDT","key":true},{"name":"DESCR"}]}"#,
            r#"{"record":"EMAIL_ADDRESSES","table":"PS_EMAIL_ADDRESSES","description":"Email Addresses","keys":["EMPLID","E_ADDR_TYPE"],"columns":[{"name":"EMPLID","key":true},{"name":"E_ADDR_TYPE","key":true},{"name":"EMAIL_ADDR"}]}"#,
            r#"{"record":"NAMES","table":"PS_NAMES","description":"Person Names","effective_dated":true,"keys":["EMPLID","NAME_TYPE","EFFDT"],"columns":[{"name":"EMPLID","key":true},{"name":"NAME_TYPE","key":true},{"name":"EFFDT","key":true},{"name":"NAME"}]}"#,
            "not json",
        ];
        Schema::parse(Path::new("s.jsonl"), &lines.join("\n"))
    }

    #[test]
    fn finds_tables_by_any_spelling() {
        let s = schema();
        assert_eq!(s.tables.len(), 5);
        for n in ["PS_JOB", "ps_job", "JOB", "SYSADM.PS_JOB", "\"PS_JOB\""] {
            assert_eq!(s.get(n).map(|t| t.table.as_str()), Some("PS_JOB"), "{n}");
        }
        assert!(s.get("PS_NOPE").is_none());
        assert_eq!(s.find_by_words("job code").first().map(|t| t.table.as_str()), Some("PS_JOBCODE_TBL"));
    }

    #[test]
    fn a_good_select_passes() {
        let s = schema();
        let r = check_sql(
            &s,
            "SELECT j.EMPLID, j.DEPTID, d.DESCR FROM SYSADM.PS_JOB j JOIN PS_DEPT_TBL d ON d.SETID = j.SETID_DEPT AND d.DEPTID = j.DEPTID \
             WHERE j.EMPLID = '{EMPLID}' AND j.EFFDT = (SELECT MAX(j2.EFFDT) FROM PS_JOB j2 WHERE j2.EMPLID = j.EMPLID AND j2.EFFDT <= SYSDATE)",
        );
        assert!(r.passed(), "{r:?}");
        assert_eq!(r.tables, ["PS_JOB", "PS_DEPT_TBL"]);
        assert_eq!(r.notes, ["มีค่าที่ต้องกรอกก่อนรัน 1 จุด"]);
    }

    #[test]
    fn wrong_tables_and_columns_are_named() {
        let s = schema();
        let r = check_sql(&s, "SELECT j.EMPLID, j.HIRE_DT FROM PS_JOB j JOIN PS_JOBS x ON x.EMPLID = j.EMPLID");
        assert!(!r.passed());
        assert!(r.errors.iter().any(|e| e.contains("ไม่มีตาราง PS_JOBS")), "{r:?}");
        assert!(r.errors.iter().any(|e| e.contains("ไม่มีคอลัมน์ HIRE_DT ในตาราง PS_JOB")), "{r:?}");
        let r = check_sql(&s, "SELECT EMAIL FROM PS_EMAIL_ADDRESSES WHERE EMPLID = '1'");
        assert!(r.errors.iter().any(|e| e.contains("ไม่มีคอลัมน์ EMAIL ")), "{r:?}");
    }

    #[test]
    fn aliases_ctes_and_pseudo_columns_are_not_errors() {
        let s = schema();
        let r = check_sql(
            &s,
            "WITH cur AS (SELECT EMPLID, MAX(EFFDT) AS MAX_DT FROM PS_JOB GROUP BY EMPLID) \
             SELECT c.EMPLID, c.MAX_DT AS LAST_DT FROM cur c WHERE ROWNUM <= 10 ORDER BY LAST_DT",
        );
        assert!(r.passed(), "{r:?}");
    }

    #[test]
    fn writes_and_several_statements_fail() {
        let s = schema();
        for sql in ["UPDATE PS_JOB SET HR_STATUS = 'I' WHERE EMPLID = '1'", "DELETE FROM PS_JOB", "SELECT 1 FROM DUAL; DELETE FROM PS_JOB", "SELECT EMPLID FROM PS_JOB FOR UPDATE"] {
            let r = check_sql(&s, sql);
            assert!(!r.passed(), "{sql}");
            assert!(!r.errors.is_empty(), "{sql}");
        }
    }

    #[test]
    fn unreadable_sql_is_a_note_not_an_error() {
        let r = check_sql(&schema(), "SELECT FROM WHERE ((");
        assert!(r.errors.is_empty() && !r.select_only, "{r:?}");
        assert!(r.notes[0].starts_with("อ่านไวยากรณ์ไม่ออก"), "{r:?}");
        // Oracle's old outer join is read, and its columns checked
        let r = check_sql(&schema(), "SELECT a.EMPLID, b.NAME FROM PS_JOB a, PS_NAMES b WHERE a.EMPLID = b.EMPLID(+)");
        assert!(r.passed(), "{r:?}");
    }

    #[test]
    fn related_tables_from_keys() {
        let s = schema();
        let out = related(&s, &[], "JOB").unwrap();
        assert!(out.contains("PS_JOB.SETID_DEPT = PS_DEPT_TBL.SETID AND PS_JOB.DEPTID = PS_DEPT_TBL.DEPTID"), "{out}");
        assert!(out.contains("PS_JOB.SETID_JOBCODE = PS_JOBCODE_TBL.SETID AND PS_JOB.JOBCODE = PS_JOBCODE_TBL.JOBCODE"), "{out}");
        let out = related(&s, &[], "PS_EMAIL_ADDRESSES").unwrap();
        assert!(out.contains("ตารางที่ PS_EMAIL_ADDRESSES อ้างถึง"), "{out}");
    }

    #[test]
    fn an_answer_is_reviewed_and_fixed() {
        let s = schema();
        let good = "ตรวจแบบนี้\n```sql\nSELECT EMPLID, HR_STATUS FROM PS_JOB WHERE EMPLID = '{EMPLID}'\n```";
        let r = review(&s, good).unwrap();
        assert_eq!((r.blocks, r.passed, r.problems.clone()), (1, 1, None));
        assert!(r.note.contains("ตรวจ SQL กับโครงสร้างตารางแล้ว 1 บล็อก") && r.note.contains("มีค่าที่ต้องกรอก"), "{}", r.note);
        assert!(review(&s, "ไม่มี SQL").is_none());
        let bad = "```sql\nSELECT EMPLID FROM PS_JOB\n```\n```sql\nUPDATE PS_JOB SET HR_STATUS = 'I'\n```\n```sql\nSELECT HIRE_DATE FROM PS_JOB\n```";
        let r = review(&s, bad).unwrap();
        let problems = r.problems.clone().unwrap();
        assert!(problems.contains("- บล็อกที่ 2: เป็นคำสั่ง UPDATE") && problems.contains("- บล็อกที่ 3: ไม่มีคอลัมน์ HIRE_DATE"), "{problems}");
        assert!(r.columns.starts_with("- PS_JOB (คีย์ EMPLID, EMPL_RCD, EFFDT, EFFSEQ): EMPLID, EMPL_RCD"), "{}", r.columns);
        assert!(fix_request(&problems, &r.columns).contains("คอลัมน์ที่มีจริง"));
        let ok = fixed_appendix(&s, &problems, Some("**บล็อกที่ 3 (แก้แล้ว)**\n```sql\nSELECT EMPLID, EFFDT FROM PS_JOB\n```"));
        assert!(ok.contains("✔ ตรวจฉบับแก้แล้ว"), "{ok}");
        let still = fixed_appendix(&s, &problems, Some("```sql\nSELECT NOPE FROM PS_JOB\n```"));
        assert!(still.contains("⚠ ฉบับแก้ยังมีปัญหา"), "{still}");
        assert!(fixed_appendix(&s, &problems, None).contains("แก้อัตโนมัติไม่สำเร็จ"));
        assert!(fixed_appendix(&s, &problems, Some("ไม่มีตารางที่ต้องใช้")).contains("ไม่ได้ SQL ฉบับแก้"));
    }

    #[test]
    fn sql_blocks_are_found() {
        let a = "ข้อความ\n```sql\nSELECT 1 FROM DUAL\n```\nอีก\n```SQL\r\nSELECT 2 FROM DUAL\n```\n```text\nx\n```";
        assert_eq!(sql_blocks(a), ["SELECT 1 FROM DUAL", "SELECT 2 FROM DUAL"]);
    }

    #[test]
    fn opens_a_table_from_the_file_or_the_schema() {
        let dir = tempfile::tempdir().unwrap();
        let md = "# PS_JOB — EE Job History\n\n## คำอธิบาย\nประวัติงาน\n\n## คอลัมน์\n| คอลัมน์ | ความหมาย | ชนิด | ความยาว | Key |\n|---|---|---|---|---|\n| EMPLID | Empl ID | CHAR | 11 | Y |\n| DEPTID | Department | CHAR | 10 | N |\n";
        std::fs::write(dir.path().join("JOB.md"), md).unwrap();
        let folders = vec![dir.path().to_string_lossy().into_owned()];
        let s = schema();
        let (text, path) = open_table(&folders, Some(&s), "PS_JOB", &["deptid".into(), "NOPE".into()]).unwrap();
        assert!(path.ends_with("JOB.md"));
        assert!(text.contains("| DEPTID |") && !text.contains("| EMPLID |"), "{text}");
        assert!(text.contains("ไม่มีคอลัมน์เหล่านี้ในไฟล์: NOPE"));
        assert!(text.contains("คอลัมน์ทั้งหมดของ PS_JOB (9 คอลัมน์)"));
        let (text, _) = open_table(&folders, Some(&s), "DEPT_TBL", &[]).unwrap();
        assert!(text.contains("จากไฟล์ schema") && text.contains("| DESCR |"), "{text}");
        assert!(open_table(&folders, Some(&s), "PS_NOPE", &[]).is_none());
        assert!(open_table(&folders, None, "../JOB", &[]).is_none());
    }
}
