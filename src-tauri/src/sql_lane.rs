//! Second search round for data questions: the service's own `SQL` folder.
//!
//! A service may hold a thousand table descriptions with near-identical names and wording. In the
//! normal search they compete with each other and with every manual, so the table the question
//! needs often falls outside the top-k. When a question is about tables or SQL, the folder named
//! `SQL` is searched again on its own (in this PC's index; a team member without the folder gets
//! the catalog and the named tables from the team server, see `team::sql_files`) and gets
//! places of its own after the normal passages. Tables named in the question always get one, and
//! so does a catalog the user wrote there (`สารบัญ….md`: which table answers what, how to join).

use crate::errors::AppResult;
use crate::services::Service;
use crate::store::{Hit, SqliteStore};
use std::path::Path;

/// Tables named in the question that are sent (whole, trimmed).
const MAX_NAMED: usize = 4;
/// Files added by meaning: fewer when the question names its tables or there is a catalog.
const BY_MEANING: usize = 4;
const BY_MEANING_NAMED: usize = 2;
/// A description this short is sent from its start (keys and columns), not just the matched chunk.
const WHOLE_FILE_CHUNKS: i64 = 20;
/// Long enough for PS_JOB (about 11,000 characters); the AI can open a longer one whole (`open_table`).
pub const NAMED_CAP: usize = 12_000;
const MEANING_CAP: usize = 3000;

/// Is the question about tables, columns or SQL?
pub fn wants_sql(question: &str) -> bool {
    let q = question.to_lowercase();
    const THAI: [&str; 7] = ["ตาราง", "คิวรี", "คิวรี่", "ฟิลด์", "คอลัมน์", "ดึงข้อมูล", "ฐานข้อมูล"];
    const WORDS: [&str; 10] = ["sql", "query", "queries", "table", "tables", "field", "fields", "column", "columns", "schema"];
    THAI.iter().any(|w| q.contains(w))
        || q.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| WORDS.contains(&w))
        || !table_names(question).is_empty()
}

/// Table-like names in the question (`PS_JOB`, `dept_tbl`), without PeopleSoft's `PS_` prefix,
/// upper-case, in order. Thai has no spaces, so a name may touch Thai letters.
pub fn table_names(question: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in question.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        let w = w.trim_matches('_').to_uppercase();
        if w.len() < 4 || !w.contains('_') || !w.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let name = w.strip_prefix("PS_").unwrap_or(&w).to_string();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Words the question may use for a table: `PS_JOB`-like names, and upper-case words without
/// `_` (`JOB`, `NAMES`) — those count only when a table file has that name (see `must_have`).
fn candidate_names(question: &str) -> Vec<String> {
    let mut out = table_names(question);
    for w in question.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if w.len() >= 3 && !w.contains('_') && w.starts_with(|c: char| c.is_ascii_uppercase()) && w.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
            if !out.iter().any(|o| o == w) {
                out.push(w.to_string());
            }
        }
    }
    out
}

/// The service's folders called `SQL`.
pub fn folders(svc: &Service) -> Vec<String> {
    svc.folders
        .iter()
        .filter(|f| Path::new(f).file_name().is_some_and(|n| n.eq_ignore_ascii_case("sql")))
        .cloned()
        .collect()
}

/// Is the file inside a folder called `SQL`? For paths of another PC, whose folders are unknown.
pub fn in_sql_folder(path: &str) -> bool {
    let mut parts = path.rsplit(['\\', '/']);
    parts.next();
    parts.any(|p| p.eq_ignore_ascii_case("sql"))
}

/// The files the question must get, best first: the catalog, then the tables it names.
pub fn must_have(question: &str, paths: &[&str]) -> Vec<String> {
    let name_of = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or_default().to_string();
    let mut out: Vec<String> = paths.iter().filter(|p| name_of(p).starts_with("สารบัญ")).take(1).map(|p| p.to_string()).collect();
    let mut named = 0;
    for table in candidate_names(question) {
        if named == MAX_NAMED {
            break;
        }
        let found = paths.iter().find(|p| {
            let name = name_of(p).to_uppercase();
            let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
            stem.strip_prefix("PS_").unwrap_or(stem) == table
        });
        if let Some(p) = found {
            if !out.iter().any(|o| o == p) {
                out.push(p.to_string());
                named += 1;
            }
        }
    }
    out
}

/// A whole file as one passage (`chunk_id` -1: it replaces loose passages of the same file).
pub fn whole_file(path: &str, text: String) -> Hit {
    Hit { chunk_id: -1, score: 1.0, keyword: true, doc_path: path.to_string(), text, ..Default::default() }
}

/// Passages from the SQL folders for `question`: the catalog, named tables, then the closest by
/// meaning, except files in `have` (already found by the normal search).
/// `vector` is None when the question could not be embedded — named tables still work.
pub fn search(store: &mut SqliteStore, folders: &[String], question: &str, vector: Option<&[f32]>, have: &[String], threshold: f32) -> AppResult<Vec<Hit>> {
    let docs = store.documents_under(folders)?;
    let mut out: Vec<Hit> = Vec::new();
    let paths: Vec<&str> = docs.iter().map(|d| d.1.as_str()).collect();
    for path in must_have(question, &paths) {
        let text = store.head_text(&path, NAMED_CAP)?;
        if !text.is_empty() {
            out.push(whole_file(&path, text));
        }
    }
    let Some(vector) = vector else { return Ok(out) };
    let room = if out.is_empty() { BY_MEANING } else { BY_MEANING_NAMED };
    let ids: Vec<i64> = docs.iter().filter(|(_, p, _)| !have.contains(p) && !out.iter().any(|o| o.doc_path == *p)).map(|d| d.0).collect();
    for mut h in store.search_documents(vector, &ids, room, threshold)? {
        if docs.iter().any(|(_, p, n)| *p == h.doc_path && *n <= WHOLE_FILE_CHUNKS) {
            h.text = store.head_text(&h.doc_path, MEANING_CAP)?;
            h.ord = 0;
        }
        out.push(h);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{NewChunk, VectorStore};

    #[test]
    fn knows_a_data_question() {
        for q in ["เขียน SQL ดึงรายชื่อ", "เก็บอยู่ในตารางไหน", "PS_JOB คืออะไร", "which table has salary"] {
            assert!(wants_sql(q), "{q}");
        }
        for q in ["ลาป่วยใช้สิทธิ์ยังไง", "ประเมินผลกี่ขั้นตอน", "how many vegetables"] {
            assert!(!wants_sql(q), "{q}");
        }
    }

    #[test]
    fn finds_table_names_next_to_thai() {
        assert_eq!(table_names("จากPS_JOBและ ps_dept_tbl, PS_JOB"), ["JOB", "DEPT_TBL"]);
        assert!(table_names("เขียน SQL ให้หน่อย").is_empty());
    }

    #[test]
    fn named_tables_come_first_and_stay_in_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = SqliteStore::open(&dir.path().join("index.db")).unwrap();
        let mut add = |path: &str, texts: &[&str], x: f32| {
            let d = s.upsert_document(path, "h", 1, 1, "ready", None).unwrap();
            let chunks: Vec<NewChunk> = texts
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let mut e = vec![x, 1.0];
                    crate::search::normalize(&mut e);
                    NewChunk { page: None, ord: i as i64, text: t.to_string(), embedding: e }
                })
                .collect();
            s.replace_chunks(d, &chunks, &[]).unwrap();
        };
        add("D:\\เอกสาร\\SQL\\JOB.md", &["PS_JOB key", "columns"], 0.0);
        add("D:\\เอกสาร\\SQL\\JOB_JR.md", &["PS_JOB_JR"], 5.0);
        add("D:\\เอกสาร\\SQL_old\\JOB.md", &["old copy"], 5.0);
        add("D:\\เอกสาร\\manual.docx", &["PS_JOB manual"], 5.0);
        let folders = vec!["d:\\เอกสาร\\sql\\".to_string()];
        let hits = search(&mut s, &folders, "PS_JOB มี key อะไร", Some(&[1.0, 0.0]), &[], 0.0).unwrap();
        let paths: Vec<&str> = hits.iter().map(|h| h.doc_path.as_str()).collect();
        assert_eq!(paths, ["D:\\เอกสาร\\SQL\\JOB.md", "D:\\เอกสาร\\SQL\\JOB_JR.md"]);
        assert_eq!(hits[0].text, "PS_JOB key\ncolumns", "the whole description");
        // no vector (model not available): the named table is still found
        assert_eq!(search(&mut s, &folders, "PS_JOB", None, &[], 0.0).unwrap().len(), 1);
        // a file the normal search already brought is not repeated
        let have = vec!["D:\\เอกสาร\\SQL\\JOB_JR.md".to_string()];
        assert_eq!(search(&mut s, &folders, "PS_JOB", Some(&[1.0, 0.0]), &have, 0.0).unwrap().len(), 1);
    }

    #[test]
    fn picks_files_of_another_pc() {
        assert!(in_sql_folder("E:\\งาน\\sql\\JOB.md"));
        assert!(in_sql_folder("/home/a/SQL/sub/JOB.md"));
        assert!(!in_sql_folder("E:\\SQL_old\\JOB.md"));
        assert!(!in_sql_folder("E:\\งาน\\sql"), "a file called sql");
        let paths = ["E:\\SQL\\JOB_JR.md", "E:\\SQL\\PS_JOB.md", "E:\\SQL\\DEPT_TBL.md", "E:\\SQL\\สารบัญตาราง.md"];
        assert_eq!(must_have("PS_DEPT_TBL กับ PS_JOB", &paths), [paths[3], paths[2], paths[1]]);
        assert_eq!(must_have("แผนกเก็บในตารางไหน", &paths), [paths[3]]);
        // a table named without `_`: only upper case, and only when the file is there
        assert_eq!(must_have("ใช้ SQL กับตาราง JOB และ DEPT_TBL", &paths), [paths[3], paths[2], paths[1]]);
        assert_eq!(must_have("ดู job ของพนักงาน", &paths), [paths[3]]);
        assert_eq!(must_have("ตาราง HRM SQL PDPA OT", &paths), [paths[3]], "upper-case words that are no table");
    }

    #[test]
    fn the_catalog_is_always_sent() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = SqliteStore::open(&dir.path().join("index.db")).unwrap();
        for (path, text) in [("D:\\SQL\\สารบัญตาราง.md", "แผนก → DEPT_TBL"), ("D:\\SQL\\X.md", "x")] {
            let d = s.upsert_document(path, "h", 1, 1, "ready", None).unwrap();
            s.replace_chunks(d, &[NewChunk { page: None, ord: 0, text: text.into(), embedding: vec![0.0, 1.0] }], &[]).unwrap();
        }
        let hits = search(&mut s, &["D:\\SQL".to_string()], "เก็บในตารางไหน", None, &[], 0.0).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "แผนก → DEPT_TBL");
    }
}
