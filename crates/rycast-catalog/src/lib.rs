//! The launcher's merged item list: every app, built-in command, plugin command and plugin item
//! in one place, each with a stable key, ranked by `rycast-search` with the user's aliases and
//! frecency.
//!
//! Follows Tinycast's `AppIndex` (`Tinycast/Features/Launcher/Service/AppIndex.swift`): each
//! source publishes a whole slice; a slice equal to the one it replaces changes nothing; names
//! are folded into search profiles once per slice (off the UI thread with [`prepare`]), never per
//! keystroke.
//!
//! Headless: no Rune, no I/O, no clock. The shell persists [`Catalog::visits`] and
//! [`Catalog::aliases`] through `rycast-store`.

#![forbid(unsafe_code)]

mod aliases;
mod favorites;
mod image;

use std::path::PathBuf;

pub use aliases::Aliases;
pub use favorites::Favorites;
pub use image::{Color, Hue, Icon, Image, Mask, Source};
use rycast_search::{Entry, Naming, Profile, Query, SearchText, Sensitivity, Signals, Usage, Visits};

/// What kind of thing an item is. Breaks a full ranking tie (apps first, as in Tinycast's
/// `rankPriority`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    App,
    Command,
    PluginCommand,
    PluginItem,
}

impl Kind {
    fn priority(self) -> i32 {
        match self {
            Kind::App => 4,
            Kind::Command | Kind::PluginCommand => 3,
            Kind::PluginItem => 2,
        }
    }

    /// The quiet label a row shows when the item has no subtitle of its own.
    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "Application",
            Kind::Command => "Command",
            Kind::PluginCommand => "Command",
            Kind::PluginItem => "Item",
        }
    }
}

/// One launcher item.
///
/// `key` is the item's stable identity and also its action id: `app:<bundle id or path>`,
/// `cmd:<command id>`, `plugin:<plugin>.<command>`, `item:<plugin>/<group>/<item>`. Frecency,
/// aliases and hotkeys are keyed by it.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    /// Ranked like the title (another language's name, the file name).
    pub alternate_titles: Vec<String>,
    /// Found by, never ranked by.
    pub keywords: Vec<String>,
    pub kind: Kind,
    pub icon: Icon,
    /// The file it opens, for apps.
    pub target: Option<PathBuf>,
    /// Names the text the item takes after its keyword (`Query`): "gh rycast" runs the
    /// quicklink whose keyword is `gh` with `rycast`. See [`Catalog::with_argument`].
    pub argument: Option<String>,
}

impl Item {
    pub fn new(key: impl Into<String>, title: impl Into<String>, kind: Kind) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            alternate_titles: Vec::new(),
            keywords: Vec::new(),
            kind,
            icon: Icon::None,
            target: None,
            argument: None,
        }
    }

    /// The row's quiet detail: its subtitle, else its kind.
    pub fn detail(&self) -> &str {
        self.subtitle.as_deref().unwrap_or(self.kind.label())
    }
}

/// An item with its names folded for matching.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub item: Item,
    profile: Profile,
}

/// Folds every item's names. Costly for large or non-Latin lists: call it off the UI thread
/// when a source is big (the app scan does), then hand the result to [`Catalog::set_prepared`].
pub fn prepare(items: Vec<Item>) -> Vec<Prepared> {
    items
        .into_iter()
        .map(|item| {
            let naming = Naming {
                name: &item.title,
                alternate_titles: item.alternate_titles.iter().map(String::as_str).collect(),
                subtitle: item.subtitle.as_deref(),
                keywords: item.keywords.iter().map(String::as_str).collect(),
            };
            let profile = naming.profile();
            Prepared { item, profile }
        })
        .collect()
}

/// Every source's slice, flattened in source order, with the user's aliases and usage.
#[derive(Default)]
pub struct Catalog {
    /// (source id, its items), in the order sources first published.
    sources: Vec<(String, Vec<Prepared>)>,
    /// Indices into `sources`, flattened: (source, item).
    flat: Vec<(usize, usize)>,
    aliases: Aliases,
    /// `aliases`, folded, per flat index.
    folded_aliases: Vec<Option<SearchText>>,
    visits: Visits,
    /// The items pinned above Suggestions, in the user's order.
    favorites: Favorites,
    /// Flat indices of the items that take an argument, so a query with a space checks only them.
    takes_argument: Vec<usize>,
    revision: u64,
}

/// The most results one query ranks.
pub const RANK_LIMIT: usize = 200;

impl Catalog {
    pub fn new(visits: Visits, aliases: Aliases) -> Self {
        let mut c = Self { visits, aliases, ..Self::default() };
        c.reflatten();
        c
    }

    /// Moves on every change that can change a ranking.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Replaces `source`'s slice. Returns false (and changes nothing) when it is unchanged.
    pub fn set(&mut self, source: &str, items: Vec<Item>) -> bool {
        if self.sources.iter().any(|(id, old)| id == source && old.iter().map(|p| &p.item).eq(items.iter())) {
            return false;
        }
        self.set_prepared(source, prepare(items))
    }

    /// Replaces `source`'s slice with items already folded by [`prepare`].
    pub fn set_prepared(&mut self, source: &str, items: Vec<Prepared>) -> bool {
        match self.sources.iter_mut().find(|(id, _)| id == source) {
            Some((_, old)) if old.iter().map(|p| &p.item).eq(items.iter().map(|p| &p.item)) => return false,
            Some((_, old)) => *old = items,
            None => self.sources.push((source.to_owned(), items)),
        }
        self.reflatten();
        true
    }

    /// Drops `source` (a plugin unloaded).
    pub fn remove(&mut self, source: &str) {
        let before = self.sources.len();
        self.sources.retain(|(id, _)| id != source);
        if self.sources.len() != before {
            self.reflatten();
        }
    }

    /// Drops every source whose id starts with `prefix` (every slice of one plugin).
    pub fn remove_prefix(&mut self, prefix: &str) {
        let before = self.sources.len();
        self.sources.retain(|(id, _)| !id.starts_with(prefix));
        if self.sources.len() != before {
            self.reflatten();
        }
    }

    fn reflatten(&mut self) {
        self.flat = self
            .sources
            .iter()
            .enumerate()
            .flat_map(|(s, (_, items))| (0..items.len()).map(move |i| (s, i)))
            .collect();
        self.folded_aliases = self.flat.iter().map(|&(s, i)| self.aliases.folded(&self.sources[s].1[i].item.key)).collect();
        self.takes_argument = (0..self.flat.len()).filter(|&i| self.at(i).item.argument.is_some()).collect();
        self.revision = self.revision.wrapping_add(1);
    }

    fn at(&self, flat: usize) -> &Prepared {
        let (s, i) = self.flat[flat];
        &self.sources[s].1[i]
    }

    pub fn len(&self) -> usize {
        self.flat.len()
    }

    pub fn is_empty(&self) -> bool {
        self.flat.is_empty()
    }

    /// The item with this key.
    pub fn get(&self, key: &str) -> Option<&Item> {
        self.sources.iter().flat_map(|(_, items)| items.iter()).map(|p| &p.item).find(|i| i.key == key)
    }

    /// Every item, in source order.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.flat.iter().map(|&(s, i)| &self.sources[s].1[i].item)
    }

    /// The items matching `query`, best first (every item by usage for an empty query).
    /// `now_ms` is read once per pass by the caller.
    pub fn rank(&self, query: &str, now_ms: u64, limit: usize) -> Vec<&Item> {
        let query = Query::new(query);
        let idx: Vec<usize> = (0..self.flat.len()).collect();
        let signals = |&i: &usize| {
            let p = self.at(i);
            Signals {
                alias: self.folded_aliases[i].as_ref(),
                usage: self.visits.usage(&p.item.key, now_ms),
                priority: p.item.kind.priority(),
                title: &p.item.title,
                boosted_terms: &[],
            }
        };
        let order = if query.is_empty() {
            rycast_search::by_usage(&idx, signals)
        } else {
            rycast_search::rank(&idx, &query, Sensitivity::default(), limit, |i| Entry {
                profile: &self.at(*i).profile,
                signals: signals(i),
            })
        };
        let mut ranked: Vec<&Item> = order.into_iter().take(limit).map(|i| &self.at(i).item).collect();
        // Data rows a plugin hands over in bulk (two thousand emoji) would otherwise bury the
        // command the user meant: "clipboard" names both 📋 and Clipboard History. A plugin item
        // the user has never opened goes after every other match; once opened, its usage lets it
        // compete like anything else. Stable, so the matcher's order holds within each part.
        if !query.is_empty() {
            ranked.sort_by_key(|item| item.kind == Kind::PluginItem && !self.visits.has(&item.key));
        }
        ranked
    }

    /// The items a query typed as `<keyword> <text>` runs with `text`: every item that takes an
    /// argument and whose alias or one of whose keywords is the first word (case ignored), most
    /// used first, with the rest of the query trimmed (empty while only "gh " is typed). `None`
    /// until the query has a word and a space.
    ///
    /// Raycast and Tinycast fill an argument in a field beside the search bar
    /// (`Tinycast/Features/Quicklinks/UI/QuicklinkArgumentsAccessory.swift`); a keyword and a
    /// space in the one field is the same thing without a second focus target.
    pub fn with_argument<'a>(&self, query: &'a str, now_ms: u64) -> Option<(Vec<&Item>, &'a str)> {
        if self.takes_argument.is_empty() {
            return None;
        }
        let query = query.trim_start();
        let (word, rest) = query.split_once(char::is_whitespace)?;
        let same = |a: &str| a.trim().to_lowercase() == word.to_lowercase();
        let mut found: Vec<&Item> = self
            .takes_argument
            .iter()
            .map(|&i| &self.at(i).item)
            .filter(|item| self.aliases.get(&item.key).is_some_and(same) || item.keywords.iter().any(|k| same(k)))
            .collect();
        if found.is_empty() {
            return None;
        }
        found.sort_by(|a, b| self.visits.usage(&b.key, now_ms).frecency.total_cmp(&self.visits.usage(&a.key, now_ms).frecency));
        Some((found, rest.trim()))
    }

    /// Records that `key` was opened, by `query` (None when the field was empty).
    pub fn visit(&mut self, key: &str, query: Option<&str>, now_ms: u64) {
        self.visits.visit(key, query, now_ms);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn visits(&self) -> &Visits {
        &self.visits
    }

    pub fn usage(&self, key: &str, now_ms: u64) -> Usage<'_> {
        self.visits.usage(key, now_ms)
    }

    /// Forgets `key`'s usage (the "Reset Ranking" action).
    pub fn reset_usage(&mut self, key: &str) {
        self.visits.reset(key);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Forgets every item's usage.
    pub fn reset_all_usage(&mut self) {
        self.visits.reset_all();
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn favorites(&self) -> &Favorites {
        &self.favorites
    }

    /// Adding, removing and reordering favorites changes no ranking, so nothing is rebuilt.
    pub fn favorites_mut(&mut self) -> &mut Favorites {
        self.revision = self.revision.wrapping_add(1);
        &mut self.favorites
    }

    pub fn aliases(&self) -> &Aliases {
        &self.aliases
    }

    /// Sets (or with a blank `alias`, clears) the alias of `key`. Returns whether it changed.
    pub fn set_alias(&mut self, key: &str, alias: &str) -> bool {
        if !self.aliases.set(key, alias) {
            return false;
        }
        self.reflatten();
        true
    }
}
