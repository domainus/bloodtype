//! [`Aliases`]: the user's short names for items, keyed by item key.
//!
//! Ports `AliasStore` (`Tinycast/Features/Launcher/Service/AliasStore.swift`): stored as typed
//! (trimming would eat a space mid-word), but a blank alias means none.

use std::collections::BTreeMap;

use rycast_search::SearchText;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Aliases(BTreeMap<String, String>);

impl Aliases {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// Sets `key`'s alias; blank clears it. Returns whether anything changed.
    pub fn set(&mut self, key: &str, alias: &str) -> bool {
        let value = (!alias.trim().is_empty()).then(|| alias.to_owned());
        if self.0.get(key) == value.as_ref() {
            return false;
        }
        match value {
            Some(v) => self.0.insert(key.to_owned(), v),
            None => self.0.remove(key),
        };
        true
    }

    /// Drops blank entries a hand-edited file may hold.
    pub fn clean(mut self) -> Self {
        self.0.retain(|_, v| !v.trim().is_empty());
        self
    }

    /// The alias folded as the ranking compares it (typed form, not romanized).
    pub(crate) fn folded(&self, key: &str) -> Option<SearchText> {
        self.get(key).map(|a| SearchText::new(a.trim(), false))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}
