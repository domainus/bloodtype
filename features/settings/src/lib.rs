//! The Settings window: General (with launch at login, [`login`]), Appearance (light and dark,
//! the themes, and a live theme editor, [`appearance`]), Hotkeys (the shortcut editor),
//! Extensions (each plugin's permissions and preferences) and Aliases. It is a second window over the same app state
//! (Rune's shared window), so a change shows in the launcher at once.
//!
//! The shortcut editor's recording is an explicit state machine ([`Recorder`], [`step`]), and so
//! is the theme editor's colour picker ([`appearance::Picker`], [`appearance::step`]).
//!
//! Settings reaches the rest of Rycast through [`SettingsHost`]: the hotkey registry, the
//! catalog (aliases, rankings), the plugins (permissions, preferences), the theme's Appearance
//! card and the paths. Its desktop adapter (`apps/desktop/src/surfaces/settings.rs`) opens the
//! window.

#![forbid(unsafe_code)]

pub mod appearance;
pub mod login;
pub mod style_editor;
pub mod ui;
pub mod view;

use std::collections::BTreeMap;

use rune::{El, Key, KeyEvent, PhysicalKeyCode, Shortcut, TextEdit, Tx};
use rycast_catalog::Catalog;
use rycast_control::proto::PluginOrigin;
use rycast_kernel::{HotkeyError, HotkeyRegistry};
use rycast_platform::Paths;
use rycast_plugin_runtime::{PrefKind, Snapshot};
use rycast_plugin_spec::Permission;
use rycast_ui::{Palette, Token};
use serde_json::Value as Json;

/// A background engine in use, as Settings → Extensions shows it.
pub enum Service {
    Running,
    /// It could not start, and why.
    Failed(String),
}

/// What Settings needs from the app. Object-safe: the state machines take
/// `&mut dyn SettingsHost`; the views are generic over the host only where Rune's callbacks
/// need its type.
pub trait SettingsHost {
    fn settings(&self) -> &SettingsState;
    fn settings_mut(&mut self) -> &mut SettingsState;
    /// The colours to draw with, for the system's light or dark appearance.
    fn palette(&self, system_dark: bool) -> Palette;
    /// Appearance's first card: light or dark, each one's theme, and the themes folder.
    fn appearance_card(&self, p: &Palette) -> El;
    /// The theme Appearance's editor changes: the one the showing appearance uses.
    fn theme_editing(&self) -> Option<appearance::Editing>;
    /// Sets one of its colours, drawn at once everywhere, over the theme's own;
    /// [`Self::save_theme`] keeps it.
    fn set_theme_color(&mut self, token: Token, color: rune::Color) -> Result<(), String>;
    /// Sets one of its style settings (fonts, sizes, corners, borders…), as
    /// [`Self::set_theme_color`] sets a colour.
    fn set_theme_style(&mut self, knob: rycast_ui::style::Knob, value: &rycast_ui::style::Value) -> Result<(), String>;
    /// Sets one of its text styles, as [`Self::set_theme_color`] sets a colour.
    fn set_theme_type(&mut self, token: rycast_ui::style::TypeToken, ty: rycast_ui::style::Type) -> Result<(), String>;
    /// Keeps the theme's unsaved changes.
    fn save_theme(&mut self);
    /// Drops the theme's unsaved changes.
    fn revert_theme(&mut self);
    /// Drops every change to the theme, so it looks as it comes.
    fn reset_theme(&mut self);
    fn paths(&self) -> &Paths;
    /// Opens a folder in the file manager (or records it, in a run that only looks at the app).
    fn show_folder(&mut self, tx: &mut rune::Tx, path: &std::path::Path) -> Result<(), String>;
    /// Root search's items, aliases and rankings.
    fn catalog(&self) -> &Catalog;
    fn catalog_mut(&mut self) -> &mut Catalog;
    /// Writes the catalog's aliases and rankings after a change.
    fn save_catalog(&mut self);
    /// Scans the installed apps again.
    fn rescan_apps(&mut self);
    fn hotkeys(&self) -> &HotkeyRegistry;
    /// Cards a feature adds at the top of the Hotkeys tab (the Hyper Key's). None by default.
    fn hotkey_cards(&self, _p: &Palette) -> Vec<El> {
        Vec::new()
    }
    /// Chords the OS refused at the last registration, with why.
    fn refused_hotkeys(&self) -> &[(String, String)];
    /// Binds `chord` to `action` (or clears it) and registers it with the OS.
    fn bind_hotkey(&mut self, action: &str, chord: Option<&str>) -> Result<(), HotkeyError>;
    /// Puts `action`'s default chord back.
    fn reset_hotkey(&mut self, action: &str);
    /// The action id of the hotkey that opens the launcher.
    fn summon_action(&self) -> &'static str;
    /// The action id of plugin command `id`.
    fn plugin_command_action(&self, id: &str) -> String;
    /// Every loaded plugin, as it last published.
    fn plugins(&self) -> &[Snapshot];
    /// Why plugins failed to load.
    fn plugin_errors(&self) -> Vec<String>;
    fn plugin_origin(&self, plugin: &str) -> PluginOrigin;
    /// The background engines plugins use, and what each is doing (only those in use).
    fn background_services(&self) -> Vec<(String, Service)>;
    /// Every plugin's background tasks (`plugin.task` ids).
    fn tasks(&self) -> Vec<rycast_control::proto::TaskInfo>;
    /// Runs background task `id` now.
    fn run_task(&mut self, id: &str);
    /// Switches background task `id` on or off.
    fn switch_task(&mut self, id: &str, on: bool);
    /// Allows `plugin` `permission` without waiting for it to ask (a background task's trigger
    /// never asks).
    fn allow_grant(&mut self, plugin: &str, permission: &Permission);
    /// The user's answer to `plugin` asking for `permission`: allowed, denied, or not asked.
    fn grant(&self, plugin: &str, permission: &Permission) -> Option<bool>;
    /// Forgets that answer, so the plugin asks again.
    fn reset_grant(&mut self, plugin: &str, permission: &Permission);
    fn pref(&self, plugin: &str, id: &str) -> Option<Json>;
    fn set_pref(&mut self, plugin: &str, id: &str, value: Json);
    fn reload_plugins(&mut self);
    /// Installed plugins that are off (not loaded): (id, name, origin).
    fn off_plugins(&self) -> Vec<(String, String, PluginOrigin)>;
    /// Turns a plugin on or off; the reply's words for the notice line.
    fn set_plugin_enabled(&mut self, id: &str, on: bool) -> String;
    /// Uninstalls one of the user's plugins; the reply's words for the notice line.
    fn uninstall_plugin(&mut self, id: &str) -> String;
    /// Hands a launch-at-login event back to the UI thread, which feeds it to
    /// [`login::dispatch`].
    fn post_login(&self) -> login::Post;
}

/// The tabs, in sidebar order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Appearance,
    Hotkeys,
    Extensions,
    Aliases,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::General, Tab::Appearance, Tab::Hotkeys, Tab::Aliases, Tab::Extensions];

    pub fn title(self) -> &'static str {
        match self {
            Tab::General => "General",
            Tab::Appearance => "Appearance",
            Tab::Hotkeys => "Hotkeys",
            Tab::Extensions => "Extensions",
            Tab::Aliases => "Aliases",
        }
    }

    /// The sidebar group it sits in.
    pub fn group(self) -> &'static str {
        match self {
            Tab::General | Tab::Appearance | Tab::Hotkeys | Tab::Aliases => "Rycast",
            Tab::Extensions => "Plugins",
        }
    }

    /// Its sidebar icon, a white glyph on a tile of [`Self::tint`].
    pub fn icon(self) -> &'static rune::Icon {
        match self {
            Tab::General => &ui::GEAR,
            Tab::Appearance => &ui::APPEARANCE,
            Tab::Hotkeys => &ui::COMMAND,
            Tab::Extensions => &ui::PUZZLE,
            Tab::Aliases => &ui::ALIAS,
        }
    }

    pub fn tint(self, p: &Palette) -> rune::Color {
        match self {
            Tab::General => p.secondary_text.alpha(1.0),
            Tab::Appearance => p.blue,
            Tab::Hotkeys => p.red,
            Tab::Extensions => p.purple,
            Tab::Aliases => p.green,
        }
    }

    /// Other words the sidebar's search finds it by (what's on its page).
    fn keywords(self) -> &'static [&'static str] {
        match self {
            Tab::General => &["open", "launch", "login", "startup", "index", "rescan", "rankings", "folder", "data", "reload"],
            Tab::Appearance => &["theme", "dark", "light", "colors", "colours", "editor", "accent", "look"],
            Tab::Hotkeys => &["shortcuts", "keyboard", "record", "bind", "chord", "hyper", "caps lock"],
            Tab::Extensions => &["plugins", "permissions", "preferences", "commands"],
            Tab::Aliases => &["alias", "abbreviation", "keyword"],
        }
    }

    /// Whether the sidebar's search `query` (lowercased) finds this tab.
    pub fn matches(self, query: &str) -> bool {
        query.is_empty() || self.title().to_lowercase().contains(query) || self.keywords().iter().any(|k| k.contains(query))
    }
}

/// Back and forward through the tabs visited, as the toolbar's arrows go (System Settings').
#[derive(Clone, Debug, Default)]
pub struct History {
    pub back: Vec<Tab>,
    pub forward: Vec<Tab>,
}

/// Shows `tab`, remembering the one left for Back.
pub fn go(h: &mut dyn SettingsHost, tab: Tab) {
    let st = h.settings_mut();
    if st.tab != tab {
        let from = std::mem::replace(&mut st.tab, tab);
        st.history.back.push(from);
        st.history.forward.clear();
    }
    st.notice = None;
}

/// The toolbar's Back (`back` true) or Forward.
pub fn travel(h: &mut dyn SettingsHost, back: bool) {
    let st = h.settings_mut();
    let (from, to) = if back { (&mut st.history.back, &mut st.history.forward) } else { (&mut st.history.forward, &mut st.history.back) };
    if let Some(tab) = from.pop() {
        to.push(st.tab);
        st.tab = tab;
        st.notice = None;
    }
}

/// The shortcut editor's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Recorder {
    #[default]
    Idle,
    /// Waiting for the user to press a chord for `action`.
    Recording { action: String },
    /// The pressed chord belongs to `owner`; asking whether to move it.
    Conflict { action: String, chord: String, owner: String },
}

#[derive(Clone, Debug)]
pub enum RecEvent {
    Start(String),
    /// A chord was pressed; `owner` is the action already holding it, if any.
    Pressed { chord: String, owner: Option<String> },
    /// Move the conflicting chord to the recorded action.
    Replace,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecEffect {
    Bind { action: String, chord: String },
    /// Clear `owner`'s chord, then bind it to `action`.
    Steal { action: String, chord: String, owner: String },
}

pub fn step(r: &mut Recorder, ev: RecEvent) -> Vec<RecEffect> {
    match (std::mem::take(r), ev) {
        (_, RecEvent::Start(action)) => {
            *r = Recorder::Recording { action };
            vec![]
        }
        (Recorder::Recording { action }, RecEvent::Pressed { chord, owner: Some(owner) }) => {
            *r = Recorder::Conflict { action, chord, owner };
            vec![]
        }
        (Recorder::Recording { action }, RecEvent::Pressed { chord, owner: None }) => vec![RecEffect::Bind { action, chord }],
        (Recorder::Conflict { action, chord, owner }, RecEvent::Replace) => vec![RecEffect::Steal { action, chord, owner }],
        (Recorder::Conflict { .. } | Recorder::Recording { .. }, RecEvent::Cancel) => vec![],
        (state, _) => {
            *r = state;
            vec![]
        }
    }
}

/// Where Settings draws: nowhere yet, its own window, or (for `--snap --scene settings`)
/// inside the launcher's. Explicit, so opening twice focuses the window instead of asking Rune
/// for a second window under the same key (which Rune refuses, leaving it behind other apps).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    #[default]
    Closed,
    Window,
    InLauncher,
}

#[derive(Default)]
pub struct SettingsState {
    pub tab: Tab,
    pub recorder: Recorder,
    pub display: Display,
    /// Text preference editors, by (plugin, preference id).
    pub edits: BTreeMap<(String, String), TextEdit>,
    /// What an editor points at for a moment when its preference disappears mid-edit.
    pub scratch: TextEdit,
    /// The Hotkeys tab's search: finds any app, command or item to bind.
    pub filter: TextEdit,
    /// The sidebar's search: narrows the tabs listed.
    pub search: TextEdit,
    pub history: History,
    /// The newest message (a refused chord, a saved secret).
    pub notice: Option<String>,
    /// Launch at login, as the OS last reported it.
    pub login: login::Login,
    /// The theme editor's colour picker.
    pub picker: appearance::Picker,
    /// Extensions' "Uninstall…" button, which asks once more in place before it acts.
    pub uninstall: Uninstall,
}

/// Uninstalling from Extensions: a press on "Uninstall…" turns that plugin's buttons into
/// "Uninstall" and "Cancel"; only the second press uninstalls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Uninstall {
    #[default]
    Idle,
    /// Waiting for the user to confirm uninstalling this plugin.
    Confirming(String),
}

/// Creates an editor for each text preference, filled with its current value.
pub fn load_edits(h: &mut dyn SettingsHost) {
    let mut edits = BTreeMap::new();
    for snap in h.plugins() {
        for p in snap.prefs.iter().filter(|p| matches!(p.kind, PrefKind::Text | PrefKind::Secret)) {
            let value = match p.kind {
                PrefKind::Text => h.pref(&snap.plugin, &p.id).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default(),
                _ => String::new(),
            };
            edits.insert((snap.plugin.clone(), p.id.clone()), TextEdit::new(value));
        }
    }
    h.settings_mut().edits = edits;
}

/// Feeds the recorder and runs its effects.
pub fn record(h: &mut dyn SettingsHost, ev: RecEvent) {
    let effects = step(&mut h.settings_mut().recorder, ev);
    for effect in effects {
        let result = match effect {
            RecEffect::Bind { action, chord } => h.bind_hotkey(&action, Some(&chord)),
            RecEffect::Steal { action, chord, owner } => h.bind_hotkey(&owner, None).and_then(|()| h.bind_hotkey(&action, Some(&chord))),
        };
        h.settings_mut().notice = result.err().map(|e| e.to_string());
    }
}

/// ⌘F (Ctrl+F off macOS) focuses the sidebar's search field with its text selected, as in
/// macOS System Settings. A hotkey being recorded takes the press first (`on_key`).
pub fn on_find(h: &mut dyn SettingsHost, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !ev.is_command('f') || ev.mods.shift || ev.mods.alt {
        return false;
    }
    let search = &mut h.settings_mut().search;
    search.anchor = 0;
    search.focus = search.text.len();
    search.focused = true;
    tx.focus("settings-search", false);
    true
}

/// The chord a key press spells, if it can be a global hotkey. Built from the physical key
/// (where the key sits), never the character it typed: Shift changes the character, so ⌘⇧1
/// arrives as `Key::Command('!')`, and "cmd+shift+!" is no accelerator the OS can register.
/// `physical` is `None` only for synthetic keys (a script's key without a code); those fall
/// back to the logical key.
pub fn chord_from(ev: &KeyEvent, physical: Option<PhysicalKeyCode>) -> Option<String> {
    let Some(code) = physical else { return chord_of(ev) };
    let shortcut = Shortcut::from_physical_key(code, ev.mods).ok()?;
    // A global hotkey needs ⌘, ⌃ or ⌥ (Shift alone would steal typing), or a function key.
    shortcut.require_modifier().ok()?;
    Some(rycast_kernel::normalize(&shortcut.to_string()))
}

/// The chord a logical key press spells in Rune's accelerator syntax (synthetic keys only).
fn chord_of(ev: &KeyEvent) -> Option<String> {
    let key = match &ev.key {
        Key::Text(t) if t == " " => "space".to_owned(),
        Key::Text(t) => t.to_lowercase(),
        Key::Command(' ') => "space".to_owned(),
        Key::Command(c) => c.to_lowercase().to_string(),
        Key::Function(n) => format!("f{n}"),
        Key::Enter => "enter".into(),
        Key::Tab => "tab".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Delete => "delete".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        Key::PageUp => "pageup".into(),
        Key::PageDown => "pagedown".into(),
        _ => return None,
    };
    let m = ev.mods;
    let mac = cfg!(target_os = "macos");
    let mut parts = Vec::new();
    if m.ctrl || (m.cmd && !mac && !m.logo) {
        parts.push("ctrl");
    }
    if m.alt {
        parts.push("alt");
    }
    if m.shift {
        parts.push("shift");
    }
    if m.logo || (m.cmd && mac) {
        parts.push("cmd");
    }
    // A global hotkey needs a modifier, or a function key on its own.
    if parts.is_empty() && !key.starts_with('f') {
        return None;
    }
    parts.push(&key);
    Some(rycast_kernel::normalize(&parts.join("+")))
}

/// While recording, the next chord goes to the recorder, never to a control. `physical` is
/// where the key sits (`Tx::physical_key`).
pub fn on_key(h: &mut dyn SettingsHost, ev: &KeyEvent, physical: Option<PhysicalKeyCode>) -> bool {
    if !matches!(h.settings().recorder, Recorder::Recording { .. }) {
        return false;
    }
    if ev.key == Key::Escape && !ev.mods.cmd && !ev.mods.alt && !ev.mods.ctrl {
        record(h, RecEvent::Cancel);
        return true;
    }
    let Some(chord) = chord_from(ev, physical) else { return true };
    let Recorder::Recording { action } = &h.settings().recorder else { return true };
    let owner = h.hotkeys().owner(&chord, action);
    record(h, RecEvent::Pressed { chord, owner });
    true
}
