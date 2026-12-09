//! A small HTTP/1.1 client for a server on this machine: JSON requests, and a server-sent event
//! stream read line by line. OpenCode's service listens on `127.0.0.1` without TLS, so plain
//! `TcpStream`s do (the system `curl` that `rycast-os` uses for the internet would cost a
//! process per prompt and can't hold the MCP WebSocket open both ways).
//!
//! The password goes only into the `Authorization` header (`Basic opencode:<password>`, as
//! OpenCode's clients send it: `opencode-rune/crates/opencode-kit/src/client.rs`).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde_json::Value;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Why a request failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    /// Nothing answered at the address.
    Connect(String),
    /// It answered with an error status.
    Status { status: u16, body: String },
    /// The connection broke or timed out mid-answer.
    Io(String),
    /// The answer wasn't what OpenCode sends.
    Shape(String),
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WireError::Connect(e) => write!(f, "can't reach OpenCode: {e}"),
            WireError::Status { status, body } => {
                let body = body.trim();
                let message = serde_json::from_str::<Value>(body)
                    .ok()
                    .and_then(|v| v.get("message").or_else(|| v.pointer("/error/message")).and_then(Value::as_str).map(str::to_owned))
                    .unwrap_or_else(|| body.chars().take(200).collect());
                write!(f, "OpenCode answered {status}: {message}")
            }
            WireError::Io(e) => write!(f, "the connection to OpenCode broke: {e}"),
            WireError::Shape(e) => write!(f, "OpenCode sent something unexpected: {e}"),
        }
    }
}

fn io(e: std::io::Error) -> WireError {
    WireError::Io(e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Patch,
    Delete,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

/// A server on this machine, and how to sign in to it.
#[derive(Clone, PartialEq, Eq)]
pub struct Server {
    host: String,
    port: u16,
    /// The `Authorization` header's value, if the server has a password.
    auth: Option<String>,
}

impl std::fmt::Debug for Server {
    // Never prints the password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Server({})", self.base())
    }
}

impl Server {
    /// `http://host:port` on this machine (`127.0.0.1`, `localhost` or `[::1]`), and its password.
    /// Anything else (another machine, `https`) is refused: Quick AI only talks to a local service.
    pub fn local(base: &str, password: Option<&str>) -> Option<Server> {
        let authority = base.trim().trim_end_matches('/').strip_prefix("http://")?;
        let authority = authority.split('/').next()?;
        let (host, port) = authority.rsplit_once(':')?;
        let host = match host {
            "" | "0.0.0.0" | "localhost" | "127.0.0.1" => "127.0.0.1",
            "::" | "[::]" | "::1" | "[::1]" => "::1",
            _ => return None,
        };
        let port = port.parse::<u16>().ok().filter(|p| *p > 0)?;
        let auth = password.map(str::trim).filter(|p| !p.is_empty()).map(|p| format!("Basic {}", base64(format!("opencode:{p}").as_bytes())));
        Some(Server { host: host.to_owned(), port, auth })
    }

    /// `http://127.0.0.1:4096`.
    pub fn base(&self) -> String {
        if self.host.contains(':') { format!("http://[{}]:{}", self.host, self.port) } else { format!("http://{}:{}", self.host, self.port) }
    }

    pub(crate) fn connect(&self, timeout: Duration) -> Result<TcpStream, WireError> {
        let addr = (self.host.as_str(), self.port)
            .to_socket_addrs()
            .map_err(|e| WireError::Connect(e.to_string()))?
            .next()
            .ok_or_else(|| WireError::Connect(format!("no address for {}", self.host)))?;
        let stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).map_err(|e| WireError::Connect(e.to_string()))?;
        stream.set_read_timeout(Some(timeout)).map_err(io)?;
        stream.set_write_timeout(Some(timeout)).map_err(io)?;
        stream.set_nodelay(true).ok();
        Ok(stream)
    }

    /// The request line and headers, ending with the blank line.
    pub(crate) fn head(&self, method: Method, path: &str, extra: &[(&str, &str)], body: Option<usize>) -> String {
        let mut h = format!("{} {path} HTTP/1.1\r\nHost: {}:{}\r\nUser-Agent: rycast\r\n", method.as_str(), self.host, self.port);
        if let Some(a) = &self.auth {
            h.push_str(&format!("Authorization: {a}\r\n"));
        }
        for (k, v) in extra {
            h.push_str(&format!("{k}: {v}\r\n"));
        }
        if let Some(len) = body {
            h.push_str(&format!("Content-Type: application/json\r\nContent-Length: {len}\r\n"));
        }
        h.push_str("\r\n");
        h
    }

    /// Sends a JSON request and reads its JSON answer (`null` for an empty one, such as 204).
    pub fn json(&self, method: Method, path: &str, body: Option<&Value>, timeout: Duration) -> Result<Value, WireError> {
        let mut stream = self.connect(timeout)?;
        let payload = body.map(Value::to_string);
        let head = self.head(method, path, &[("Accept", "application/json"), ("Connection", "close")], payload.as_ref().map(String::len));
        stream.write_all(head.as_bytes()).map_err(io)?;
        if let Some(p) = &payload {
            stream.write_all(p.as_bytes()).map_err(io)?;
        }
        let mut reader = BufReader::new(stream);
        let answer = read_head(&mut reader)?;
        let mut bytes = Vec::new();
        answer.body(reader).read_to_end(&mut bytes).map_err(io)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if !(200..300).contains(&answer.status) {
            return Err(WireError::Status { status: answer.status, body: text });
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|e| WireError::Shape(format!("{e} in the answer to {} {path}", method.as_str())))
    }

    /// Opens a server-sent event stream (`GET path`, `Accept: text/event-stream`).
    pub fn events(&self, path: &str, idle: Duration) -> Result<EventStream, WireError> {
        let mut stream = self.connect(idle)?;
        let head = self.head(Method::Get, path, &[("Accept", "text/event-stream"), ("Cache-Control", "no-cache")], None);
        stream.write_all(head.as_bytes()).map_err(io)?;
        let closer = stream.try_clone().map_err(io)?;
        let mut reader = BufReader::new(stream);
        let answer = read_head(&mut reader)?;
        if !(200..300).contains(&answer.status) {
            let mut bytes = Vec::new();
            answer.body(reader).take(4096).read_to_end(&mut bytes).ok();
            return Err(WireError::Status { status: answer.status, body: String::from_utf8_lossy(&bytes).into_owned() });
        }
        Ok(EventStream { lines: BufReader::new(answer.body(reader)), closer: Closer(closer) })
    }
}

/// Ends a connection from another thread (stopping a stream that is waiting for data).
pub struct Closer(TcpStream);

impl From<TcpStream> for Closer {
    fn from(stream: TcpStream) -> Self {
        Closer(stream)
    }
}

impl Closer {
    pub fn close(&self) {
        self.0.shutdown(Shutdown::Both).ok();
    }

    pub fn try_clone(&self) -> Option<Closer> {
        self.0.try_clone().ok().map(Closer)
    }
}

/// A status line and the headers that decide how the body is framed.
pub(crate) struct Answer {
    pub status: u16,
    framing: Framing,
}

enum Framing {
    Length(u64),
    Chunked,
    UntilClose,
}

impl Answer {
    fn body<R: BufRead + Send + 'static>(&self, reader: R) -> Box<dyn Read + Send> {
        match self.framing {
            Framing::Length(n) => Box::new(reader.take(n)),
            Framing::Chunked => Box::new(Chunked { inner: reader, left: 0, done: false }),
            Framing::UntilClose => Box::new(reader),
        }
    }
}

/// Reads the status line and headers.
pub(crate) fn read_head<R: BufRead>(reader: &mut R) -> Result<Answer, WireError> {
    let mut line = String::new();
    reader.read_line(&mut line).map_err(io)?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| WireError::Shape(format!("not an HTTP answer: {:?}", line.trim())))?;
    let mut framing = Framing::UntilClose;
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(io)? == 0 {
            break;
        }
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        let Some((k, v)) = l.split_once(':') else { continue };
        match k.trim().to_ascii_lowercase().as_str() {
            "content-length" => {
                if let Ok(n) = v.trim().parse() {
                    framing = Framing::Length(n);
                }
            }
            "transfer-encoding" if v.to_ascii_lowercase().contains("chunked") => framing = Framing::Chunked,
            _ => {}
        }
    }
    Ok(Answer { status, framing })
}

/// A `Transfer-Encoding: chunked` body as a plain stream of bytes.
struct Chunked<R> {
    inner: R,
    left: u64,
    done: bool,
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut size = String::new();
            // A chunk ends with CRLF before the next size line.
            loop {
                size.clear();
                if self.inner.read_line(&mut size)? == 0 {
                    self.done = true;
                    return Ok(0);
                }
                if !size.trim().is_empty() {
                    break;
                }
            }
            let hex = size.trim().split(';').next().unwrap_or("0");
            self.left = u64::from_str_radix(hex, 16).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            if self.left == 0 {
                self.done = true;
                return Ok(0);
            }
        }
        let want = buf.len().min(self.left as usize);
        let n = self.inner.read(&mut buf[..want])?;
        if n == 0 {
            self.done = true;
        }
        self.left -= n as u64;
        Ok(n)
    }
}

/// A server-sent event stream: [`EventStream::next`] returns each event's `data` (multi-line
/// `data:` fields joined), skipping comments and heartbeats.
pub struct EventStream {
    lines: BufReader<Box<dyn Read + Send>>,
    closer: Closer,
}

impl EventStream {
    /// A handle that ends the stream from another thread.
    pub fn closer(&self) -> Option<Closer> {
        self.closer.try_clone()
    }

    /// The next event's data. `Ok(None)` when the server ended the stream.
    pub fn next_event(&mut self) -> Result<Option<String>, WireError> {
        let mut data: Option<String> = None;
        let mut line = String::new();
        loop {
            line.clear();
            if self.lines.read_line(&mut line).map_err(io)? == 0 {
                return Ok(None);
            }
            let l = line.trim_end_matches(['\r', '\n']);
            if l.is_empty() {
                match data.take() {
                    Some(d) => return Ok(Some(d)),
                    None => continue,
                }
            }
            if let Some(rest) = l.strip_prefix("data:") {
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                match &mut data {
                    Some(d) => {
                        d.push('\n');
                        d.push_str(rest);
                    }
                    None => data = Some(rest.to_owned()),
                }
            }
            // `event:`, `id:`, `retry:` and `:` comments carry nothing Rycast reads.
        }
    }
}

/// Standard base64 with padding (Basic auth, the WebSocket key).
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ABC[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Percent-encodes a query or path component (everything but RFC 3986 unreserved characters).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
