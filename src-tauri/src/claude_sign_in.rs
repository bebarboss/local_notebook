//! Sign in with a Claude Pro / Max / Team / Enterprise plan (same OAuth as Claude Code / BotAsk).
//!
//! PKCE + loopback redirect → plan token (`sk-ant-oat01-…`) stored in Credential Manager like an API key.

use crate::loopback_redirect::{self, Listener, Outcome};
use crate::oauth_util;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Claude Code's public client (same as `claude setup-token`).
pub const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
pub const AUTHORIZE_URL: &str = "https://claude.com/cai/oauth/authorize";
pub const TOKEN_URL: &str = "https://platform.claude.com/v1/oauth/token";
pub const SUCCESS_URL: &str = "https://platform.claude.com/oauth/code/success?app=claude-code";
pub const SCOPE: &str = "user:inference";
const TOKEN_LIFETIME_S: u64 = 31_536_000;
const CALLBACK_PATH: &str = "/callback";
const FAILED_PAGE: &str = "Sign-in was canceled or failed. You can close this window.";
const PLAN_TOKEN_PREFIX: &str = concat!("sk", "-ant-oat");
const PATIENCE: Duration = Duration::from_secs(600);

const NOT_APPROVED: &str = "ยังไม่อนุมัติการเข้าสู่ระบบ Claude — ลองอีกครั้ง";
const DIDNT_FINISH: &str = "การเข้าสู่ระบบ Claude ยังไม่เสร็จ — เริ่มใหม่แล้วอนุมัติในเบราว์เซอร์";
const NO_LONGER_RUNNING: &str = "การเข้าสู่ระบบนี้หมดอายุแล้ว — เริ่มใหม่";
const REFUSED: &str = "Claude ไม่รับการเข้าสู่ระบบ — ลองอีกครั้ง";
const LOST: &str = "ติดต่อ Claude ไม่ได้ — ตรวจเน็ตแล้วลองใหม่";
const UNREADABLE: &str = "Claude ตอบกลับมาอ่านไม่ได้ — ลองอีกครั้ง";

pub struct SignIn {
    verifier: String,
    state: String,
    loopback_redirect: String,
    loopback_url: String,
    token_url: String,
    listener: Mutex<Option<Listener>>,
    cancelled: AtomicBool,
}

impl SignIn {
    pub fn start() -> Result<Self, String> {
        let listener = Listener::on_any_port(CALLBACK_PATH).map_err(|error| {
            format!("DocAsk เริ่มการเข้าสู่ระบบบนเครื่องนี้ไม่ได้ ลองอีกครั้ง ({error})")
        })?;
        let verifier = oauth_util::random();
        let state = oauth_util::random();
        let challenge = oauth_util::pkce_challenge(&verifier);
        let loopback_redirect = listener.redirect_uri();
        let loopback_url = authorize_url(&loopback_redirect, &challenge, &state)?;
        Ok(Self {
            verifier,
            state,
            loopback_redirect,
            loopback_url,
            token_url: TOKEN_URL.into(),
            listener: Mutex::new(Some(listener)),
            cancelled: AtomicBool::new(false),
        })
    }

    pub fn url(&self) -> &str {
        &self.loopback_url
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn finish(&self) -> Result<String, String> {
        let listener = self
            .listener
            .lock()
            .unwrap()
            .take()
            .ok_or_else(|| NO_LONGER_RUNNING.to_string())?;
        let (outcome, reply) = listener
            .wait(&self.state, PATIENCE, &|| self.cancelled.load(Ordering::SeqCst))
            .map_err(|ended| {
                log::warn!("[claude-sign-in] ended before finish ({ended:?})");
                loopback_redirect::said_for(&ended).to_string()
            })?;
        match outcome {
            Outcome::Error { error, .. } => {
                reply.text("200 OK", FAILED_PAGE);
                Err(if error == "access_denied" {
                    NOT_APPROVED.into()
                } else {
                    log::warn!("[claude-sign-in] Claude ended ({error})");
                    DIDNT_FINISH.into()
                })
            }
            Outcome::Code { code, .. } => match self.exchange(&code) {
                Ok(token) => {
                    reply.redirect(SUCCESS_URL);
                    Ok(token)
                }
                Err(failure) => {
                    reply.text("200 OK", FAILED_PAGE);
                    Err(failure.said())
                }
            },
        }
    }

    fn exchange(&self, code: &str) -> Result<String, Failure> {
        // Blocking HTTP: finish() already runs on a worker thread via spawn_blocking.
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(25))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("DocAsk/", env!("CARGO_PKG_VERSION"), "-claude-sign-in"))
            .build()
            .map_err(|_| Failure::Lost)?;
        let response = client
            .post(&self.token_url)
            .header(reqwest::header::ACCEPT, "application/json")
            .json(&serde_json::json!({
                "grant_type": "authorization_code",
                "code": code,
                "redirect_uri": self.loopback_redirect,
                "client_id": CLIENT_ID,
                "code_verifier": self.verifier,
                "state": self.state,
                "expires_in": TOKEN_LIFETIME_S,
            }))
            .send()
            .map_err(|_| Failure::Lost)?;
        if !response.status().is_success() {
            return Err(Failure::Refused);
        }
        let body: serde_json::Value = response.json().map_err(|_| Failure::Unreadable)?;
        body.get("access_token")
            .and_then(|token| token.as_str())
            .map(str::trim)
            .filter(|token| token.starts_with(PLAN_TOKEN_PREFIX) && token.len() > 30)
            .map(str::to_owned)
            .ok_or(Failure::Unreadable)
    }
}

enum Failure {
    Refused,
    Lost,
    Unreadable,
}

impl Failure {
    fn said(self) -> String {
        match self {
            Failure::Refused => REFUSED,
            Failure::Lost => LOST,
            Failure::Unreadable => UNREADABLE,
        }
        .into()
    }
}

fn authorize_url(redirect_uri: &str, challenge: &str, state: &str) -> Result<String, String> {
    let mut url = url::Url::parse(AUTHORIZE_URL)
        .map_err(|_| "DocAsk เริ่มการเข้าสู่ระบบกับ Claude ไม่ได้".to_string())?;
    url.query_pairs_mut().extend_pairs([
        ("code", "true"),
        ("client_id", CLIENT_ID),
        ("response_type", "code"),
        ("redirect_uri", redirect_uri),
        ("scope", SCOPE),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("state", state),
    ]);
    Ok(url.into())
}

static ACTIVE: Mutex<Option<Arc<SignIn>>> = Mutex::new(None);

fn active() -> std::sync::MutexGuard<'static, Option<Arc<SignIn>>> {
    ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Start sign-in; returns the browser URL to open.
pub fn begin() -> Result<String, String> {
    let signing = Arc::new(SignIn::start()?);
    let url = signing.url().to_owned();
    if let Some(previous) = active().replace(signing) {
        previous.cancel();
    }
    Ok(url)
}

/// Wait for the browser redirect and return the plan token.
pub fn finish() -> Result<String, String> {
    let signing = active()
        .clone()
        .ok_or_else(|| NO_LONGER_RUNNING.to_string())?;
    let result = signing.finish();
    let mut current = active();
    if current
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, &signing))
    {
        current.take();
    }
    result
}

pub fn cancel() {
    if let Some(signing) = active().take() {
        signing.cancel();
    }
}

/// True when this credential is a Claude plan OAuth token (not an API key).
pub fn is_plan_token(key: &str) -> bool {
    key.trim().starts_with(PLAN_TOKEN_PREFIX)
}
