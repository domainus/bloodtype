//! The rows the launcher shows: root search (the calculator's answer, then the catalog ranked
//! by `rycast-search`, then up to five files from file search, then plugin fallbacks), or the
//! top view's filtered rows.

use rycast_catalog::{Icon, RANK_LIMIT};

use crate::App;
use crate::shell::actions::ActionId;
use crate::shell::core::core;

/// What a row does when picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A catalog item, by its action id (parsed from the catalog key).
    Action(ActionId),
    /// A plugin fallback, run with the query.
    Fallback(ActionId),
    /// An item that takes text, typed after its keyword ("gh rycast"): its key, the keyword and
    /// the text.
    Argument { key: ActionId, word: String, text: String },
    /// Row `index` of the top view's items.
    ViewItem(usize),
    /// The calculator's answer to the query: ↵ copies it, ⌘↵ pastes it.
    Answer(rycast_feature_calculator::Shown),
    /// Ask Quick AI the query (the last root row, as Raycast's "Ask AI" is; ⇥ does the same).
    /// Leading `@server` words scope the chat (`surfaces::quick_ai::menus`).
    AskAi,
    /// An MCP server whose `@` mention is being typed: ↵ or ⇥ completes it.
    Mention(String),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub target: Target,
    pub title: String,
    pub detail: String,
    pub icon: Icon,
    /// A quiet badge: the alias or hotkey the user gave it.
    pub badge: Option<String>,
    /// Root search's group for the row, and what it is; `None` in a view.
    pub root: Option<(Group, Kind)>,
}

/// Root search's groups, each under its heading (after Raycast's root search).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Calculator,
    /// With nothing typed: what the user pinned, in their order (Raycast's Favorites).
    Favorites,
    /// With nothing typed: what the user opens most.
    Suggestions,
    /// With nothing typed: the rest, by kind.
    Applications,
    Commands,
    Items,
    /// The catalog's matches for what's typed.
    Results,
    Files,
    /// Plugin fallbacks and Quick AI, run with what's typed.
    UseWith,
    /// With `@` typed: the MCP servers to ask with.
    Mentions,
}

impl Group {
    pub fn heading(self, query: &str) -> String {
        match self {
            Group::Calculator => "Calculator".into(),
            Group::Favorites => "Favorites".into(),
            Group::Suggestions => "Suggestions".into(),
            Group::Applications => "Applications".into(),
            Group::Commands => "Commands".into(),
            Group::Items => "Items".into(),
            Group::Results => "Results".into(),
            Group::Files => "Files".into(),
            Group::UseWith => format!("Use “{}” with…", query.trim()),
            Group::Mentions => "Ask Quick AI with".into(),
        }
    }
}

/// What a root row is, shown quietly at its right end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Application,
    Command,
    Item,
    File,
    Folder,
    Calculator,
    QuickAi,
    McpServer,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Application => "Application",
            Kind::Command => "Command",
            Kind::Item => "Item",
            Kind::File => "File",
            Kind::Folder => "Folder",
            Kind::Calculator => "Calculator",
            Kind::QuickAi => "Quick AI",
            Kind::McpServer => "MCP Server",
        }
    }

    fn of(kind: rycast_catalog::Kind) -> Kind {
        match kind {
            rycast_catalog::Kind::App => Kind::Application,
            rycast_catalog::Kind::Command | rycast_catalog::Kind::PluginCommand => Kind::Command,
            rycast_catalog::Kind::PluginItem => Kind::Item,
        }
    }
}

/// The rows showing now.
pub fn rows(s: &App) -> Vec<Row> {
    let query = s.launcher.query.text.as_str();
    match s.launcher.stack.last() {
        Some(frame) => {
            let Some(data) = frame.data() else { return Vec::new() };
            frame
                .rows(query)
                .into_iter()
                .map(|i| {
                    let it = &data.items[i];
                    Row {
                        target: Target::ViewItem(i),
                        title: it.title.clone(),
                        detail: it.subtitle.clone().unwrap_or_default(),
                        icon: it.icon.clone(),
                        // For the CLI's report; the panel draws the accessories themselves.
                        badge: it.accessories.iter().map(|a| a.summary()).reduce(|a, b| format!("{a} · {b}")),
                        root: None,
                    }
                })
                .collect()
        }
        None => root(s, query),
    }
}

fn root(s: &App, query: &str) -> Vec<Row> {
    // "@linear …" is a question for Quick AI with that server, nothing to search for.
    if let Some(rows) = crate::surfaces::quick_ai::menus::rows(s, query) {
        return rows;
    }
    let c = core(s);
    let now = rycast_platform::wall_ms();
    let mut rows: Vec<Row> = Vec::new();
    // First, as Raycast and Tinycast put the calculator above every other result.
    if let Some(a) = rycast_feature_calculator::answer(s, query) {
        rows.push(Row { title: a.text.clone(), detail: a.note.clone().unwrap_or_else(|| "Calculator".into()), icon: Icon::Glyph("=".into()), badge: None, root: Some((Group::Calculator, Kind::Calculator)), target: Target::Answer(a) });
    }
    let typed = !query.trim().is_empty();
    // Rows that take the rest of the query ("gh rycast"). One reached by the user's own alias
    // leads; one reached by a keyword it shares with others ("ai" for every Ask …) waits under
    // any item whose title is what was typed ("ai chat history" opens AI Chat History).
    let mut by_alias: Vec<Row> = Vec::new();
    let mut by_keyword: Vec<Row> = Vec::new();
    if let Some((items, text)) = c.catalog.with_argument(query, now) {
        let word = query.split_whitespace().next().unwrap_or_default();
        for item in items {
            let Ok(key) = item.key.parse::<ActionId>() else { continue };
            let name = item.argument.as_deref().unwrap_or("Text");
            let row = Row {
                target: Target::Argument { key, word: word.to_owned(), text: text.to_owned() },
                title: item.title.clone(),
                detail: if text.is_empty() { format!("Type a {} after “{word}”", name.to_lowercase()) } else { format!("{name}: {text}") },
                icon: item.icon.clone(),
                badge: Some(word.to_owned()),
                root: Some((Group::Results, Kind::of(item.kind))),
            };
            if c.catalog.aliases().get(&item.key).is_some_and(|a| a.trim().eq_ignore_ascii_case(word)) {
                by_alias.push(row);
            } else {
                by_keyword.push(row);
            }
        }
    }
    rows.append(&mut by_alias);
    let row = |item: &rycast_catalog::Item, group: Group| -> Option<Row> {
        let id = item.key.parse::<ActionId>().ok()?;
        let alias = c.catalog.aliases().get(&item.key).map(str::to_owned);
        let hotkey = s.kernel.hotkeys.chord(&item.key).map(crate::shell::keycaps);
        Some(Row {
            target: Target::Action(id),
            title: item.title.clone(),
            detail: item.subtitle.clone().unwrap_or_default(),
            icon: item.icon.clone(),
            badge: hotkey.or(alias),
            root: Some((group, Kind::of(item.kind))),
        })
    };
    // With nothing typed, the user's favorites lead in their own order, as in Raycast's root
    // search; a favorite whose item is gone (an uninstalled app) waits unseen until it returns.
    // Typed, a favorite ranks like anything else.
    let favorites = c.catalog.favorites();
    if !typed {
        rows.extend(favorites.iter().filter_map(|key| c.catalog.get(key)).filter_map(|item| row(item, Group::Favorites)));
    }
    let ranked: Vec<Row> = c.catalog.rank(query, now, RANK_LIMIT).into_iter().filter(|item| typed || !favorites.contains(&item.key)).filter_map(|item| {
            let kind = Kind::of(item.kind);
            let group = match (typed, kind) {
                (true, _) => Group::Results,
                (false, _) if c.catalog.visits().has(&item.key) => Group::Suggestions,
                (false, Kind::Application) => Group::Applications,
                (false, Kind::Item) => Group::Items,
                (false, _) => Group::Commands,
            };
            row(item, group)
    }).collect();
    let typed_lower = query.trim().to_lowercase();
    let titled = ranked.iter().take_while(|r| !typed_lower.is_empty() && r.title.to_lowercase().starts_with(&typed_lower)).count();
    let mut ranked = ranked.into_iter();
    rows.extend(ranked.by_ref().take(titled));
    rows.append(&mut by_keyword);
    rows.extend(ranked);
    // After every catalog row, as Nanolight lists files under apps (`results.zig`).
    rows.extend(rycast_feature_file_search::root_hits(s, query).into_iter().map(|h| Row {
        icon: h.icon(),
        detail: h.place,
        title: h.name,
        root: Some((Group::Files, match h.entry {
            rycast_os::files::Entry::Folder => Kind::Folder,
            rycast_os::files::Entry::File => Kind::File,
        })),
        target: Target::Action(ActionId::File(h.path)),
        badge: None,
    }));
    if typed {
        for f in crate::plugin_host::fallbacks(s) {
            rows.push(Row {
                target: Target::Fallback(f.action),
                title: f.title.replace("{query}", query.trim()),
                detail: f.plugin_name,
                icon: f.icon,
                badge: None,
                root: Some((Group::UseWith, Kind::Command)),
            });
        }
        rows.push(Row { target: Target::AskAi, title: format!("Ask AI “{}”", query.trim()), detail: String::new(), icon: Icon::Glyph("✦".into()), badge: None, root: Some((Group::UseWith, Kind::QuickAi)) });
    }
    rows
}
