//! The action panel (⌘K): what can be done with the picked row. Root rows get the host's own
//! actions (open, show in folder, alias, hotkey, reset ranking); a plugin view's rows get the
//! actions the plugin listed, then the view's own.

use rune::Tx;

use super::items::{Row, Target};
use super::views::{Frame, Source};
use crate::App;
use crate::shell::actions::ActionId;
use crate::shell::core::{core, core_mut};

/// What an action does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The row's own primary action (what Enter does).
    Primary,
    /// Show an app in Finder (or the file manager).
    Reveal(String),
    /// Show a file or folder in Finder (or the file manager).
    RevealFile(std::path::PathBuf),
    /// Copy this text.
    Copy(String),
    /// Paste this text into the app in front.
    Paste(String),
    /// Open the host's alias form for a catalog item.
    SetAlias(String),
    /// Open Settings → Hotkeys, recording a chord for this action id.
    SetHotkey(String),
    /// Forget the item's usage history.
    ResetRanking(String),
    /// A plugin action: `onAction(id, itemId)`.
    Plugin { id: String, item: Option<String> },
    /// Take a photo, switch cameras, mirror (Open Camera).
    Camera(rycast_control::proto::CameraAction),
    /// Stop, paste, copy, ask again, new chat, Chat History, open or delete a chat (Quick AI).
    Ai(rycast_control::proto::AiAction),
}

#[derive(Clone, Debug)]
pub struct Action {
    pub title: String,
    pub shortcut: Option<String>,
    pub kind: Kind,
}

impl Action {
    /// The plugin's shortcut as a chord. Plugins write `cmd+c`, `ctrl+x`, `cmd+shift+p` (or a
    /// label such as `⌘C`); `cmd` means the platform's primary modifier, so `cmd+c` is ⌘C on
    /// macOS and Ctrl+C on Linux. The host's own `↵` isn't a chord.
    pub fn chord(&self) -> Option<rune::Chord> {
        let sc = self.shortcut.as_deref()?.trim();
        let spec = if sc.contains('+') && sc.len() > 1 {
            sc.split('+')
                .map(|t| match t.trim().to_ascii_lowercase().as_str() {
                    "cmd" | "command" | "⌘" => "mod".to_owned(),
                    other => other.to_owned(),
                })
                .collect::<Vec<_>>()
                .join("+")
        } else {
            let mut parts = Vec::new();
            for c in sc.chars() {
                parts.push(match c {
                    '⌘' => "mod".to_owned(),
                    '⇧' => "shift".to_owned(),
                    '⌥' => "alt".to_owned(),
                    '⌃' => "ctrl".to_owned(),
                    '⌫' => "backspace".to_owned(),
                    c => c.to_lowercase().to_string(),
                });
            }
            parts.join("+")
        };
        // A bare key would fire while the user types in the search field.
        spec.contains('+').then(|| rune::Chord::parse(&spec).ok()).flatten()
    }

    /// How the shortcut reads here: "⌘C" on macOS, "Ctrl+C" elsewhere.
    pub fn label(&self) -> Option<String> {
        self.chord().map(|c| c.label()).or_else(|| self.shortcut.clone())
    }
}

fn action(title: &str, shortcut: Option<&str>, kind: Kind) -> Action {
    Action { title: title.to_owned(), shortcut: shortcut.map(str::to_owned), kind }
}

/// The actions for `row`.
pub fn for_row(s: &App, row: &Row) -> Vec<Action> {
    match &row.target {
        Target::Action(ActionId::File(path)) => {
            let folder = path.is_dir();
            let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            vec![
                action(if folder { "Open Folder" } else { "Open File" }, Some("↵"), Kind::Primary),
                action(if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in Folder" }, Some("cmd+enter"), Kind::RevealFile(path.clone())),
                action("Copy Path", Some("cmd+shift+c"), Kind::Copy(path.display().to_string())),
                action("Copy Name", Some("cmd+alt+c"), Kind::Copy(name)),
            ]
        }
        Target::Action(id) => {
            let key = id.to_string();
            let is_app = matches!(id, ActionId::App(_));
            let mut list = vec![action(if is_app { "Open Application" } else { "Run" }, Some("↵"), Kind::Primary)];
            if is_app {
                let label = if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in Folder" };
                list.push(action(label, None, Kind::Reveal(key.clone())));
            }
            list.push(action("Set Alias…", None, Kind::SetAlias(key.clone())));
            list.push(action("Set Hotkey…", None, Kind::SetHotkey(key.clone())));
            if core(s).catalog.visits().has(&key) {
                list.push(action("Reset Ranking", None, Kind::ResetRanking(key)));
            }
            list
        }
        Target::Fallback(_) | Target::Argument { .. } => vec![action("Run", Some("↵"), Kind::Primary)],
        Target::AskAi => vec![action("Ask AI", Some("↵"), Kind::Primary)],
        Target::Answer(a) => vec![action("Copy Answer", Some("↵"), Kind::Primary), action("Paste Answer", Some("cmd+enter"), Kind::Paste(a.copy.clone()))],
        Target::ViewItem(i) => {
            let Some(data) = s.launcher.stack.last().and_then(Frame::data) else { return Vec::new() };
            let item = data.items.get(*i);
            let mut list: Vec<Action> = item
                .into_iter()
                .flat_map(|it| &it.actions)
                .map(|a| Action {
                    title: a.title.clone(),
                    shortcut: a.shortcut.clone(),
                    kind: Kind::Plugin { id: a.id.clone(), item: item.map(|it| it.id.clone()) },
                })
                .collect();
            list.extend(data.actions.iter().map(|a| Action {
                title: a.title.clone(),
                shortcut: a.shortcut.clone(),
                kind: Kind::Plugin { id: a.id.clone(), item: item.map(|it| it.id.clone()) },
            }));
            if let Some(first) = list.first_mut() {
                first.shortcut = Some("↵".into());
            }
            list
        }
    }
}

/// The actions of the picked row, or of the view itself when it has no rows (a detail or form).
pub fn for_picked(s: &App, row: usize) -> Vec<Action> {
    match s.launcher.stack.last().map(|f| &f.source) {
        Some(Source::Camera) => return crate::camera::view::actions(),
        Some(Source::Ai) => return crate::ai::view::actions(s),
        Some(Source::AiHistory) => {
            let item = super::items::rows(s).get(row).and_then(|r| if let Target::ViewItem(i) = r.target { Some(i) } else { None });
            return crate::ai::history::actions(s, item);
        }
        _ => {}
    }
    let rows = super::items::rows(s);
    match rows.get(row) {
        Some(r) => for_row(s, r),
        // No rows: an empty list's empty view offers its own actions, else the view's.
        None => s
            .launcher
            .stack
            .last()
            .and_then(Frame::data)
            .map(|d| {
                let empty = d.empty.as_ref().filter(|e| rows.is_empty() && !e.actions.is_empty());
                empty.map_or(&d.actions, |e| &e.actions)
                    .iter()
                    .map(|a| Action { title: a.title.clone(), shortcut: a.shortcut.clone(), kind: Kind::Plugin { id: a.id.clone(), item: None } })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Runs a row's primary action.
pub fn run_row(s: &mut App, row: &Row, tx: &mut Tx) {
    let query = s.launcher.query.text.clone();
    match &row.target {
        Target::Action(id) => {
            if let Err(e) = crate::shell::actions::run(s, id, Some(&query), None, tx) {
                crate::plugin_host::toast(s, e);
            }
            if crate::shell::actions::dismisses(s, id) {
                super::view::dispatch(s, super::Event::Dismiss, tx);
            }
        }
        Target::Fallback(key) => {
            if let Err(e) = crate::shell::actions::run(s, key, Some(&query), None, tx) {
                crate::plugin_host::toast(s, e);
            }
        }
        // Ranked by the keyword alone: "gh" learns this item, whatever was searched for.
        Target::Argument { key, word, text } => {
            let argument = (!text.is_empty()).then_some(text.as_str());
            if let Err(e) = crate::shell::actions::run(s, key, Some(word), argument, tx) {
                crate::plugin_host::toast(s, e);
            }
        }
        Target::AskAi => crate::ai::from_root(s, &query, tx),
        // As Raycast's calculator: ↵ copies the answer and closes, ⌘↵ pastes it.
        Target::Answer(a) => {
            crate::shell::copy(s, a.copy.clone());
            super::view::dispatch(s, super::Event::Dismiss, tx);
        }
        Target::ViewItem(_) if s.launcher.stack.last().is_some_and(|f| f.source == Source::AiHistory) => {
            let row_index = super::items::rows(s).iter().position(|r| r.target == row.target).unwrap_or(0);
            if let Some(a) = for_picked(s, row_index).into_iter().next() {
                run(s, a, tx);
            }
        }
        Target::ViewItem(_) => match for_row(s, row).into_iter().next() {
            Some(a) => run(s, a, tx),
            None => crate::plugin_host::toast(s, "This item has no actions".into()),
        },
    }
}

/// Runs action `index` of row `row`.
pub fn run_at(s: &mut App, row: usize, index: usize, tx: &mut Tx) {
    if let Some(a) = for_picked(s, row).into_iter().nth(index) {
        match a.kind {
            Kind::Primary => {
                if let Some(r) = super::items::rows(s).into_iter().nth(row) {
                    run_row(s, &r, tx);
                }
            }
            _ => run(s, a, tx),
        }
    }
}

fn run(s: &mut App, a: Action, tx: &mut Tx) {
    match a.kind {
        Kind::Primary => {}
        Kind::Reveal(key) => {
            crate::shell::actions::reveal(s, &key);
            super::view::dispatch(s, super::Event::Dismiss, tx);
        }
        Kind::RevealFile(path) => {
            if let Err(e) = tx.reveal_path(&path) {
                crate::plugin_host::toast(s, format!("can't show {}: {e:?}", path.display()));
            }
            super::view::dispatch(s, super::Event::Dismiss, tx);
        }
        Kind::Copy(text) => {
            crate::shell::copy(s, text);
            crate::plugin_host::toast(s, "Copied".into());
        }
        Kind::Paste(text) => crate::shell::paste(s, text, tx),
        Kind::SetAlias(key) => {
            let c = core(s);
            let title = c.catalog.get(&key).map_or_else(|| key.clone(), |i| i.title.clone());
            let current = c.catalog.aliases().get(&key).map(str::to_owned);
            let picked = match s.launcher.phase {
                super::Phase::Open { picked } | super::Phase::Actions { row: picked, .. } | super::Phase::Dropdown { row: picked, .. } => picked,
                _ => 0,
            };
            let saved = s.launcher.query.text.clone();
            s.launcher.query.clear();
            s.launcher.query.focused = false;
            s.launcher.stack.push(Frame::alias(&key, &title, current.as_deref(), saved, picked));
            super::view::dispatch(s, super::Event::Pushed, tx);
        }
        Kind::SetHotkey(key) => {
            crate::settings::open_hotkey(s, &key, tx);
        }
        Kind::ResetRanking(key) => {
            let c = core_mut(s);
            c.catalog.reset_usage(&key);
            crate::shell::core::save_catalog(c);
            crate::plugin_host::toast(s, "Ranking reset".into());
        }
        Kind::Plugin { id, item } => crate::plugin_host::view_action(s, &id, item),
        Kind::Camera(action) => crate::camera::act(s, action, None, tx),
        Kind::Ai(action) => {
            if let rycast_control::Reply::Error { message, .. } = crate::ai::act(s, action, crate::ai::Via::Panel, tx) {
                crate::plugin_host::toast(s, message);
            }
        }
    }
}

/// Submits the top form: the host's alias form saves the alias; a plugin form calls `onSubmit`.
pub fn submit_form(s: &mut App, tx: &mut Tx) {
    let Some(frame) = s.launcher.stack.last() else { return };
    match frame.source.clone() {
        Source::Alias { key, title } => {
            let alias = frame.values().get("alias").and_then(|v| v.as_str()).unwrap_or_default().trim().to_owned();
            let c = core_mut(s);
            if c.catalog.set_alias(&key, &alias) {
                crate::shell::core::save_catalog(c);
            }
            let message = if alias.is_empty() { format!("Removed the alias for {title}") } else { format!("“{alias}” now opens {title}") };
            super::view::pop(s, tx);
            crate::plugin_host::toast(s, message);
        }
        Source::Plugin { .. } => crate::plugin_host::view_action(s, "submit", None),
        Source::Camera | Source::Ai | Source::AiHistory => {}
    }
}
