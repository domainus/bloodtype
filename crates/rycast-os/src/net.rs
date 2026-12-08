//! HTTP for the `Http` service and the OAuth loopback sign-in (PKCE) for `OAuth`.
//!
//! HTTP goes through the system's `curl` (on every macOS, and on nearly every Linux desktop):
//! it brings the OS's certificate store and proxy settings and adds no TLS stack to the binary.
//! The plugin host checks the URL's host against the plugin's manifest before calling here.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::process;
use crate::{OsError, OsResult};

/// An HTTP request.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout: Option<Duration>,
}

/// An HTTP response (any status; only transport failures are errors).
#[derive(Clone, Debug, Default)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// The host part of an `http(s)` URL, lowercased, without port or credentials.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    let host = if host.starts_with('[') { host.split(']').next()?.trim_start_matches('[') } else { host.split(':').next()? };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Sends `req` and waits for the whole response.
pub fn fetch(req: &Request) -> OsResult<Response> {
    if host_of(&req.url).is_none() {
        return Err(OsError::Failed(format!("not an http(s) URL: {}", req.url)));
    }
    let headers_file = std::env::temp_dir().join(format!("rycast-http-{}.txt", random_token(8)));
    let timeout = req.timeout.unwrap_or(Duration::from_secs(30));
    let mut args: Vec<String> = vec![
        "-sS".into(),
        "--compressed".into(),
        "-X".into(),
        if req.method.is_empty() { "GET".into() } else { req.method.to_ascii_uppercase() },
        "--max-time".into(),
        timeout.as_secs().max(1).to_string(),
        "-D".into(),
        headers_file.display().to_string(),
    ];
    for (k, v) in &req.headers {
        if k.contains(['\r', '\n', ':']) || v.contains(['\r', '\n']) {
            return Err(OsError::Failed(format!("invalid header `{k}`")));
        }
        args.push("-H".into());
        args.push(format!("{k}: {v}"));
    }
    if req.body.is_some() {
        args.push("--data-binary".into());
        args.push("@-".into());
    }
    args.push("--".into());
    args.push(req.url.clone());
    let out = process::run("curl", &args, req.body.as_deref(), timeout + Duration::from_secs(5));
    let raw_headers = std::fs::read_to_string(&headers_file).unwrap_or_default();
    std::fs::remove_file(&headers_file).ok();
    let out = out?;
    if out.status != 0 {
        return Err(OsError::Failed(format!("request failed: {}", out.stderr.trim())));
    }
    // With redirects or `100 Continue` there are several header blocks; the last one is the answer.
    let block = raw_headers.trim_end().rsplit("\r\n\r\n").next().unwrap_or_default();
    let mut lines = block.lines();
    let status = lines.next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).unwrap_or(0);
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    Ok(Response { status, headers, body: out.stdout })
}

/// `len` random bytes as URL-safe base64 (PKCE verifiers, OAuth state, temp names).
pub fn random_token(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    getrandom::fill(&mut bytes).ok();
    base64url(&bytes)
}

/// URL-safe base64 without padding (RFC 4648 §5), as PKCE requires.
pub fn base64url(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(char::from(ABC[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    out
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What an OAuth provider needs for an authorization-code sign-in with PKCE.
#[derive(Clone, Debug, Default)]
pub struct OAuthRequest {
    pub authorize_url: String,
    pub token_url: String,
    pub client_id: String,
    pub scopes: Vec<String>,
    /// Extra query parameters for the authorize URL (`prompt=consent`, say).
    pub extra: Vec<(String, String)>,
}

/// How long the loopback listener waits for the browser to come back.
pub const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);

/// Runs a PKCE sign-in (RFC 7636, RFC 8252 loopback redirect): listens on `127.0.0.1`, opens
/// the provider's page with `open`, waits for the redirect, and trades the code for tokens.
/// Returns the token endpoint's JSON body as text.
pub fn sign_in(req: &OAuthRequest, open: impl FnOnce(&str) -> OsResult<()>) -> OsResult<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let verifier = random_token(48);
    let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
    let state = random_token(16);
    let mut url = format!(
        "{}{}response_type=code&client_id={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256&state={}",
        req.authorize_url,
        if req.authorize_url.contains('?') { "&" } else { "?" },
        encode(&req.client_id),
        encode(&redirect),
        challenge,
        state
    );
    if !req.scopes.is_empty() {
        url.push_str(&format!("&scope={}", encode(&req.scopes.join(" "))));
    }
    for (k, v) in &req.extra {
        url.push_str(&format!("&{}={}", encode(k), encode(v)));
    }
    open(&url)?;
    let code = wait_for_code(&listener, &state)?;
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("client_id", req.client_id.as_str()),
        ("code_verifier", verifier.as_str()),
    ];
    token_request(&req.token_url, &form)
}

/// Trades a refresh token for new tokens. Returns the token endpoint's JSON body as text.
pub fn refresh(token_url: &str, client_id: &str, refresh_token: &str) -> OsResult<String> {
    token_request(token_url, &[("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("client_id", client_id)])
}

fn token_request(token_url: &str, form: &[(&str, &str)]) -> OsResult<String> {
    let body = form.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&");
    let res = fetch(&Request {
        method: "POST".into(),
        url: token_url.into(),
        headers: vec![
            ("Content-Type".into(), "application/x-www-form-urlencoded".into()),
            ("Accept".into(), "application/json".into()),
        ],
        body: Some(body.into_bytes()),
        timeout: None,
    })?;
    let text = String::from_utf8_lossy(&res.body).into_owned();
    if !(200..300).contains(&res.status) {
        return Err(OsError::Failed(format!("token endpoint answered {}: {text}", res.status)));
    }
    Ok(text)
}

/// Accepts connections until one carries `?code=…&state=<state>` (or an error), or the timeout.
fn wait_for_code(listener: &TcpListener, state: &str) -> OsResult<String> {
    listener.set_nonblocking(true)?;
    let start = Instant::now();
    loop {
        if start.elapsed() > SIGN_IN_TIMEOUT {
            return Err(OsError::Failed("sign-in timed out".into()));
        }
        let (stream, _) = match listener.accept() {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).ok();
        let query = line.split_whitespace().nth(1).and_then(|p| p.split_once('?')).map(|(_, q)| q).unwrap_or("");
        let params: Vec<(String, String)> =
            query.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (decode(k), decode(v))).collect();
        let get = |k: &str| params.iter().find(|(pk, _)| pk == k).map(|(_, v)| v.clone());
        let (page, outcome) = match (get("code"), get("state"), get("error")) {
            (_, _, Some(err)) => ("Sign-in was cancelled. You can close this tab.", Some(Err(OsError::Failed(format!("sign-in refused: {err}"))))),
            (Some(code), Some(s), None) if s == state => ("Signed in. You can close this tab and return to Rycast.", Some(Ok(code))),
            _ => ("Waiting for sign-in…", None),
        };
        let body = format!("<!doctype html><meta charset=utf-8><title>Rycast</title><p style=\"font:16px system-ui;margin:3em\">{page}</p>");
        let mut stream = stream;
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).ok();
        if let Some(outcome) = outcome {
            return outcome;
        }
    }
}
