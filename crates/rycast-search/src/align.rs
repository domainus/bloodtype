//! The best alignment of a query over a text, where a word start outscores any other letter,
//! and how loose a hit may be and still show.
//!
//! Ports `LauncherMatch` and `SearchSensitivity` (`Tinycast/Features/Launcher/Model/LauncherMatch.swift`).

use crate::text::{SearchText, is_separator};

/// How a query fits a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The query is the whole text.
    Exact,
    /// `skipped` counts query separators with nothing to land on.
    Scored { score: i32, skipped: u32 },
}

impl Outcome {
    /// One number to order outcomes by: an exact hit beats any alignment.
    pub fn value(self) -> i32 {
        match self {
            Outcome::Exact => i32::MAX,
            Outcome::Scored { score, .. } => score,
        }
    }
}

/// A cell no alignment reaches.
const NONE: i32 = i32::MIN;

/// Below this many letters the pre-check costs more than the alignment it would skip.
const PRECHECK_THRESHOLD: usize = 2;

/// Matches queries against texts, reusing two rows of scratch so a ranking pass allocates once,
/// not once per candidate. Make one per pass (or keep one around) and call [`Matcher::matches`].
#[derive(Default)]
pub struct Matcher {
    previous: Vec<i32>,
    current: Vec<i32>,
}

impl Matcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// How `query` fits `target`, or `None` when it doesn't.
    pub fn matches(&mut self, query: &SearchText, target: &SearchText) -> Option<Outcome> {
        let (q, t) = (query.units(), target.units());
        if q.is_empty() {
            return None;
        }
        if q == t {
            return Some(Outcome::Exact);
        }
        let letters = q.iter().filter(|&&c| !is_separator(c)).count();
        if letters > t.len() || (letters > PRECHECK_THRESHOLD && !is_rough_subsequence(q, t)) {
            return None;
        }
        self.align(q, t, target.word_starts(), letters)
    }

    /// One row per query character; a running maximum keeps a row linear in the text.
    fn align(&mut self, q: &[char], t: &[char], word_starts: &[bool], letters: usize) -> Option<Outcome> {
        let width = t.len() as isize;
        let letters = letters as isize;
        let (previous, current) = (&mut self.previous, &mut self.current);
        for row in [&mut *previous, &mut *current] {
            row.clear();
            row.resize(t.len(), NONE);
        }
        // The first column the last kept row matched at; the next row starts after it.
        let mut anchor: isize = -1;
        let (mut row_start, mut row_end) = (0usize, 0usize);
        let mut matched: isize = 0;
        let mut skipped = 0u32;

        for &unit in q {
            let unit_is_separator = is_separator(unit);
            let lower = anchor + 1;
            // Matched separators count against letters still owed, so the bound can pass the end.
            let upper = width.min(width - (letters - 1 - matched));
            let mut first: isize = -1;
            let mut gap_best = NONE;
            for column in lower..upper.max(lower) {
                let c = column as usize;
                if anchor >= 0 && column - 2 >= anchor {
                    gap_best = gap_best.max(previous[c - 2]);
                }
                let candidate = t[c];
                let same = candidate == unit;
                let both_separators = !same && unit_is_separator && is_separator(candidate);
                if !(same || both_separators) {
                    current[c] = NONE;
                    continue;
                }
                let points = if both_separators {
                    1
                } else if anchor < 0 && column == 0 {
                    4
                } else if word_starts[c] {
                    3
                } else {
                    2
                };
                current[c] = if anchor < 0 {
                    points
                } else {
                    let mut best = NONE;
                    let adjacent = previous[c - 1];
                    if adjacent != NONE {
                        best = adjacent + points;
                    }
                    if gap_best != NONE {
                        best = best.max(gap_best + points - 1);
                    }
                    best
                };
                if first < 0 {
                    first = column;
                }
            }
            if first >= 0 {
                anchor = first;
                matched += 1;
                (row_start, row_end) = (lower as usize, upper as usize);
                std::mem::swap(previous, current);
            } else if unit_is_separator {
                skipped += 1;
            } else {
                return None;
            }
        }
        if anchor < 0 {
            return None;
        }
        let best = previous[row_start..row_end].iter().copied().max().unwrap_or(NONE);
        (best != NONE).then_some(Outcome::Scored { score: best, skipped })
    }
}

/// A query separator may skip ahead, so this only rules out a letter the text lacks.
fn is_rough_subsequence(q: &[char], t: &[char]) -> bool {
    let mut position = 0;
    for &unit in q {
        if is_separator(unit) {
            if t.get(position).is_some_and(|&c| is_separator(c)) {
                position += 1;
            }
            continue;
        }
        match t[position..].iter().position(|&c| c == unit) {
            Some(found) => position += found + 1,
            None => return false,
        }
    }
    true
}

/// How loose a fuzzy hit may be and still show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sensitivity {
    Low,
    #[default]
    Medium,
    High,
}

impl Sensitivity {
    /// `query_len` is in the units the outcome was scored against.
    pub fn accepts(self, outcome: Outcome, query_len: usize) -> bool {
        let Outcome::Scored { score, skipped } = outcome else { return true };
        let length = query_len as f64 - f64::from(skipped);
        let score = f64::from(score);
        match self {
            Sensitivity::Low => true,
            Sensitivity::Medium => score >= 1.5 * (length - 2.0) + 4.0,
            Sensitivity::High => score > 2.0 * length,
        }
    }
}
