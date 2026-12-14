//! [`Favorites`]: the items the user pinned to the top of root search, in their order.
//!
//! After Raycast's Favorites (the "Add to Favorites" action, ⌃⌘↑/↓ to reorder): a short list the
//! user keeps by hand, shown above Suggestions while nothing is typed.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Favorites(Vec<String>);

impl Favorites {
    pub fn contains(&self, key: &str) -> bool {
        self.0.iter().any(|k| k == key)
    }

    /// Where `key` is, counted from 0.
    pub fn position(&self, key: &str) -> Option<usize> {
        self.0.iter().position(|k| k == key)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// Adds `key` at the end. Returns whether it was new.
    pub fn add(&mut self, key: &str) -> bool {
        if self.contains(key) {
            return false;
        }
        self.0.push(key.to_owned());
        true
    }

    /// Returns whether it was there.
    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|k| k != key);
        self.0.len() != before
    }

    /// Moves `key` to `to` (counted from 0, clamped to the list). Returns whether it moved.
    pub fn move_to(&mut self, key: &str, to: usize) -> bool {
        let Some(from) = self.position(key) else { return false };
        let to = to.min(self.0.len() - 1);
        if from == to {
            return false;
        }
        let k = self.0.remove(from);
        self.0.insert(to, k);
        true
    }

    /// Drops blank and repeated entries a hand-edited file may hold.
    pub fn clean(mut self) -> Self {
        let mut seen = std::collections::HashSet::new();
        self.0.retain(|k| !k.trim().is_empty() && seen.insert(k.clone()));
        self
    }
}
