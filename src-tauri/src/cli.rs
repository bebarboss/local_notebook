//! `docask-cli` — console companion for other programs (BotAsk) and `serve` for localhost MCP HTTP.
//! Logic lives in `external` / `mcp_http` so the GUI and CLI share one path.

use crate::external::{self, ExtError};
use crate::mcp_http::{self, DEFAULT_PORT};
use clap::{Parser, Subcommand};
use serde::Serialize;
use std::io::Write;

#[derive(Parser, Debug)]
#[command(name = "docask-cli", version, about = "DocAsk CLI — ค้น/ถาม/บันทึกความรู้ และ MCP สำหรับโปรแกรมอื่น")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// รายการ service: id, ชื่อ, จำนวนเอกสาร, เวลา index ล่าสุด
    Services {
        #[arg(long)]
        json: bool,
    },
    /// ค้นเอกสารอย่างเดียว ไม่เรียก LLM ตอบ
    Search {
        #[arg(long)]
        service: String,
        #[arg(long)]
        q: String,
        #[arg(long = "top-k")]
        top_k: Option<u32>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        mock: bool,
    },
    /// ค้น + ให้ LLM ตอบพร้อมอ้างอิง (อาจคืน needs_user ให้เรียก answer-clarify ต่อ)
    Ask {
        #[arg(long)]
        service: String,
        #[arg(long)]
        q: String,
        #[arg(long = "top-k")]
        top_k: Option<u32>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        mock: bool,
        /// คำถาม clarify ก่อนหน้า (คู่กับ --clarify-answer) เพื่อข้าม needs_user
        #[arg(long = "clarify-question")]
        clarify_question: Option<String>,
        #[arg(long = "clarify-answer")]
        clarify_answer: Option<String>,
    },
    /// ตอบ clarify หลัง ask คืน needs_user (เทียบเท่า ask พร้อม --clarify-*)
    AnswerClarify {
        #[arg(long)]
        service: String,
        #[arg(long)]
        q: String,
        #[arg(long = "clarify-question")]
        clarify_question: String,
        #[arg(long)]
        answer: String,
        #[arg(long = "top-k")]
        top_k: Option<u32>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        mock: bool,
    },
    /// บันทึกความรู้เป็นไฟล์ .knowledge.md (ต้องเปิดอนุญาตเขียนในตั้งค่า)
    SaveKnowledge {
        #[arg(long)]
        service: String,
        #[arg(long)]
        title: String,
        /// เนื้อหา markdown ของบันทึก (หรือส่งทาง stdin ถ้าไม่ใส่)
        #[arg(long)]
        markdown: Option<String>,
        #[arg(long, default_value = "solved")]
        status: String,
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// เปิด MCP HTTP บน 127.0.0.1 ให้ BotAsk / agent อื่นต่อ (Ctrl+C หยุด)
    Serve {
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
    },
}

#[derive(Serialize)]
struct ErrOut<'a> {
    ok: bool,
    code: &'a str,
    message: &'a str,
}

fn print_json<T: Serialize>(v: &T) {
    let s = serde_json::to_string(v).unwrap_or_else(|_| r#"{"ok":false,"code":"ERROR","message":"serialize"}"#.into());
    let out = std::io::stdout();
    let mut lock = out.lock();
    let _ = lock.write_all(s.as_bytes());
    let _ = lock.write_all(b"\n");
    let _ = lock.flush();
}

fn emit_error(e: &ExtError) {
    print_json(&ErrOut { ok: false, code: e.code, message: &e.message });
    eprintln!("docask-cli: [{}] {}", e.code, e.message);
}

fn cmd_services(json: bool) -> Result<(), ExtError> {
    let out = external::list_services()?;
    if json {
        print_json(&out);
    } else if out.services.is_empty() {
        println!("ยังไม่มี service");
    } else {
        for s in &out.services {
            let kind = if s.shared { " [ทีม]" } else { "" };
            println!("{:<14} {}{}  — {} เอกสาร", s.id, s.name, kind, s.documents);
        }
    }
    Ok(())
}

async fn cmd_search(service: &str, q: &str, top_k: Option<u32>, json: bool) -> Result<(), ExtError> {
    let out = external::search_docs(service, q, top_k).await?;
    if json {
        print_json(&out);
    } else {
        println!("ค้น \"{}\" ใน {} ({}) — {} ท่อน", q, out.service, out.embedding_source, out.passages.len());
        for p in &out.passages {
            let page = p.page.map(|n| format!(" น.{n}")).unwrap_or_default();
            println!("[{}] {}{}  ({:.3})", p.n, p.file, page, p.score);
        }
    }
    Ok(())
}

async fn cmd_ask(
    service: &str,
    q: &str,
    top_k: Option<u32>,
    json: bool,
    mock: bool,
    clarify_question: Option<&str>,
    clarify_answer: Option<&str>,
) -> Result<(), ExtError> {
    let pairs: Vec<(String, String)> = match (clarify_question, clarify_answer) {
        (Some(cq), Some(ca)) if !cq.trim().is_empty() && !ca.trim().is_empty() => {
            vec![(cq.to_string(), ca.to_string())]
        }
        (None, None) => Vec::new(),
        _ => {
            return Err(ExtError::new(
                "INVALID",
                2,
                "ต้องใส่ทั้ง --clarify-question และ --clarify-answer หรือไม่ใส่เลย",
            ));
        }
    };
    let out = external::ask_docs(service, q, top_k, mock, &pairs).await?;
    print_ask(&out, json);
    Ok(())
}

async fn cmd_answer_clarify(
    service: &str,
    q: &str,
    clarify_question: &str,
    answer: &str,
    top_k: Option<u32>,
    json: bool,
    mock: bool,
) -> Result<(), ExtError> {
    let out = external::answer_clarify(service, q, clarify_question, answer, top_k, mock).await?;
    print_ask(&out, json);
    Ok(())
}

fn print_ask(out: &external::AskResult, json: bool) {
    if json {
        print_json(out);
        return;
    }
    if out.needs_user {
        println!("ต้องการข้อมูลเพิ่มจากผู้ใช้:");
        if let Some(cq) = &out.clarify_question {
            println!("  คำถาม: {cq}");
        }
        if !out.clarify_choices.is_empty() {
            println!("  ตัวเลือก: {}", out.clarify_choices.join(" | "));
        }
        println!("ตอบด้วย: docask-cli answer-clarify --service … --q … --clarify-question \"…\" --answer \"…\"");
        return;
    }
    println!("{}\n", out.answer);
    for c in &out.citations {
        let page = c.page.map(|n| format!(" น.{n}")).unwrap_or_default();
        println!("[{}] {}{}", c.n, c.file, page);
    }
}

fn cmd_save_knowledge(
    service: &str,
    title: &str,
    markdown: Option<String>,
    status: &str,
    date: Option<String>,
    json: bool,
) -> Result<(), ExtError> {
    let body = match markdown {
        Some(m) if !m.trim().is_empty() => m,
        _ => {
            let mut buf = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf)
                .map_err(|e| ExtError::new("IO", 1, format!("อ่าน stdin ไม่ได้: {e}")))?;
            if buf.trim().is_empty() {
                return Err(ExtError::new("INVALID", 2, "ใส่ --markdown หรือส่งเนื้อหาทาง stdin"));
            }
            buf
        }
    };
    let out = external::save_knowledge(service, title, &body, status, date.as_deref(), "docask-cli")?;
    if json {
        print_json(&out);
    } else {
        println!("บันทึกแล้ว: {}", out.path);
    }
    Ok(())
}

async fn run(cli: Cli) -> i32 {
    match cli.cmd {
        Cmd::Serve { port } => mcp_http::serve(port).await,
        other => {
            let result = match other {
                Cmd::Services { json } => cmd_services(json),
                Cmd::Search { service, q, top_k, json, mock: _ } => cmd_search(&service, &q, top_k, json).await,
                Cmd::Ask {
                    service,
                    q,
                    top_k,
                    json,
                    mock,
                    clarify_question,
                    clarify_answer,
                } => {
                    cmd_ask(
                        &service,
                        &q,
                        top_k,
                        json,
                        mock,
                        clarify_question.as_deref(),
                        clarify_answer.as_deref(),
                    )
                    .await
                }
                Cmd::AnswerClarify {
                    service,
                    q,
                    clarify_question,
                    answer,
                    top_k,
                    json,
                    mock,
                } => {
                    cmd_answer_clarify(&service, &q, &clarify_question, &answer, top_k, json, mock).await
                }
                Cmd::SaveKnowledge { service, title, markdown, status, date, json } => {
                    cmd_save_knowledge(&service, &title, markdown, &status, date, json)
                }
                Cmd::Serve { .. } => unreachable!(),
            };
            match result {
                Ok(()) => 0,
                Err(e) => {
                    emit_error(&e);
                    e.exit
                }
            }
        }
    }
}

#[cfg(windows)]
fn set_utf8_console() {
    use windows::Win32::System::Console::{SetConsoleCP, SetConsoleOutputCP};
    unsafe {
        let _ = SetConsoleOutputCP(65001);
        let _ = SetConsoleCP(65001);
    }
}

pub fn main() -> i32 {
    #[cfg(windows)]
    set_utf8_console();
    let cli = Cli::parse();
    tauri::async_runtime::block_on(run(cli))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_subcommand() {
        assert!(matches!(Cli::try_parse_from(["docask-cli", "services", "--json"]).unwrap().cmd, Cmd::Services { json: true }));
        let s = Cli::try_parse_from(["docask-cli", "search", "--service", "hr", "--q", "ลาป่วย", "--top-k", "8", "--json"]).unwrap();
        match s.cmd {
            Cmd::Search { service, q, top_k, json, mock } => {
                assert_eq!((service.as_str(), q.as_str(), top_k, json, mock), ("hr", "ลาป่วย", Some(8), true, false));
            }
            _ => panic!("expected search"),
        }
        assert!(matches!(
            Cli::try_parse_from(["docask-cli", "ask", "--service", "POS", "--q", "x", "--mock"]).unwrap().cmd,
            Cmd::Ask { mock: true, .. }
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "docask-cli",
                "answer-clarify",
                "--service",
                "hr",
                "--q",
                "สิทธิลา",
                "--clarify-question",
                "ประเภทไหน",
                "--answer",
                "ลาป่วย",
                "--json"
            ])
            .unwrap()
            .cmd,
            Cmd::AnswerClarify { json: true, .. }
        ));
        assert!(matches!(
            Cli::try_parse_from(["docask-cli", "serve", "--port", "8790"]).unwrap().cmd,
            Cmd::Serve { port: 8790 }
        ));
        assert!(matches!(
            Cli::try_parse_from(["docask-cli", "save-knowledge", "--service", "hr", "--title", "t", "--markdown", "body"]).unwrap().cmd,
            Cmd::SaveKnowledge { .. }
        ));
    }

    #[test]
    fn bad_arguments_are_rejected() {
        assert!(Cli::try_parse_from(["docask-cli", "search", "--service", "hr"]).is_err());
        assert!(Cli::try_parse_from(["docask-cli", "frobnicate"]).is_err());
        assert!(Cli::try_parse_from(["docask-cli"]).is_err());
    }
}
