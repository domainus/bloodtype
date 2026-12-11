//! OpenCode's MCP servers, as Quick AI last heard of them: kept across launches so the "Ask …"
//! commands show before OpenCode answers. The rows and `@` mentions they make are the
//! launcher's (`surfaces/quick_ai`).

use rycast_ai::servers::McpServer;

use crate::QuickAiHost;

const CACHE: rycast_store::Doc<Vec<McpServer>> = rycast_store::Doc::new("mcp-servers");

/// Reads the cached list at startup.
pub fn load(h: &mut dyn QuickAiHost) {
    let list = h.services().store.read(&CACHE);
    h.quick_ai_mut().m.servers = crate::machine::Servers::Cached(list);
    h.servers_changed();
}

/// The list changed: the cache, and the rows.
pub fn show(h: &mut dyn QuickAiHost) {
    h.services().store.write(&CACHE, &h.quick_ai().m.servers.list().to_vec());
    h.servers_changed();
}

/// Whether OpenCode lists `server` (an "Ask …" command can run).
pub fn exists(h: &dyn QuickAiHost, server: &str) -> bool {
    h.quick_ai().m.servers.list().iter().any(|x| x.name == server)
}

/// What `rycast ai servers` reports.
pub fn list(h: &dyn QuickAiHost) -> rycast_control::Reply {
    use rycast_control::proto::ServerInfo;
    let m = &h.quick_ai().m;
    let error = match &m.servers {
        crate::machine::Servers::Failed { error, .. } => Some(error.clone()),
        _ => None,
    };
    let servers = m.servers.list().iter().map(|x| ServerInfo { name: x.name.clone(), title: x.label(), status: x.status.wire().to_owned() }).collect();
    rycast_control::Reply::Servers { servers, error }
}
