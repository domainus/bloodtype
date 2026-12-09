//! The launcher panel: an explicit state machine ([`step`]), the rows it shows ([`items`]),
//! plugin views on a back stack ([`views`]), the action panel ([`actions`]) and its view
//! ([`view`]).

pub mod actions;
mod cells;
pub mod form;
pub mod items;
pub mod list;
pub mod metadata;
pub mod scenes;
pub mod view;
pub mod views;

use rune::TextEdit;

/// What the panel is doing. `picked` indexes the rows showing now (root results, or the top
/// view's rows); the back stack itself is data in [`Launcher::stack`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Hidden,
    Open { picked: usize },
    /// The action panel (⌘K) is open over row `row`; `picked` indexes its actions.
    Actions { row: usize, picked: usize },
    /// A plugin is asking for a permission; the question covers the panel.
    Asking { picked: usize },
    /// The search bar's dropdown (⌘P) is open over row `row`; `picked` indexes its choices.
    Dropdown { row: usize, picked: usize },
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// The global shortcut was pressed.
    Summon,
    /// The panel lost focus.
    Dismiss,
    /// Escape, with `depth` views on the back stack.
    Escape { depth: usize },
    /// The query text changed.
    QueryEdited,
    /// Arrow keys: move the pick by `delta` among `count` rows (or actions), wrapping.
    Move { delta: i32, count: usize },
    /// Pick row (or action) `index` of `count` directly (`rycast pick`).
    Pick { index: usize, count: usize },
    /// Enter, with `count` rows (or actions) showing.
    Submit { count: usize },
    /// ⌘K with `count` actions for the picked row.
    ToggleActions { count: usize },
    /// ⌘P with `count` dropdown choices, `current` the one picked now.
    ToggleDropdown { count: usize, current: usize },
    /// A plugin view was pushed (or the stack changed under the pick).
    Pushed,
    /// A view was popped; `picked` is the pick saved when it was pushed.
    Popped { picked: usize },
    /// The permission gate needs an answer.
    Ask,
    /// The question was answered.
    Answered,
}

/// What the caller does after a transition. [`step`] performs no I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Note the frontmost app (paste and window commands act on it) before showing.
    RecordFrontmost,
    ShowWindow,
    HideWindow,
    ClearQuery,
    /// Rescan installed apps in the background (Tinycast rescans on every open).
    Rescan,
    /// Run the row at this index.
    Run(usize),
    /// Run action `action` of row `row`.
    RunAction { row: usize, action: usize },
    /// Pick dropdown choice `index` as the view's filter.
    PickFilter(usize),
    PopView,
    /// Drop every pushed view (the panel closed).
    ClearStack,
}

/// The launcher's state. The query's text lives in `query` (Rune's text field edits it in
/// place); everything with modes lives in `phase`; pushed plugin views live in `stack`.
pub struct Launcher {
    pub phase: Phase,
    pub query: TextEdit,
    pub stack: Vec<views::Frame>,
    /// What a form field's editor points at for a moment if its form is replaced mid-edit.
    pub scratch: TextEdit,
}

impl Default for Launcher {
    fn default() -> Self {
        let mut query = TextEdit::new("");
        query.focused = true;
        Self { phase: Phase::Hidden, query, stack: Vec::new(), scratch: TextEdit::new("") }
    }
}

fn hide() -> Vec<Effect> {
    vec![Effect::HideWindow, Effect::ClearQuery, Effect::ClearStack]
}

fn wrap(picked: usize, delta: i32, count: usize) -> usize {
    (picked as i64 + delta as i64).rem_euclid(count as i64) as usize
}

/// The launcher's one transition function.
pub fn step(l: &mut Launcher, ev: Event) -> Vec<Effect> {
    use Phase::*;
    match (l.phase, ev) {
        (Hidden, Event::Summon) => {
            l.phase = Open { picked: 0 };
            vec![Effect::RecordFrontmost, Effect::ShowWindow, Effect::Rescan]
        }
        (Hidden, Event::Ask) => {
            l.phase = Asking { picked: 0 };
            vec![Effect::RecordFrontmost, Effect::ShowWindow]
        }
        (Open { .. } | Actions { .. } | Dropdown { .. }, Event::Summon | Event::Dismiss) => {
            l.phase = Hidden;
            hide()
        }
        (Open { .. }, Event::Escape { depth: 0 }) => {
            l.phase = Hidden;
            hide()
        }
        (Open { .. }, Event::Escape { .. }) => vec![Effect::PopView],
        (Open { .. } | Actions { .. } | Dropdown { .. }, Event::QueryEdited) => {
            l.phase = Open { picked: 0 };
            vec![]
        }
        (Open { picked }, Event::Move { delta, count }) if count > 0 => {
            l.phase = Open { picked: wrap(picked, delta, count) };
            vec![]
        }
        (Open { .. }, Event::Pick { index, count }) if index < count => {
            l.phase = Open { picked: index };
            vec![]
        }
        (Actions { row, .. }, Event::Pick { index, count }) if index < count => {
            l.phase = Actions { row, picked: index };
            vec![]
        }
        (Open { picked }, Event::Submit { count }) if picked < count => vec![Effect::Run(picked)],
        (Open { picked }, Event::ToggleActions { count }) if count > 0 => {
            l.phase = Actions { row: picked, picked: 0 };
            vec![]
        }
        (Actions { row, .. }, Event::ToggleActions { .. } | Event::Escape { .. }) => {
            l.phase = Open { picked: row };
            vec![]
        }
        (Open { picked }, Event::ToggleDropdown { count, current }) if count > 0 => {
            l.phase = Dropdown { row: picked, picked: current.min(count - 1) };
            vec![]
        }
        (Dropdown { row, .. }, Event::ToggleDropdown { .. } | Event::Escape { .. }) => {
            l.phase = Open { picked: row };
            vec![]
        }
        (Dropdown { row, picked }, Event::Move { delta, count }) if count > 0 => {
            l.phase = Dropdown { row, picked: wrap(picked, delta, count) };
            vec![]
        }
        (Dropdown { row, .. }, Event::Pick { index, count }) if index < count => {
            l.phase = Dropdown { row, picked: index };
            vec![]
        }
        // The rows change under the new filter: start from the top.
        (Dropdown { picked, .. }, Event::Submit { count }) if picked < count => {
            l.phase = Open { picked: 0 };
            vec![Effect::PickFilter(picked)]
        }
        (Actions { row, picked }, Event::Move { delta, count }) if count > 0 => {
            l.phase = Actions { row, picked: wrap(picked, delta, count) };
            vec![]
        }
        (Actions { row, picked }, Event::Submit { count }) if picked < count => {
            l.phase = Open { picked: row };
            vec![Effect::RunAction { row, action: picked }]
        }
        (Open { .. } | Actions { .. } | Asking { .. } | Dropdown { .. }, Event::Pushed) => {
            if let Asking { .. } = l.phase {
                return vec![];
            }
            l.phase = Open { picked: 0 };
            vec![]
        }
        (Open { .. } | Actions { .. } | Dropdown { .. }, Event::Popped { picked }) => {
            l.phase = Open { picked };
            vec![]
        }
        (Open { picked } | Actions { row: picked, .. } | Dropdown { row: picked, .. }, Event::Ask) => {
            l.phase = Asking { picked };
            vec![]
        }
        (Asking { picked }, Event::Answered) => {
            l.phase = Open { picked };
            vec![]
        }
        (Asking { .. }, Event::Summon | Event::Dismiss) => {
            // The question stays queued; it shows again on the next open.
            l.phase = Hidden;
            hide()
        }
        _ => vec![],
    }
}
