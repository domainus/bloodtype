//! Calling one MCP tool with no model, through OpenCode (`MCP.Call`, saved Code Mode programs).
//!
//! OpenCode holds every MCP connection and sign-in, and has no HTTP route that calls a tool
//! outside a model's turn. So Rycast writes a small OpenCode plugin into its own Quick AI folder
//! ([`install`], `opencode/bloodtype-mcp.ts`) that offers one over OpenCode's plugin RPC route,
//! `POST /api/rpc/rycast.mcp/call`. Each call names a session Rycast created for these calls, so
//! OpenCode's permission rules run as they do for a model's call.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::http::{Method, Server, WireError, encode};
use crate::opencode::Client;

/// The plugin, as OpenCode loads it.
const PLUGIN: &str = include_str!("../opencode/bloodtype-mcp.ts");
/// A tool may take a while (a search across a big workspace).
const TIMEOUT: Duration = Duration::from_secs(120);

/// Writes the plugin as `<workspace>/.opencode/plugins/rycast-mcp.ts`, replacing an older copy.
pub fn install(workspace: &Path) -> std::io::Result<()> {
    let dir = workspace.join(".opencode").join("plugins");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join("rycast-mcp.ts");
    // Shared with Blood Type, whose names it has.
    let text = PLUGIN.replace("BloodType", "Rycast").replace("Blood Type", "Rycast").replace("bloodtype", "rycast");
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&file, text)?;
    }
    Ok(())
}

/// Why a call failed.
#[derive(Debug)]
pub enum CallError {
    /// The session calls run in is gone (OpenCode was reset): make another and try again.
    NoSession,
    /// OpenCode answers, but not to the plugin's route (an OpenCode without plugin RPC, or the
    /// plugin didn't load).
    NoBridge(String),
    /// The tool, its server or OpenCode refused or failed it.
    Failed(String),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::NoSession => f.write_str("OpenCode lost Rycast's session"),
            CallError::NoBridge(e) => write!(f, "OpenCode didn't load Rycast's MCP bridge (is it new enough for plugin RPC?): {e}"),
            CallError::Failed(e) => f.write_str(e),
        }
    }
}

/// A session to call tools in, in `directory`. Returns its id.
pub fn session(server: &Server, directory: &str) -> Result<String, String> {
    let id = crate::opencode::new_id("ses_", crate::opencode::Order::Descending);
    Client::new(server.clone()).create_session(directory, &id, "Rycast tool calls", None, None).map_err(|e| format!("OpenCode couldn't start a session for tool calls: {e}"))?;
    Ok(id)
}

/// Calls `tool` of MCP server `namespace` (`tools.<namespace>.<tool>` in Code Mode) with `args`.
/// Resolves with the tool's output: its structured result, or JSON its text holds, or the text.
pub fn call(server: &Server, directory: &str, session: &str, namespace: &str, tool: &str, args: &Value) -> Result<Value, CallError> {
    let path = format!("/api/rpc/rycast.mcp/call?location%5Bdirectory%5D={}", encode(directory));
    let input = json!({ "input": { "sessionID": session, "tool": format!("{namespace}_{tool}"), "args": args } });
    match server.json(Method::Post, &path, Some(&input), TIMEOUT) {
        Ok(v) => Ok(output(v.get("output").unwrap_or(&v))),
        Err(WireError::Status { status, body }) => Err(refused(status, &body)),
        Err(e) => Err(CallError::Failed(e.to_string())),
    }
}

/// What the plugin answered with: `{ output, text }`.
fn output(v: &Value) -> Value {
    match v.get("output") {
        Some(o) if !o.is_null() => o.clone(),
        _ => match v.get("text").and_then(Value::as_str) {
            Some(t) => serde_json::from_str(t.trim()).unwrap_or_else(|_| Value::String(t.to_owned())),
            None => Value::Null,
        },
    }
}

/// An error answer: OpenCode's `RpcError` (`{ type, message, data }`), a missing session, or
/// a route that isn't there.
fn refused(status: u16, body: &str) -> CallError {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let message = v.get("message").and_then(Value::as_str).unwrap_or(body).to_owned();
    let kind = v.get("type").and_then(Value::as_str).unwrap_or_default();
    if message.contains("Session not found") || v.get("_tag").and_then(Value::as_str) == Some("SessionNotFoundError") {
        return CallError::NoSession;
    }
    if status == 404 || kind.starts_with("rpc.") && kind != "rpc.invalid_output" {
        return CallError::NoBridge(message);
    }
    CallError::Failed(message)
}
