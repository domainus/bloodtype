//! The Settings window: General (with launch at login, [`login`]), Hotkeys (the shortcut editor), Extensions (each plugin's
//! permissions and preferences) and Aliases. It is a second window over the same [`App`] state
//! (Rune's shared window), so a change shows in the launcher at once.
//!
//! The shortcut editor's recording is an explicit state machine ([`Recorder`], [`step`]).

pub mod login;
pub mod ui;
pub mod view;

use std::collections::BTreeMap;

use rune::{Key, KeyEvent, PhysicalKeyCode, SharedWindowSpec, Shortcut, TextEdit, Tx};
use rycast_kernel::{CommandEntry, Feature, KernelBuilder, Slot};
use rycast_plugin_runtime::PrefKind;

use crate::App;

/// The tabs, in sidebar order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Hotkeys,
    Extensions,
    Aliases,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::General, Tab::Hotkeys, Tab::Aliases, Tab::Extensions];

    pub fn title(self) -> &'static str {
        match self {
            Tab::General => "General",
            Tab::Hotkeys => "Hotkeys",
            Tab::Extensions => "Extensions",
            Tab::Aliases => "Aliases",
        }
    }

    /// The sidebar group it sits in.
    pub fn group(self) -> &'static str {
        match self {
            Tab::General | Tab::Hotkeys | Tab::Aliases => "Rycast",
            Tab::Extensions => "Plugins",
        }
    }

    /// Its sidebar icon, a white glyph on a tile of [`Self::tint`].
    pub fn icon(self) -> &'static rune::Icon {
        match self {
            Tab::General => &ui::GEAR,
            Tab::Hotkeys => &ui::COMMAND,
            Tab::Extensions => &ui::PUZZLE,
            Tab::Aliases => &ui::ALIAS,
        }
    }

    pub fn tint(self, p: &rycast_ui::Palette) -> rune::Color {
        match self {
            Tab::General => p.secondary_text.alpha(1.0),
            Tab::Hotkeys => p.red,
            Tab::Extensions => p.purple,
            Tab::Aliases => p.green,
        }
    }

    /// Other words the sidebar's search finds it by (what's on its page).
    fn keywords(self) -> &'static [&'static str] {
        match self {
            Tab::General => &["open", "launch", "login", "startup", "appearance", "theme", "dark", "light", "index", "rescan", "rankings", "folder", "data", "reload"],
            Tab::Hotkeys => &["shortcuts", "keyboard", "record", "bind", "chord"],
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
pub fn go(s: &mut App, tab: Tab) {
    let st = state_mut(s);
    if st.tab != tab {
        let from = std::mem::replace(&mut st.tab, tab);
        st.history.back.push(from);
        st.history.forward.clear();
    }
    st.notice = None;
}

/// The toolbar's Back (`back` true) or Forward.
pub fn travel(s: &mut App, back: bool) {
    let st = state_mut(s);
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
}

pub static SETTINGS: Slot<SettingsState> = Slot::new();

pub fn state(s: &App) -> &SettingsState {
    s.kernel.slots.get(&SETTINGS)
}

pub fn state_mut(s: &mut App) -> &mut SettingsState {
    s.kernel.slots.get_mut(&SETTINGS)
}

pub struct SettingsFeature;

impl Feature<App> for SettingsFeature {
    fn id(&self) -> &'static str {
        "settings"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&SETTINGS);
        b.add_command(
            CommandEntry::new("settings.open", "Open Settings", |s: &mut App, tx| open(s, Tab::General, tx))
                .keywords(&["preferences", "hotkeys", "shortcuts", "extensions", "aliases"])
                .glyph("⚙"),
        );
        // ⌘, opens an app's settings on macOS; the launcher's too, as in Raycast.
        b.add_window_key("cmd:settings.open", "mod+comma");
    }
}

/// Whether the launcher window should draw Settings instead (headless preview only).
pub fn previewing(s: &App) -> bool {
    state(s).display == Display::InLauncher
}

/// Opens (or focuses) the Settings window on `tab`.
pub fn open(s: &mut App, tab: Tab, tx: &mut Tx) {
    load_edits(s);
    // Ask the OS each time: the person may have changed it in System Settings meanwhile.
    login::dispatch(s, login::Event::Query(None));
    match state(s).display {
        Display::InLauncher => go(s, tab),
        Display::Window => {
            go(s, tab);
            tx.focus_window("settings");
        }
        Display::Closed => {
            let st = state_mut(s);
            st.tab = tab;
            st.notice = None;
            st.history = History::default();
            st.search.clear();
            st.display = Display::Window;
            let spec = SharedWindowSpec::new("settings", "Rycast Settings", rycast_ui::metrics::SETTINGS, view::view)
                .min_size((700.0, 460.0))
                .centered()
                // System Settings' shape: the content runs under a transparent titlebar, the
                // traffic lights sit inside the floating sidebar, and only the toolbar and the
                // sidebar's top band drag the window (so the arrows under them stay clickable).
                .chrome(rune::Chrome { full_size_content: true, traffic_lights: Some(ui::TRAFFIC_LIGHTS), drag_regions: true })
                .on_key_capture(on_key)
                .on_close(|s: &mut App, _tx: &mut Tx| {
                    let st = state_mut(s);
                    st.display = Display::Closed;
                    st.recorder = Recorder::Idle;
                })
                // Rycast runs as a menu-bar (accessory) app whose launcher is a non-activating
                // panel, so a new window opens on top of whatever app was frontmost without
                // the app ever becoming active: on macOS it stayed blank and deaf to keys and
                // the scroll wheel until clicked. Focusing it once it exists activates the app
                // (winit's `focus_window` calls `activateIgnoringOtherApps`), so it paints and
                // takes the keyboard at once, as Raycast's and Tinycast's settings windows do.
                .on_created(|handle| handle.focus());
            tx.open_shared_window(spec);
        }
    }
}

/// Opens Settings → Hotkeys, recording a chord for `action` (the launcher's "Set Hotkey…").
pub fn open_hotkey(s: &mut App, action: &str, tx: &mut Tx) {
    crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
    open(s, Tab::Hotkeys, tx);
    state_mut(s).filter.clear();
    record(s, RecEvent::Start(action.to_owned()));
}

/// Creates an editor for each text preference, filled with its current value.
fn load_edits(s: &mut App) {
    let prefs = crate::plugin_host::prefs(s);
    let shared = crate::plugin_host::state(s).shared.clone();
    let mut edits = BTreeMap::new();
    for (plugin, _, p) in prefs {
        if matches!(p.kind, PrefKind::Text | PrefKind::Secret) {
            let value = match (&shared, &p.kind) {
                (Some(sh), PrefKind::Text) => sh.borrow().pref(&plugin, &p.id).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default(),
                _ => String::new(),
            };
            edits.insert((plugin, p.id), TextEdit::new(value));
        }
    }
    state_mut(s).edits = edits;
}

/// Feeds the recorder and runs its effects.
pub fn record(s: &mut App, ev: RecEvent) {
    let effects = step(&mut state_mut(s).recorder, ev);
    for effect in effects {
        let result = match effect {
            RecEffect::Bind { action, chord } => crate::shell::hotkeys::bind(s, &action, Some(&chord)),
            RecEffect::Steal { action, chord, owner } => {
                crate::shell::hotkeys::bind(s, &owner, None).and_then(|()| crate::shell::hotkeys::bind(s, &action, Some(&chord)))
            }
        };
        state_mut(s).notice = result.err().map(|e| e.to_string());
    }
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

/// While recording, the next chord goes to the recorder, never to a control.
fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !matches!(state(s).recorder, Recorder::Recording { .. }) {
        return false;
    }
    if ev.key == Key::Escape && !ev.mods.cmd && !ev.mods.alt && !ev.mods.ctrl {
        record(s, RecEvent::Cancel);
        return true;
    }
    let Some(chord) = chord_from(ev, tx.physical_key()) else { return true };
    let Recorder::Recording { action } = &state(s).recorder else { return true };
    let owner = s.kernel.hotkeys.owner(&chord, action);
    record(s, RecEvent::Pressed { chord, owner });
    true
}
