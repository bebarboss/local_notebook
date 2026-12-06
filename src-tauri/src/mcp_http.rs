//! Localhost MCP HTTP for BotAsk / other agents — same shape as BotAsk's host-desktop-bridge:
//! `GET /health`, `GET|POST /mcp` (tools/list + tools/call), `POST /tools/<name>`.
//! Bind `127.0.0.1` only. Virtual Key never leaves Credential Manager.

use crate::config::Settings;
use crate::external::{self, ExtError};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::SocketAddr;
use tokio::net::TcpListener;

pub const DEFAULT_PORT: u16 = 8790;

type BoxBody = Full<Bytes>;

fn json_response(status: StatusCode, body: Value) -> Response<BoxBody> {
    let bytes = Bytes::from(body.to_string());
    Response::builder()
        .status(status)
        .header("content-type", "application/json; charset=utf-8")
        .header("access-control-allow-origin", "*")
        .header("access-control-allow-methods", "GET, POST, OPTIONS")
        .header("access-control-allow-headers", "content-type")
        .body(Full::new(bytes))
        .unwrap()
}

fn tools_catalogue(write: bool) -> Vec<Value> {
    let mut tools = vec![
        json!({
            "name": "list_services",
            "description": "List DocAsk services (document collections): id, name, document count, last indexed.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "search_docs",
            "description": "Search a DocAsk service index and return ranked passages with file/page/score/text. Prefer this over ask_docs when you will reason yourself.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string", "description": "Service id or name" },
                    "q": { "type": "string", "description": "Search query" },
                    "top_k": { "type": "integer", "minimum": 1, "maximum": 30 }
                },
                "required": ["service", "q"]
            }
        }),
        json!({
            "name": "ask_docs",
            "description": "Search a DocAsk service and answer with citations (key stays in DocAsk). If the result has needsUser=true, ask the person clarifyQuestion (or clarifyChoices) then call answer_clarify — do not invent the answer.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string" },
                    "q": { "type": "string" },
                    "top_k": { "type": "integer", "minimum": 1, "maximum": 30 },
                    "mock": { "type": "boolean", "description": "Offline mock answer (tests)" },
                    "clarifications": {
                        "type": "array",
                        "description": "Prior ask_user Q&A pairs so DocAsk can answer without needsUser",
                        "items": {
                            "type": "object",
                            "properties": {
                                "question": { "type": "string" },
                                "answer": { "type": "string" }
                            },
                            "required": ["question", "answer"]
                        }
                    }
                },
                "required": ["service", "q"]
            }
        }),
        json!({
            "name": "answer_clarify",
            "description": "After ask_docs returned needsUser, send the person's answer (choice label or free text) to get the final cited answer.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string" },
                    "q": { "type": "string", "description": "Original user question from ask_docs" },
                    "clarify_question": { "type": "string", "description": "The clarifyQuestion from ask_docs" },
                    "answer": { "type": "string", "description": "What the person chose or typed" },
                    "top_k": { "type": "integer", "minimum": 1, "maximum": 30 },
                    "mock": { "type": "boolean" }
                },
                "required": ["service", "q", "clarify_question", "answer"]
            }
        }),
    ];
    if write {
        tools.push(json!({
            "name": "save_knowledge",
            "description": "Save a knowledge note (*.knowledge.md) into a DocAsk service folder — same as DocAsk's \"บันทึกเป็นความรู้\". Requires write enabled in DocAsk Settings › โปรแกรมอื่น.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string" },
                    "title": { "type": "string" },
                    "markdown": { "type": "string", "description": "Note body (problem / fix sections)" },
                    "status": { "type": "string", "enum": ["solved", "unverified"], "default": "solved" },
                    "date": { "type": "string", "description": "YYYY-MM-DD; default today" }
                },
                "required": ["service", "title", "markdown"]
            }
        }));
        tools.push(json!({
            "name": "draft_knowledge",
            "description": "Draft knowledge note(s) from a conversation transcript (BotAsk chat text). Returns drafts — call save_knowledge after the user confirms.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string" },
                    "transcript": { "type": "string" },
                    "mock": { "type": "boolean" }
                },
                "required": ["service", "transcript"]
            }
        }));
    }
    tools
}

fn err_json(e: &ExtError) -> Value {
    json!({ "ok": false, "code": e.code, "message": e.message })
}

fn require_external_enabled() -> Result<(), ExtError> {
    let s = Settings::load();
    if !s.external_mcp {
        return Err(ExtError::new(
            "DISABLED",
            5,
            "ยังไม่เปิดให้โปรแกรมอื่นเข้าถึง — เปิดที่ตั้งค่า › โปรแกรมอื่น ใน DocAsk",
        ));
    }
    Ok(())
}

async fn invoke_tool(name: &str, args: &Value) -> Result<Value, ExtError> {
    require_external_enabled()?;
    let write = Settings::load().external_mcp_write;
    match name {
        "list_services" => {
            let r = external::list_services()?;
            Ok(serde_json::to_value(r).unwrap_or(json!({})))
        }
        "search_docs" => {
            let service = args.get("service").and_then(|v| v.as_str()).unwrap_or("");
            let q = args.get("q").and_then(|v| v.as_str()).unwrap_or("");
            if service.is_empty() || q.is_empty() {
                return Err(ExtError::new("INVALID", 2, "ต้องมี service และ q"));
            }
            let top_k = args.get("top_k").and_then(|v| v.as_u64()).map(|n| n as u32);
            let r = external::search_docs(service, q, top_k).await?;
            Ok(serde_json::to_value(r).unwrap_or(json!({})))
        }
        "ask_docs" => {
            let service = args.get("service").and_then(|v| v.as_str()).unwrap_or("");
            let q = args.get("q").and_then(|v| v.as_str()).unwrap_or("");
            if service.is_empty() || q.is_empty() {
                return Err(ExtError::new("INVALID", 2, "ต้องมี service และ q"));
            }
            let top_k = args.get("top_k").and_then(|v| v.as_u64()).map(|n| n as u32);
            let mock = args.get("mock").and_then(|v| v.as_bool()).unwrap_or(false);
            let clarifications: Vec<(String, String)> = args
                .get("clarifications")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let question = item.get("question")?.as_str()?.to_string();
                            let answer = item.get("answer")?.as_str()?.to_string();
                            Some((question, answer))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let r = external::ask_docs(service, q, top_k, mock, &clarifications).await?;
            Ok(serde_json::to_value(r).unwrap_or(json!({})))
        }
        "answer_clarify" => {
            let service = args.get("service").and_then(|v| v.as_str()).unwrap_or("");
            let q = args.get("q").and_then(|v| v.as_str()).unwrap_or("");
            let cq = args
                .get("clarify_question")
                .or_else(|| args.get("clarifyQuestion"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let answer = args.get("answer").and_then(|v| v.as_str()).unwrap_or("");
            if service.is_empty() || q.is_empty() || cq.is_empty() || answer.is_empty() {
                return Err(ExtError::new(
                    "INVALID",
                    2,
                    "ต้องมี service, q, clarify_question และ answer",
                ));
            }
            let top_k = args.get("top_k").and_then(|v| v.as_u64()).map(|n| n as u32);
            let mock = args.get("mock").and_then(|v| v.as_bool()).unwrap_or(false);
            let r = external::answer_clarify(service, q, cq, answer, top_k, mock).await?;
            Ok(serde_json::to_value(r).unwrap_or(json!({})))
        }
        "save_knowledge" => {
            if !write {
                return Err(ExtError::new("WRITE_DISABLED", 5, "ยังไม่อนุญาตให้บันทึกความรู้จากโปรแกรมอื่น"));
            }
            let service = args.get("service").and_then(|v| v.as_str()).unwrap_or("");
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let markdown = args.get("markdown").and_then(|v| v.as_str()).unwrap_or("");
            let status = args.get("status").and_then(|v| v.as_str()).unwrap_or("solved");
            let date = args.get("date").and_then(|v| v.as_str());
            let r = external::save_knowledge(service, title, markdown, status, date, "BotAsk")?;
            Ok(serde_json::to_value(r).unwrap_or(json!({})))
        }
        "draft_knowledge" => {
            if !write {
                return Err(ExtError::new("WRITE_DISABLED", 5, "ยังไม่อนุญาตให้บันทึกความรู้จากโปรแกรมอื่น"));
            }
            let service = args.get("service").and_then(|v| v.as_str()).unwrap_or("");
            let transcript = args.get("transcript").and_then(|v| v.as_str()).unwrap_or("");
            let mock = args.get("mock").and_then(|v| v.as_bool()).unwrap_or(false);
            let r = external::draft_knowledge(service, transcript, mock).await?;
            Ok(serde_json::to_value(r).unwrap_or(json!({})))
        }
        _ => Err(ExtError::new("UNKNOWN_TOOL", 2, format!("ไม่รู้จัก tool: {name}"))),
    }
}

async fn handle(req: Request<Incoming>) -> Result<Response<BoxBody>, Infallible> {
    let method = req.method().clone();
    let path = req.uri().path().to_string();

    if method == Method::OPTIONS {
        return Ok(Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header("access-control-allow-origin", "*")
            .header("access-control-allow-methods", "GET, POST, OPTIONS")
            .header("access-control-allow-headers", "content-type")
            .body(Full::new(Bytes::new()))
            .unwrap());
    }

    let settings = Settings::load();
    let write = settings.external_mcp_write;
    let enabled = settings.external_mcp;

    if path == "/health" {
        return Ok(json_response(
            StatusCode::OK,
            json!({
                "ok": true,
                "service": "docask-mcp",
                "mode": "knowledge",
                "ready": enabled,
                "write": write && enabled,
                "mcpUrl": format!("http://127.0.0.1:{DEFAULT_PORT}/mcp"),
            }),
        ));
    }

    if (path == "/mcp" || path == "/v1/tools") && (method == Method::GET || method == Method::HEAD) {
        return Ok(json_response(
            StatusCode::OK,
            json!({
                "ok": true,
                "ready": enabled,
                "write": write && enabled,
                "message": if enabled {
                    "DocAsk knowledge tools. Add this URL under BotAsk → Connections → Your own MCP servers."
                } else {
                    "Enable in DocAsk Settings › โปรแกรมอื่น (MCP starts with the app)."
                },
                "tools": tools_catalogue(write && enabled),
            }),
        ));
    }

    // POST /tools/<name>
    if method == Method::POST && path.starts_with("/tools/") {
        let name = path.trim_start_matches("/tools/");
        let body = match read_json(req).await {
            Ok(v) => v,
            Err(e) => return Ok(json_response(StatusCode::BAD_REQUEST, json!({ "ok": false, "message": e }))),
        };
        return Ok(match invoke_tool(name, &body).await {
            Ok(result) => json_response(StatusCode::OK, json!({ "ok": true, "tool": name, "result": result })),
            Err(e) => json_response(StatusCode::BAD_REQUEST, json!({ "ok": false, "tool": name, "error": err_json(&e) })),
        });
    }

    // POST /mcp — JSON-RPC tools/list | tools/call
    if path == "/mcp" && method == Method::POST {
        let body = match read_json(req).await {
            Ok(v) => v,
            Err(e) => {
                return Ok(json_response(
                    StatusCode::BAD_REQUEST,
                    json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e } }),
                ));
            }
        };
        let id = body.get("id").cloned().unwrap_or(Value::Null);
        let method_name = body.get("method").and_then(|m| m.as_str()).unwrap_or("");
        match method_name {
            "tools/list" => {
                let tools: Vec<Value> = tools_catalogue(write && enabled)
                    .into_iter()
                    .map(|t| {
                        json!({
                            "name": t["name"],
                            "description": t["description"],
                            "inputSchema": t["inputSchema"]
                        })
                    })
                    .collect();
                return Ok(json_response(StatusCode::OK, json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": tools } })));
            }
            "tools/call" => {
                let name = body.pointer("/params/name").and_then(|v| v.as_str()).unwrap_or("");
                let args = body.pointer("/params/arguments").cloned().unwrap_or(json!({}));
                return Ok(match invoke_tool(name, &args).await {
                    Ok(result) => json_response(
                        StatusCode::OK,
                        json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": { "content": [{ "type": "text", "text": result.to_string() }] }
                        }),
                    ),
                    Err(e) => json_response(
                        StatusCode::OK,
                        json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": { "code": -32000, "message": e.message, "data": { "code": e.code } }
                        }),
                    ),
                });
            }
            _ => {
                return Ok(json_response(
                    StatusCode::OK,
                    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "Method not found" } }),
                ));
            }
        }
    }

    Ok(json_response(StatusCode::NOT_FOUND, json!({ "error": "not_found" })))
}

async fn read_json(req: Request<Incoming>) -> Result<Value, String> {
    let bytes = req
        .into_body()
        .collect()
        .await
        .map_err(|e| e.to_string())?
        .to_bytes();
    if bytes.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

async fn accept_loop(listener: TcpListener) {
    loop {
        let (stream, _) = match listener.accept().await {
            Ok(s) => s,
            Err(e) => {
                log::warn!("mcp accept: {e}");
                continue;
            }
        };
        let io = TokioIo::new(stream);
        tokio::spawn(async move {
            let svc = service_fn(handle);
            if let Err(e) = http1::Builder::new().serve_connection(io, svc).await {
                if !e.to_string().contains("connection reset") {
                    log::debug!("mcp http: {e}");
                }
            }
        });
    }
}

/// Block forever serving MCP on `127.0.0.1:port`. Returns process exit code on bind failure.
pub async fn serve(port: u16) -> i32 {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("docask-cli: bind {addr} ไม่ได้: {e}");
            return 1;
        }
    };
    let settings = Settings::load();
    eprintln!(
        "docask-cli: MCP listening on http://127.0.0.1:{port}/mcp  external={} write={}",
        settings.external_mcp, settings.external_mcp_write
    );
    eprintln!("เพิ่ม URL นี้ใน BotAsk → Connections → Your own MCP servers");
    accept_loop(listener).await;
    0
}

/// Join handle for the in-app MCP task (GUI). `None` when not listening.
static MCP_TASK: parking_lot::Mutex<Option<tauri::async_runtime::JoinHandle<()>>> =
    parking_lot::Mutex::new(None);

/// Start or stop the localhost MCP to match Settings › โปรแกรมอื่น (`external_mcp`).
/// Safe to call repeatedly from setup and `save_settings`.
pub fn ensure_running(enabled: bool) {
    let mut slot = MCP_TASK.lock();
    if !enabled {
        if let Some(h) = slot.take() {
            h.abort();
            log::info!("mcp: stopped (external access off)");
        }
        return;
    }
    if slot.is_some() {
        return;
    }
    let handle = tauri::async_runtime::spawn(async move {
        let addr = SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT));
        match TcpListener::bind(addr).await {
            Ok(listener) => {
                log::info!("mcp: listening on http://127.0.0.1:{DEFAULT_PORT}/mcp");
                accept_loop(listener).await;
            }
            Err(e) => log::warn!("mcp: bind {addr} failed: {e} (is docask-cli serve already running?)"),
        }
    });
    *slot = Some(handle);
}
