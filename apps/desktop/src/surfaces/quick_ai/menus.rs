//! Quick AI's menus and rows in the launcher.
//!
//! - The ⌘P model menu, on the search bar's dropdown that plugin lists use
//!   (`launcher::list::dropdown_button` / `dropdown_panel`): Quick AI's frame carries a
//!   [`Dropdown`] of OpenCode's models, grouped by provider, and the frame's `live.filter` is the
//!   pick. Picking one (↵, a click, `rycast filter`) lands in [`pick_at`]; `rycast ai model` in
//!   `rycast_feature_quick_ai::models`. Raycast's Quick AI has the same ⌘P model menu; Tinycast
//!   has none (one provider, one model).
//! - Asking with one MCP server: an "Ask Linear" command per server the user set up in OpenCode,
//!   and `@linear …` typed in root search. Both start a chat whose OpenCode session sees only
//!   that server's tools (`rycast_ai::servers::scope_rules`). Rycast connects to no server
//!   itself: OpenCode lists them (`GET /api/mcp`) and holds their connections and sign-ins.
//!   After Raycast's MCP support (manual.raycast.com/model-context-protocol).

use rune::{TextEdit, Tx};
use rycast_ai::models::{Catalog, ModelRef, Pick};
use rycast_ai::servers::{self, McpServer};
use rycast_catalog::{Icon, Item, Kind as CatalogKind};
use rycast_feature_quick_ai::QuickAiHost;
use rycast_feature_quick_ai::machine::Event;
use rycast_feature_quick_ai::models::DEFAULT;
use rycast_feature_quick_ai::offered::Models;

use crate::App;
use crate::launcher::items::{Group, Kind, Row, Target};
use crate::launcher::views::{Content, Dropdown, DropdownOption, Section, Source};
use crate::shell::core::{core_mut, save_catalog};

/// The scheme of "Ask …" commands' action ids (`ask:linear`).
pub const SCHEME: &str = "ask";
const ICON: &str = "@";
/// The catalog slice the "Ask …" commands are published in.
const SLICE: &str = "mcp";

/// The menu for `catalog`: "Default" first, then each provider's models under its name.
fn dropdown(catalog: &Catalog, pick: &Pick) -> Dropdown {
    let default = match &catalog.default {
        Some(m) => format!("Default ({})", catalog.name_of(m)),
        None => "Default".into(),
    };
    let mut options = vec![DropdownOption { title: default, value: DEFAULT.into(), ..DropdownOption::default() }];
    let mut sections = vec![Section::default()];
    // A pick OpenCode no longer lists (its provider signed out) still shows, so the bar says
    // what questions go to.
    if let Pick::Model(m) = pick
        && catalog.get(m).is_none()
    {
        options.push(DropdownOption { title: format!("{m} (unavailable)"), value: m.to_string(), ..DropdownOption::default() });
    }
    for model in &catalog.models {
        if sections.last().and_then(|s| s.title.as_deref()) != Some(model.provider_name.as_str()) {
            sections.push(Section { title: Some(model.provider_name.clone()), subtitle: None });
        }
        options.push(DropdownOption { title: model.name.clone(), value: model.model.to_string(), section: sections.len() - 1, ..DropdownOption::default() });
    }
    Dropdown { tooltip: Some("Model".into()), options, sections, value: None, store: false }
}

fn value(pick: &Pick) -> String {
    match pick {
        Pick::Default => DEFAULT.into(),
        Pick::Model(m) => m.to_string(),
    }
}

/// Puts the menu on Quick AI's frame (when it's on the stack). No list yet, no menu: ⌘P does
/// nothing until OpenCode answers.
pub fn show_models(s: &mut App) {
    let m = &s.quick_ai().m;
    let (menu, filter) = match &m.models {
        Models::Loaded(c) => (Some(dropdown(c, &m.pick)), Some(value(&m.pick))),
        Models::Unknown | Models::Loading | Models::Failed(_) => (None, None),
    };
    for frame in s.launcher.stack.iter_mut().filter(|f| f.source == Source::Ai) {
        if let Content::Ready { data, .. } = &mut frame.content {
            data.dropdown.clone_from(&menu);
        }
        frame.live.filter.clone_from(&filter);
    }
}

/// The menu's choice `index` was picked.
pub fn pick_at(s: &mut App, index: usize) {
    let Some(frame) = s.launcher.stack.last() else { return };
    let Some(value) = frame.data().and_then(|d| d.dropdown.as_ref()).and_then(|d| d.options.get(index)).map(|o| o.value.clone()) else { return };
    let pick = if value == DEFAULT {
        Pick::Default
    } else {
        match value.parse::<ModelRef>() {
            Ok(m) => Pick::Model(m),
            Err(_) => return,
        }
    };
    rycast_feature_quick_ai::dispatch(s, Event::PickModel(pick));
}

/// Publishes an Ask command for each MCP server OpenCode lists.
pub fn publish_servers(s: &mut App) {
    let items = s.quick_ai().m.servers.list().iter().map(item).collect();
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

/// "Ask Linear" (`ask:linear`): Quick AI in a chat with only Linear's tools, asking `text` when
/// there is some.
pub fn ask(s: &mut App, server: &str, text: Option<&str>, tx: &mut Tx) {
    super::open(s, None, tx);
    let now_ms = rycast_platform::wall_ms();
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => rycast_feature_quick_ai::dispatch(s, Event::AskFresh { text: format!("@{server} {t}"), now_ms }),
        None => rycast_feature_quick_ai::dispatch(s, Event::Scope { scope: vec![server.to_owned()], now_ms }),
    }
}

/// Root search's text changed: an `@` alone asks OpenCode for its servers again (connecting
/// first if Quick AI hasn't yet this run), so a server set up a minute ago shows.
pub fn typed(s: &mut App, query: &str) {
    if query.trim() == "@" {
        rycast_feature_quick_ai::dispatch(s, Event::WantServers);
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
    let known = s.quick_ai().m.servers.list();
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

