//! The launcher panel: an explicit state machine ([`step`]), the items it searches
//! ([`items`]) and its view ([`view`]).

pub mod items;
pub mod view;

use rune::TextEdit;

/// Whether the panel is showing, and what is picked while it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Hidden,
    /// `picked` indexes the ranked results for the current query.
    Open { picked: usize },
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// The global shortcut was pressed.
    Summon,
    /// Escape, or the panel lost focus.
    Dismiss,
    /// The query text changed; `count` is the new number of results.
    QueryEdited,
    /// Arrow keys: move the pick by `delta` among `count` results, wrapping.
    Move { delta: i32, count: usize },
    /// Enter, with `count` results showing.
    Submit { count: usize },
}

/// What the caller does after a transition. [`step`] performs no I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    ShowWindow,
    HideWindow,
    ClearQuery,
    /// Run the result at this index in the current ranking.
    Run(usize),
}

/// The launcher's state. The query's text lives in `query` (Rune's text field edits it in
/// place); everything with modes lives in `phase`.
pub struct Launcher {
    pub phase: Phase,
    pub query: TextEdit,
}

impl Default for Launcher {
    fn default() -> Self {
        let mut query = TextEdit::new("");
        query.focused = true;
        Self { phase: Phase::Hidden, query }
    }
}

/// The launcher's one transition function.
pub fn step(l: &mut Launcher, ev: Event) -> Vec<Effect> {
    match (l.phase, ev) {
        (Phase::Hidden, Event::Summon) => {
            l.phase = Phase::Open { picked: 0 };
            vec![Effect::ShowWindow]
        }
        (Phase::Open { .. }, Event::Summon | Event::Dismiss) => {
            l.phase = Phase::Hidden;
            vec![Effect::HideWindow, Effect::ClearQuery]
        }
        (Phase::Open { .. }, Event::QueryEdited) => {
            l.phase = Phase::Open { picked: 0 };
            vec![]
        }
        (Phase::Open { picked }, Event::Move { delta, count }) if count > 0 => {
            let next = (picked as i64 + delta as i64).rem_euclid(count as i64) as usize;
            l.phase = Phase::Open { picked: next };
            vec![]
        }
        (Phase::Open { picked }, Event::Submit { count }) if picked < count => {
            l.phase = Phase::Hidden;
            vec![Effect::Run(picked), Effect::HideWindow, Effect::ClearQuery]
        }
        _ => vec![],
    }
}
