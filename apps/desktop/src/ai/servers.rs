//! Asking Quick AI with one MCP server: an "Ask Linear" command per server the user set up in
//! OpenCode, and `@linear …` typed in root search. Both start a chat whose OpenCode session sees
//! only that server's tools (`rycast_ai::servers::scope_rules`). Rycast connects to no server
//! itself: OpenCode lists them (`GET /api/mcp`, as opencode-rune's Settings does) and holds their
//! connections and sign-ins.
//!
//! After Raycast's MCP support: an "Ask <server>" command and `@` mentions of a server in AI
//! chats (manual.raycast.com/model-context-protocol). Tools as root commands come later, if at
//! all (Ryan, Dec 11).

use rune::{TextEdit, Tx};
use rycast_ai::servers::{self, McpServer};
use rycast_catalog::{Icon, Item, Kind as CatalogKind};

use super::machine::Event;
use super::{dispatch, state, state_mut};
use crate::App;
use crate::launcher::items::{Group, Kind, Row, Target};
use crate::shell::core::{core_mut, save_catalog};

/// The last list OpenCode gave, so the rows are there before Quick AI first connects.
const CACHE: rycast_store::Doc<Vec<McpServer>> = rycast_store::Doc::new("mcp-servers");
/// The catalog slice of "Ask …" commands.
const SLICE: &str = "mcp";
/// The "Ask …" commands' action ids: `ask:<server>`.
pub const SCHEME: &str = "ask";
const ICON: &str = "@";

/// Reads the cached list at startup and publishes its rows.
pub fn load(s: &mut App) {
    let list = super::history::store(s).read(&CACHE);
    state_mut(s).m.servers = super::machine::Servers::Cached(list);
    publish_rows(s);
}

/// The list changed: new rows, and the cache.
pub fn show(s: &mut App) {
    super::history::store(s).write(&CACHE, &state(s).m.servers.list().to_vec());
    publish_rows(s);
}

fn publish_rows(s: &mut App) {
    let items = state(s).m.servers.list().iter().map(item).collect();
    let c = core_mut(s);
    if c.catalog.set(SLICE, items) {
        save_catalog(c);
    }
}

fn item(server: &McpServer) -> Item {
    let label = server.label();
    let mut it = Item::new(format!("{SCHEME}:{}", server.name), format!("Ask {label}"), CatalogKind::Command);
    it.subtitle = Some(match server.status.note() {
        Some(note) => format!("MCP server, {note}"),
        None => format!("Quick AI with {label}'s tools"),
    });
    it.keywords = vec![server.name.clone(), "mcp".into(), "ai".into(), "@".into()];
    it.icon = Icon::Glyph(ICON.into());
    // "ask linear what's blocking me", or an alias followed by the question.
    it.argument = Some("Question".into());
    it
}

/// Whether OpenCode lists `server` (an "Ask …" command can run).
pub fn exists(s: &App, server: &str) -> bool {
    state(s).m.servers.list().iter().any(|x| x.name == server)
}

/// "Ask Linear" (`ask:linear`): Quick AI in a chat with only Linear's tools, asking `text` when
/// there is some.
pub fn ask(s: &mut App, server: &str, text: Option<&str>, tx: &mut Tx) {
    super::open(s, None, tx);
    let now_ms = rycast_platform::wall_ms();
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => dispatch(s, Event::AskFresh { text: format!("@{server} {t}"), now_ms }),
        None => dispatch(s, Event::Scope { scope: vec![server.to_owned()], now_ms }),
    }
}

/// Root search's text changed: an `@` alone asks OpenCode for its servers again (connecting
/// first if Quick AI hasn't yet this run), so a server set up a minute ago shows.
pub fn typed(s: &mut App, query: &str) {
    if query.trim() == "@" {
        dispatch(s, Event::WantServers);
    }
}

/// Root search's rows when the query starts with `@`, `None` otherwise (or when no leading word
/// names a server OpenCode lists, so the text is searched as usual).
///
/// - While a mention is being typed ("@li"), the servers it could be, to complete with ↵ or ⇥.
/// - After whole mentions ("@linear what's blocking me"), one row that asks the rest with
///   those servers.
pub fn rows(s: &App, query: &str) -> Option<Vec<Row>> {
    let q = query.trim_start();
    if !q.starts_with('@') {
        return None;
    }
    let known = state(s).m.servers.list();
    let (scope, rest) = servers::mentions(q, known);
    if let Some(partial) = rest.strip_prefix('@').filter(|p| !p.chars().any(char::is_whitespace)) {
        let low = partial.to_lowercase();
        let rows: Vec<Row> = known
            .iter()
            .filter(|x| !scope.contains(&x.name))
            .filter(|x| x.name.to_lowercase().starts_with(&low) || x.label().to_lowercase().starts_with(&low))
            .map(|x| Row {
                target: Target::Mention(x.name.clone()),
                title: format!("@{}", x.name),
                detail: match x.status.note() {
                    Some(note) => format!("Ask {}: {note}", x.label()),
                    None => format!("Ask {}", x.label()),
                },
                icon: Icon::Glyph(ICON.into()),
                badge: None,
                root: Some((Group::Mentions, Kind::McpServer)),
            })
            .collect();
        // Nothing matches (or OpenCode isn't asked yet): search the text as usual.
        return (!rows.is_empty()).then_some(rows);
    }
    if scope.is_empty() {
        return None;
    }
    let who = servers::labels(&scope, known);
    let title = if rest.trim().is_empty() { format!("Ask {who}") } else { format!("Ask {who} “{}”", rest.trim()) };
    let notes: Vec<String> = scope.iter().filter_map(|n| servers::find(known, n)).filter_map(|x| x.status.note().map(|note| format!("{}: {note}", x.label()))).collect();
    Some(vec![Row { target: Target::AskAi, title, detail: notes.join(" · "), icon: Icon::Glyph(ICON.into()), badge: None, root: Some((Group::Mentions, Kind::QuickAi)) }])
}

/// ↵ or ⇥ on a server being typed after `@`: completes the mention ("@li" → "@linear ").
pub fn complete(s: &mut App, server: &str, tx: &mut Tx) {
    let text = s.launcher.query.text.clone();
    let start = text.trim_end().rfind('@').unwrap_or(0);
    let done = format!("{}@{server} ", &text[..start]);
    let mut query = TextEdit::new(&done);
    query.set_caret(done.len());
    query.focused = true;
    s.launcher.query = query;
    crate::launcher::view::query_changed(s, tx);
}

/// What `rycast ai servers` reports.
pub fn list(s: &App) -> rycast_control::Reply {
    use rycast_control::proto::ServerInfo;
    let m = &state(s).m;
    let error = match &m.servers {
        super::machine::Servers::Failed { error, .. } => Some(error.clone()),
        _ => None,
    };
    let servers = m.servers.list().iter().map(|x| ServerInfo { name: x.name.clone(), title: x.label(), status: x.status.wire().to_owned() }).collect();
    rycast_control::Reply::Servers { servers, error }
}
