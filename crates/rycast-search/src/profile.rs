//! The one place an entry's searchable names are decided, for every kind alike, and the
//! [`Profile`] they fold into once per index change.
//!
//! Ports `EntryNaming` and `SearchProfile` (`Tinycast/Features/Launcher/Model/EntryNaming.swift`).

use std::collections::HashSet;

use crate::text::{SearchText, fold};

/// An entry's names as its source gives them.
#[derive(Clone, Debug, Default)]
pub struct Naming<'a> {
    pub name: &'a str,
    /// Ranked like the title: a translation, a renamed file, a snippet keyword.
    pub alternate_titles: Vec<&'a str>,
    /// What the entry comes from, shown beside it: an extension's title.
    pub subtitle: Option<&'a str>,
    /// Found by, never ranked by: a declared name, a command's keywords.
    pub keywords: Vec<&'a str>,
}

impl<'a> Naming<'a> {
    pub fn new(name: &'a str) -> Self {
        Self { name, ..Self::default() }
    }

    /// Folds every name once. Build it when the index changes, never per keystroke.
    pub fn profile(&self) -> Profile {
        let title = SearchText::new(self.name, true);
        // Folded, never transliterated: these compare against the query as typed.
        let alternate_titles =
            usable(&self.alternate_titles, &[self.name]).map(|t| SearchText::new(t, false)).collect();
        let subtitle = self
            .subtitle
            .map(|s| SearchText::new(s, true))
            .filter(|s| !s.is_empty() && s.units() != title.units());
        let rejecting: Vec<&str> = std::iter::once(self.name).chain(self.alternate_titles.iter().copied()).collect();
        let keywords: Vec<SearchText> = usable(&self.keywords, &rejecting).map(|k| SearchText::new(k, true)).collect();
        let mut phrases = Vec::new();
        // Title and subtitle joined find "spotify music" for Spotify under "Music". Skipped when
        // the subtitle is already a run of the title ("Search Emoji & Symbols" under "Emoji &
        // Symbols"): joining then only repeats words, and the repeat lets a scattered query
        // ("smile": s·m·i·l from the title, e from the repeat) match. Tinycast joins always
        // (`Tinycast/Features/Launcher/Model/EntryNaming.swift`); its subtitles rarely repeat.
        let repeats = |s: &SearchText| s.units().is_empty() || title.units().windows(s.len()).any(|w| w == s.units());
        if let Some(subtitle) = subtitle.as_ref().filter(|s| !repeats(s)) {
            phrases.push(title.joined(subtitle));
            phrases.push(subtitle.joined(&title));
        }
        Profile { title, alternate_titles, subtitle, keywords, phrases }
    }
}

/// An entry's names, folded. Built by [`Naming::profile`] alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Profile {
    pub title: SearchText,
    pub alternate_titles: Vec<SearchText>,
    pub subtitle: Option<SearchText>,
    /// Match to appear, never to rank, and only from the start of one of their words: "cat"
    /// must not find a command through its keyword "characters". Tinycast matches keywords as
    /// loosely as titles (`EntryNaming.swift`); a keyword is a word, not a name, so a scattered
    /// hit inside one is noise.
    pub keywords: Vec<SearchText>,
    /// Title and subtitle joined both ways: matched as loosely as a title, never ranked by.
    pub phrases: Vec<SearchText>,
}

/// macOS bundle names end in `.app`; the name a user types doesn't.
pub fn strip_app_extension(name: &str) -> &str {
    name.strip_suffix(".app").unwrap_or(name)
}

/// Info.plist lists repeat the name and ship `ALTERNATE_NAME_1` placeholders: trimmed, with
/// blanks, placeholders and names already present (after folding) dropped.
fn usable<'s>(raw: &[&'s str], existing: &[&str]) -> impl Iterator<Item = &'s str> {
    let mut seen: HashSet<String> = existing.iter().map(|e| fold(strip_app_extension(e))).collect();
    raw.iter().filter_map(move |candidate| {
        let name = candidate.trim();
        if name.is_empty() || is_placeholder(name) {
            return None;
        }
        let key = fold(strip_app_extension(name));
        (!key.is_empty() && seen.insert(key)).then_some(name)
    })
}

/// A lone SCREAMING_SNAKE token is an untranslated placeholder, and several ship.
fn is_placeholder(name: &str) -> bool {
    name.contains('_') && !name.chars().any(|c| c.is_lowercase() || c.is_whitespace())
}
