//! OpenCode's session API and event stream, as Quick AI uses them.
//!
//! A Quick AI chat is an ordinary OpenCode session in Rycast's own folder: created with
//! `POST /api/session`, asked with `POST /api/session/:id/prompt`, stopped with
//! `POST /api/session/:id/interrupt`. The session runs the user's default agent, and the model
//! picked in Quick AI's ⌘P menu (`crate::models`).
//! Everything it does arrives on `GET /api/event` as `{ type, data }` JSON
//! (`packages/schema/src/session-event.ts`, `permission.ts`), read here into [`AiEvent`]s.

use std::time::Duration;

use serde_json::{Value, json};

use crate::http::{EventStream, Method, Server, WireError, encode};
use crate::models::{Catalog, ModelRef};

const TIMEOUT: Duration = Duration::from_secs(15);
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
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// One decoded event and the session it's about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionEvent {
    pub session: String,
    pub event: AiEvent,
}

/// Reads one `/api/event` payload. `None` for everything Quick AI doesn't show.
pub fn decode(payload: &str) -> Option<SessionEvent> {
    let v: Value = serde_json::from_str(payload).ok()?;
    let ty = v.get("type")?.as_str()?;
    let data = v.get("data")?;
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
        "permission.asked" => AiEvent::Permission(PermissionAsk {
            request: s("id")?,
            action: s("action").unwrap_or_default(),
            resources: data.get("resources").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default(),
            message: s("message"),
        }),
        "permission.replied" => AiEvent::PermissionSettled { request: s("requestID")? },
        "session.execution.succeeded" => AiEvent::Finished(Outcome::Succeeded),
        "session.execution.failed" => {
            let message = data.pointer("/error/message").and_then(Value::as_str).unwrap_or("the run failed");
            AiEvent::Finished(Outcome::Failed(message.to_owned()))
        }
        "session.execution.interrupted" => AiEvent::Finished(Outcome::Interrupted),
        _ => return None,
    };
    Some(SessionEvent { session, event })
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

    /// A new session in `directory`, with the user's default agent, and `model` (OpenCode's
    /// default without one). With `rules`, OpenCode applies them on top of the agent's
    /// (`crate::servers::scope_rules`). Returns its id.
    pub fn create_session(&self, directory: &str, model: Option<&ModelRef>, rules: Option<&Value>) -> Result<String, WireError> {
        let mut body = json!({ "location": { "directory": directory } });
        if let Some(m) = model {
            body["model"] = m.wire();
        }
        if let Some(r) = rules {
            body["permissions"] = r.clone();
        }
        let v = self.server.json(Method::Post, "/api/session", Some(&body), TIMEOUT)?;
        let info = v.get("data").unwrap_or(&v);
        info.get("id").and_then(Value::as_str).map(str::to_owned).ok_or_else(|| WireError::Shape("no session id in the answer".into()))
    }

    /// Asks `text` in `session`.
    pub fn prompt(&self, session: &str, text: &str) -> Result<(), WireError> {
        self.prompt_with(session, text, Vec::new())
    }

    /// Asks `text` in `session` with `files` (each as [`crate::attach::wire`] gives it).
    pub fn prompt_with(&self, session: &str, text: &str, files: Vec<Value>) -> Result<(), WireError> {
        let mut body = json!({ "text": text });
        if !files.is_empty() {
            body["files"] = Value::Array(files);
        }
        self.server.json(Method::Post, &format!("/api/session/{}/prompt", encode(session)), Some(&body), TIMEOUT).map(|_| ())
    }

    /// Switches `session` to `model` from its next question on.
    pub fn switch_model(&self, session: &str, model: &ModelRef) -> Result<(), WireError> {
        self.server.json(Method::Post, &format!("/api/session/{}/model", encode(session)), Some(&json!({ "model": model.wire() })), TIMEOUT).map(|_| ())
    }

    /// The chat models OpenCode offers in `directory`, and its default.
    pub fn models(&self, directory: &str) -> Result<Catalog, WireError> {
        let at = format!("location%5Bdirectory%5D={}", encode(directory));
        let models = self.server.json(Method::Get, &format!("/api/model?{at}"), None, TIMEOUT)?;
        let default = self.server.json(Method::Get, &format!("/api/model/default?{at}"), None, TIMEOUT)?;
        // Provider names only head the menu's groups: without them, the ids do.
        let providers = self.server.json(Method::Get, &format!("/api/provider?{at}"), None, TIMEOUT).unwrap_or_default();
        Ok(Catalog::read(&models, &default, &providers))
    }

    /// The MCP servers OpenCode has set up for sessions in `directory`, and their status.
    pub fn mcp_servers(&self, directory: &str) -> Result<Vec<crate::servers::McpServer>, WireError> {
        let at = format!("location%5Bdirectory%5D={}", encode(directory));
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

    /// Opens the event stream.
    pub fn events(&self) -> Result<EventStream, WireError> {
        self.server.events("/api/event", EVENTS_IDLE)
    }

    /// The client MCP route Rycast attaches its tools on, for sessions in `directory`
    /// (`packages/protocol/src/groups/mcp.ts` `MCP_CLIENT_PATH`).
    pub fn mcp_path(directory: &str, name: &str) -> String {
        format!("/api/experimental/client-mcp?location%5Bdirectory%5D={}&name={}", encode(directory), encode(name))
    }
}
