//! Shared read/write API for `docask-cli` and the localhost MCP HTTP server.
//! Same retrieval and knowledge write path the GUI uses — no second copy of search logic.

use crate::chats::SourceRef;
use crate::commands::{build_prompt, retrieve, AppState, Catalog};
use crate::config::{self, GatewayConfig, Settings};
use crate::embed::{Embedder, Source};
use crate::errors::AppError;
use crate::knowledge;
use crate::llm;
use crate::rerank::Reranker;
use crate::secrets;
use crate::services::{Service, ServiceRegistry};
use crate::store::{Stores, VectorStore};
use parking_lot::Mutex;
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const ASK_TIMEOUT: Duration = Duration::from_secs(120);

// --------------------------------------------------------------------- errors

#[derive(Debug)]
pub struct ExtError {
    pub code: &'static str,
    pub exit: i32,
    pub message: String,
}

impl ExtError {
    pub fn new(code: &'static str, exit: i32, message: impl Into<String>) -> Self {
        Self { code, exit, message: message.into() }
    }
}

pub fn map_err(e: AppError) -> ExtError {
    let (code, exit) = match e.code.as_str() {
        "gateway_unreachable" => ("GATEWAY_TIMEOUT", 4),
        "http_401" | "http_403" | "no_key" => ("GATEWAY_AUTH", 4),
        "http_404" | "http_429" | "http_error" | "network" => ("GATEWAY_ERROR", 4),
        "index_missing" | "no_embedding_model" | "db" => ("INDEX_NOT_READY", 5),
        "not_found" => ("SERVICE_NOT_FOUND", 3),
        "invalid" => ("INVALID", 2),
        "io" => ("IO", 1),
        _ => ("ERROR", 1),
    };
    ExtError::new(code, exit, e.message)
}

// --------------------------------------------------------------------- JSON shapes

#[derive(Serialize, Clone)]
pub struct SvcInfo {
    pub id: String,
    pub name: String,
    pub documents: i64,
    pub last_indexed_at: Option<i64>,
    pub shared: bool,
}

#[derive(Serialize)]
pub struct Passage {
    pub n: usize,
    pub file: String,
    pub page: Option<u32>,
    pub score: f32,
    pub text: String,
}

#[derive(Serialize)]
pub struct Citation {
    pub n: usize,
    pub file: String,
    pub page: Option<u32>,
    pub text: String,
}

#[derive(Serialize)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

#[derive(Serialize)]
pub struct ServicesResult {
    pub ok: bool,
    pub services: Vec<SvcInfo>,
}

#[derive(Serialize)]
pub struct SearchResult {
    pub ok: bool,
    pub service: String,
    pub embedding_source: String,
    pub query: String,
    pub passages: Vec<Passage>,
}

/// Bound when the GUI is running so MCP `save_knowledge` can start the same indexer the UI uses.
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);

/// Call once from app setup so in-process MCP can reindex after writes.
pub fn bind_app(app: AppHandle) {
    *APP.lock() = Some(app);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskResult {
    pub ok: bool,
    pub service: String,
    pub answer: String,
    pub citations: Vec<Citation>,
    pub model: String,
    pub usage: Usage,
    /// When true, DocAsk needs a user choice/text before answering — call `answer_clarify` (or
    /// `ask_docs` again with `clarifications`). Never blocks the DocAsk GUI from MCP.
    /// Serialized as `needsUser` for BotAsk.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub needs_user: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clarify_question: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clarify_choices: Vec<String>,
}

fn ask_done(
    service: String,
    answer: String,
    citations: Vec<Citation>,
    model: String,
    usage: Usage,
) -> AskResult {
    AskResult {
        ok: true,
        service,
        answer,
        citations,
        model,
        usage,
        needs_user: false,
        clarify_question: None,
        clarify_choices: Vec::new(),
    }
}

#[derive(Serialize)]
pub struct SaveKnowledgeResult {
    pub ok: bool,
    pub service: String,
    pub path: String,
}

#[derive(Serialize)]
pub struct DraftKnowledgeResult {
    pub ok: bool,
    pub service: String,
    pub drafts: Vec<DraftOut>,
}

#[derive(Serialize)]
pub struct DraftOut {
    pub title: String,
    pub markdown: String,
}

fn passage(s: &SourceRef) -> Passage {
    Passage { n: s.n, file: s.doc_path.clone(), page: s.page, score: s.score, text: s.text.clone() }
}
fn citation(s: &SourceRef) -> Citation {
    Citation { n: s.n, file: s.doc_path.clone(), page: s.page, text: s.text.clone() }
}

// --------------------------------------------------------------------- helpers

pub fn resolve_service(all: &[Service], key: &str) -> Result<Service, ExtError> {
    all.iter()
        .find(|s| s.id == key)
        .or_else(|| all.iter().find(|s| s.name.eq_ignore_ascii_case(key)))
        .cloned()
        .ok_or_else(|| ExtError::new("SERVICE_NOT_FOUND", 3, format!("ไม่พบ service: {key}")))
}

/// Shared/team services may be **read** via MCP when a local index exists on this PC.
/// Writes stay blocked until there is a clear knowledge path for team services.
pub fn reject_shared_write(svc: &Service) -> Result<(), ExtError> {
    if svc.shared {
        return Err(ExtError::new(
            "UNSUPPORTED_SERVICE",
            3,
            format!(
                "service \"{}\" เป็นแบบทีม — โปรแกรมอื่นอ่านได้ แต่ยังบันทึกความรู้ไม่ได้ในรอบนี้",
                svc.name
            ),
        ));
    }
    Ok(())
}

fn folder_ready(dir: &Path) -> bool {
    crate::embed::find_onnx(dir).is_some() && dir.join("tokenizer.json").is_file()
}

pub fn ensure_embeddable(settings: &Settings) -> Result<Source, ExtError> {
    let src = Source::parse(&settings.embedding_model).map_err(map_err)?;
    if Embedder::status_of(&src).ready {
        return Ok(src);
    }
    if src.is_remote() {
        return Err(ExtError::new(
            "INDEX_NOT_READY",
            5,
            format!("แหล่ง embedding \"{}\" ยังไม่พร้อม (ตรวจ Key / เซิร์ฟเวอร์ ในแอป DocAsk)", src.id()),
        ));
    }
    let mut looked = Vec::new();
    if let Some(p) = Embedder::status_of(&src).path {
        looked.push(p);
    }
    if let Source::Local(m) = &src {
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
            let next_to_exe = dir.join("models").join(m.as_str());
            if folder_ready(&next_to_exe) {
                return Err(ExtError::new(
                    "INDEX_NOT_READY",
                    5,
                    format!(
                        "พบโมเดลที่ {} แต่ DocAsk ยังไม่ได้ตั้งค่าใช้โฟลเดอร์นี้ — เปิดแอปแล้วเลือกที่ ตั้งค่า › Embedding และ Index",
                        next_to_exe.display()
                    ),
                ));
            }
            looked.push(next_to_exe.display().to_string());
        }
    }
    Err(ExtError::new(
        "INDEX_NOT_READY",
        5,
        format!("ยังไม่มีโมเดล embedding ({}) — หาจาก: {}", src.id(), looked.join(" | ")),
    ))
}

pub fn mock_answer(q: &str, sources: &[SourceRef]) -> String {
    if sources.is_empty() {
        return format!("(mock) ไม่พบข้อมูลที่เกี่ยวข้องกับ \"{q}\"");
    }
    let cites: String = (1..=sources.len()).map(|n| format!("[{n}]")).collect();
    format!("(mock) จากเอกสารที่พบ {} ท่อน นี่คือคำตอบจำลองสำหรับ \"{q}\" {cites}", sources.len())
}

fn catalog<'a>(settings: &Settings, services: &[Service], stores: &'a Stores) -> Catalog<'a> {
    Catalog {
        embedder: Arc::new(Embedder::default()),
        reranker: Arc::new(Reranker::default()),
        stores,
        settings: settings.clone(),
        services: services.to_vec(),
    }
}

/// Calendar date `YYYY-MM-DD` for knowledge filenames (UTC; callers may pass local `date` instead).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs / 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as i64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

// --------------------------------------------------------------------- public ops

pub fn list_services() -> Result<ServicesResult, ExtError> {
    let services = ServiceRegistry::load().list();
    let stores = Stores::new_read_only();
    // Shared/team services may still have a local index on this PC (read path) — report real counts.
    let infos: Vec<SvcInfo> = services
        .into_iter()
        .map(|s| {
            let (documents, last) = match stores.get(&s.id) {
                Ok(store) => {
                    let st = store.lock();
                    (st.stats().map(|t| t.0).unwrap_or(0), st.last_indexed_at().ok().flatten())
                }
                Err(_) => (0, None),
            };
            SvcInfo { id: s.id, name: s.name, documents, last_indexed_at: last, shared: s.shared }
        })
        .collect();
    Ok(ServicesResult { ok: true, services: infos })
}

pub async fn search_docs(service: &str, q: &str, top_k: Option<u32>) -> Result<SearchResult, ExtError> {
    let settings = Settings::load();
    let services = ServiceRegistry::load().list();
    let mut svc = resolve_service(&services, service)?;
    if let Some(k) = top_k {
        svc.top_k = k.clamp(1, 30);
    }
    let src = ensure_embeddable(&settings)?;
    let stores = Stores::new_read_only();
    let cx = catalog(&settings, &services, &stores);
    let noop = |_: String| {};
    let sources = retrieve(&cx, &noop, &svc, false, &[q.to_string()], &[]).await.map_err(map_err)?;
    Ok(SearchResult {
        ok: true,
        service: svc.name,
        embedding_source: src.id(),
        query: q.to_string(),
        passages: sources.iter().map(passage).collect(),
    })
}

/// `clarifications` are prior ask_user Q&A pairs from the caller (BotAsk). When empty, DocAsk may
/// return `needs_user` instead of a final answer so the Bot can ask the person and call again.
pub async fn ask_docs(
    service: &str,
    q: &str,
    top_k: Option<u32>,
    mock: bool,
    clarifications: &[(String, String)],
) -> Result<AskResult, ExtError> {
    let settings = Settings::load();
    let services = ServiceRegistry::load().list();
    let mut svc = resolve_service(&services, service)?;
    if let Some(k) = top_k {
        svc.top_k = k.clamp(1, 30);
    }
    ensure_embeddable(&settings)?;
    let stores = Stores::new_read_only();
    let cx = catalog(&settings, &services, &stores);
    let noop = |_: String| {};
    let sources = retrieve(&cx, &noop, &svc, false, &[q.to_string()], &[]).await.map_err(map_err)?;

    if mock {
        return Ok(ask_done(
            svc.name,
            mock_answer(q, &sources),
            sources.iter().map(citation).collect(),
            format!("{} (mock)", svc.model),
            Usage { prompt_tokens: 0, completion_tokens: 0 },
        ));
    }

    let base = GatewayConfig::load().base();
    let model = config::load_models(&base)
        .into_iter()
        .find(|m| m.id == svc.model)
        .ok_or_else(|| ExtError::new("ERROR", 1, format!("ไม่พบการตั้งค่าโมเดล \"{}\" ของ service นี้", svc.model)))?;
    let key = secrets::require_key().map_err(map_err)?;
    let effort = (model.reasoning_effort_format == "chat-completions"
        && model.supports_reasoning_effort.iter().any(|e| e == &svc.effort))
        .then_some(svc.effort.as_str());

    // First-time ask with no clarifications: probe ask_user without blocking DocAsk UI.
    if clarifications.is_empty() && model.tool_calling {
        let probe = crate::clarify::start_messages(q, &sources);
        let tools = crate::clarify::tools_schema();
        if let Ok(reply) = llm::complete_tools(
            &model.url,
            &key,
            &model.id,
            effort,
            model.max_output_tokens.min(1500),
            &probe,
            &tools,
            crate::clarify::PER_CALL,
        )
        .await
        {
            for tc in reply.tool_calls {
                if tc.name != "ask_user" {
                    continue;
                }
                let (cq, choices) = crate::clarify::parse_ask(&tc.arguments);
                if cq.is_empty() {
                    continue;
                }
                return Ok(AskResult {
                    ok: true,
                    service: svc.name,
                    answer: String::new(),
                    citations: sources.iter().map(citation).collect(),
                    model: model.id,
                    usage: Usage { prompt_tokens: 0, completion_tokens: 0 },
                    needs_user: true,
                    clarify_question: Some(cq),
                    clarify_choices: choices,
                });
            }
        }
    }

    let mut messages = build_prompt(&svc, &sources, &[], None, q, false, None, None);
    crate::clarify::apply_to_prompt(&mut messages, clarifications);
    let req = llm::Request {
        url: &model.url,
        key: &key,
        model: &model.id,
        effort,
        max_tokens: model.max_output_tokens,
        messages: &messages,
    };
    let (text, pt, ct) = llm::complete_with_usage(&req, ASK_TIMEOUT).await.map_err(map_err)?;
    let text = if text.trim().is_empty() {
        "(Gateway ไม่ได้ส่งคำตอบกลับมา)".to_string()
    } else {
        text
    };
    Ok(ask_done(
        svc.name,
        text,
        sources.iter().map(citation).collect(),
        model.id,
        Usage { prompt_tokens: pt, completion_tokens: ct },
    ))
}

/// Continue after `ask_docs` returned `needs_user` — same as `ask_docs` with clarifications filled.
pub async fn answer_clarify(
    service: &str,
    q: &str,
    clarify_question: &str,
    answer: &str,
    top_k: Option<u32>,
    mock: bool,
) -> Result<AskResult, ExtError> {
    let pairs = vec![(clarify_question.to_string(), answer.to_string())];
    ask_docs(service, q, top_k, mock, &pairs).await
}

/// Write one `*.knowledge.md` into the service's knowledge folder (same path as the GUI button).
/// When DocAsk GUI is running (bound app handle), starts the same incremental indexer as the UI.
pub fn save_knowledge(
    service: &str,
    title: &str,
    markdown: &str,
    status: &str,
    date: Option<&str>,
    source_label: &str,
) -> Result<SaveKnowledgeResult, ExtError> {
    let settings = Settings::load();
    if !settings.external_mcp_write {
        return Err(ExtError::new(
            "WRITE_DISABLED",
            5,
            "ยังไม่อนุญาตให้โปรแกรมอื่นบันทึกความรู้ — เปิดที่ตั้งค่า › โปรแกรมอื่น ใน DocAsk",
        ));
    }
    let date = date.unwrap_or("").trim();
    let date = if date.is_empty() { today() } else { date.to_string() };
    let status = if status == "unverified" || status == "ยังไม่ยืนยัน" {
        "unverified"
    } else {
        "solved"
    };

    // Prefer the live GUI registry + indexer when BotAsk hits in-app MCP.
    if let Some(app) = APP.lock().clone() {
        let state = app.state::<AppState>();
        let list = state.services.lock().list();
        let svc = resolve_service(&list, service)?;
        reject_shared_write(&svc)?;
        let (svc, folders_changed) = state.services.lock().ensure_knowledge_dir(&svc.id).map_err(map_err)?;
        let path = knowledge::write_note(
            Path::new(&svc.knowledge_dir),
            title,
            status,
            &date,
            source_label,
            markdown,
        )
        .map_err(map_err)?;
        if folders_changed {
            state.watchers.watch(&svc);
        }
        state.indexer.start(app.clone(), svc.id.clone(), false);
        let _ = app.emit("services-changed", ());
        return Ok(SaveKnowledgeResult {
            ok: true,
            service: svc.name,
            path: path.to_string_lossy().into_owned(),
        });
    }

    // Headless CLI: write the note; index on next GUI open / reindex.
    let mut reg = ServiceRegistry::load();
    let list = reg.list();
    let svc = resolve_service(&list, service)?;
    reject_shared_write(&svc)?;
    let (svc, _) = reg.ensure_knowledge_dir(&svc.id).map_err(map_err)?;
    let path = knowledge::write_note(
        Path::new(&svc.knowledge_dir),
        title,
        status,
        &date,
        source_label,
        markdown,
    )
    .map_err(map_err)?;
    Ok(SaveKnowledgeResult {
        ok: true,
        service: svc.name,
        path: path.to_string_lossy().into_owned(),
    })
}

/// Draft knowledge notes from a transcript (BotAsk conversation text) using the Gateway.
pub async fn draft_knowledge(service: &str, transcript: &str, mock: bool) -> Result<DraftKnowledgeResult, ExtError> {
    let settings = Settings::load();
    if !settings.external_mcp_write {
        return Err(ExtError::new(
            "WRITE_DISABLED",
            5,
            "ยังไม่อนุญาตให้โปรแกรมอื่นบันทึกความรู้ — เปิดที่ตั้งค่า › โปรแกรมอื่น ใน DocAsk",
        ));
    }
    let services = ServiceRegistry::load().list();
    let svc = resolve_service(&services, service)?;
    reject_shared_write(&svc)?;
    let transcript = transcript.trim();
    if transcript.is_empty() {
        return Err(ExtError::new("INVALID", 2, "transcript ว่าง"));
    }
    // reuse the GUI's length cap by truncating the same way knowledge::transcript would for a huge paste
    let t: String = if transcript.chars().count() > 24_000 {
        transcript.chars().take(24_000).collect()
    } else {
        transcript.to_string()
    };

    let drafts = if mock {
        vec![DraftOut {
            title: format!("(mock) {}", svc.name),
            markdown: format!(
                "## ปัญหา / อาการ\n{t}\n\n## สาเหตุ\nไม่ระบุ\n\n## การตรวจสอบ\nไม่ระบุ\n\n## วิธีแก้ไข\nไม่ระบุ\n\n## เอกสารอ้างอิง\nไม่ระบุ\n"
            ),
        }]
    } else {
        let base = GatewayConfig::load().base();
        let model = config::load_models(&base)
            .into_iter()
            .find(|m| m.id == svc.model)
            .ok_or_else(|| ExtError::new("ERROR", 1, format!("ไม่พบการตั้งค่าโมเดล \"{}\"", svc.model)))?;
        let key = secrets::require_key().map_err(map_err)?;
        let effort = (model.reasoning_effort_format == "chat-completions"
            && model.supports_reasoning_effort.iter().any(|e| e == &svc.effort))
            .then_some(svc.effort.as_str());
        let req_messages = knowledge::draft_prompt(&t);
        let req = llm::Request {
            url: &model.url,
            key: &key,
            model: &model.id,
            effort,
            max_tokens: model.max_output_tokens.min(4096),
            messages: &req_messages,
        };
        let text = llm::complete_within(&req, ASK_TIMEOUT).await.map_err(map_err)?;
        knowledge::parse_drafts(&text, &svc.name)
            .into_iter()
            .map(|d| DraftOut { title: d.title, markdown: d.markdown })
            .collect()
    };

    Ok(DraftKnowledgeResult {
        ok: true,
        service: svc.name,
        drafts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::SourceRef;

    fn src(n: usize, path: &str, page: Option<u32>, score: f32) -> SourceRef {
        SourceRef {
            n,
            service_id: "hr".into(),
            service_name: "HR".into(),
            doc_path: path.into(),
            file_name: Path::new(path).file_name().unwrap().to_string_lossy().into_owned(),
            page,
            ord: 0,
            score,
            rerank_score: None,
            keyword: false,
            knowledge: false,
            web: false,
            text: "เนื้อหาตัวอย่าง".into(),
        }
    }

    #[test]
    fn resolves_service_by_id_or_name() {
        let all = vec![Service {
            id: "hr".into(),
            name: "ฝ่ายบุคคล".into(),
            code: "HR".into(),
            color: String::new(),
            folders: vec![],
            files: vec![],
            excluded: vec![],
            model: "godev1".into(),
            effort: "medium".into(),
            top_k: 5,
            system_prompt: String::new(),
            knowledge_dir: String::new(),
            shared: false,
            created_at: 0,
            updated_at: 0,
        }];
        assert_eq!(resolve_service(&all, "hr").unwrap().id, "hr");
        assert_eq!(resolve_service(&all, "ฝ่ายบุคคล").unwrap().id, "hr");
        assert_eq!(resolve_service(&all, "ไม่มี").unwrap_err().exit, 3);
        let shared = Service { shared: true, ..all[0].clone() };
        assert!(reject_shared_write(&all[0]).is_ok(), "local service may write");
        assert_eq!(
            reject_shared_write(&shared).unwrap_err().code,
            "UNSUPPORTED_SERVICE",
            "shared service: write blocked, read allowed elsewhere"
        );
    }

    #[test]
    fn mock_answer_cites_each_passage() {
        let s = vec![src(1, "a.pdf", None, 0.4), src(2, "b.pdf", None, 0.3)];
        let a = mock_answer("คำถาม", &s);
        assert!(a.contains("[1]") && a.contains("[2]"));
        assert!(mock_answer("x", &[]).contains("ไม่พบ"));
    }

    #[test]
    fn exit_codes_follow_the_spec() {
        assert_eq!(map_err(AppError::unreachable()).exit, 4);
        assert_eq!(map_err(AppError::no_key()).exit, 4);
        assert_eq!(map_err(AppError::from_status(404, "")).exit, 4);
        assert_eq!(map_err(AppError::new("index_missing", "x")).exit, 5);
        assert_eq!(map_err(AppError::new("db", "locked")).code, "INDEX_NOT_READY");
    }

    #[test]
    fn ask_result_json_uses_camel_case() {
        let v = serde_json::to_value(AskResult {
            ok: true,
            service: "Demo".into(),
            answer: String::new(),
            citations: vec![],
            model: "m".into(),
            usage: Usage { prompt_tokens: 0, completion_tokens: 0 },
            needs_user: true,
            clarify_question: Some("สิทธิลาแบบไหน?".into()),
            clarify_choices: vec!["ลาป่วย".into()],
        })
        .unwrap();
        assert!(v.get("needsUser").and_then(|x| x.as_bool()).unwrap());
        assert_eq!(v.get("clarifyQuestion").and_then(|x| x.as_str()), Some("สิทธิลาแบบไหน?"));
        assert!(v.get("clarifyChoices").is_some());
        assert!(v.get("needs_user").is_none());
        assert!(v.get("clarify_question").is_none());
    }
}
