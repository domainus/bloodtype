//! The MCP servers the user set up in OpenCode, as Quick AI scopes a chat to them.
//!
//! Rycast connects to none of them itself: OpenCode holds the connections and the sign-ins
//! (Ryan, Dec 11: no second sign-in). `GET /api/mcp` lists them with their status
//! (`packages/protocol/src/groups/mcp.ts`, `Mcp.Server`), and a chat that asks "@linear …" is an
//! OpenCode session created with a permissions ruleset that denies every *other* server's tools
//! (`POST /api/session`'s `permissions`). OpenCode drops denied tools from the session's tool
//! list and Code Mode catalog ("Session permissions narrow discovery the same way they narrow
//! the tool snapshot", `packages/core/src/session/context.ts`), so the model sees only that
//! server's tools, plus OpenCode's own and Rycast's.
//!
//! After Raycast's `@` mentions of MCP servers (manual.raycast.com/model-context-protocol).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Rycast's own client-hosted server (`tools.rycast.*`): never a server to ask, never denied.
pub const RYCAST: &str = "rycast";

/// Where a server stands in OpenCode (`Mcp.Status`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Connected,
    Pending,
    Disabled,
    Failed,
    NeedsAuth,
}

impl Status {
    fn read(text: &str) -> Option<Self> {
        Some(match text {
            "connected" => Status::Connected,
            "pending" => Status::Pending,
            "disabled" => Status::Disabled,
            "failed" => Status::Failed,
            "needs_auth" => Status::NeedsAuth,
            _ => return None,
        })
    }

    /// What a row says about a server that can't answer now; `None` when it can.
    pub fn note(&self) -> Option<&'static str> {
        match self {
            Status::Connected => None,
            Status::Pending => Some("starting in OpenCode"),
            Status::Disabled => Some("disabled in OpenCode"),
            Status::Failed => Some("failed to start in OpenCode"),
            Status::NeedsAuth => Some("sign in to it in OpenCode"),
        }
    }

    pub fn wire(&self) -> &'static str {
        match self {
            Status::Connected => "connected",
            Status::Pending => "pending",
            Status::Disabled => "disabled",
            Status::Failed => "failed",
            Status::NeedsAuth => "needs_auth",
        }
    }
}

/// One MCP server OpenCode knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServer {
    /// Its name in OpenCode's config (`mcp.servers.<name>`): what `@` takes.
    pub name: String,
    /// `serverInfo.title`, while it's connected and gives one.
    #[serde(default)]
    pub title: Option<String>,
    pub status: Status,
}

impl McpServer {
    /// What rows call it: its own title, else its config name with a capital ("linear" →
    /// "Linear").
    pub fn label(&self) -> String {
        match &self.title {
            Some(t) if !t.trim().is_empty() => t.trim().to_owned(),
            _ => capitalized(&self.name),
        }
    }
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// Reads `GET /api/mcp`'s answer (`{ location, data: [Mcp.Server] }`), Rycast's own server left
/// out, sorted by label.
pub fn read(answer: &Value) -> Vec<McpServer> {
    let list = answer.get("data").unwrap_or(answer);
    let mut servers: Vec<McpServer> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let name = v.get("name")?.as_str()?.to_owned();
            let status = Status::read(v.pointer("/status/status").or_else(|| v.get("status"))?.as_str()?)?;
            let title = v.get("title").and_then(Value::as_str).map(str::to_owned);
            Some(McpServer { name, title, status })
        })
        .filter(|s| s.name != RYCAST)
        .collect();
    servers.sort_by_key(|s| s.label().to_lowercase());
    servers
}

/// A server's namespace in OpenCode: its tools' permission actions are `<namespace>_<tool>`
/// (`packages/core/src/tool/runtime.ts` `normalizedName`).
pub fn namespace(server: &str) -> String {
    server.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

/// The permission rules that leave a session only `scope`'s MCP tools: a deny for every other
/// server's `<namespace>_*`. OpenCode's rules are last-match-wins over the agent's
/// (`packages/core/src/permission/policy.ts`), and a deny can't be undone without an allow, which
/// would also skip OpenCode's own asks. So a deny that would also catch a scoped server's tools
/// (`linear_*` when `linear_eu` is in scope) is left out: that other server stays visible
/// rather than the scoped one vanishing.
pub fn scope_rules(all: &[McpServer], scope: &[String]) -> Value {
    let scoped: Vec<String> = scope.iter().map(|s| namespace(s)).collect();
    let rules: Vec<Value> = all
        .iter()
        .filter(|s| !scope.contains(&s.name))
        .map(|s| namespace(&s.name))
        .filter(|ns| !scoped.iter().any(|kept| kept.starts_with(&format!("{ns}_"))))
        .map(|ns| json!({ "action": format!("{ns}_*"), "resource": "*", "effect": "deny" }))
        .collect();
    Value::Array(rules)
}

/// Leading `@name` words of `text` that name a server in `known` (by config name or label, any
/// case), and the rest. Stops at the first word that isn't such a mention, so an `@` later in
/// a question stays part of it. A mention of a server OpenCode doesn't list stays in the text.
pub fn mentions<'a>(text: &'a str, known: &[McpServer]) -> (Vec<String>, &'a str) {
    let mut scope: Vec<String> = Vec::new();
    let mut rest = text.trim_start();
    while let Some(word) = rest.split_whitespace().next()
        && let Some(name) = word.strip_prefix('@')
        && let Some(server) = find(known, name)
    {
        if !scope.contains(&server.name) {
            scope.push(server.name.clone());
        }
        rest = rest[word.len()..].trim_start();
    }
    (scope, rest)
}

/// The server `name` names: its config name or its label, any case.
pub fn find<'a>(known: &'a [McpServer], name: &str) -> Option<&'a McpServer> {
    known.iter().find(|s| s.name.eq_ignore_ascii_case(name) || s.label().eq_ignore_ascii_case(name))
}

/// The labels of `scope`, joined for a title: "Linear", "Linear and GitHub", "Linear, GitHub and
/// Sentry".
pub fn labels(scope: &[String], known: &[McpServer]) -> String {
    let names: Vec<String> = scope.iter().map(|n| find(known, n).map_or_else(|| capitalized(n), McpServer::label)).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}
