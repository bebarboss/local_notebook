//! OAuth redirect caught on this computer's loopback (RFC 8252 §7.3).
//! Used by Claude plan sign-in (`claude_sign_in`).

use crate::oauth_util;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

const REQUEST_PATIENCE: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(50);
const PORT_ATTEMPTS: usize = 16;

pub struct Listener {
    listeners: Vec<TcpListener>,
    port: u16,
    path: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Code { code: String, state: String },
    Error { error: String, state: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    TimedOut,
    Cancelled,
    Failed(String),
}

pub const STOPPED: &str = "ยกเลิกการเข้าสู่ระบบแล้ว เริ่มใหม่ได้";
pub const TOOK_TOO_LONG: &str = "การเข้าสู่ระบบใช้เวลานานเกินไป เริ่มใหม่ได้";
pub const COULDNT_LISTEN: &str = "DocAsk รอรับการเข้าสู่ระบบบนเครื่องนี้ไม่ได้ ลองอีกครั้ง";

pub fn said_for(ended: &Ended) -> &'static str {
    match ended {
        Ended::Cancelled => STOPPED,
        Ended::TimedOut => TOOK_TOO_LONG,
        Ended::Failed(_) => COULDNT_LISTEN,
    }
}

impl Listener {
    /// System-picked port on both loopbacks when IPv6 exists (browsers may try `::1` first).
    pub fn on_any_port(path: &'static str) -> std::io::Result<Self> {
        let mut last = None;
        for _ in 0..PORT_ATTEMPTS {
            let ipv4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let port = ipv4.local_addr()?.port();
            let listeners = match TcpListener::bind((Ipv6Addr::LOCALHOST, port)) {
                Ok(ipv6) => vec![ipv4, ipv6],
                Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                    last = Some(error);
                    continue;
                }
                Err(_) => vec![ipv4],
            };
            for listener in &listeners {
                listener.set_nonblocking(true)?;
            }
            return Ok(Self {
                listeners,
                port,
                path,
            });
        }
        Err(last.unwrap_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "no port was free on both loopbacks",
            )
        }))
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://localhost:{}{}", self.port, self.path)
    }

    pub fn wait(
        &self,
        state: &str,
        patience: Duration,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(Outcome, Reply), Ended> {
        let deadline = Instant::now() + patience;
        loop {
            if cancelled() {
                return Err(Ended::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(Ended::TimedOut);
            }
            let accepted = self
                .listeners
                .iter()
                .find_map(|listener| match listener.accept() {
                    Ok((stream, _)) => Some(Ok(stream)),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => None,
                    Err(error) => Some(Err(error)),
                });
            match accepted {
                None => std::thread::sleep(POLL),
                Some(Err(error)) => return Err(Ended::Failed(error.to_string())),
                Some(Ok(stream)) => match self.receive(stream, state) {
                    Received::Ours(outcome, reply) => return Ok((outcome, reply)),
                    Received::Answered => {}
                },
            }
        }
    }

    fn receive(&self, mut stream: TcpStream, state: &str) -> Received {
        let Ok(line) = oauth_util::read_callback_request(&mut stream, REQUEST_PATIENCE) else {
            return Received::Answered;
        };
        let target = line.split_whitespace().nth(1).unwrap_or("/");
        let Ok(parsed) = url::Url::parse(&format!("http://localhost{target}")) else {
            Reply(stream).text("400 Bad Request", "");
            return Received::Answered;
        };
        if parsed.path() != self.path {
            Reply(stream).text("404 Not Found", "");
            return Received::Answered;
        }
        let mut code = None;
        let mut error = None;
        let mut given = None;
        for (name, value) in parsed.query_pairs() {
            match name.as_ref() {
                "code" if code.is_none() => code = Some(value.into_owned()),
                "error" if error.is_none() => error = Some(value.into_owned()),
                "state" if given.is_none() => given = Some(value.into_owned()),
                _ => {}
            }
        }
        let carries = code.as_deref().is_some_and(|c| !c.is_empty()) || error.is_some();
        if given.as_deref() != Some(state) || !carries {
            Reply(stream).page(
                "400 Bad Request",
                "ลิงก์นี้หมดอายุแล้ว",
                &["DocAsk เริ่มการเข้าสู่ระบบรอบใหม่แล้ว — กลับไปที่แท็บล่าสุด หรือปิดแท็บนี้"],
            );
            return Received::Answered;
        }
        let state = state.to_owned();
        let outcome = match (error, code) {
            (Some(error), _) => Outcome::Error { error, state },
            (None, Some(code)) => Outcome::Code { code, state },
            (None, None) => unreachable!("checked above"),
        };
        Received::Ours(outcome, Reply(stream))
    }
}

enum Received {
    Ours(Outcome, Reply),
    Answered,
}

pub struct Reply(TcpStream);

impl Reply {
    pub fn redirect(self, location: &str) {
        self.send(
            "302 Found",
            &[("Location", location)],
            "text/plain; charset=utf-8",
            "",
        );
    }

    pub fn text(self, status: &str, body: &str) {
        self.send(status, &[], "text/plain; charset=utf-8", body);
    }

    pub fn page(self, status: &str, heading: &str, lines: &[&str]) {
        let lines: String = lines.iter().map(|line| format!("<p>{line}</p>")).collect();
        let body = format!(
            "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <title>{heading}</title><style>\
             body{{margin:0;min-height:100vh;display:grid;place-items:center;\
             font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;\
             background:#f6f7f9;color:#1f2328}}\
             main{{max-width:440px;margin:24px;padding:32px;border:1px solid #d8dee4;\
             border-radius:12px;background:#fff}}\
             h1{{font-size:22px;line-height:1.25;margin:0 0 12px}}\
             p{{font-size:15px;line-height:1.5;margin:0;color:#57606a}}p+p{{margin-top:8px}}\
             @media (prefers-color-scheme: dark){{body{{background:#0d1117;color:#e6edf3}}\
             main{{background:#161b22;border-color:#30363d}}p{{color:#9da7b3}}}}\
             </style></head><body><main><h1>{heading}</h1>{lines}</main></body></html>"
        );
        self.send(status, &[], "text/html; charset=utf-8", &body);
    }

    fn send(self, status: &str, headers: &[(&str, &str)], kind: &str, body: &str) {
        let mut stream = self.0;
        let extra: String = headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}\r\n"))
            .collect();
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\n{extra}Content-Type: {kind}\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
             X-Content-Type-Options: nosniff\r\n\
             Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.flush();
        let _ = stream.shutdown(std::net::Shutdown::Write);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let mut buffer = [0u8; 4096];
        while matches!(stream.read(&mut buffer), Ok(read) if read > 0) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    #[test]
    fn accepts_callback_only_after_wait_starts() {
        let listener = Listener::on_any_port("/callback").expect("bind");
        let uri = listener.redirect_uri();
        let state = "test-state";
        let cancelled = AtomicBool::new(false);

        // Mimic sign_in_claude_plan: wait first, then the "browser" hits /callback.
        let hit = format!("{uri}?code=test-code&state=test-state");
        let browser = thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            http_get(&hit).expect("browser get");
        });

        let (outcome, reply) = listener
            .wait(state, Duration::from_secs(5), &|| cancelled.load(Ordering::SeqCst))
            .expect("callback");
        reply.text("200 OK", "ok");
        assert_eq!(
            outcome,
            Outcome::Code {
                code: "test-code".into(),
                state: state.into(),
            }
        );
        browser.join().expect("browser thread");
    }

    fn http_get(url: &str) -> std::io::Result<()> {
        let parsed = url::Url::parse(url).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let host = parsed.host_str().unwrap_or("127.0.0.1");
        let port = parsed.port().unwrap_or(80);
        let path = match parsed.query() {
            Some(q) => format!("{}?{q}", parsed.path()),
            None => parsed.path().to_string(),
        };
        let mut stream = std::net::TcpStream::connect((host, port))?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
        )?;
        stream.flush()?;
        let mut buf = Vec::new();
        let _ = stream.read_to_end(&mut buf);
        Ok(())
    }
}
