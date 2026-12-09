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
    Answer(crate::calc::Shown),
    /// Ask Quick AI the query (the last root row, as Raycast's "Ask AI" is; ⇥ does the same).
    AskAi,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub target: Target,
    pub title: String,
    pub detail: String,
    pub icon: Icon,
    /// A quiet badge: the alias or hotkey the user gave it.
    pub badge: Option<String>,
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
                    }
                })
                .collect()
        }
        None => root(s, query),
    }
}

fn root(s: &App, query: &str) -> Vec<Row> {
    let c = core(s);
    let now = rycast_platform::wall_ms();
    let mut rows: Vec<Row> = Vec::new();
    // First, as Raycast and Tinycast put the calculator above every other result.
    if let Some(a) = crate::calc::answer(s, query) {
        rows.push(Row { title: a.text.clone(), detail: a.note.clone(), icon: Icon::Glyph("=".into()), badge: None, target: Target::Answer(a) });
    }
    if let Some((items, text)) = c.catalog.with_argument(query, now) {
        let word = query.split_whitespace().next().unwrap_or_default();
        rows.extend(items.into_iter().filter_map(|item| {
            let key = item.key.parse::<ActionId>().ok()?;
            let name = item.argument.as_deref().unwrap_or("Text");
            Some(Row {
                target: Target::Argument { key, word: word.to_owned(), text: text.to_owned() },
                title: item.title.clone(),
                detail: if text.is_empty() { format!("Type a {} after “{word}”", name.to_lowercase()) } else { format!("{name}: {text}") },
                icon: item.icon.clone(),
                badge: Some(word.to_owned()),
            })
        }));
    }
    rows.extend(c.catalog.rank(query, now, RANK_LIMIT).into_iter().filter_map(|item| {
            let id = item.key.parse::<ActionId>().ok()?;
            let alias = c.catalog.aliases().get(&item.key).map(str::to_owned);
            let hotkey = s.kernel.hotkeys.chord(&item.key).map(crate::shell::keycaps);
            Some(Row {
                target: Target::Action(id),
                title: item.title.clone(),
                detail: item.detail().to_owned(),
                icon: item.icon.clone(),
                badge: hotkey.or(alias),
            })
    }));
    // After every catalog row, as Nanolight lists files under apps (`results.zig`).
    rows.extend(crate::files::root_hits(s, query).into_iter().map(|h| Row {
        icon: h.icon(),
        detail: h.place,
        title: h.name,
        target: Target::Action(ActionId::File(h.path)),
        badge: None,
    }));
    if !query.trim().is_empty() {
        for f in crate::plugin_host::fallbacks(s) {
            rows.push(Row {
                target: Target::Fallback(f.action),
                title: f.title.replace("{query}", query.trim()),
                detail: f.plugin_name,
                icon: f.icon,
                badge: None,
            });
        }
        rows.push(Row { target: Target::AskAi, title: format!("Ask AI “{}”", query.trim()), detail: "Quick AI".into(), icon: Icon::Glyph("✦".into()), badge: Some("⇥".into()) });
    }
    rows
}
