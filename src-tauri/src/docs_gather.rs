//! Bounded multi-step document gather after the first retrieval.
//! The model may call `search_more` a few times before the final answer — not the old open-ended agentic loop.
//! A service with a `SQL` folder also gets table tools: open a table's description (whole, or only
//! some columns), find tables by subject, and see how a table joins others (`sql_schema`).

use crate::agent::Step;
use crate::chats::SourceRef;
use serde_json::{json, Value};
use std::time::Duration;

pub const MAX_ROUNDS: usize = 4;
pub const PER_CALL: Duration = Duration::from_secs(45);
pub const WALL: Duration = Duration::from_secs(120);
/// Tool text shown back to the gather model (the passage itself goes to the answer whole).
const TOOL_ECHO: usize = 4000;

/// The tools; `tables` adds the table tools (the service has a `SQL` folder).
pub fn tools_schema(tables: bool) -> Value {
    let mut tools = search_tool();
    if tables {
        if let (Some(a), Value::Array(more)) = (tools.as_array_mut(), table_tools()) {
            a.extend(more);
        }
    }
    tools
}

fn table_tools() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "open_table",
                "description": "เปิดคำอธิบายโครงสร้างตารางฐานข้อมูลทั้งไฟล์ (คอลัมน์ ความหมาย คีย์) ใช้เมื่อจะเขียนหรือตรวจ SQL ที่ใช้ตารางนี้แต่ยังไม่มีโครงสร้างครบในท่อนที่มี · ระบุ columns เพื่อดูเฉพาะคอลัมน์ที่สนใจในตารางที่ใหญ่มาก",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "ชื่อตาราง เช่น PS_JOB หรือ JOB" },
                        "columns": { "type": "array", "items": { "type": "string" }, "maxItems": 30, "description": "ไม่บังคับ: ชื่อคอลัมน์ที่ต้องการดู" }
                    },
                    "required": ["name"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "find_tables",
                "description": "หาตารางที่เก็บข้อมูลเรื่องที่ต้องการ เมื่อยังไม่รู้ชื่อตาราง เช่น \"หน่วยงาน\", \"job code description\", \"อีเมลพนักงาน\" · ได้รายชื่อตารางพร้อมคำอธิบายสั้น แล้วค่อย open_table ตารางที่ใช่",
                "parameters": {
                    "type": "object",
                    "properties": { "query": { "type": "string", "description": "เรื่องที่ต้องการ ภาษาไทยหรืออังกฤษ" } },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "related_tables",
                "description": "ดูว่าตารางนี้ JOIN กับตารางไหนด้วยคอลัมน์อะไร (เดาจากคอลัมน์คีย์ที่ชื่อตรงกัน) ใช้ก่อนเขียน SQL หลายตาราง",
                "parameters": {
                    "type": "object",
                    "properties": { "name": { "type": "string", "description": "ชื่อตาราง เช่น PS_JOB" } },
                    "required": ["name"]
                }
            }
        }
    ])
}

fn search_tool() -> Value {
    json!([{
        "type": "function",
        "function": {
            "name": "search_more",
            "description": "ค้นเอกสารเพิ่มด้วยคำค้นใหม่ เมื่อท่อนที่มีอยู่ยังไม่พอตอบ หรือยังขาดมุมที่สำคัญ — ห้ามเรียกถ้าตอบได้จากท่อนที่มีแล้ว",
            "parameters": {
                "type": "object",
                "properties": {
                    "queries": {
                        "type": "array",
                        "items": { "type": "string" },
                        "minItems": 1,
                        "maxItems": 3,
                        "description": "คำค้นสั้น ๆ 1–3 คำ/วลี ที่ต่างจากที่ค้นไปแล้ว"
                    },
                    "reason": {
                        "type": "string",
                        "description": "เหตุผลสั้น ๆ ว่าทำไมต้องค้นเพิ่ม"
                    }
                },
                "required": ["queries"]
            }
        }
    }])
}

pub fn start_messages(question: &str, sources: &[SourceRef], tables: bool) -> Value {
    let mut brief = String::from("ท่อนเอกสารที่มีตอนนี้:\n");
    if sources.is_empty() {
        brief.push_str("(ยังไม่มีท่อน)\n");
    } else {
        for s in sources.iter().take(12) {
            let snip: String = s.text.chars().take(160).collect();
            brief.push_str(&format!(
                "- [{}] {} — {}\n",
                s.n,
                s.file_name,
                snip.replace('\n', " ")
            ));
        }
    }
    let mut system = String::from(
        "คุณช่วยตัดสินว่าต้องค้นเอกสารเพิ่มก่อนตอบหรือไม่\n\
- ถ้าท่อนที่มีพอตอบได้แล้ว ให้ตอบข้อความสั้น ๆ ว่า ready โดยไม่เรียกเครื่องมือ\n\
- ถ้ายังขาดข้อมูลสำคัญ ให้เรียก search_more ครั้งละชุดคำค้น\n\
- ห้ามแต่งคำตอบยาวในขั้นนี้",
    );
    if tables {
        system.push_str(
            "\n- service นี้มีโครงสร้างตารางฐานข้อมูล ถ้าคำตอบน่าจะต้องมี SQL (ถามเรื่องตาราง/ข้อมูล หรือเป็นเคสปัญหาที่ต้องตรวจข้อมูล):\n\
  · ตารางที่จะใช้ต้องมีโครงสร้างครบในท่อนที่มี ถ้ายังไม่มีหรือมีไม่ครบ ให้ open_table (ท่อนที่ตัดมาบางส่วนถือว่ายังไม่ครบ)\n\
  · ยังไม่รู้ว่าข้อมูลอยู่ตารางไหน ให้ find_tables แล้ว open_table ตัวที่ใช่ · ตารางหลักควรเป็นตารางจริงของระบบ ไม่ใช่ตารางชั่วคราว (TMP/TEMP/WRK)\n\
  · ต้อง JOIN หลายตาราง ให้ related_tables เพื่อรู้คอลัมน์ที่ใช้เชื่อม\n\
  · เรียกหลายเครื่องมือพร้อมกันในรอบเดียวได้",
        );
    }
    json!([
        {
            "role": "system",
            "content": system
        },
        {
            "role": "user",
            "content": format!("คำถามผู้ใช้: {question}\n\n{brief}")
        }
    ])
}

pub fn parse_search_more(args: &str) -> (Vec<String>, String) {
    let Ok(v) = serde_json::from_str::<Value>(args) else {
        return (Vec::new(), String::new());
    };
    let mut queries: Vec<String> = v
        .get("queries")
        .and_then(|q| q.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .take(3)
                .collect()
        })
        .unwrap_or_default();
    if queries.is_empty() {
        if let Some(q) = v.get("query").and_then(|x| x.as_str()) {
            let q = q.trim();
            if !q.is_empty() {
                queries.push(q.to_string());
            }
        }
    }
    let reason = v
        .get("reason")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    (queries, reason)
}

pub fn append_round(messages: &mut Value, tool_id: &str, queries: &[String], reason: &str, found: usize) {
    let Some(arr) = messages.as_array_mut() else { return };
    let args = json!({ "queries": queries, "reason": reason });
    arr.push(json!({
        "role": "assistant",
        "content": null,
        "tool_calls": [{
            "id": tool_id,
            "type": "function",
            "function": { "name": "search_more", "arguments": args.to_string() }
        }]
    }));
    arr.push(json!({
        "role": "tool",
        "tool_call_id": tool_id,
        "content": format!("found={found} new passages for queries={queries:?}. If enough, reply ready with no tools.")
    }));
}

/// The table tools' arguments: `name` and optional `columns` / `query`.
pub fn parse_table_args(args: &str) -> (String, Vec<String>) {
    let v: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let name = v.get("name").or_else(|| v.get("query")).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let columns = v
        .get("columns")
        .and_then(|c| c.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(30).collect())
        .unwrap_or_default();
    (name, columns)
}

/// One tool call and its result, for the next round.
pub fn append_tool(messages: &mut Value, tool_id: &str, name: &str, args: &str, result: &str) {
    let Some(arr) = messages.as_array_mut() else { return };
    let echo: String = result.chars().take(TOOL_ECHO).collect();
    arr.push(json!({
        "role": "assistant",
        "content": null,
        "tool_calls": [{ "id": tool_id, "type": "function", "function": { "name": name, "arguments": args } }]
    }));
    arr.push(json!({ "role": "tool", "tool_call_id": tool_id, "content": echo }));
}

/// A table or its joins as a passage of its own (`doc_path` the description file or the schema).
pub fn table_source(service_id: &str, service_name: &str, path: &str, label: &str, ord: i64, text: String) -> SourceRef {
    let file_name = if path.to_lowercase().ends_with(".jsonl") {
        label.to_string()
    } else {
        std::path::Path::new(path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| label.to_string())
    };
    SourceRef {
        n: 0,
        service_id: service_id.to_string(),
        service_name: service_name.to_string(),
        doc_path: path.to_string(),
        file_name,
        page: None,
        ord,
        score: 1.0,
        rerank_score: None,
        keyword: true,
        knowledge: false,
        web: false,
        text,
    }
}

/// Put a whole table in place of the loose passages of the same file (they are parts of it).
pub fn replace_file(into: &mut Vec<SourceRef>, s: SourceRef) -> usize {
    let was = into.iter().any(|e| e.doc_path == s.doc_path && e.ord == s.ord);
    if was {
        return 0;
    }
    let whole_file = !s.doc_path.to_lowercase().ends_with(".jsonl");
    if whole_file {
        into.retain(|e| e.doc_path != s.doc_path);
    }
    into.push(s);
    for (i, e) in into.iter_mut().enumerate() {
        e.n = i + 1;
    }
    1
}

pub fn table_step(kind: &str, detail: &str, found: usize) -> Step {
    Step { kind: kind.into(), detail: detail.to_string(), found }
}

/// Merge new passages into `into`, skipping near-duplicates (same docPath + page + ord).
pub fn merge_sources(into: &mut Vec<SourceRef>, more: Vec<SourceRef>) -> usize {
    let before = into.len();
    for s in more {
        let dup = into.iter().any(|e| e.doc_path == s.doc_path && e.page == s.page && e.ord == s.ord);
        if !dup {
            into.push(s);
        }
    }
    for (i, s) in into.iter_mut().enumerate() {
        s.n = i + 1;
    }
    into.len().saturating_sub(before)
}

pub fn step_for(queries: &[String], found: usize) -> Step {
    Step {
        kind: "docsearch".into(),
        detail: queries.join(" · "),
        found,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_queries() {
        let (q, r) = parse_search_more(r#"{"queries":["ลาป่วย","สิทธิ"],"reason":"ขาดสิทธิ"}"#);
        assert_eq!(q, vec!["ลาป่วย", "สิทธิ"]);
        assert_eq!(r, "ขาดสิทธิ");
        assert!(parse_search_more("x").0.is_empty());
    }

    #[test]
    fn table_tools_only_with_a_sql_folder() {
        let names = |v: Value| -> Vec<String> { v.as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect() };
        assert_eq!(names(tools_schema(false)), ["search_more"]);
        assert_eq!(names(tools_schema(true)), ["search_more", "open_table", "find_tables", "related_tables"]);
        assert_eq!(parse_table_args(r#"{"name":" PS_JOB ","columns":["HIRE_DT",""]}"#), ("PS_JOB".to_string(), vec!["HIRE_DT".to_string()]));
        assert_eq!(parse_table_args(r#"{"query":"หน่วยงาน"}"#).0, "หน่วยงาน");
    }

    #[test]
    fn a_whole_table_replaces_its_pieces() {
        let piece = table_source("hr", "HR", "D:/SQL/JOB.md", "JOB", 3, "บางส่วน".into());
        let other = table_source("hr", "HR", "D:/a.pdf", "a", 0, "x".into());
        let mut into = vec![other, piece];
        assert_eq!(replace_file(&mut into, table_source("hr", "HR", "D:/SQL/JOB.md", "JOB", -1, "ทั้งไฟล์".into())), 1);
        assert_eq!(into.len(), 2);
        assert_eq!((into[1].text.as_str(), into[1].n), ("ทั้งไฟล์", 2));
        assert_eq!(replace_file(&mut into, table_source("hr", "HR", "D:/SQL/JOB.md", "JOB", -1, "อีกครั้ง".into())), 0);
        // tables drawn from one schema file stay side by side
        let mut into = Vec::new();
        replace_file(&mut into, table_source("hr", "HR", "D:/SQL/s.jsonl", "PS_A (schema)", -10, "a".into()));
        replace_file(&mut into, table_source("hr", "HR", "D:/SQL/s.jsonl", "PS_B (schema)", -11, "b".into()));
        assert_eq!(into.len(), 2);
        assert_eq!(into[0].file_name, "PS_A (schema)");
    }

    #[test]
    fn merges_without_dup_paths() {
        let a = SourceRef {
            n: 1,
            service_id: "hr".into(),
            service_name: "HR".into(),
            doc_path: "a.pdf".into(),
            file_name: "a.pdf".into(),
            page: Some(1),
            ord: 0,
            score: 0.5,
            rerank_score: None,
            keyword: false,
            knowledge: false,
            web: false,
            text: "x".into(),
        };
        let mut into = vec![a.clone()];
        let added = merge_sources(
            &mut into,
            vec![
                a.clone(),
                SourceRef {
                    n: 99,
                    doc_path: "b.pdf".into(),
                    file_name: "b.pdf".into(),
                    ..a
                },
            ],
        );
        assert_eq!(added, 1);
        assert_eq!(into.len(), 2);
        assert_eq!(into[1].n, 2);
    }
}
