//! What the user opens, and by which query, as bounded on-device frecency data.
//!
//! Ports `LauncherRankingStore` (`Tinycast/Features/Launcher/Model/LauncherRankingStore.swift`):
//! each open adds 100 to a score that halves every ten days and never drops below 1, and the
//! last three queries an entry was opened by steer the ranking for 408 hours after the open.
//! Headless: the caller passes the wall clock in (`rycast_platform::wall_ms`) and persists the
//! [`Visits`] table (it is `serde`), off the UI thread.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::text::SearchText;

const DAY_MS: f64 = 86_400_000.0;
/// The score halves every ten days.
pub const HALF_LIFE_MS: f64 = 10.0 * DAY_MS;
/// What one open adds to the score.
pub const VISIT_WEIGHT: f64 = 100.0;
/// Past this since the last open, an entry's search terms stop steering the ranking.
pub const TERM_WINDOW_MS: u64 = 408 * 3_600_000;
/// How many past queries an entry remembers.
pub const TERM_LIMIT: usize = 3;
/// `exp` overflows an `f64` just past this.
const EXPONENT_CEILING: f64 = 709.78;
/// Caps pasted input, so one visit can't store a paragraph as a term.
const QUERY_LIMIT: usize = 64;

/// One entry's usage record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    /// When the decayed score falls back to 1 (Unix ms), so a later anchor is always the higher
    /// score. Storing this one instant instead of a score and a time keeps decay implicit.
    pub anchor_ms: f64,
    pub opened_ms: u64,
    /// Distinct and folded, most recent last, at most [`TERM_LIMIT`].
    pub search_terms: Vec<String>,
}

/// What one ranking pass reads about an entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage<'a> {
    /// 1 for an entry never opened, or opened too long ago to count.
    pub frecency: f64,
    /// Empty unless the entry was opened recently enough for its terms to steer a query.
    pub search_terms: &'a [String],
}

impl Usage<'_> {
    pub const UNUSED: Usage<'static> = Usage { frecency: 1.0, search_terms: &[] };
}

/// Every entry's usage, keyed by a stable entry id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Visits {
    visits: HashMap<String, Visit>,
}

impl Visits {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops entries whose score has decayed back to 1: exactly an entry never opened. Run it on
    /// a table read back from disk or imported from a backup.
    pub fn prune(&mut self, now_ms: u64) {
        self.visits.retain(|key, v| !key.is_empty() && v.anchor_ms > now_ms as f64);
    }

    /// Records an open. `query` is `None` when the text was no search for the entry.
    pub fn visit(&mut self, key: &str, query: Option<&str>, now_ms: u64) {
        if key.is_empty() {
            return;
        }
        let previous = self.visits.remove(key);
        let score = previous.as_ref().map_or(1.0, |v| frecency(v.anchor_ms, now_ms));
        let mut terms = previous.map(|v| v.search_terms).unwrap_or_default();
        if let Some(term) = query.map(normalize).filter(|t| !t.is_empty() && t.chars().count() <= QUERY_LIMIT) {
            terms.retain(|t| *t != term);
            terms.push(term);
            let excess = terms.len().saturating_sub(TERM_LIMIT);
            terms.drain(..excess);
        }
        self.visits.insert(
            key.to_owned(),
            Visit { anchor_ms: anchor(score, now_ms), opened_ms: now_ms, search_terms: terms },
        );
    }

    /// One entry's usage at `now_ms`. Read the clock once per ranking pass, not per entry.
    pub fn usage(&self, key: &str, now_ms: u64) -> Usage<'_> {
        let Some(visit) = self.visits.get(key) else { return Usage::UNUSED };
        let frecency = frecency(visit.anchor_ms, now_ms);
        let recent = frecency > 1.0 && now_ms.saturating_sub(visit.opened_ms) < TERM_WINDOW_MS;
        Usage { frecency, search_terms: if recent { &visit.search_terms } else { &[] } }
    }

    pub fn has(&self, key: &str) -> bool {
        self.visits.contains_key(key)
    }

    pub fn is_empty(&self) -> bool {
        self.visits.is_empty()
    }

    pub fn reset(&mut self, key: &str) {
        self.visits.remove(key);
    }

    pub fn reset_all(&mut self) {
        self.visits.clear();
    }
}

/// The form a query is matched in, so a term is stored as the ranking will compare it.
pub fn normalize(query: &str) -> String {
    SearchText::new(query.trim(), true).string()
}

fn decay() -> f64 {
    std::f64::consts::LN_2 / HALF_LIFE_MS
}

/// The decayed score at `now_ms` of an entry anchored at `anchor_ms`.
pub fn frecency(anchor_ms: f64, now_ms: u64) -> f64 {
    let exponent = decay() * (anchor_ms - now_ms as f64);
    exponent.min(EXPONENT_CEILING).exp().max(1.0)
}

/// The anchor that puts the score at `score + VISIT_WEIGHT` right now.
fn anchor(score: f64, now_ms: u64) -> f64 {
    now_ms as f64 + (score + VISIT_WEIGHT).ln() / decay()
}
