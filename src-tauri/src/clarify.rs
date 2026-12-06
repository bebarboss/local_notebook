//! Mid-turn "ask the user" for docs/chat: the model may call `ask_user` before answering
//! when the question is ambiguous or needs a choice. The UI shows choices or a short text box
//! (same pause pattern as coding file-permission prompts).

use crate::chats::SourceRef;
use crate::llm::ChatMessage;
use serde_json::{json, Value};

pub const MAX_ROUNDS: usize = 3;
pub const PER_CALL: std::time::Duration = std::time::Duration::from_secs(45);

pub fn tools_schema() -> Value {
    json!([{
        "type": "function",
        "function": {
            "name": "ask_user",
            "description": "ถามผู้ใช้เพื่อขอข้อมูลเพิ่ม หรือให้เลือกตัวเลือก ก่อนตอบคำถาม — ใช้เมื่อคำถามกำกวม ขาดบริบทสำคัญ หรือมีทางเลือกชัดเจนหลายทาง ห้ามใช้ถ้าตอบได้เลยจากเอกสาร/ความรู้ที่มี",
            "parameters": {
                "type": "object",
                "properties": {
                    "question": { "type": "string", "description": "คำถามสั้น ๆ ที่จะแสดงให้ผู้ใช้" },
                    "choices": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "ตัวเลือก 2–5 ข้อ (ไม่ใส่ถ้าต้องการให้พิมพ์เอง)"
                    }
                },
                "required": ["question"]
            }
        }
    }])
}

/// Opening messages for the clarify loop (no full passages — titles/scores only).
pub fn start_messages(question: &str, sources: &[SourceRef]) -> Value {
    let mut src = String::new();
    for s in sources.iter().take(8) {
        let page = s.page.map(|p| format!(" หน้า{p}")).unwrap_or_default();
        src.push_str(&format!("- [{}] {}{} (score {:.2})\n", s.n, s.file_name, page, s.score));
    }
    if src.is_empty() {
        src.push_str("(ยังไม่มีท่อนเอกสาร)\n");
    }
    json!([
        {
            "role": "system",
            "content": "คุณช่วยตัดสินใจว่าต้องถามผู้ใช้เพิ่มก่อนตอบหรือไม่\n\
- ถ้าคำถามชัดและตอบจากเอกสาร/ความรู้ได้เลย ให้ตอบข้อความสั้น ๆ ว่า DONE โดยไม่เรียกเครื่องมือ\n\
- ถ้ากำกวม ขาดรายละเอียดสำคัญ หรือมีทางเลือกหลายทาง ให้เรียก ask_user ครั้งละหนึ่งคำถาม\n\
- ถามได้สูงสุดไม่กี่ครั้ง แล้ว DONE\n\
- ห้ามตอบคำถามจริงในขั้นนี้"
        },
        {
            "role": "user",
            "content": format!("คำถามผู้ใช้:\n{question}\n\nท่อนเอกสารที่ค้นเจอ (ชื่อไฟล์เท่านั้น):\n{src}")
        }
    ])
}

pub fn parse_ask(args: &str) -> (String, Vec<String>) {
    let Ok(v) = serde_json::from_str::<Value>(args) else {
        return (String::new(), Vec::new());
    };
    let q = v.get("question").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let mut choices: Vec<String> = v
        .get("choices")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    choices.truncate(5);
    (q, choices)
}

/// Append the assistant's tool call and the user's reply into the JSON message list.
pub fn append_round(messages: &mut Value, tool_id: &str, question: &str, choices: &[String], answer: &str) {
    let Some(arr) = messages.as_array_mut() else { return };
    let args = json!({ "question": question, "choices": choices });
    arr.push(json!({
        "role": "assistant",
        "content": null,
        "tool_calls": [{
            "id": tool_id,
            "type": "function",
            "function": { "name": "ask_user", "arguments": args.to_string() }
        }]
    }));
    arr.push(json!({
        "role": "tool",
        "tool_call_id": tool_id,
        "content": answer
    }));
}

/// Fold Q&A clarifications into the final answer prompt as an extra user note.
pub fn apply_to_prompt(messages: &mut Vec<ChatMessage>, pairs: &[(String, String)]) {
    if pairs.is_empty() {
        return;
    }
    let mut block = String::from("ข้อมูลเพิ่มจากผู้ใช้ (ตอบคำถามยืนยันระหว่างทาง):\n");
    for (q, a) in pairs {
        block.push_str(&format!("- {q} → {a}\n"));
    }
    if let Some(last) = messages.last_mut() {
        if last.role == "user" {
            last.content.push_str("\n\n");
            last.content.push_str(&block);
            return;
        }
    }
    messages.push(ChatMessage::new("user", block));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ask_arguments() {
        let (q, c) = parse_ask(r#"{"question":"ระบบไหน?","choices":["HR","POS",""]}"#);
        assert_eq!(q, "ระบบไหน?");
        assert_eq!(c, vec!["HR", "POS"]);
        assert!(parse_ask("x").0.is_empty());
    }

    #[test]
    fn apply_appends_to_last_user() {
        let mut msgs = vec![
            ChatMessage::new("system", "s"),
            ChatMessage::new("user", "คำถามเดิม"),
        ];
        apply_to_prompt(&mut msgs, &[("เลือกระบบ".into(), "HR".into())]);
        assert!(msgs[1].content.contains("HR"));
        assert!(msgs[1].content.contains("เลือกระบบ"));
    }
}
