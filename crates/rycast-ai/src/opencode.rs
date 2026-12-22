//! OpenCode's session API and event stream, as Quick AI uses them.
//!
//! A Quick AI chat is an ordinary OpenCode session in Rycast's own folder: created with
//! `POST /api/session`, asked with `POST /api/session/:id/prompt`, stopped with
//! `POST /api/session/:id/interrupt`. The session runs the user's default agent, and the model
//! picked in Quick AI's ⌘P menu (`crate::models`).
//! Everything it does arrives on `GET /api/event` as `{ type, data }` JSON
//! (`packages/schema/src/session-event.ts`, `permission.ts`, `form.ts`), read here into
//! [`AiEvent`]s. The stream is volatile: after it drops, [`Client::snapshot`] reads what was
//! missed (as OpenCode's own clients resynchronize on `server.connected`).
//!
//! Rycast names its sessions and questions itself (`id`), so a request that timed out can be
//! sent again without making a second one (OpenCode returns the first).

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::chat::{Block, ToolState};
use crate::forms::Form;
use crate::http::{EventStream, Method, Server, WireError, encode};
use crate::models::{Catalog, ModelRef};

const TIMEOUT: Duration = Duration::from_secs(15);
/// How long a folder's plugins may take to start before its lists are read as they are, and how
/// often to look (`packages/cli-rs/crates/acp/src/catalog.rs` `POLL_FOR`, `POLL`).
const SETTLE: Duration = Duration::from_secs(5);
const SETTLE_POLL: Duration = Duration::from_millis(50);
/// The service writes a heartbeat every 15 s; a stream silent for longer than this is dead
/// (a Mac that slept), so it's reopened (`opencode-kit/src/client/worker.rs` `EVENTS_IDLE`).
pub const EVENTS_IDLE: Duration = Duration::from_secs(45);

/// An answer to OpenCode's own permission request (`Permission.Reply`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Once,
    Always,
    Reject,
}

impl Decision {
    pub fn wire(self) -> &'static str {
        match self {
            Decision::Once => "once",
            Decision::Always => "always",
            Decision::Reject => "reject",
        }
    }
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Succeeded,
    Failed(String),
    /// Stopped (by the user, or the service shutting down).
    Interrupted,
}

/// What a session did, as Quick AI shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum AiEvent {
    /// The run began.
    Started,
    /// Reasoning is under way (its text isn't shown).
    Thinking,
    /// More of the answer.
    Text(String),
    /// A tool started: `call` names it within the session.
    ToolStarted { call: String, name: String },
    /// A tool's whole input, once the model finished writing it (`session.tool.called`).
    ToolCalled { call: String, input: Value },
    ToolEnded { call: String, failed: bool },
    /// OpenCode asks before running something (its own permission rules).
    Permission(PermissionAsk),
    /// The ask was answered (here, in OpenCode, or by a rule).
    PermissionSettled { request: String },
    /// The session asks the user something and waits (the `question` tool, an MCP form).
    Form(Form),
    /// The form was answered or cancelled (here or in another OpenCode client).
    FormSettled { form: String },
    Finished(Outcome),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionAsk {
    pub request: String,
    /// What it wants to do (`rycast_run`, `bash`, `edit`).
    pub action: String,
    pub resources: Vec<String>,
    /// Its own explanation, if it gave one.
    pub message: Option<String>,
}

impl PermissionAsk {
    /// Reads a `Permission.Request` (`permission.asked`'s data, or an item of `GET …/permission`).
    fn read(data: &Value) -> Option<PermissionAsk> {
        let s = |k: &str| data.get(k).and_then(Value::as_str).map(str::to_owned);
        Some(PermissionAsk {
            request: s("id")?,
            action: s("action").unwrap_or_default(),
            resources: data.get("resources").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default(),
            message: s("message"),
        })
    }
}

/// One decoded event and the session it's about.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionEvent {
    pub session: String,
    pub event: AiEvent,
}

/// What the event stream brings.
#[derive(Clone, Debug, PartialEq)]
pub enum Streamed {
    /// The stream (re)opened (`server.connected`, always its first event). Events sent while
    /// it was closed are lost (`/api/event` is volatile by contract), so whatever was in
    /// flight is read again ([`Client::snapshot`]).
    Connected,
    Session(SessionEvent),
    /// The models offered in `directory` changed (everywhere, without one).
    Models { directory: Option<String> },
}

/// The events Quick AI reads: the stream is asked for only these (`/api/event?types=`), so
/// other sessions' text (a coding session in OpenCode streaming tokens) never reaches Rycast.
pub const EVENT_TYPES: &[&str] = &[
    "session.execution.started",
    "session.reasoning.started",
    "session.text.delta",
    "session.tool.input.started",
    "session.tool.called",
    "session.tool.success",
    "session.tool.failed",
    "permission.asked",
    "permission.replied",
    "form.created",
    "form.replied",
    "form.cancelled",
    "session.execution.succeeded",
    "session.execution.failed",
    "session.execution.interrupted",
    "model.updated",
];

/// Reads one `/api/event` payload. `None` for everything Quick AI doesn't show.
pub fn decode(payload: &str) -> Option<Streamed> {
    let v: Value = serde_json::from_str(payload).ok()?;
    let ty = v.get("type")?.as_str()?;
    if ty == "server.connected" {
        return Some(Streamed::Connected);
    }
    if ty == "model.updated" {
        return Some(Streamed::Models { directory: v.pointer("/location/directory").and_then(Value::as_str).map(str::to_owned) });
    }
    let data = v.get("data")?;
    if ty == "form.created" {
        let form = Form::read(data.get("form")?)?;
        return Some(Streamed::Session(SessionEvent { session: form.session.clone(), event: AiEvent::Form(form) }));
    }
    let session = data.get("sessionID")?.as_str()?.to_owned();
    let s = |k: &str| data.get(k).and_then(Value::as_str).map(str::to_owned);
    let event = match ty {
        "session.execution.started" => AiEvent::Started,
        "session.reasoning.started" => AiEvent::Thinking,
        "session.text.delta" => AiEvent::Text(s("delta")?),
        "session.tool.input.started" => AiEvent::ToolStarted { call: s("id")?, name: s("name").unwrap_or_default() },
        "session.tool.called" => AiEvent::ToolCalled { call: s("id")?, input: data.get("input").cloned().unwrap_or(Value::Null) },
        "session.tool.success" => AiEvent::ToolEnded { call: s("id")?, failed: false },
        "session.tool.failed" => AiEvent::ToolEnded { call: s("id")?, failed: true },
        "permission.asked" => AiEvent::Permission(PermissionAsk::read(data)?),
        "permission.replied" => AiEvent::PermissionSettled { request: s("requestID")? },
        "form.replied" | "form.cancelled" => AiEvent::FormSettled { form: s("id")? },
        "session.execution.succeeded" => AiEvent::Finished(Outcome::Succeeded),
        "session.execution.failed" => {
            let message = data.pointer("/error/message").and_then(Value::as_str).unwrap_or("the run failed");
            AiEvent::Finished(Outcome::Failed(message.to_owned()))
        }
        "session.execution.interrupted" => AiEvent::Finished(Outcome::Interrupted),
        _ => return None,
    };
    Some(Streamed::Session(SessionEvent { session, event }))
}

/// A session's last answer as OpenCode stored it, for catching up after the stream missed
/// events ([`Client::snapshot`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// The answer's text and tool calls since the last question, in order.
    pub blocks: Vec<Block>,
    /// How the run ended, once it has.
    pub outcome: Option<Outcome>,
    /// What it waits on, while it still runs.
    pub permission: Option<PermissionAsk>,
    pub form: Option<Form>,
}

impl Snapshot {
    /// The answer's text without its tool calls.
    pub fn text(&self) -> String {
        let parts: Vec<&str> = self.blocks.iter().filter_map(|b| if let Block::Text(t) = b { Some(t.trim()) } else { None }).collect();
        parts.join("\n\n")
    }
}

/// Reads `GET …/message?order=desc` (newest first) back to the last question: what was answered
/// since, and how the run ended if it did (its `idle` message).
fn read_answer(messages: &Value) -> (Vec<Block>, Option<Outcome>) {
    let mut outcome = None;
    let mut newest_first = Vec::new();
    for m in messages.get("data").and_then(Value::as_array).into_iter().flatten() {
        match m.get("type").and_then(Value::as_str) {
            Some("user") => break,
            Some("idle") if outcome.is_none() => {
                outcome = Some(match m.get("outcome").and_then(Value::as_str) {
                    Some("failed") => Outcome::Failed(m.pointer("/error/message").and_then(Value::as_str).unwrap_or("the run failed").to_owned()),
                    Some("interrupted") => Outcome::Interrupted,
                    _ => Outcome::Succeeded,
                });
            }
            Some("assistant") => newest_first.push(m),
            _ => {}
        }
    }
    let mut blocks: Vec<Block> = Vec::new();
    for m in newest_first.into_iter().rev() {
        for c in m.get("content").and_then(Value::as_array).into_iter().flatten() {
            let s = |k: &str| c.get(k).and_then(Value::as_str).map(str::to_owned);
            match c.get("type").and_then(Value::as_str) {
                Some("text") => {
                    let text = s("text").unwrap_or_default();
                    match blocks.last_mut() {
                        Some(Block::Text(t)) => t.push_str(&text),
                        _ => blocks.push(Block::Text(text)),
                    }
                }
                Some("tool") => {
                    let state = match c.pointer("/state/status").and_then(Value::as_str) {
                        Some("completed") => ToolState::Done,
                        Some("error") => ToolState::Failed,
                        _ => ToolState::Running,
                    };
                    let code = c.pointer("/state/input/code").and_then(Value::as_str).map(str::to_owned);
                    blocks.push(Block::Tool { call: s("id").unwrap_or_default(), name: s("name").unwrap_or_default(), state, code });
                }
                _ => {}
            }
        }
    }
    (blocks, outcome)
}

/// A new id for something Rycast names before OpenCode sees it (a session, a question), in
/// OpenCode's form (`packages/schema/src/identifier.ts`): 12 hex digits of the time and a
/// counter, then 14 random letters. Sessions count down so the newest sorts first.
pub fn new_id(prefix: &str, order: Order) -> String {
    use std::hash::BuildHasher;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    const LETTERS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = rycast_platform::wall_ms().wrapping_mul(0x1000).wrapping_add(n & 0xfff);
    let value = match order {
        Order::Ascending => now,
        Order::Descending => !now,
    };
    let time = format!("{:012x}", value & 0xffff_ffff_ffff);
    let seed = std::collections::hash_map::RandomState::new();
    let tail: String = (0..14u64).map(|i| char::from(LETTERS[(seed.hash_one((n, i)) % LETTERS.len() as u64) as usize])).collect();
    format!("{prefix}{time}{tail}")
}

/// How an id sorts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Ascending,
    Descending,
}

/// The service, as Quick AI talks to it.
#[derive(Clone, Debug)]
pub struct Client {
    pub server: Server,
}

impl Client {
    pub fn new(server: Server) -> Self {
        Self { server }
    }

    /// A new session in `directory` named `id` ([`new_id`]) and titled `title`, with the user's
    /// default agent, and `model` (OpenCode's default without one). With `rules`, OpenCode
    /// applies them on top of the agent's (`crate::servers::scope_rules`). Sent again once if
    /// the connection broke mid-answer: the same id gets the same session back.
    pub fn create_session(&self, directory: &str, id: &str, title: &str, model: Option<&ModelRef>, rules: Option<&Value>) -> Result<(), WireError> {
        let mut body = json!({ "id": id, "location": { "directory": directory } });
        if !title.is_empty() {
            body["title"] = Value::String(title.to_owned());
        }
        if let Some(m) = model {
            body["model"] = m.wire();
        }
        if let Some(r) = rules {
            body["permissions"] = r.clone();
        }
        again(|| self.server.json(Method::Post, "/api/session", Some(&body), TIMEOUT)).map(|_| ())
    }

    /// Asks `text` in `session`.
    pub fn prompt(&self, session: &str, text: &str) -> Result<(), WireError> {
        self.prompt_with(session, text, Vec::new())
    }

    /// Asks `text` in `session` with `files` (each as [`crate::attach::wire`] gives it). Named,
    /// so it's sent again once if the connection broke mid-answer without asking it twice.
    pub fn prompt_with(&self, session: &str, text: &str, files: Vec<Value>) -> Result<(), WireError> {
        let mut body = json!({ "id": new_id("msg_", Order::Ascending), "text": text });
        if !files.is_empty() {
            body["files"] = Value::Array(files);
        }
        again(|| self.server.json(Method::Post, &format!("/api/session/{}/prompt", encode(session)), Some(&body), TIMEOUT)).map(|_| ())
    }

    /// Switches `session` to `model` from its next question on.
    pub fn switch_model(&self, session: &str, model: &ModelRef) -> Result<(), WireError> {
        self.server.json(Method::Post, &format!("/api/session/{}/model", encode(session)), Some(&json!({ "model": model.wire() })), TIMEOUT).map(|_| ())
    }

    /// Waits for `directory`'s plugins to start. OpenCode loads a folder when it's first asked
    /// about (after it starts, updates, or dropped the folder as idle), and until its plugins
    /// have started it answers with empty lists rather than waiting: no models, no MCP servers
    /// ("The snapshot may precede initial plugin settlement", `packages/protocol/src/groups/model.ts`).
    /// Its plugin list is empty for as long, which is how OpenCode's own client tells
    /// (`packages/cli-rs/crates/acp/src/catalog.rs` `load`). Models found later still come as
    /// [`Streamed::Models`].
    fn settle(&self, at: &str) {
        let began = Instant::now();
        while began.elapsed() < SETTLE {
            match self.server.json(Method::Get, &format!("/api/plugin?{at}"), None, TIMEOUT) {
                Ok(v) if v.get("data").and_then(Value::as_array).is_some_and(Vec::is_empty) => std::thread::sleep(SETTLE_POLL),
                // Started, or an OpenCode that doesn't say.
                _ => return,
            }
        }
    }

    /// The chat models OpenCode offers in `directory`, and its default.
    pub fn models(&self, directory: &str) -> Result<Catalog, WireError> {
        let at = format!("location%5Bdirectory%5D={}", encode(directory));
        self.settle(&at);
        let models = self.server.json(Method::Get, &format!("/api/model?{at}"), None, TIMEOUT)?;
        let default = self.server.json(Method::Get, &format!("/api/model/default?{at}"), None, TIMEOUT)?;
        // Provider names only head the menu's groups: without them, the ids do.
        let providers = self.server.json(Method::Get, &format!("/api/provider?{at}"), None, TIMEOUT).unwrap_or_default();
        Ok(Catalog::read(&models, &default, &providers))
    }

    /// The MCP servers OpenCode has set up for sessions in `directory`, and their status.
    pub fn mcp_servers(&self, directory: &str) -> Result<Vec<crate::servers::McpServer>, WireError> {
        let at = format!("location%5Bdirectory%5D={}", encode(directory));
        self.settle(&at);
        self.server.json(Method::Get, &format!("/api/mcp?{at}"), None, TIMEOUT).map(|v| crate::servers::read(&v))
    }

    /// Stops `session`'s run.
    pub fn interrupt(&self, session: &str) -> Result<(), WireError> {
        self.server.json(Method::Post, &format!("/api/session/{}/interrupt", encode(session)), None, TIMEOUT).map(|_| ())
    }

    /// Answers one of OpenCode's permission requests.
    pub fn reply_permission(&self, session: &str, request: &str, decision: Decision) -> Result<(), WireError> {
        let path = format!("/api/session/{}/permission/{}/reply", encode(session), encode(request));
        self.server.json(Method::Post, &path, Some(&json!({ "decision": decision.wire() })), TIMEOUT).map(|_| ())
    }

    /// Answers form `form` with `answer` (`{ <field key>: value }`).
    pub fn reply_form(&self, session: &str, form: &str, answer: &Value) -> Result<(), WireError> {
        let path = format!("/api/session/{}/form/{}/reply", encode(session), encode(form));
        self.server.json(Method::Post, &path, Some(&json!({ "answer": answer })), TIMEOUT).map(|_| ())
    }

    /// Cancels form `form`. With `message`, the model reads it and goes on; without, the
    /// question reads as dismissed.
    pub fn cancel_form(&self, session: &str, form: &str, message: Option<&str>) -> Result<(), WireError> {
        let mut path = format!("/api/session/{}/form/{}", encode(session), encode(form));
        if let Some(m) = message {
            path.push_str(&format!("?message={}", encode(m)));
        }
        self.server.json(Method::Delete, &path, None, TIMEOUT).map(|_| ())
    }

    /// What `session` answered since its last question, and whether its run ended, as OpenCode
    /// stored it; while it still runs, the permission request or form it waits on.
    pub fn snapshot(&self, session: &str) -> Result<Snapshot, WireError> {
        let at = encode(session);
        let messages = self.server.json(Method::Get, &format!("/api/session/{at}/message?order=desc&limit=50"), None, TIMEOUT)?;
        let (blocks, outcome) = read_answer(&messages);
        let (mut permission, mut form) = (None, None);
        if outcome.is_none() {
            let list = |what: &str| self.server.json(Method::Get, &format!("/api/session/{at}/{what}"), None, TIMEOUT).map(|v| v.get("data").and_then(Value::as_array).cloned().unwrap_or_default());
            permission = list("permission")?.iter().find_map(PermissionAsk::read);
            form = list("form")?.iter().find_map(Form::read);
        }
        Ok(Snapshot { blocks, outcome, permission, form })
    }

    /// Opens the event stream, asking for only [`EVENT_TYPES`]. An OpenCode that doesn't know
    /// one of them refuses the list (400): then every event comes, and [`decode`] picks.
    pub fn events(&self) -> Result<EventStream, WireError> {
        let types: Vec<String> = EVENT_TYPES.iter().map(|t| format!("types={}", encode(t))).collect();
        match self.server.events(&format!("/api/event?{}", types.join("&")), EVENTS_IDLE) {
            Err(WireError::Status { status: 400, .. }) => self.server.events("/api/event", EVENTS_IDLE),
            other => other,
        }
    }

    /// The client MCP route Rycast attaches its tools on, for sessions in `directory`
    /// (`packages/protocol/src/groups/mcp.ts` `MCP_CLIENT_PATH`).
    pub fn mcp_path(directory: &str, name: &str) -> String {
        format!("/api/experimental/client-mcp?location%5Bdirectory%5D={}&name={}", encode(directory), encode(name))
    }
}

/// Runs `request`, and once more if the connection broke before the answer came (not when
/// nothing answered, or it answered with an error). Only for requests that name what they make.
fn again<T>(request: impl Fn() -> Result<T, WireError>) -> Result<T, WireError> {
    match request() {
        Err(WireError::Io(_)) => request(),
        other => other,
    }
}
