//! Quick AI without the UI: everything about talking to the local OpenCode service, and the
//! chats Rycast keeps of it.
//!
//! - [`http`]: a small HTTP/1.1 client for a server on this machine (JSON requests and a
//!   server-sent event stream). OpenCode's service listens on `127.0.0.1`, so there is no TLS.
//! - [`ws`]: the WebSocket client the MCP bridge uses.
//! - [`service`]: finds the service OpenCode's desktop app runs (`service.json`), or starts
//!   `opencode serve --service`.
//! - [`opencode`]: its session API and its `/api/event` stream, read into [`opencode::AiEvent`]s.
//! - [`models`]: the models OpenCode offers and the one Quick AI asks with.
//! - [`mcp`]: Rycast as a client-hosted MCP server, answering OpenCode over that WebSocket.
//! - [`servers`]: the MCP servers set up in OpenCode, and scoping a chat to some of them.
//! - [`bridge`]: calling one MCP tool with no model, through a small OpenCode plugin.
//! - [`forms`]: the questions a session asks the user (the `question` tool, MCP forms).
//! - [`chat`]: the chats Rycast keeps, and when a summon starts a new one.
//! - [`attach`]: files pasted into a question, and how they go to OpenCode.
//!
//! Headless: no Rune. Every call here may block: callers run it off the UI thread.

#![forbid(unsafe_code)]

pub mod attach;
pub mod bridge;
pub mod chat;
pub mod forms;
pub mod http;
pub mod mcp;
pub mod models;
pub mod opencode;
pub mod servers;
pub mod service;
pub mod ws;
