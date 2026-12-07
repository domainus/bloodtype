//! What the launcher searches: the kernel's built-in commands and every plugin's commands,
//! ranked by `rycast-search` (Tinycast's matcher and rule-by-rule order).

use rycast_search::{Entry, Naming, Profile, Query, Sensitivity, Signals, Usage};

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
    /// The title and keywords, folded for matching.
    profile: Profile,
}

impl Item {
    fn signals(&self) -> Signals<'_> {
        // Frecency and aliases arrive with the app index; until then every entry is unused.
        Signals { alias: None, usage: Usage::UNUSED, priority: 0, title: &self.title, boosted_terms: &[] }
    }
}

fn profile(title: &str, keywords: impl IntoIterator<Item = impl AsRef<str>>) -> Profile {
    let keywords: Vec<_> = keywords.into_iter().collect();
    Naming { keywords: keywords.iter().map(AsRef::as_ref).collect(), ..Naming::new(title) }.profile()
}

/// Every item, unranked, in a stable order (built-ins first, then plugins in load order).
pub fn all(s: &App) -> Vec<Item> {
    let builtins = s.kernel.commands.iter().map(|c| Item {
        source: Source::Builtin(c.id),
        title: c.title.to_owned(),
        detail: "Rycast".to_owned(),
        profile: profile(c.title, c.keywords),
    });
    let mut items: Vec<Item> = builtins.collect();
    s.plugins.for_each_command(|c| {
        items.push(Item {
            source: Source::Plugin(c.id.clone()),
            title: c.title.clone(),
            detail: c.subtitle.clone().unwrap_or_default(),
            profile: profile(&c.title, &c.keywords),
        });
    });
    items
}

/// The most results one query ranks; the view shows fewer.
const RANK_LIMIT: usize = 200;

/// The items matching the current query, best first; every item, by usage, for an empty query.
pub fn ranked(s: &App) -> Vec<Item> {
    let items = all(s);
    let query = Query::new(&s.launcher.query.text);
    let order = if query.is_empty() {
        rycast_search::by_usage(&items, Item::signals)
    } else {
        rycast_search::rank(&items, &query, Sensitivity::default(), RANK_LIMIT, |i| Entry { profile: &i.profile, signals: i.signals() })
    };
    let mut items: Vec<Option<Item>> = items.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| items.get_mut(i).and_then(Option::take)).collect()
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
