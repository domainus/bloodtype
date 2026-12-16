//! The launcher panel: an explicit state machine ([`step`]), the rows it shows ([`items`]),
//! plugin views on a back stack ([`views`]), the action panel ([`actions`]) and its view
//! ([`view`]).

pub mod action_spec;
pub mod actions;
pub mod arguments;
mod cells;
pub mod dialog;
pub mod form;
pub mod items;
pub mod list;
pub mod markdown;
pub mod metadata;
pub mod panel;
pub mod peek;
pub mod pickers;
pub mod quick;
pub mod scenes;
pub mod scroll;
pub mod then;
pub mod view;
pub mod views;

use rune::TextEdit;

/// What the panel is doing. `picked` indexes the rows showing now (root results, or the top
/// view's rows); the back stack itself is data in [`Launcher::stack`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Hidden,
    Open { picked: usize },
    /// The action panel (⌘K) is open over row `row`, showing `menu`; `picked` indexes its
    /// actions.
    Actions { row: usize, picked: usize, menu: Menu },
    /// Quick Look (⌘Y) previews row `picked`'s file; ↑/↓ move to the next row's.
    Peek { picked: usize },
    /// A plugin is asking for a permission; the question covers the panel.
    Asking { picked: usize },
    /// The search bar's dropdown (⌘P) is open over row `row`; `picked` indexes its choices.
    Dropdown { row: usize, picked: usize },
    /// The keyboard is in a command's argument fields ([`arguments`]): the picked row's, after
    /// the query, or a launch's in the search field's place. `picked` is the row to come back to.
    Arguments { picked: usize },
}

/// Which actions the panel lists: the row's own, or those of the submenu at this index among
/// them (Raycast's `ActionPanel.Submenu`). One level deep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Top,
    Sub(usize),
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
    /// A submenu action was run: open its `count` actions. It was action `index` of the panel.
    OpenSubmenu { index: usize, count: usize },
    /// ⌘Y (or Quick Look from the panel), on a row that has a file to preview.
    TogglePeek,
    /// A plugin view was pushed (or the stack changed under the pick).
    Pushed,
    /// A view was popped; `picked` is the pick saved when it was pushed.
    Popped { picked: usize },
    /// The permission gate needs an answer.
    Ask,
    /// The question was answered.
    Answered,
    /// A command's arguments need filling ([`arguments::open`]).
    FillArguments,
    /// The open menu's (⌘K's or ⌘P's) search text changed.
    FindEdited,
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
    /// Run action `action` of `menu` for row `row`.
    RunAction { row: usize, menu: Menu, action: usize },
    /// Pick dropdown choice `index` as the view's filter.
    PickFilter(usize),
    /// Load Quick Look's preview of the picked row (Quick Look opened, or the pick moved).
    Preview,
    /// Drop Quick Look's preview.
    ClosePreview,
    PopView,
    /// Drop every pushed view (the panel closed).
    ClearStack,
    /// Run the command with its argument fields' values.
    RunArguments,
    /// Drop the argument fields.
    DropArguments,
    /// Give the keyboard back to the search field: the picked row's fields stay, a launch's go.
    LeaveArguments,
    /// Empty the menu's search field (a menu opened, or another took its place).
    ClearFind,
    /// Put the keyboard where the phase types: the menu's search field while ⌘K or ⌘P shows,
    /// else the search bar.
    Refocus,
}

/// Which menu floats over the launcher, if any: each has its own search field, emptied when it
/// opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Floating {
    Actions(Menu),
    Dropdown,
}

fn floating(phase: Phase) -> Option<Floating> {
    match phase {
        Phase::Actions { menu, .. } => Some(Floating::Actions(menu)),
        Phase::Dropdown { .. } => Some(Floating::Dropdown),
        _ => None,
    }
}

/// Whether `title` matches what was typed in a menu's search field: every word, case ignored
/// (Raycast's "Search for actions…").
pub fn finds(find: &str, title: &str) -> bool {
    let title = title.to_lowercase();
    find.split_whitespace().all(|w| title.contains(&w.to_lowercase()))
}

/// The launcher's state. The query's text lives in `query` (Rune's text field edits it in
/// place); everything with modes lives in `phase`; pushed plugin views live in `stack`.
pub struct Launcher {
    pub phase: Phase,
    pub query: TextEdit,
    pub stack: Vec<views::Frame>,
    /// What a form field's editor points at for a moment if its form is replaced mid-edit.
    pub scratch: TextEdit,
    /// Quick Look's preview, loaded off the UI thread.
    pub preview: peek::Preview,
    /// A command's argument fields, while `Phase::Arguments` shows them.
    pub args: arguments::Args,
    /// The search field of the menu floating over the launcher (⌘K, ⌘P): its text narrows the
    /// menu's lines, and `picked` indexes the lines it leaves.
    pub find: TextEdit,
    /// Where each list's viewport is scrolled, as Rune last reported it.
    pub seen: scroll::Seen,
    /// Whether ⌘ is held long enough that rows show ⌘1 to ⌘9.
    pub reveal: quick::Reveal,
}

impl Default for Launcher {
    fn default() -> Self {
        let mut query = TextEdit::new("");
        query.focused = true;
        Self { phase: Phase::Hidden, query, stack: Vec::new(), scratch: TextEdit::new(""), preview: peek::Preview::Closed, args: arguments::Args::Closed, find: TextEdit::new(""), seen: scroll::Seen::default(), reveal: quick::Reveal::Idle }
    }
}

fn hide() -> Vec<Effect> {
    vec![Effect::HideWindow, Effect::ClearQuery, Effect::ClearStack, Effect::DropArguments]
}

fn wrap(picked: usize, delta: i32, count: usize) -> usize {
    (picked as i64 + delta as i64).rem_euclid(count as i64) as usize
}

/// The launcher's one transition function. A menu (⌘K, ⌘P) that opens, or gives way to another,
/// starts with an empty search field; the keyboard follows the phase.
pub fn step(l: &mut Launcher, ev: Event) -> Vec<Effect> {
    let before = floating(l.phase);
    let mut effects = transition(l, ev);
    let after = floating(l.phase);
    if before != after {
        if after.is_some() {
            effects.push(Effect::ClearFind);
        }
        effects.push(Effect::Refocus);
    }
    effects
}

fn transition(l: &mut Launcher, ev: Event) -> Vec<Effect> {
    use Phase::*;
    match (l.phase, ev) {
        (Hidden, Event::Summon) => {
            l.phase = Open { picked: 0 };
            vec![Effect::RecordFrontmost, Effect::ShowWindow, Effect::Rescan]
        }
        (Hidden, Event::FillArguments) => {
            l.phase = Arguments { picked: 0 };
            vec![Effect::RecordFrontmost, Effect::ShowWindow]
        }
        (Open { picked } | Actions { row: picked, .. } | Dropdown { row: picked, .. } | Peek { picked } | Arguments { picked }, Event::FillArguments) => {
            l.phase = Arguments { picked };
            vec![Effect::ClosePreview]
        }
        (Arguments { picked }, Event::Escape { .. }) => {
            l.phase = Open { picked };
            vec![Effect::LeaveArguments]
        }
        // Moving the pick takes the row's fields with it (Tinycast's `moveVertically`).
        (Arguments { picked }, Event::Move { delta, count }) if count > 0 => {
            l.phase = Open { picked: wrap(picked, delta, count) };
            vec![Effect::LeaveArguments]
        }
        (Arguments { .. }, Event::QueryEdited) => {
            l.phase = Open { picked: 0 };
            vec![Effect::LeaveArguments]
        }
        (Arguments { .. }, Event::Summon | Event::Dismiss) => {
            l.phase = Hidden;
            hide()
        }
        // `arguments::submit` checked the required fields first.
        (Arguments { picked }, Event::Submit { .. }) => {
            l.phase = Open { picked };
            vec![Effect::RunArguments]
        }
        (Arguments { picked }, Event::Ask) => {
            l.phase = Asking { picked };
            vec![Effect::DropArguments]
        }
        (Arguments { .. }, Event::Pushed) => {
            l.phase = Open { picked: 0 };
            vec![Effect::DropArguments]
        }
        (Hidden, Event::Ask) => {
            l.phase = Asking { picked: 0 };
            vec![Effect::RecordFrontmost, Effect::ShowWindow]
        }
        (Open { .. } | Actions { .. } | Dropdown { .. } | Peek { .. }, Event::Summon | Event::Dismiss) => {
            l.phase = Hidden;
            let mut effects = hide();
            effects.push(Effect::ClosePreview);
            effects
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
        (Peek { .. }, Event::QueryEdited) => {
            l.phase = Open { picked: 0 };
            vec![Effect::ClosePreview]
        }
        (Open { picked }, Event::TogglePeek) => {
            l.phase = Peek { picked };
            vec![Effect::Preview]
        }
        (Peek { picked }, Event::TogglePeek | Event::Escape { .. }) => {
            l.phase = Open { picked };
            vec![Effect::ClosePreview]
        }
        (Peek { picked }, Event::Move { delta, count }) if count > 0 => {
            l.phase = Peek { picked: wrap(picked, delta, count) };
            vec![Effect::Preview]
        }
        (Peek { .. }, Event::Pick { index, count }) if index < count => {
            l.phase = Peek { picked: index };
            vec![Effect::Preview]
        }
        (Peek { picked }, Event::Submit { count }) if picked < count => {
            l.phase = Open { picked };
            vec![Effect::ClosePreview, Effect::Run(picked)]
        }
        (Peek { picked }, Event::ToggleActions { count }) if count > 0 => {
            l.phase = Actions { row: picked, picked: 0, menu: Menu::Top };
            vec![Effect::ClosePreview]
        }
        (Open { picked }, Event::Move { delta, count }) if count > 0 => {
            l.phase = Open { picked: wrap(picked, delta, count) };
            vec![]
        }
        (Open { .. }, Event::Pick { index, count }) if index < count => {
            l.phase = Open { picked: index };
            vec![]
        }
        (Actions { row, menu, .. }, Event::Pick { index, count }) if index < count => {
            l.phase = Actions { row, picked: index, menu };
            vec![]
        }
        (Open { picked }, Event::Submit { count }) if picked < count => vec![Effect::Run(picked)],
        (Open { picked }, Event::ToggleActions { count }) if count > 0 => {
            l.phase = Actions { row: picked, picked: 0, menu: Menu::Top };
            vec![]
        }
        // Escape leaves a submenu for the panel it came from, on the submenu's own row.
        (Actions { row, menu: Menu::Sub(index), .. }, Event::Escape { .. }) => {
            l.phase = Actions { row, picked: index, menu: Menu::Top };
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
        (Actions { row, picked, menu }, Event::Move { delta, count }) if count > 0 => {
            l.phase = Actions { row, picked: wrap(picked, delta, count), menu };
            vec![]
        }
        (Actions { row, picked, menu }, Event::Submit { count }) if picked < count => {
            l.phase = Open { picked: row };
            vec![Effect::RunAction { row, menu, action: picked }]
        }
        (Open { picked: row }, Event::OpenSubmenu { index, count }) if count > 0 => {
            l.phase = Actions { row, picked: 0, menu: Menu::Sub(index) };
            vec![]
        }
        (Open { .. } | Actions { .. } | Dropdown { .. } | Peek { .. } | Asking { .. }, Event::Pushed) => {
            let close = matches!(l.phase, Peek { .. });
            if let Asking { .. } = l.phase {
                return vec![];
            }
            l.phase = Open { picked: 0 };
            if close { vec![Effect::ClosePreview] } else { vec![] }
        }
        (Open { .. } | Actions { .. } | Dropdown { .. } | Peek { .. }, Event::Popped { picked }) => {
            let close = matches!(l.phase, Peek { .. });
            l.phase = Open { picked };
            if close { vec![Effect::ClosePreview] } else { vec![] }
        }
        (Open { picked } | Actions { row: picked, .. } | Dropdown { row: picked, .. } | Peek { picked }, Event::Ask) => {
            l.phase = Asking { picked };
            vec![Effect::ClosePreview]
        }
        (Actions { row, menu, .. }, Event::FindEdited) => {
            l.phase = Actions { row, picked: 0, menu };
            vec![]
        }
        (Dropdown { row, .. }, Event::FindEdited) => {
            l.phase = Dropdown { row, picked: 0 };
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
