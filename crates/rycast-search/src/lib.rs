//! Headless fuzzy matching for the launcher. Strictly no Rune, no I/O, no allocation per
//! candidate beyond the result list: this runs on every keystroke against every item the
//! launcher knows about, so it stays a leaf crate built at `opt-level = 3` even in dev.
//!
//! The scorer is deliberately simple to start: a case-insensitive subsequence match that
//! rewards consecutive runs and word starts. Swap it for something better here without
//! touching callers; they only see [`score`] and [`rank`].

#![forbid(unsafe_code)]

/// One ranked hit: the candidate's index in the slice given to [`rank`] and its score.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub index: usize,
    pub score: u32,
}

/// Scores `candidate` against `query`, or `None` when the query is not a subsequence of it.
/// An empty query matches everything with score 0.
pub fn score(query: &str, candidate: &str) -> Option<u32> {
    if query.is_empty() {
        return Some(0);
    }
    let mut q = query.chars().flat_map(char::to_lowercase).peekable();
    let mut total: u32 = 0;
    let mut run: u32 = 0;
    let mut prev: Option<char> = None;
    for c in candidate.chars() {
        let Some(&want) = q.peek() else { break };
        let lower = c.to_lowercase().next().unwrap_or(c);
        let word_start = prev.is_none_or(|p| !p.is_alphanumeric()) || (c.is_uppercase() && prev.is_some_and(char::is_lowercase));
        if lower == want {
            q.next();
            run += 1;
            total += 1 + run * 2 + if word_start { 8 } else { 0 };
        } else {
            run = 0;
        }
        prev = Some(c);
    }
    if q.peek().is_some() {
        return None;
    }
    // Shorter candidates win ties: "Notes" beats "Notes Archive" for "no".
    Some(total * 16 / (candidate.chars().count() as u32 + 16).max(1) + total)
}

/// Ranks `candidates` against `query`, best first. Ties keep the candidates' original order so
/// the host's own ordering (recent first, say) breaks them.
pub fn rank<'a>(query: &str, candidates: impl IntoIterator<Item = &'a str>) -> Vec<Hit> {
    let mut hits: Vec<Hit> = candidates
        .into_iter()
        .enumerate()
        .filter_map(|(index, c)| score(query, c).map(|score| Hit { index, score }))
        .collect();
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    hits
}
