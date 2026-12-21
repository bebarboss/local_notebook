//! Paths, settings, gateway config and models.json (no secrets in any of these files).

use crate::errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const GROUP_NAME: &str = "Gosoft Agent Gateway";
pub const OPENAI_GATEWAY_URL: &str = "https://api.openai.com";
pub const ANTHROPIC_GATEWAY_URL: &str = "https://api.anthropic.com";
pub const GOOGLE_GATEWAY_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
pub const XAI_GATEWAY_URL: &str = "https://api.x.ai";
pub const TRUSTEDROUTER_GATEWAY_URL: &str = "https://api.trustedrouter.com";
pub const PRIVATEMODE_GATEWAY_URL: &str = "https://proxyless-api.privatemode.ai";
/// Placeholder — user replaces ACCOUNT_ID / GATEWAY_ID (Cloudflare AI Gateway OpenAI-compat).
pub const CLOUDFLARE_GATEWAY_URL: &str =
    "https://gateway.ai.cloudflare.com/v1/ACCOUNT_ID/GATEWAY_ID/compat";
pub const API_TYPE: &str = "Chat Completions";
pub const PROVIDER_GOSOFT: &str = "gosoft";
pub const PROVIDER_OPENAI: &str = "openai";
pub const PROVIDER_ANTHROPIC: &str = "anthropic";
pub const PROVIDER_GOOGLE: &str = "google";
pub const PROVIDER_XAI: &str = "xai";
pub const PROVIDER_CLOUDFLARE: &str = "cloudflare";
pub const PROVIDER_TRUSTEDROUTER: &str = "trustedrouter";
pub const PROVIDER_PRIVATEMODE: &str = "privatemode";
pub const PROVIDER_COMPATIBLE: &str = "openai-compatible";
/// Company models whose limits come from the Gateway guide (`/v1/models` returns names only).
/// The list of models itself always comes from the connected provider.
const GUIDE_MODEL_IDS: [&str; 6] = ["godev1", "godev2", "godev3", "gothink1", "gothink2", "gothink3"];

/// One row in Setup / Settings › เลือก Provider (same catalogue idea as BotAsk).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderOption {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub default_url: String,
    /// URL is fixed for public providers; the user types it for the company Gateway,
    /// openai-compatible and Cloudflare (gateway path).
    pub url_locked: bool,
}

pub fn provider_catalogue() -> Vec<ProviderOption> {
    vec![
        ProviderOption {
            id: PROVIDER_GOSOFT.into(),
            name: GROUP_NAME.into(),
            summary: "ใส่ Gateway URL และ Virtual Key ที่ได้จาก Admin · ใช้ผ่าน VPN บริษัท".into(),
            default_url: String::new(),
            url_locked: false,
        },
        ProviderOption {
            id: PROVIDER_OPENAI.into(),
            name: "OpenAI".into(),
            summary: "ใช้ OpenAI API key (DocAsk ไม่รองรับ ChatGPT plan sign-in)".into(),
            default_url: OPENAI_GATEWAY_URL.into(),
            url_locked: true,
        },
        ProviderOption {
            id: PROVIDER_ANTHROPIC.into(),
            name: "Anthropic".into(),
            summary: "เข้าสู่ระบบด้วย Claude plan หรือใส่ Anthropic API key".into(),
            default_url: ANTHROPIC_GATEWAY_URL.into(),
            url_locked: true,
        },
        ProviderOption {
            id: PROVIDER_GOOGLE.into(),
            name: "Google Gemini".into(),
            summary: "ใช้ Google AI Studio key สำหรับ Gemini API".into(),
            default_url: GOOGLE_GATEWAY_URL.into(),
            url_locked: true,
        },
        ProviderOption {
            id: PROVIDER_XAI.into(),
            name: "xAI".into(),
            summary: "ใช้ xAI API key สำหรับ Grok".into(),
            default_url: XAI_GATEWAY_URL.into(),
            url_locked: true,
        },
        ProviderOption {
            id: PROVIDER_CLOUDFLARE.into(),
            name: "Cloudflare".into(),
            summary: "ใส่ URL ของ AI Gateway (compat) + API token — ไม่มี OAuth ใน DocAsk".into(),
            default_url: CLOUDFLARE_GATEWAY_URL.into(),
            url_locked: false,
        },
        ProviderOption {
            id: PROVIDER_TRUSTEDROUTER.into(),
            name: "TrustedRouter".into(),
            summary: "ใช้ TrustedRouter API key สำหรับโมเดลจากหลาย provider".into(),
            default_url: TRUSTEDROUTER_GATEWAY_URL.into(),
            url_locked: true,
        },
        ProviderOption {
            id: PROVIDER_PRIVATEMODE.into(),
            name: "Privatemode".into(),
            summary: "ใช้ Privatemode API key สำหรับโมเดลบน confidential computing".into(),
            default_url: PRIVATEMODE_GATEWAY_URL.into(),
            url_locked: true,
        },
        ProviderOption {
            id: PROVIDER_COMPATIBLE.into(),
            name: "Any OpenAI-compatible endpoint".into(),
            summary: "Azure, Bedrock, Mistral, DeepSeek, Ollama, vLLM หรือ endpoint ของคุณ".into(),
            default_url: "https://".into(),
            url_locked: false,
        },
    ]
}

pub fn normalize_provider_id(id: &str) -> String {
    match id.trim() {
        PROVIDER_OPENAI => PROVIDER_OPENAI.into(),
        PROVIDER_ANTHROPIC => PROVIDER_ANTHROPIC.into(),
        PROVIDER_GOOGLE => PROVIDER_GOOGLE.into(),
        PROVIDER_XAI => PROVIDER_XAI.into(),
        PROVIDER_CLOUDFLARE => PROVIDER_CLOUDFLARE.into(),
        PROVIDER_TRUSTEDROUTER => PROVIDER_TRUSTEDROUTER.into(),
        PROVIDER_PRIVATEMODE => PROVIDER_PRIVATEMODE.into(),
        PROVIDER_COMPATIBLE => PROVIDER_COMPATIBLE.into(),
        _ => PROVIDER_GOSOFT.into(),
    }
}

pub fn provider_display_name(id: &str) -> &'static str {
    match normalize_provider_id(id).as_str() {
        PROVIDER_OPENAI => "OpenAI",
        PROVIDER_ANTHROPIC => "Anthropic",
        PROVIDER_GOOGLE => "Google Gemini",
        PROVIDER_XAI => "xAI",
        PROVIDER_CLOUDFLARE => "Cloudflare",
        PROVIDER_TRUSTEDROUTER => "TrustedRouter",
        PROVIDER_PRIVATEMODE => "Privatemode",
        PROVIDER_COMPATIBLE => "OpenAI-compatible",
        _ => GROUP_NAME,
    }
}

pub fn provider_default_url(id: &str) -> &'static str {
    match normalize_provider_id(id).as_str() {
        PROVIDER_OPENAI => OPENAI_GATEWAY_URL,
        PROVIDER_ANTHROPIC => ANTHROPIC_GATEWAY_URL,
        PROVIDER_GOOGLE => GOOGLE_GATEWAY_URL,
        PROVIDER_XAI => XAI_GATEWAY_URL,
        PROVIDER_CLOUDFLARE => CLOUDFLARE_GATEWAY_URL,
        PROVIDER_TRUSTEDROUTER => TRUSTEDROUTER_GATEWAY_URL,
        PROVIDER_PRIVATEMODE => PRIVATEMODE_GATEWAY_URL,
        // company Gateway / openai-compatible: the user types the URL
        _ => "",
    }
}

/// `%APPDATA%\DocAsk` (override with DOCASK_DATA_DIR for tests/portable use).
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("DOCASK_DATA_DIR") {
        return PathBuf::from(p);
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("DocAsk")
}

pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> AppResult<Option<T>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Atomic write (tmp + rename) so a crash never leaves half a config file.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub user_name: String,
    pub setup_done: bool,
    pub history_turns: u32,
    pub auto_delete_days: u32,
    pub top_k: u32,
    pub threshold: f32,
    pub chunk_size: usize,
    pub chunk_overlap: usize,
    pub embedding_model: String,
    /// search the team database on the embedding server and sync local indexes up (team.rs)
    pub team_server: bool,
    pub last_service_id: Option<String>,
    /// latest.json URL for in-app updates (empty = updates off)
    pub update_url: String,
    pub auto_check_update: bool,
    /// OCR pictures, scanned PDF pages and image files
    pub ocr_enabled: bool,
    /// keep pictures from documents and show them with answers
    pub keep_images: bool,
    /// re-order search hits with the reranker model (when it is downloaded)
    pub rerank: bool,
    /// also search by exact words (trigram keyword index) and fuse with vector search
    pub hybrid: bool,
    /// how hard indexing may work the CPU: "light" | "normal" | "fast"
    pub index_load: String,
    /// UI font: "looped" (Thai with loops, easiest to read) | "sarabun" | "plex" | "system"
    pub font: String,
    /// text size: "s" | "m" | "l" | "xl"
    pub text_size: String,
    /// when Windows starts DocAsk at sign-in, stay in the tray instead of opening the window
    pub start_hidden: bool,
    /// after a knowledge note is saved, look for a note of the same problem (knowledge.rs)
    pub knowledge_dup_check: bool,
    /// how alike two notes must be (cosine of their first chunks) to be called the same
    pub knowledge_dup_threshold: f32,
    /// coding mode: extra command prefixes the agent may run, on top of the ones auto-detected from
    /// the project (e.g. "cargo test", "npm run build"). Each is matched by leading tokens.
    pub code_commands: Vec<String>,
    /// allow `docask-cli serve` / MCP on localhost to list/search/ask this PC's DocAsk indexes
    #[serde(default)]
    pub external_mcp: bool,
    /// allow external MCP/CLI to write `*.knowledge.md` into a service (requires `external_mcp`)
    #[serde(default)]
    pub external_mcp_write: bool,
}

/// The server that came with this build, else bge-m3 on this PC.
fn default_embedding() -> String {
    // the built-in server once this PC has its token, else bge-m3 here
    if crate::embed_server::configured() {
        format!("{}bge-m3", crate::embed_server::PREFIX)
    } else {
        crate::embed::ModelId::BgeM3.as_str().to_string()
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            user_name: std::env::var("USERNAME").unwrap_or_default(),
            setup_done: false,
            history_turns: 20,
            auto_delete_days: 0,
            top_k: 5,
            threshold: 0.3,
            chunk_size: 1000,
            chunk_overlap: 150,
            // "bge-m3" on this PC, or "server:<model>" / "gateway:<model>" (Settings › Embedding)
            embedding_model: default_embedding(),
            team_server: false,
            last_service_id: None,
            update_url: crate::updater::DEFAULT_UPDATE_URL.to_string(),
            auto_check_update: true,
            ocr_enabled: true,
            keep_images: true,
            rerank: true,
            hybrid: true,
            index_load: "normal".into(),
            font: "looped".into(),
            text_size: "m".into(),
            start_hidden: true,
            knowledge_dup_check: true,
            knowledge_dup_threshold: 0.85,
            code_commands: Vec::new(),
            external_mcp: false,
            external_mcp_write: false,
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        data_dir().join("settings.json")
    }
    pub fn load() -> Settings {
        read_json::<Settings>(&Self::path()).ok().flatten().unwrap_or_default().sanitize()
    }
    pub fn save(&self) -> AppResult<()> {
        write_json(&Self::path(), self)
    }
    pub fn sanitize(mut self) -> Self {
        if !matches!(self.theme.as_str(), "light" | "dark" | "system") {
            self.theme = "system".into();
        }
        self.history_turns = self.history_turns.min(20);
        self.top_k = self.top_k.clamp(1, 30);
        self.threshold = self.threshold.clamp(0.0, 1.0);
        self.chunk_size = self.chunk_size.clamp(300, 4000);
        self.chunk_overlap = self.chunk_overlap.min(self.chunk_size / 2);
        self.knowledge_dup_threshold = if self.knowledge_dup_threshold.is_finite() { self.knowledge_dup_threshold.clamp(0.5, 0.99) } else { 0.85 };
        // v0.8.0 had no local models and could save an empty choice
        // bge-m3 is the only local model since v0.12.0 (e5 indexes are redone once it is there);
        // a build with a server uses it until bge-m3 has been downloaded on purpose
        let m = self.embedding_model.trim();
        let remote = (m.starts_with(crate::gateway_embed::PREFIX) && m != crate::gateway_embed::PREFIX)
            || (m.starts_with(crate::embed_server::PREFIX) && m != crate::embed_server::PREFIX);
        let local_ready = m == "bge-m3" && crate::embed::Embedder::status(crate::embed::ModelId::BgeM3).ready;
        if !remote && !local_ready {
            self.embedding_model = default_embedding();
        }
        if !matches!(self.font.as_str(), "looped" | "sarabun" | "plex" | "system") {
            self.font = "looped".into();
        }
        if !matches!(self.text_size.as_str(), "s" | "m" | "l" | "xl") {
            self.text_size = "m".into();
        }
        if !matches!(self.index_load.as_str(), "light" | "normal" | "fast") {
            self.index_load = "normal".into();
        }
        if !matches!(self.auto_delete_days, 0 | 30 | 90) {
            self.auto_delete_days = 0;
        }
        // extra allowed coding commands: trim, keep only ones with safe characters (same rule the
        // runner enforces), drop blanks/dups, and cap the list.
        let mut cmds: Vec<String> = Vec::new();
        for c in std::mem::take(&mut self.code_commands) {
            let c = c.trim().to_string();
            if !c.is_empty() && crate::coderun::sanitize(&c).is_ok() && !cmds.contains(&c) {
                cmds.push(c);
            }
            if cmds.len() >= 40 {
                break;
            }
        }
        self.code_commands = cmds;
        self.user_name = self.user_name.chars().take(60).collect();
        self.update_url = self.update_url.trim().to_string();
        if !self.update_url.is_empty() && !self.update_url.starts_with("https://") {
            self.update_url.clear();
        }
        self
    }
}

// ---------------------------------------------------------------- gateway

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GatewayConfig {
    /// `gosoft` | `openai` | `openai-compatible` — which Setup provider row was chosen.
    #[serde(default = "default_provider_id")]
    pub provider: String,
    pub url: String,
    pub last_test_at: Option<i64>,
    pub last_test_passed: Option<u32>,
    pub last_test_total: Option<u32>,
}

fn default_provider_id() -> String {
    PROVIDER_GOSOFT.into()
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            provider: PROVIDER_GOSOFT.into(),
            url: String::new(),
            last_test_at: None,
            last_test_passed: None,
            last_test_total: None,
        }
    }
}

impl GatewayConfig {
    pub fn path() -> PathBuf {
        data_dir().join("gateway.json")
    }
    pub fn load() -> Self {
        read_json(&Self::path()).ok().flatten().unwrap_or_default()
    }
    pub fn save(&self) -> AppResult<()> {
        write_json(&Self::path(), self)
    }
    pub fn base(&self) -> String {
        normalize_base(&self.url)
    }

    pub fn provider_id(&self) -> String {
        normalize_provider_id(&self.provider)
    }
}

/// Accepts `https://host`, `https://host/` or `https://host/v1` and returns `https://host`.
pub fn normalize_base(url: &str) -> String {
    let mut u = url.trim().trim_end_matches('/').to_string();
    if u.ends_with("/v1") {
        u.truncate(u.len() - 3);
    }
    u
}

/// The saved base URL, or a clear message when none has been entered yet.
pub fn require_base(url: &str) -> AppResult<String> {
    let b = normalize_base(url);
    if b.is_empty() {
        return Err(AppError::new("no_url", "ยังไม่ได้ใส่ Gateway URL — ใส่ใน ตั้งค่า › AI Provider"));
    }
    Ok(b)
}

/// Validate a gateway base URL for the chosen provider.
/// OpenAI-compatible (and Cloudflare path editing) also allow `http://127.0.0.1` / `localhost`.
pub fn validate_gateway_url_for(provider: &str, url: &str) -> AppResult<String> {
    let u = normalize_base(url);
    if u.is_empty() || u == "https:" {
        return Err(AppError::new("invalid_url", "กรุณาใส่ Gateway URL"));
    }
    if u.contains(char::is_whitespace) || u.len() <= "https://".len().min(u.len()) {
        return Err(AppError::new("invalid_url", "Gateway URL ไม่ถูกต้อง หรือมีช่องว่าง"));
    }
    if matches!(normalize_provider_id(provider).as_str(), PROVIDER_CLOUDFLARE)
        && (u.contains("ACCOUNT_ID") || u.contains("GATEWAY_ID"))
    {
        return Err(AppError::new(
            "invalid_url",
            "แทนที่ ACCOUNT_ID และ GATEWAY_ID ใน URL ของ Cloudflare AI Gateway",
        ));
    }
    let https = u.starts_with("https://") && u.len() > "https://".len();
    let local_http = matches!(
        normalize_provider_id(provider).as_str(),
        PROVIDER_COMPATIBLE | PROVIDER_CLOUDFLARE
    ) && (u.starts_with("http://127.0.0.1") || u.starts_with("http://localhost"));
    if !https && !local_http {
        return Err(AppError::new(
            "invalid_url",
            "Gateway URL ต้องขึ้นต้นด้วย https:// (หรือ http://127.0.0.1 สำหรับ OpenAI-compatible)",
        ));
    }
    Ok(u)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayInfo {
    pub provider: String,
    pub group_name: String,
    pub display_name: String,
    pub url: String,
    pub api_type: String,
    pub has_key: bool,
    pub key_last4: Option<String>,
    pub last_test_at: Option<i64>,
    pub last_test_passed: Option<u32>,
    pub last_test_total: Option<u32>,
    /// LiteLLM usage dashboard only exists on Gosoft Gateway.
    pub usage_supported: bool,
}

// ---------------------------------------------------------------- models

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    pub tool_calling: bool,
    pub vision: bool,
    pub thinking: bool,
    pub context_window: u64,
    pub max_output_tokens: u64,
    pub supports_reasoning_effort: Vec<String>,
    pub reasoning_effort_format: String,
    pub enabled: bool,
    pub hidden: bool,
    /// typed in by the user, not advertised by the provider — kept when the list is reloaded
    pub manual: bool,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            url: String::new(),
            tool_calling: true,
            vision: false,
            thinking: true,
            context_window: 1_000_000,
            max_output_tokens: 64_000,
            supports_reasoning_effort: vec!["low".into(), "medium".into(), "high".into()],
            reasoning_effort_format: "chat-completions".into(),
            enabled: true,
            hidden: false,
            manual: false,
        }
    }
}

pub fn chat_url(base: &str) -> String {
    chat_url_for(PROVIDER_GOSOFT, base)
}

/// Chat Completions URL for a provider base.
/// Google Gemini's OpenAI-compat root already ends with `/openai` — do not append `/v1`.
pub fn chat_url_for(provider: &str, base: &str) -> String {
    let b = normalize_base(base);
    match normalize_provider_id(provider).as_str() {
        PROVIDER_GOOGLE => format!("{b}/chat/completions"),
        PROVIDER_CLOUDFLARE if b.contains("/compat") => format!("{b}/chat/completions"),
        _ => format!("{b}/v1/chat/completions"),
    }
}

/// Model listing URL for a provider base (same `/v1` rule as [`chat_url_for`]).
pub fn models_url_for(provider: &str, base: &str) -> String {
    let b = normalize_base(base);
    match normalize_provider_id(provider).as_str() {
        PROVIDER_GOOGLE => format!("{b}/models"),
        PROVIDER_CLOUDFLARE if b.contains("/compat") => format!("{b}/models"),
        // pages of 20 by default
        PROVIDER_ANTHROPIC => format!("{b}/v1/models?limit=1000"),
        _ => format!("{b}/v1/models"),
    }
}

/// A model we only know the name of. Embedding / speech / image models start switched off.
fn listed_model(provider: &str, id: &str, url: &str) -> ModelConfig {
    let base = ModelConfig { id: id.into(), name: id.into(), url: url.into(), enabled: is_likely_chat_model(id), ..Default::default() };
    if normalize_provider_id(provider) == PROVIDER_GOSOFT && GUIDE_MODEL_IDS.contains(&id) {
        return base;
    }
    ModelConfig {
        thinking: false,
        supports_reasoning_effort: vec![],
        context_window: 128_000,
        max_output_tokens: 16_384,
        ..base
    }
}

/// The model list after (re)loading it from the provider: every model it advertises, in its order.
/// Models already known keep their switch and limits; ones the user typed in stay at the end.
pub fn merge_provider_models(provider: &str, base: &str, ids: &[String], current: &[ModelConfig]) -> Vec<ModelConfig> {
    let url = chat_url_for(provider, base);
    let mut out: Vec<ModelConfig> = Vec::with_capacity(ids.len());
    for id in ids.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if out.iter().any(|m| m.id == id) {
            continue;
        }
        out.push(match current.iter().find(|m| m.id == id) {
            Some(m) => ModelConfig { url: url.clone(), manual: false, ..m.clone() },
            None => listed_model(provider, id, &url),
        });
    }
    for m in current.iter().filter(|m| m.manual) {
        if !out.iter().any(|x| x.id == m.id) {
            out.push(ModelConfig { url: url.clone(), ..m.clone() });
        }
    }
    out
}

fn is_likely_chat_model(id: &str) -> bool {
    let l = id.to_ascii_lowercase();
    !(l.contains("embed")
        || l.contains("rerank")
        || l.contains("moderation")
        || l.contains("tts")
        || l.contains("whisper")
        || l.contains("dall-e")
        || l.contains("transcribe")
        || l.contains("image")
        || l.contains("sora")
        || l.contains("davinci")
        || l.contains("babbage")
        || l.contains("ada-")
        || l.ends_with("-ada"))
}

pub fn models_path() -> PathBuf {
    data_dir().join("models.json")
}

/// Empty until a provider has been connected.
pub fn load_models() -> Vec<ModelConfig> {
    read_json::<Vec<ModelConfig>>(&models_path()).ok().flatten().unwrap_or_default()
}

pub fn save_models(models: &[ModelConfig]) -> AppResult<()> {
    write_json(&models_path(), &models)
}

/// Point every model that used the old gateway at the new one.
pub fn rebase_models(models: &mut [ModelConfig], provider: &str, old_base: &str, new_base: &str) {
    let old = normalize_base(old_base);
    let next = chat_url_for(provider, new_base);
    for m in models.iter_mut() {
        if m.url.starts_with(&old) || m.url.is_empty() {
            m.url = next.clone();
        }
    }
}

/// Read models from VS Code's `chatLanguageModels.json`.
/// The `apiKey` field (a `${input:chat.lm.secret.…}` reference) is skipped and never read.
pub fn import_vscode_models(path: &Path, base: &str) -> AppResult<Vec<ModelConfig>> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let v: Value = serde_json::from_str(strip_jsonc(&text).as_str())?;
    let mut out = Vec::new();
    collect_models(&v, base, &mut out);
    out.dedup_by(|a, b| a.id == b.id);
    if out.is_empty() {
        return Err(AppError::new("import_empty", "ไม่พบรายการ models ในไฟล์นี้"));
    }
    Ok(out)
}

fn collect_models(v: &Value, base: &str, out: &mut Vec<ModelConfig>) {
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                if k.eq_ignore_ascii_case("apikey") {
                    continue; // secret reference — do not read
                }
                if k == "models" {
                    if let Value::Array(items) = child {
                        for it in items {
                            if let Some(m) = model_from_value(it, base) {
                                out.push(m);
                            }
                        }
                        continue;
                    }
                }
                collect_models(child, base, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| collect_models(i, base, out)),
        _ => {}
    }
}

fn model_from_value(v: &Value, base: &str) -> Option<ModelConfig> {
    let o = v.as_object()?;
    let id = o.get("id").and_then(Value::as_str)?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let d = ModelConfig::default();
    let b = |k: &str, def: bool| o.get(k).and_then(Value::as_bool).unwrap_or(def);
    let n = |keys: &[&str], def: u64| keys.iter().find_map(|k| o.get(*k).and_then(Value::as_u64)).unwrap_or(def);
    let efforts = o
        .get("supportsReasoningEffort")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>())
        .filter(|a| !a.is_empty())
        .unwrap_or(d.supports_reasoning_effort.clone());
    Some(ModelConfig {
        name: o.get("name").and_then(Value::as_str).unwrap_or(&id).to_string(),
        url: o.get("url").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| chat_url(base)),
        tool_calling: b("toolCalling", d.tool_calling),
        vision: b("vision", d.vision),
        thinking: b("thinking", d.thinking),
        context_window: n(&["contextWindow", "maxInputTokens"], d.context_window),
        max_output_tokens: n(&["maxOutputTokens"], d.max_output_tokens),
        supports_reasoning_effort: efforts,
        reasoning_effort_format: o
            .get("reasoningEffortFormat")
            .and_then(Value::as_str)
            .unwrap_or(&d.reasoning_effort_format)
            .to_string(),
        enabled: true,
        hidden: false,
        manual: false,
        id,
    })
}

/// VS Code JSON files may contain // and /* */ comments and trailing commas.
fn strip_jsonc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            _ => out.push(c),
        }
    }
    // trailing commas
    let re = regex::Regex::new(r",(\s*[}\]])").unwrap();
    re.replace_all(&out, "$1").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bge_m3_is_the_only_local_model() {
        let with = |m: &str| Settings { embedding_model: m.into(), ..Settings::default() }.sanitize().embedding_model;
        assert_eq!(Settings::default().embedding_model, "bge-m3");
        assert_eq!(with("multilingual-e5-small"), "bge-m3");
        assert_eq!(with("multilingual-e5-base"), "bge-m3");
        assert_eq!(with(""), "bge-m3");
        assert_eq!(with("server:"), "bge-m3");
        assert_eq!(with("server:bge-m3"), "server:bge-m3");
        assert_eq!(with("gateway:text-embedding-3-small"), "gateway:text-embedding-3-small");
    }

    fn ids(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn nothing_is_preset_before_connecting() {
        assert_eq!(GatewayConfig::default().url, "");
        assert_eq!(provider_default_url(PROVIDER_GOSOFT), "");
        let p = provider_catalogue().into_iter().find(|p| p.id == PROVIDER_GOSOFT).unwrap();
        assert!(!p.url_locked && p.default_url.is_empty());
        assert_eq!(require_base("").unwrap_err().code, "no_url");
        assert!(validate_gateway_url_for(PROVIDER_GOSOFT, "").is_err());
        assert!(validate_gateway_url_for(PROVIDER_GOSOFT, "https://").is_err());
    }

    #[test]
    fn lists_every_model_the_provider_has() {
        let m = merge_provider_models(PROVIDER_GOSOFT, "https://gw.example.com/v1", &ids(&["godev1", "new-model", "bge-m3-embed", "godev1"]), &[]);
        assert_eq!(m.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["godev1", "new-model", "bge-m3-embed"]);
        assert_eq!(m.iter().map(|x| x.enabled).collect::<Vec<_>>(), [true, true, false], "non-chat starts off");
        assert!(m.iter().all(|x| x.url == "https://gw.example.com/v1/chat/completions"));
        assert!(m[0].thinking && m[0].context_window == 1_000_000 && m[0].max_output_tokens == 64_000);
        assert!(!m[1].thinking && m[1].supports_reasoning_effort.is_empty());
    }

    #[test]
    fn reloading_keeps_switches_and_typed_models() {
        let mut cur = merge_provider_models(PROVIDER_COMPATIBLE, "https://a.example.com", &ids(&["m1", "m2", "gone"]), &[]);
        cur[0].enabled = false;
        cur[1].context_window = 5;
        cur.push(ModelConfig { id: "typed".into(), manual: true, ..Default::default() });
        let m = merge_provider_models(PROVIDER_COMPATIBLE, "https://b.example.com", &ids(&["m2", "m1", "m3"]), &cur);
        assert_eq!(m.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["m2", "m1", "m3", "typed"]);
        assert!(!m[1].enabled && m[2].enabled && m[3].manual);
        assert_eq!(m[0].context_window, 5);
        assert!(m.iter().all(|x| x.url.starts_with("https://b.example.com/")));
    }

    #[test]
    fn model_list_urls() {
        assert_eq!(models_url_for(PROVIDER_GOSOFT, "https://gw.example.com/"), "https://gw.example.com/v1/models");
        assert_eq!(models_url_for(PROVIDER_GOOGLE, GOOGLE_GATEWAY_URL), "https://generativelanguage.googleapis.com/v1beta/openai/models");
    }

    #[test]
    fn normalizes_base() {
        assert_eq!(normalize_base("https://a.b/v1/"), "https://a.b");
        assert!(validate_gateway_url_for(PROVIDER_GOSOFT, "http://a.b").is_err());
        assert!(validate_gateway_url_for(PROVIDER_COMPATIBLE, "http://127.0.0.1:4000").is_ok());
    }

    #[test]
    fn catalogue_matches_botask_plus_gosoft() {
        let ids: Vec<_> = provider_catalogue().into_iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            vec![
                "gosoft",
                "openai",
                "anthropic",
                "google",
                "xai",
                "cloudflare",
                "trustedrouter",
                "privatemode",
                "openai-compatible",
            ]
        );
    }

    #[test]
    fn google_chat_url_skips_extra_v1() {
        let u = chat_url_for(PROVIDER_GOOGLE, GOOGLE_GATEWAY_URL);
        assert_eq!(
            u,
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert!(!u.contains("/openai/v1/"));
    }

    #[test]
    fn cloudflare_placeholder_rejected() {
        assert!(validate_gateway_url_for(PROVIDER_CLOUDFLARE, CLOUDFLARE_GATEWAY_URL).is_err());
    }

    #[test]
    fn import_skips_api_key() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("chatLanguageModels.json");
        std::fs::write(
            &p,
            r#"// comment
            [{ "name": "Gosoft Agent Gateway", "apiKey": "${input:chat.lm.secret.abcd}",
               "models": [ {"id":"godev1","name":"godev1","maxOutputTokens":64000,},
                           {"id":"gothink2","contextWindow":1000000} ] }]"#,
        )
        .unwrap();
        let m = import_vscode_models(&p, "https://gw.example.com").unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].id, "gothink2");
        let dump = serde_json::to_string(&m).unwrap();
        assert!(!dump.contains("secret"));
    }
}
