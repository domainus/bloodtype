//! Rycast as an MCP server that OpenCode reaches over its own WebSocket.
//!
//! OpenCode's service lets a client host MCP tools for it: the client opens
//! `/api/experimental/client-mcp` and answers MCP JSON-RPC 2.0 requests on that socket
//! (`packages/server/src/mcp/client.ts`; opencode-rune's `rune_mcp` does the same). The tools
//! then join Code Mode as `tools.rycast.<name>`, and each call passes OpenCode's own permission
//! rules first (action `rycast_<name>`), so Rycast adds no prompts of its own.
//!
//! This module only reads and writes the protocol: [`handle`] turns one text frame into a
//! reply to send, or a tool call for the caller to run (on the UI thread), whose answer goes
//! back through [`result`].

use serde_json::{Value, json};

/// The newest MCP revision Rycast speaks. An older one asked for is echoed back.
const PROTOCOL: &str = "2025-11-25";

/// One tool Rycast offers.
#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// JSON Schema of its arguments (an `object`).
    pub input_schema: Value,
    /// Only reads: OpenCode may call it again freely (`readOnlyHint`).
    pub read_only: bool,
}

/// What a frame asks of Rycast.
#[derive(Debug)]
pub enum Handled {
    /// Send this frame back.
    Reply(String),
    /// Run a tool, then send [`result`] with this `id`.
    Call { id: Value, name: String, arguments: Value, session: Option<String> },
    /// A notification or a reply to nothing: nothing to send.
    Nothing,
}

/// Reads one text frame.
pub fn handle(frame: &str, tools: &[Tool]) -> Handled {
    let Ok(msg) = serde_json::from_str::<Value>(frame) else {
        return Handled::Reply(error(Value::Null, -32700, "parse error"));
    };
    let Some(method) = msg.get("method").and_then(Value::as_str) else { return Handled::Nothing };
    // A request without an id is a notification (`notifications/initialized`, `…/cancelled`).
    let Some(id) = msg.get("id").cloned() else { return Handled::Nothing };
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL);
            let version = if asked < PROTOCOL { asked } else { PROTOCOL };
            Handled::Reply(ok(id, json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": true } },
                "serverInfo": { "name": "rycast", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Rycast is the user's keyboard launcher on this computer. Its tools search and open apps, run launcher commands and plugin actions, and read or change Rycast's own settings (hotkeys, aliases, preferences). For anything about Rycast itself, including making or changing a Rycast plugin (commands, views, calculator units and phrases), load the `rycast` skill first.",
            })))
        }
        "ping" => Handled::Reply(ok(id, json!({}))),
        "tools/list" => Handled::Reply(ok(id, json!({ "tools": tools.iter().map(listed).collect::<Vec<_>>() }))),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else { return Handled::Reply(error(id, -32602, "tools/call needs a name")) };
            if !tools.iter().any(|t| t.name == name) {
                return Handled::Reply(error(id, -32602, &format!("unknown tool {name}")));
            }
            let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let session = params.pointer("/_meta/ai.opencode~1sessionID").and_then(Value::as_str).map(str::to_owned);
            Handled::Call { id, name: name.to_owned(), arguments, session }
        }
        _ => Handled::Reply(error(id, -32601, &format!("method not found: {method}"))),
    }
}

/// The answer to a [`Handled::Call`]: `text` is shown to the model; `failed` marks it an error.
pub fn result(id: Value, text: &str, failed: bool) -> String {
    ok(id, json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
}

/// Tells OpenCode the tool list changed (plugins reloaded).
pub fn list_changed() -> String {
    json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" }).to_string()
}

fn listed(t: &Tool) -> Value {
    json!({
        "name": t.name,
        "description": t.description,
        "inputSchema": t.input_schema,
        "annotations": { "readOnlyHint": t.read_only, "destructiveHint": false, "openWorldHint": false },
    })
}

fn ok(id: Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn error(id: Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}
