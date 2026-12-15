//! Finds the local OpenCode service, or starts it.
//!
//! OpenCode's desktop app runs `opencode serve --service` in the background and registers it in
//! `<state>/opencode/service.json` (`url`, `password`). Rycast reuses that service, so its chats
//! are ordinary OpenCode sessions (Ryan, Dec 9). Where to look follows OpenCode's own clients
//! (`opencode-rune/crates/opencode-kit/src/local_service.rs`, `packages/client/src/service-probe.ts`):
//! `$OPENCODE_SERVER_URL` first, then the registration, then the CLI's own `service.json`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rycast_platform::OpenCodeEnv;
use serde_json::Value;

use crate::http::{Method, Server};

/// How long a service that was just started may take to register and answer.
const START_TIMEOUT: Duration = Duration::from_secs(20);

/// Why there's no service to talk to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// `opencode` isn't installed (or not where an app can find it).
    NotInstalled,
    /// It was started but never answered.
    NotStarting(String),
    /// The registered service answered something other than OpenCode, or refused the password.
    Refused(String),
    /// The service Quick AI was using went away and none took its place.
    Stopped,
}

impl Unavailable {
    /// The panel's headline for it.
    pub fn title(&self) -> &'static str {
        match self {
            Unavailable::NotInstalled => "OpenCode Isn't Installed",
            Unavailable::NotStarting(_) => "OpenCode Didn't Start",
            Unavailable::Refused(_) => "OpenCode Refused Rycast",
            Unavailable::Stopped => "OpenCode Stopped",
        }
    }

    /// What the panel says.
    pub fn message(&self) -> String {
        match self {
            Unavailable::NotInstalled => "Quick AI runs on OpenCode. Install it from opencode.ai, then press ↵ to try again.".into(),
            Unavailable::NotStarting(e) => format!("OpenCode didn't start: {e}. Press ↵ to try again."),
            Unavailable::Refused(e) => format!("OpenCode's service refused Rycast: {e}. Press ↵ to try again."),
            Unavailable::Stopped => "OpenCode's service stopped. Quick AI picks it up again when it's back, or press ↵ to start it.".into(),
        }
    }
}

/// The candidate `service.json` files, in order.
fn registrations(env: &OpenCodeEnv) -> Vec<PathBuf> {
    [
        env.state_home.as_ref().map(|d| d.join("opencode").join("service.json")),
        env.config_dir.as_ref().map(|d| d.join("service.json")),
        env.config_home.as_ref().map(|d| d.join("opencode").join("service.json")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A `service.json`: the registration (`url`, `password`) or the CLI's config (`hostname`, `port`,
/// `password`).
fn read_registration(path: &Path) -> Option<Server> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let password = v.get("password").and_then(Value::as_str);
    match v.get("url").and_then(Value::as_str) {
        Some(url) => Server::local(url, password),
        None => {
            let host = v.get("hostname").and_then(Value::as_str).unwrap_or("127.0.0.1");
            let port = v.get("port")?.as_u64()?;
            Server::local(&format!("http://{host}:{port}"), password)
        }
    }
}

/// The service OpenCode says is running, without asking it anything.
pub fn registered(env: &OpenCodeEnv) -> Option<Server> {
    if let Some(url) = &env.server_url {
        return Server::local(url, env.password.as_deref());
    }
    registrations(env).iter().find_map(|p| read_registration(p))
}

/// Whether `server` answers as OpenCode (`GET /api/info`).
pub fn answers(server: &Server) -> Result<(), Unavailable> {
    match server.json(Method::Get, "/api/info", None, Duration::from_secs(2)) {
        Ok(v) if v.is_object() => Ok(()),
        Ok(_) => Err(Unavailable::Refused("its /api/info isn't OpenCode's".into())),
        Err(crate::http::WireError::Status { status: 401 | 403, .. }) => Err(Unavailable::Refused("wrong password".into())),
        Err(e) => Err(Unavailable::NotStarting(e.to_string())),
    }
}

/// Where `opencode` might be: `$PATH`, then where its installers put it (an app started from
/// the Dock gets a short `PATH`).
fn binary(env: &OpenCodeEnv) -> Option<PathBuf> {
    let home = |rel: &str| env.home.as_ref().map(|h| h.join(rel));
    env.path
        .iter()
        .map(|d| d.join("opencode"))
        .chain([home(".opencode/bin/opencode"), home(".bun/bin/opencode"), home(".local/bin/opencode")].into_iter().flatten())
        .chain(["/opt/homebrew/bin/opencode", "/usr/local/bin/opencode"].into_iter().map(PathBuf::from))
        .find(|p| p.is_file())
}

/// The running service, starting `opencode serve --service` when none answers. Blocks for up to
/// [`START_TIMEOUT`]: call it off the UI thread.
pub fn ensure(env: &OpenCodeEnv) -> Result<Server, Unavailable> {
    if let Some(server) = registered(env) {
        match answers(&server) {
            Ok(()) => return Ok(server),
            // An override names one server: don't start another behind it.
            Err(e) if env.server_url.is_some() => return Err(e),
            // A stale registration (the service died): start it again below.
            Err(_) => {}
        }
    }
    let bin = binary(env).ok_or(Unavailable::NotInstalled)?;
    Command::new(&bin)
        .args(["serve", "--service"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Unavailable::NotStarting(format!("{}: {e}", bin.display())))?;
    let began = Instant::now();
    let mut last = Unavailable::NotStarting("it never registered".into());
    while began.elapsed() < START_TIMEOUT {
        std::thread::sleep(Duration::from_millis(250));
        let Some(server) = registered(env) else { continue };
        match answers(&server) {
            Ok(()) => return Ok(server),
            Err(e) => last = e,
        }
    }
    Err(last)
}
