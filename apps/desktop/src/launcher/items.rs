//! What the launcher searches: the kernel's built-in commands and every plugin's commands,
//! ranked by `rycast-search`.

use crate::App;

/// Where an item comes from, and so how it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Builtin(&'static str),
    Plugin(String),
}

pub struct Item {
    pub source: Source,
    pub title: String,
    pub detail: String,
    /// Title and keywords, the text the query matches.
    haystack: String,
}

/// Every item, unranked, in a stable order (built-ins first, then plugins in load order).
pub fn all(s: &App) -> Vec<Item> {
    let builtins = s.kernel.commands.iter().map(|c| Item {
        source: Source::Builtin(c.id),
        title: c.title.to_owned(),
        detail: "Rycast".to_owned(),
        haystack: std::iter::once(c.title).chain(c.keywords.iter().copied()).collect::<Vec<_>>().join(" "),
    });
    let mut items: Vec<Item> = builtins.collect();
    s.plugins.for_each_command(|c| {
        items.push(Item {
            source: Source::Plugin(c.id.clone()),
            title: c.title.clone(),
            detail: c.subtitle.clone().unwrap_or_default(),
            haystack: std::iter::once(c.title.as_str()).chain(c.keywords.iter().map(String::as_str)).collect::<Vec<_>>().join(" "),
        });
    });
    items
}

/// The items matching the current query, best first.
pub fn ranked(s: &App) -> Vec<Item> {
    let mut items: Vec<Option<Item>> = all(s).into_iter().map(Some).collect();
    let hits = rycast_search::rank(&s.launcher.query.text, items.iter().map(|i| i.as_ref().map_or("", |i| i.haystack.as_str())));
    hits.into_iter().filter_map(|h| items.get_mut(h.index).and_then(Option::take)).collect()
}

/// Runs an item. Plugin failures are logged, not fatal.
pub fn run(s: &mut App, source: &Source, tx: &mut rune::Tx) {
    match source {
        Source::Builtin(id) => {
            if let Some(run) = s.kernel.commands.get(id).map(|c| c.run) {
                run(s, tx);
            }
        }
        Source::Plugin(id) => {
            if let Err(e) = s.plugins.run(id) {
                eprintln!("rycast: {e}");
            }
        }
    }
}
