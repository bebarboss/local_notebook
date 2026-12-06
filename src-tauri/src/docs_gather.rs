//! Bounded multi-step document gather after the first retrieval.
//! The model may call `search_more` a few times before the final answer — not the old open-ended agentic loop.

use crate::agent::Step;
use crate::chats::SourceRef;
use serde_json::{json, Value};
use std::time::Duration;

pub const MAX_ROUNDS: usize = 3;
pub const PER_CALL: Duration = Duration::from_secs(45);
pub const WALL: Duration = Duration::from_secs(90);

pub fn tools_schema() -> Value {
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

pub fn start_messages(question: &str, sources: &[SourceRef]) -> Value {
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
    json!([
        {
            "role": "system",
            "content": "คุณช่วยตัดสินว่าต้องค้นเอกสารเพิ่มก่อนตอบหรือไม่\n\
- ถ้าท่อนที่มีพอตอบได้แล้ว ให้ตอบข้อความสั้น ๆ ว่า ready โดยไม่เรียกเครื่องมือ\n\
- ถ้ายังขาดข้อมูลสำคัญ ให้เรียก search_more ครั้งละชุดคำค้น\n\
- ห้ามแต่งคำตอบยาวในขั้นนี้"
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
