//! The action panel (⌘K): what can be done with the picked row, in sections, with submenus.
//! Root rows get the host's own actions (open, show in folder, Quick Look, alias, hotkey, reset
//! ranking); a plugin view's rows get the actions the plugin listed, then the view's own. A
//! plugin's built-in actions (Copy, Open, Trash…) run as the matching service call, through the
//! permission gate, so they can do no more than the plugin's own permissions allow.

use std::path::PathBuf;

use rune::Tx;
use rycast_plugin_runtime::{Call, Data};
use rycast_plugin_spec::Method;
use serde_json::Value as Json;

use super::Menu;
use super::action_spec::{ActionSpec, Does, Section, Style};
use super::items::{Row, Target};
use super::views::{Frame, Source};
use crate::App;
use crate::shell::actions::{Launch, LaunchType};
use crate::plugin_host::done::{After, Done};
use crate::shell::actions::ActionId;
use crate::shell::core::{core, core_mut};

/// What an action does.
#[derive(Clone, Debug)]
pub enum Kind {
    /// The row's own primary action (what Enter does).
    Primary,
    /// Show an app in Finder (or the file manager).
    Reveal(String),
    /// Show a file or folder in Finder (or the file manager).
    RevealFile(PathBuf),
    /// Copy this text.
    Copy(String),
    /// Paste this text into the app in front.
    Paste(String),
    /// List the installed apps to open this URL or path in.
    OpenWith(String),
    /// Open this URL or path in the app at this path (a row of the Open With list).
    OpenIn { app: PathBuf, target: String },
    /// Move a file row's file to the Trash.
    Trash(PathBuf),
    /// Show or hide Quick Look on the picked row.
    QuickLook,
    /// Open these actions as a panel of their own.
    Submenu(Vec<Action>),
    /// Open the host's alias form for a catalog item.
    SetAlias(String),
    /// Open Settings → Hotkeys, recording a chord for this action id.
    SetHotkey(String),
    /// Forget the item's usage history.
    ResetRanking(String),
    /// Pin, unpin or reorder a catalog item in root search's Favorites.
    Favorite(Favorite),
    /// Turn this plugin off (Settings → Extensions turns it back on).
    DisablePlugin(String),
    /// Ask, then uninstall this user plugin.
    UninstallPlugin(String),
    /// A plugin action: `onAction(id, itemId)`.
    Plugin { id: String, item: Option<String> },
    /// A plugin's built-in action, run as this service call on its behalf.
    Service { call: Call, after: After, dismiss: bool },
    /// Open a plugin's view (`Push`, `CreateSnippet`, `CreateQuicklink`).
    Push { plugin: String, view: String, props: Json },
    /// Ask for a date, then `onAction(id, itemId, props, date)`.
    PickDate { id: String, item: Option<String> },
    /// The date a Pick Date row stands for, handed back to the view below.
    DatePicked(String),
    /// Take a photo, switch cameras, mirror (Open Camera).
    Camera(rycast_control::proto::CameraAction),
    /// Stop, paste, copy, ask again, new chat, Chat History, open or delete a chat (Quick AI).
    Ai(rycast_control::proto::AiAction),
}

/// What a Favorites action does to the item with this key (after Raycast's root actions).
#[derive(Clone, Debug)]
pub enum Favorite {
    Add(String),
    Remove(String),
    /// One place toward the top.
    Up(String),
    Down(String),
}

#[derive(Clone, Debug)]
pub struct Action {
    pub title: String,
    pub icon: rycast_catalog::Icon,
    pub shortcut: Option<String>,
    pub style: Style,
    /// Which section of the panel it is in (counted from 0), and that section's heading.
    pub section: usize,
    pub heading: Option<String>,
    pub kind: Kind,
}

impl Action {
    /// Rycast's own symbol for a built-in action, drawn when the action brings no icon.
    pub fn symbol(&self) -> Option<rycast_ui::symbols::Symbol> {
        use rycast_ui::symbols::Symbol;
        Some(match &self.kind {
            Kind::Primary => Symbol::Open,
            Kind::Reveal(_) | Kind::RevealFile(_) => Symbol::Folder,
            Kind::Copy(_) => Symbol::Copy,
            Kind::Paste(_) => Symbol::Paste,
            Kind::OpenWith(_) => Symbol::Apps,
            Kind::Trash(_) => Symbol::Trash,
            Kind::QuickLook => Symbol::Eye,
            Kind::SetAlias(_) => Symbol::Tag,
            Kind::SetHotkey(_) => Symbol::Command,
            Kind::ResetRanking(_) => Symbol::Reset,
            Kind::Favorite(Favorite::Add(_)) => Symbol::Star,
            Kind::Favorite(Favorite::Remove(_)) => Symbol::Unstar,
            Kind::Favorite(Favorite::Up(_)) => Symbol::Up,
            Kind::Favorite(Favorite::Down(_)) => Symbol::Down,
            Kind::DisablePlugin(_) => Symbol::Disable,
            Kind::UninstallPlugin(_) => Symbol::Trash,
            Kind::PickDate { .. } => Symbol::Calendar,
            Kind::Ai(rycast_control::proto::AiAction::Copy { .. }) => Symbol::Copy,
            Kind::Ai(rycast_control::proto::AiAction::Paste) => Symbol::Paste,
            Kind::Ai(rycast_control::proto::AiAction::Delete { .. }) => Symbol::Trash,
            Kind::Ai(rycast_control::proto::AiAction::Regenerate) => Symbol::Reset,
            Kind::Service { call, .. } => match call.method {
                Method::ClipboardWriteText => Symbol::Copy,
                Method::PasteText => Symbol::Paste,
                Method::OpenUrl | Method::OpenPath | Method::OpenWith => Symbol::Open,
                Method::FilesReveal => Symbol::Folder,
                Method::FilesTrash => Symbol::Trash,
                _ => return None,
            },
            _ => return None,
        })
    }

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

    fn in_section(mut self, section: usize, heading: Option<String>) -> Self {
        self.section = section;
        self.heading = heading;
        self
    }

    fn destructive(mut self) -> Self {
        self.style = Style::Destructive;
        self
    }
}

/// An action in the first section, drawn plainly.
pub fn action(title: &str, shortcut: Option<&str>, kind: Kind) -> Action {
    Action { title: title.to_owned(), icon: rycast_catalog::Icon::None, shortcut: shortcut.map(str::to_owned), style: Style::Default, section: 0, heading: None, kind }
}

/// Numbers the sections of `groups` in order and flattens them.
fn sections(groups: Vec<(Option<String>, Vec<Action>)>) -> Vec<Action> {
    groups
        .into_iter()
        .filter(|(_, list)| !list.is_empty())
        .enumerate()
        .flat_map(|(i, (heading, list))| list.into_iter().map(move |a| a.in_section(i, heading.clone())))
        .collect()
}

/// The label for showing a path in the file manager here.
pub fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in Folder" }
}

/// A plugin's actions, read: each built-in kind becomes what it does here.
fn from_plugin(plugin: &str, item: Option<&str>, groups: &[Section]) -> Vec<(Option<String>, Vec<Action>)> {
    groups.iter().map(|g| (g.title.clone(), g.actions.iter().map(|a| from_spec(plugin, item, a)).collect())).collect()
}

fn from_spec(plugin: &str, item: Option<&str>, a: &ActionSpec) -> Action {
    let service = |method: Method, args: Vec<Data>, toast: Option<&str>, reload: bool, dismiss: bool| Kind::Service {
        call: Call { plugin: plugin.to_owned(), method, args },
        after: After { toast: toast.map(str::to_owned), reload },
        dismiss,
    };
    let text = |t: &str| Data::String(t.to_owned());
    // Any `scheme:` link (`https:`, `mailto:`, `x-apple.systempreferences:`, `ical:`, `zoommtg:`)
    // opens as a URL; a path never has one (`~/x`, `/x`; a drive letter is one letter).
    let is_url = |t: &str| t.split_once(':').is_some_and(|(scheme, _)| scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')));
    let kind = match &a.does {
        Does::Plugin { id } => Kind::Plugin { id: id.clone(), item: item.map(str::to_owned) },
        Does::Copy { content } => service(Method::ClipboardWriteText, vec![text(content)], Some("Copied to Clipboard"), false, false),
        Does::Paste { content } => service(Method::PasteText, vec![text(content)], None, false, false),
        Does::Open { target, app: Some(app) } => service(Method::OpenWith, vec![text(target), text(app)], None, false, true),
        Does::Open { target, app: None } if is_url(target) => service(Method::OpenUrl, vec![text(target)], None, false, true),
        Does::Open { target, app: None } => service(Method::OpenPath, vec![text(target)], None, false, true),
        Does::OpenInBrowser { url } => service(Method::OpenUrl, vec![text(url)], None, false, true),
        Does::OpenWith { target } => Kind::OpenWith(target.clone()),
        Does::ShowInFinder { path } => service(Method::FilesReveal, vec![text(&crate::plugin_host::exec::expand_home(path))], None, false, true),
        Does::Trash { paths } => {
            let list = Data::List(paths.iter().map(|p| text(p)).collect());
            service(Method::FilesTrash, vec![list], Some("Moved to Trash"), true, false)
        }
        Does::Push { view, props } => Kind::Push { plugin: plugin.to_owned(), view: view.clone(), props: props.clone() },
        Does::PickDate { id } => Kind::PickDate { id: id.clone(), item: item.map(str::to_owned) },
        Does::CreateSnippet { text, name, keyword } => {
            Kind::Push { plugin: "snippets".into(), view: "edit".into(), props: serde_json::json!({ "text": text, "name": name, "keyword": keyword }) }
        }
        Does::CreateQuicklink { link, name, keyword } => {
            Kind::Push { plugin: "quicklinks".into(), view: "edit".into(), props: serde_json::json!({ "link": link, "name": name, "keyword": keyword }) }
        }
        Does::Submenu { sections: groups } => Kind::Submenu(sections(from_plugin(plugin, item, groups))),
        Does::ToggleQuickLook => Kind::QuickLook,
    };
    Action { title: a.title.clone(), icon: a.icon.clone(), shortcut: a.shortcut.clone(), style: a.style, section: 0, heading: None, kind }
}

/// The actions for `row`.
pub fn for_row(s: &App, row: &Row) -> Vec<Action> {
    match &row.target {
        Target::Action(ActionId::File(path)) => {
            let folder = path.is_dir();
            let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let shown = path.display().to_string();
            sections(vec![
                (None, vec![
                    action(if folder { "Open Folder" } else { "Open File" }, Some("↵"), Kind::Primary),
                    action(reveal_label(), Some("cmd+enter"), Kind::RevealFile(path.clone())),
                    action("Open With…", Some("cmd+shift+o"), Kind::OpenWith(shown.clone())),
                    action("Quick Look", Some("cmd+y"), Kind::QuickLook),
                ]),
                (None, vec![
                    action("Copy Path", Some("cmd+shift+c"), Kind::Copy(shown)),
                    action("Copy Name", Some("cmd+alt+c"), Kind::Copy(name)),
                ]),
                (None, vec![action("Move to Trash", Some("ctrl+x"), Kind::Trash(path.clone())).destructive()]),
            ])
        }
        Target::Action(id) => {
            let key = id.to_string();
            let is_app = matches!(id, ActionId::App(_));
            let mut open = vec![action(if is_app { "Open Application" } else { "Open Command" }, Some("↵"), Kind::Primary)];
            if is_app {
                open.push(action(reveal_label(), Some("cmd+enter"), Kind::Reveal(key.clone())));
            }
            // Raycast's favorites actions and their chords: ⇧⌘F pins, ⌃⌘↑/↓ reorder.
            let favorites = core(s).catalog.favorites();
            let favorite = match favorites.position(&key) {
                None => vec![action("Add to Favorites", Some("cmd+shift+f"), Kind::Favorite(Favorite::Add(key.clone())))],
                Some(at) => {
                    let mut list = Vec::new();
                    if at > 0 {
                        list.push(action("Move Up in Favorites", Some("ctrl+cmd+up"), Kind::Favorite(Favorite::Up(key.clone()))));
                    }
                    if at + 1 < favorites.len() {
                        list.push(action("Move Down in Favorites", Some("ctrl+cmd+down"), Kind::Favorite(Favorite::Down(key.clone()))));
                    }
                    list.push(action("Remove from Favorites", Some("cmd+shift+f"), Kind::Favorite(Favorite::Remove(key.clone()))));
                    list
                }
            };
            let mut rycast = vec![action("Set Alias…", None, Kind::SetAlias(key.clone())), action("Set Hotkey…", None, Kind::SetHotkey(key.clone()))];
            if core(s).catalog.visits().has(&key) {
                rycast.push(action("Reset Ranking", None, Kind::ResetRanking(key)));
            }
            let mut groups = vec![(None, open), (None, favorite), (None, rycast)];
            // After Raycast's "Disable Command" and "Uninstall Extension" on a root command:
            // any plugin can be turned off; only the user's own can be uninstalled.
            if let ActionId::PluginCommand { plugin, .. } = id {
                let mut manage = vec![action("Disable Plugin", None, Kind::DisablePlugin(plugin.clone()))];
                if crate::plugin_host::origin(s, plugin) == rycast_control::proto::PluginOrigin::User {
                    manage.push(action("Uninstall Plugin…", None, Kind::UninstallPlugin(plugin.clone())).destructive());
                }
                groups.push((None, manage));
            }
            sections(groups)
        }
        Target::Fallback(_) | Target::Argument { .. } => vec![action("Run", Some("↵"), Kind::Primary)],
        Target::AskAi => vec![action("Ask AI", Some("↵"), Kind::Primary)],
        Target::Mention(_) => vec![action("Complete", Some("↵"), Kind::Primary)],
        Target::Answer(a) => vec![action("Copy Answer", Some("↵"), Kind::Primary), action("Paste Answer", Some("cmd+enter"), Kind::Paste(a.copy.clone()))],
        Target::ViewItem(i) => {
            let Some(frame) = s.launcher.stack.last() else { return Vec::new() };
            let Some(data) = frame.data() else { return Vec::new() };
            let plugin = match &frame.source {
                Source::Plugin { plugin, .. } => plugin.as_str(),
                _ => "",
            };
            let item = data.items.get(*i);
            let id = item.map(|it| it.id.as_str());
            let mut groups = item.map(|it| from_plugin(plugin, id, &it.actions.0)).unwrap_or_default();
            groups.extend(from_plugin(plugin, id, &data.actions.0));
            // A row with a file to preview gets Quick Look even when the plugin didn't list it.
            let listed = groups.iter().flat_map(|(_, l)| l).any(|a| matches!(a.kind, Kind::QuickLook));
            if item.is_some_and(|it| it.quick_look.is_some()) && !listed {
                groups.push((None, vec![action("Quick Look", Some("cmd+y"), Kind::QuickLook)]));
            }
            let mut list = sections(groups);
            if let Some(first) = list.first_mut() {
                first.shortcut = Some("↵".into());
            }
            list
        }
    }
}

/// The actions of the picked row, or of the view itself when it has no rows (a detail or form).
pub fn for_picked(s: &App, row: usize) -> Vec<Action> {
    let view_item = || super::items::rows(s).get(row).and_then(|r| if let Target::ViewItem(i) = r.target { Some(i) } else { None });
    match s.launcher.stack.last().map(|f| &f.source) {
        Some(Source::Camera) => return crate::surfaces::camera::actions(s),
        Some(Source::Ai) => return crate::surfaces::quick_ai::keys::actions(s),
        Some(Source::AiHistory) => return crate::surfaces::quick_ai::history::actions(s, view_item()),
        Some(Source::OpenWith { .. } | Source::PickDate { .. }) => return super::pickers::actions(s, view_item()),
        _ => {}
    }
    let rows = super::items::rows(s);
    match rows.get(row) {
        Some(r) => for_row(s, r),
        None => {
            let Some(frame) = s.launcher.stack.last() else { return Vec::new() };
            let plugin = match &frame.source {
                Source::Plugin { plugin, .. } => plugin.as_str(),
                _ => "",
            };
            // No rows: an empty list's empty view offers its own actions, else the view's.
            frame
                .data()
                .map(|d| {
                    let empty = d.empty.as_ref().filter(|e| rows.is_empty() && !e.actions.is_empty());
                    sections(from_plugin(plugin, None, &empty.map_or(&d.actions, |e| &e.actions).0))
                })
                .unwrap_or_default()
        }
    }
}

/// The actions the panel lists in `menu`: the row's own, or a submenu's.
pub fn showing(s: &App, row: usize, menu: Menu) -> Vec<Action> {
    let top = for_picked(s, row);
    match menu {
        Menu::Top => top,
        Menu::Sub(i) => match top.into_iter().nth(i).map(|a| a.kind) {
            Some(Kind::Submenu(list)) => list,
            _ => Vec::new(),
        },
    }
}

/// The actions [`showing`] that match the menu's search field, each with its index among them
/// (what [`run_at`] takes).
pub fn shown(s: &App, row: usize, menu: Menu) -> Vec<(usize, Action)> {
    let find = s.launcher.find.text.as_str();
    showing(s, row, menu).into_iter().enumerate().filter(|(_, a)| super::finds(find, &a.title)).collect()
}

/// The file Quick Look shows for `row`: a file search row's file, or a view row's `quickLook`.
pub fn preview_path(s: &App, row: usize) -> Option<PathBuf> {
    match super::items::rows(s).get(row).map(|r| r.target.clone())? {
        Target::Action(ActionId::File(path)) => Some(path),
        Target::ViewItem(i) => {
            let data = s.launcher.stack.last()?.data()?;
            let path = data.items.get(i)?.quick_look.as_deref()?;
            Some(PathBuf::from(crate::plugin_host::exec::expand_home(path)))
        }
        _ => None,
    }
}

/// Runs a row's primary action.
pub fn run_row(s: &mut App, row: &Row, tx: &mut Tx) {
    let query = s.launcher.query.text.clone();
    match &row.target {
        Target::Action(id) => {
            if let Err(e) = crate::shell::actions::run(s, id, Launch::new(LaunchType::Launcher).query(&query), tx) {
                crate::plugin_host::toast(s, e);
            }
            if crate::shell::actions::dismisses(s, id) {
                super::view::dispatch(s, super::Event::Dismiss, tx);
            }
        }
        Target::Fallback(key) => {
            if let Err(e) = crate::shell::actions::run(s, key, Launch::new(LaunchType::Launcher).query(&query), tx) {
                crate::plugin_host::toast(s, e);
            }
        }
        // Ranked by the keyword alone: "gh" learns this item, whatever was searched for.
        Target::Argument { key, word, text } => {
            let mut launch = Launch::new(LaunchType::Launcher).query(word);
            launch.text = (!text.is_empty()).then(|| text.clone());
            if let Err(e) = crate::shell::actions::run(s, key, launch, tx) {
                crate::plugin_host::toast(s, e);
            }
        }
        Target::AskAi => crate::surfaces::quick_ai::from_root(s, &query, tx),
        Target::Mention(server) => crate::surfaces::quick_ai::menus::complete(s, server, tx),
        // As Raycast's calculator: ↵ copies the answer and closes, ⌘↵ pastes it.
        Target::Answer(a) => {
            crate::shell::copy(s, a.copy.clone());
            super::view::dispatch(s, super::Event::Dismiss, tx);
            // The panel is gone: say so where the eye is, as Raycast's HUD does.
            crate::shell::hud::show(s, format!("Copied {}", a.text));
        }
        Target::ViewItem(_) if s.launcher.stack.last().is_some_and(|f| matches!(f.source, Source::AiHistory | Source::OpenWith { .. } | Source::PickDate { .. })) => {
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

/// Runs action `index` of `menu` for row `row`.
pub fn run_at(s: &mut App, row: usize, menu: Menu, index: usize, tx: &mut Tx) {
    let Some(a) = showing(s, row, menu).into_iter().nth(index) else { return };
    match (a.kind, menu) {
        (Kind::Primary, _) => {
            if let Some(r) = super::items::rows(s).into_iter().nth(row) {
                run_row(s, &r, tx);
            }
        }
        // One level of submenus: a submenu inside one opens nothing.
        (Kind::Submenu(list), Menu::Top) => super::view::dispatch(s, super::Event::OpenSubmenu { index, count: list.len() }, tx),
        (Kind::Submenu(_), Menu::Sub(_)) => {}
        (kind, _) => run(s, Action { kind, ..a }, tx),
    }
}

fn run(s: &mut App, a: Action, tx: &mut Tx) {
    match a.kind {
        Kind::Primary | Kind::Submenu(_) => {}
        Kind::QuickLook => super::peek::toggle(s, tx),
        Kind::OpenWith(target) => super::pickers::open_with(s, &target, tx),
        Kind::OpenIn { app, target } => {
            let os = core(s).os.clone();
            let spawned = rune::task::spawn("rycast-open-with", move || {
                if let Err(e) = os.apps.open_with(&app, &target) {
                    eprintln!("rycast: can't open {target}: {e}");
                }
            });
            if spawned.is_ok() {
                super::view::dispatch(s, super::Event::Dismiss, tx);
            }
        }
        Kind::Trash(path) => {
            let inbox = core(s).inbox.clone();
            let shown = path.display().to_string();
            let done = Done::Action { inbox, after: After { toast: Some(format!("Moved {shown} to the Trash")), reload: false } };
            let spawned = rune::task::spawn("rycast-trash", move || match rycast_os::trash::trash(&path, &rycast_platform::Env::resolve()) {
                Ok(()) => done.complete(Data::Nil),
                Err(e) => done.reject(e.to_string()),
            });
            if spawned.is_ok() {
                // The file's row goes with it.
                rycast_feature_file_search::dispatch(s, rycast_feature_file_search::Event::Cleared);
            }
        }
        Kind::Service { call, after, dismiss } => {
            if dismiss {
                super::view::dispatch(s, super::Event::Dismiss, tx);
            }
            let inbox = core(s).inbox.clone();
            crate::plugin_host::engines::gate_call(s, call, Done::Action { inbox, after }, tx);
        }
        Kind::Push { plugin, view, props } => crate::plugin_host::push(s, &plugin, &view, props, tx),
        Kind::PickDate { id, item } => super::pickers::pick_date(s, id, item, tx),
        Kind::DatePicked(date) => super::pickers::picked(s, date, tx),
        Kind::Reveal(key) => {
            crate::shell::actions::reveal(s, &key);
            super::view::dispatch(s, super::Event::Dismiss, tx);
        }
        Kind::RevealFile(path) => {
            if let Err(e) = crate::shell::opens::reveal(tx, &path) {
                crate::plugin_host::toast(s, format!("can't show {}: {e:?}", path.display()));
            }
            super::view::dispatch(s, super::Event::Dismiss, tx);
        }
        Kind::Copy(text) => {
            crate::shell::copy(s, text);
            crate::plugin_host::toast_event(s, crate::plugin_host::toast::Event::Show(crate::plugin_host::toast::Toast::host_done("Copied to Clipboard".into())));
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
            crate::surfaces::settings::open_hotkey(s, &key, tx);
        }
        Kind::ResetRanking(key) => {
            let c = core_mut(s);
            c.catalog.reset_usage(&key);
            crate::shell::core::save_catalog(c);
            crate::plugin_host::toast(s, "Ranking reset".into());
        }
        Kind::Favorite(f) => {
            // Places count from 1 for `rycast favorites move`: Up is the place above (the
            // item's index), Down the one below.
            let at = |s: &App, key: &str| core(s).catalog.favorites().position(key).unwrap_or(0);
            let (reply, key) = match f {
                Favorite::Add(key) => (crate::control::prefs::add_favorite(s, &key), key),
                Favorite::Remove(key) => (crate::control::prefs::remove_favorite(s, &key), key),
                Favorite::Up(key) => (crate::control::prefs::move_favorite(s, &key, at(s, &key).max(1)), key),
                Favorite::Down(key) => (crate::control::prefs::move_favorite(s, &key, at(s, &key) + 2), key),
            };
            // The row moves with its item, so the pick follows it (into Favorites, back down to
            // where it ranks, or one place over).
            follow(s, &key, tx);
            match reply {
                rycast_control::Reply::Done { message } | rycast_control::Reply::Unchanged { message } | rycast_control::Reply::Error { message, .. } => crate::plugin_host::toast(s, message),
                _ => {}
            }
        }
        Kind::DisablePlugin(plugin) => {
            let reply = crate::plugin_host::install::set_enabled(s, &plugin, false);
            crate::plugin_host::install::toast(s, reply, true);
        }
        Kind::UninstallPlugin(plugin) => crate::plugin_host::install::ask_uninstall(s, &plugin, tx),
        Kind::Plugin { id, item } => crate::plugin_host::view_action(s, &id, item, None),
        Kind::Camera(action) => crate::surfaces::camera::act(s, action, None, tx),
        Kind::Ai(action) => {
            if let rycast_control::Reply::Error { message, .. } = crate::surfaces::quick_ai::act(s, action, rycast_feature_quick_ai::Via::Panel, tx) {
                crate::plugin_host::toast(s, message);
            }
        }
    }
}

/// Picks the row of catalog item `key` again after it moved (in or out of Favorites, or one
/// place over), so ⌃⌘↑ pressed twice moves the same item twice.
fn follow(s: &mut App, key: &str, tx: &mut Tx) {
    let rows = super::items::rows(s);
    let found = rows.iter().position(|r| matches!(&r.target, Target::Action(id) if id.to_string() == key));
    if let Some(index) = found {
        super::view::dispatch(s, super::Event::Pick { index, count: rows.len() }, tx);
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
        Source::Plugin { .. } => crate::plugin_host::view_action(s, "submit", None, None),
        Source::Camera | Source::Ai | Source::AiHistory | Source::OpenWith { .. } | Source::PickDate { .. } => {}
    }
}
