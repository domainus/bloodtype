//! The launcher's two orderings: [`rank`] for a query, rule by rule, and [`by_usage`] for the
//! empty field.
//!
//! Ports `LauncherOrder` (`Tinycast/Features/Launcher/Model/LauncherOrder.swift`). The first rule
//! that separates two entries decides: exact alias, boosted term, exact title (queries over 3
//! characters), past query, exact subtitle, alias and term prefixes, match quality, frecency,
//! title, kind priority, and last a natural-order name.

use std::cmp::Ordering;

use crate::align::{Matcher, Outcome, Sensitivity};
use crate::frecency::Usage;
use crate::profile::Profile;
use crate::text::SearchText;

/// A query folded once per pass, in both forms the fields compare against.
#[derive(Clone, Debug, Default)]
pub struct Query {
    /// Titles, subtitles, keywords and past queries compare against the Latin reading.
    latin: SearchText,
    /// Alternate titles and aliases compare against the text as typed.
    typed: SearchText,
    term: String,
}

impl Query {
    pub fn new(raw: &str) -> Self {
        let trimmed = raw.trim();
        let typed = SearchText::as_typed(trimmed);
        Self { latin: SearchText::romanized(trimmed), term: typed.string(), typed }
    }

    pub fn is_empty(&self) -> bool {
        self.typed.is_empty()
    }
}

/// What ranks an entry besides its names.
#[derive(Clone, Copy, Debug)]
pub struct Signals<'a> {
    /// A short name the user gave the entry, folded.
    pub alias: Option<&'a SearchText>,
    pub usage: Usage<'a>,
    /// Which kind wins a full tie; higher first.
    pub priority: i32,
    /// The display title, for the last, natural-order tiebreak.
    pub title: &'a str,
    /// Queries this entry wins until the user opens a rival more. Folded.
    pub boosted_terms: &'a [String],
}

/// One entry as a ranking pass sees it.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    pub profile: &'a Profile,
    pub signals: Signals<'a>,
}

/// The indices of `items` that match `query`, best first, at most `limit`. Empty for an empty
/// query: show [`by_usage`] then.
pub fn rank<'a, T>(
    items: &'a [T],
    query: &Query,
    sensitivity: Sensitivity,
    limit: usize,
    entry: impl Fn(&'a T) -> Entry<'a>,
) -> Vec<usize> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut matcher = Matcher::new();
    let scored: Vec<Candidate<'a>> = items
        .iter()
        .enumerate()
        .filter_map(|(position, item)| {
            let Entry { profile, signals } = entry(item);
            let facts = Facts::new(&mut matcher, profile, &signals, query, sensitivity)?;
            Some(Candidate { facts: Some(facts), signals, position })
        })
        .collect();
    let length = query.latin.len();
    let mut order = sorted(&scored, |a, b| compare(a, b, length));
    order.truncate(limit);
    order.into_iter().map(|i| scored[i].position).collect()
}

/// The empty list: most frecent first, then aliased entries, then by kind and name.
pub fn by_usage<'a, T>(items: &'a [T], signals: impl Fn(&'a T) -> Signals<'a>) -> Vec<usize> {
    let candidates: Vec<Candidate<'a>> = items
        .iter()
        .enumerate()
        .map(|(position, item)| Candidate { facts: None, signals: signals(item), position })
        .collect();
    sorted(&candidates, tiebreak).into_iter().map(|i| candidates[i].position).collect()
}

// MARK: One entry's match

struct Candidate<'a> {
    /// `None` only in [`by_usage`], where no query was matched.
    facts: Option<Facts>,
    signals: Signals<'a>,
    position: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AliasHit {
    None,
    Prefix,
    Exact,
}

/// How a past query relates to this one; `len` is the stored term's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TermHit {
    None,
    Exact { len: usize },
    Prefix { len: usize },
    /// The query runs a few characters past the stored term.
    Overbounds { len: usize },
}

/// How many characters a query may run past a stored term and still be read as it.
const OVERBOUNDS_REACH: usize = 3;
/// A stored term this long or longer is specific enough to reorder a longer query.
const OVERBOUNDS_FLOOR: usize = 3;

impl TermHit {
    fn strength(self) -> u8 {
        match self {
            TermHit::None => 0,
            TermHit::Overbounds { .. } => 1,
            TermHit::Prefix { .. } => 2,
            TermHit::Exact { .. } => 3,
        }
    }

    fn is_exact(self) -> bool {
        matches!(self, TermHit::Exact { .. })
    }

    fn is_prefix(self) -> bool {
        matches!(self, TermHit::Prefix { .. })
    }

    fn is_long_overbounds(self) -> bool {
        matches!(self, TermHit::Overbounds { len } if len >= OVERBOUNDS_FLOOR)
    }
}

/// What a query found in one entry. Built only when the entry matches at all.
struct Facts {
    alias: AliasHit,
    is_boosted: bool,
    title_exact: bool,
    /// The best of the title and alternate titles; exact is `i32::MAX`, a miss `i32::MIN`.
    title: i32,
    title_prefix: bool,
    /// The query starts one of the title's words ("set" in "Open Settings"), not scattered.
    word_prefix: bool,
    subtitle_exact: bool,
    subtitle: i32,
    term: TermHit,
}

impl Facts {
    fn new(m: &mut Matcher, profile: &Profile, signals: &Signals, query: &Query, sensitivity: Sensitivity) -> Option<Self> {
        let (latin_len, typed_len) = (query.latin.len(), query.typed.len());
        let alias = signals.alias.map_or(AliasHit::None, |a| alias_hit(a, &query.typed));
        let is_boosted = signals.boosted_terms.contains(&query.term);
        let title_match = m.matches(&query.latin, &profile.title);
        // An alias that didn't hit as an alias still ranks like an alternate title.
        let unhit_alias = signals.alias.filter(|_| alias == AliasHit::None);
        let alternate_titles = || profile.alternate_titles.iter().chain(unhit_alias);
        let alternates: Vec<Option<Outcome>> = alternate_titles().map(|t| m.matches(&query.typed, t)).collect();
        let subtitle_match = profile.subtitle.as_ref().and_then(|s| m.matches(&query.latin, s));

        let passes = |outcome: Option<Outcome>, len: usize| outcome.is_some_and(|o| sensitivity.accepts(o, len));
        let is_matching = alias != AliasHit::None
            || passes(title_match, latin_len)
            || alternates.iter().any(|&o| passes(o, typed_len))
            || passes(subtitle_match, latin_len)
            || profile.keywords.iter().any(|k| starts_a_word(k, &query.latin))
            || profile.phrases.iter().any(|k| passes(m.matches(&query.latin, k), latin_len));
        if !is_matching {
            return None;
        }

        Some(Self {
            alias,
            is_boosted,
            title_exact: title_match == Some(Outcome::Exact) || alternates.contains(&Some(Outcome::Exact)),
            title: alternates.iter().fold(value(title_match), |best, &o| best.max(value(o))),
            title_prefix: profile.title.units().starts_with(query.latin.units())
                || alternate_titles().any(|t| t.units().starts_with(query.typed.units())),
            word_prefix: starts_a_word(&profile.title, &query.latin) || alternate_titles().any(|t| starts_a_word(t, &query.typed)),
            subtitle_exact: subtitle_match == Some(Outcome::Exact),
            subtitle: value(subtitle_match),
            term: term_hit(signals.usage.search_terms, query.latin.units()),
        })
    }
}

/// Whether `query` is the beginning of one of `text`'s words (or the whole of it).
fn starts_a_word(text: &SearchText, query: &SearchText) -> bool {
    let (t, q) = (text.units(), query.units());
    let starts = text.word_starts();
    !q.is_empty() && (0..=t.len().saturating_sub(q.len())).any(|i| (i == 0 || starts[i]) && t[i..].starts_with(q))
}

/// A miss sorts below every alignment.
fn value(outcome: Option<Outcome>) -> i32 {
    outcome.map_or(i32::MIN, Outcome::value)
}

/// A prefix hit must leave some of the alias still untyped.
fn alias_hit(alias: &SearchText, query: &SearchText) -> AliasHit {
    let (a, q) = (alias.units(), query.units());
    if a.len() > q.len() {
        if a.starts_with(q) { AliasHit::Prefix } else { AliasHit::None }
    } else if a == q {
        AliasHit::Exact
    } else {
        AliasHit::None
    }
}

/// Newest term first: an exact one wins outright, then the newest prefix, then the longest
/// term the query runs a little past.
fn term_hit(terms: &[String], query: &[char]) -> TermHit {
    let mut best = TermHit::None;
    for term in terms.iter().rev() {
        let len = term.chars().count();
        if len == 0 {
            continue;
        }
        if len > query.len() {
            if term.chars().zip(query).all(|(a, &b)| a == b) && !best.is_prefix() {
                best = TermHit::Prefix { len };
            }
        } else if len == query.len() {
            if term.chars().eq(query.iter().copied()) {
                return TermHit::Exact { len };
            }
        } else if term.chars().zip(query).all(|(a, &b)| a == b) && query.len() - len <= OVERBOUNDS_REACH {
            match best {
                TermHit::None => best = TermHit::Overbounds { len },
                TermHit::Overbounds { len: held } if len > held => best = TermHit::Overbounds { len },
                _ => {}
            }
        }
    }
    best
}

// MARK: The comparator

/// `Less` puts `a` first; the first rule that separates the two decides.
fn compare(a: &Candidate, b: &Candidate, length: usize) -> Ordering {
    let (Some(x), Some(y)) = (&a.facts, &b.facts) else { return tiebreak(a, b) };
    if x.alias != y.alias && (x.alias == AliasHit::Exact || y.alias == AliasHit::Exact) {
        return first_if(x.alias == AliasHit::Exact);
    }
    if x.is_boosted != y.is_boosted {
        let (boosted, other) = if x.is_boosted { (a, b) } else { (b, a) };
        let used = other.signals.usage.frecency;
        // A boost holds until the user opens the rival more.
        if !(used > 1.0 && used > boosted.signals.usage.frecency) {
            return first_if(x.is_boosted);
        }
    }
    if length > 3 && (x.title_exact || y.title_exact) {
        if x.title_exact != y.title_exact {
            return first_if(x.title_exact);
        }
        return term_strength(x.term, y.term).then(frecency(a, b)).then_with(|| tiebreak(a, b));
    }
    if x.term.is_exact() || y.term.is_exact() {
        if x.term.is_exact() != y.term.is_exact() {
            return first_if(x.term.is_exact());
        }
        return frecency(a, b).then_with(|| tiebreak(a, b));
    }
    if x.subtitle_exact || y.subtitle_exact {
        if x.subtitle_exact != y.subtitle_exact {
            return first_if(x.subtitle_exact);
        }
        return frecency(a, b).then(descending(x.title, y.title)).then_with(|| tiebreak(a, b));
    }
    if (x.alias == AliasHit::Prefix) != (y.alias == AliasHit::Prefix) {
        return first_if(x.alias == AliasHit::Prefix);
    }
    if x.term.is_prefix() != y.term.is_prefix() {
        return first_if(x.term.is_prefix());
    }
    if x.term != TermHit::None && y.term != TermHit::None {
        if x.term.is_prefix() && y.term.is_prefix() && frecency(a, b).is_ne() {
            return frecency(a, b);
        }
        if let (TermHit::Overbounds { len: l }, TermHit::Overbounds { len: r }) = (x.term, y.term)
            && l != r
            && (l >= OVERBOUNDS_FLOOR || r >= OVERBOUNDS_FLOOR)
        {
            return descending(l, r);
        }
        if x.term.is_long_overbounds() != y.term.is_long_overbounds() {
            return first_if(x.term.is_long_overbounds());
        }
    }
    if x.term.is_long_overbounds() && y.term == TermHit::None {
        return Ordering::Less;
    }
    if y.term.is_long_overbounds() && x.term == TermHit::None {
        return Ordering::Greater;
    }
    descending(x.title.max(x.subtitle), y.title.max(y.subtitle))
        .then(frecency(a, b))
        .then(descending(x.title, y.title))
        .then(descending(x.title_prefix, y.title_prefix))
        // Not in Tinycast: its alignment scores "set" the same in "Open Settings" and the
        // scattered "Spreadsheet", leaving the order to the alphabet.
        .then(descending(x.word_prefix, y.word_prefix))
        .then(descending(a.signals.priority, b.signals.priority))
        .then_with(|| collate(a.signals.title, b.signals.title))
}

/// What decides two entries the query can't tell apart.
fn tiebreak(a: &Candidate, b: &Candidate) -> Ordering {
    frecency(a, b)
        .then(descending(a.signals.alias.is_some(), b.signals.alias.is_some()))
        .then(descending(a.signals.priority, b.signals.priority))
        .then_with(|| collate(a.signals.title, b.signals.title))
}

fn term_strength(x: TermHit, y: TermHit) -> Ordering {
    match (x, y) {
        _ if x.strength() != y.strength() => descending(x.strength(), y.strength()),
        (TermHit::Overbounds { len: l }, TermHit::Overbounds { len: r }) => descending(l, r),
        _ => Ordering::Equal,
    }
}

fn frecency(a: &Candidate, b: &Candidate) -> Ordering {
    b.signals.usage.frecency.partial_cmp(&a.signals.usage.frecency).unwrap_or(Ordering::Equal)
}

/// Higher first (`true` before `false`).
fn descending<T: Ord>(left: T, right: T) -> Ordering {
    right.cmp(&left)
}

/// `Less` when the rule favours `a`.
fn first_if(a_wins: bool) -> Ordering {
    if a_wins { Ordering::Less } else { Ordering::Greater }
}

/// Numeric and case-blind, like Foundation's `localizedStandardCompare`: `Item 2` before
/// `Item 10`.
pub fn collate(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.char_indices().peekable(), b.char_indices().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some((i, c)), Some((j, d))) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let left = digit_run(a, i, &mut x);
                let right = digit_run(b, j, &mut y);
                let order = left.len().cmp(&right.len()).then_with(|| left.cmp(right));
                if order.is_ne() {
                    return order;
                }
            }
            (Some((_, c)), Some((_, d))) => {
                let order = c.to_lowercase().cmp(d.to_lowercase());
                if order.is_ne() {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// The digit run starting at byte `start`, without leading zeros, consuming it from `chars`.
fn digit_run<'s>(s: &'s str, start: usize, chars: &mut std::iter::Peekable<std::str::CharIndices>) -> &'s str {
    let mut end = start;
    while let Some(&(i, c)) = chars.peek() {
        if !c.is_ascii_digit() {
            break;
        }
        end = i + 1;
        chars.next();
    }
    let run = &s[start..end];
    let trimmed = run.trim_start_matches('0');
    if trimmed.is_empty() { &run[run.len() - 1..] } else { trimmed }
}

/// Sorts indices of `items` with a rule-by-rule comparator. A merge sort of our own, because
/// rules such as the boost (which consults frecency pairwise) aren't guaranteed transitive,
/// and the standard sorts may panic on a comparator that isn't a total order. Ties keep the
/// items' original order.
fn sorted<T>(items: &[T], cmp: impl Fn(&T, &T) -> Ordering) -> Vec<usize> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    let mut scratch = order.clone();
    let mut width = 1;
    while width < order.len() {
        for start in (0..order.len()).step_by(2 * width) {
            let mid = (start + width).min(order.len());
            let end = (start + 2 * width).min(order.len());
            let (mut i, mut j) = (start, mid);
            for slot in &mut scratch[start..end] {
                // Take from the right run only when it is strictly better: stability.
                let take_right = j < end && (i >= mid || cmp(&items[order[j]], &items[order[i]]).is_lt());
                if take_right {
                    *slot = order[j];
                    j += 1;
                } else {
                    *slot = order[i];
                    i += 1;
                }
            }
        }
        std::mem::swap(&mut order, &mut scratch);
        width *= 2;
    }
    order
}
