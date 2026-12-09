//! The control protocol: one [`Request`] in, one [`Reply`] out, each a single JSON line.
//! Every launcher action the app can take is a [`Command`] (after Spaceman's `WorkerAction` and
//! Hex's `ControlCommand`): the CLI builds one, the running app answers it on its UI thread.

use serde::{Deserialize, Serialize};

/// Bumped on any breaking change to [`Command`] or [`Reply`]. An app and a CLI that disagree
/// answer [`ErrorCode::Outdated`] instead of guessing.
pub const CONTROL_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub version: u32,
    #[serde(flatten)]
    pub command: Command,
}

impl Request {
    pub fn new(command: Command) -> Self {
        Self { version: CONTROL_VERSION, command }
    }
}

/// A plugin permission answer, as Settings → Extensions records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GrantChoice {
    Allow,
    Deny,
    /// Forget the answer: the plugin asks again.
    Reset,
}

/// On or off, for a setting the command line turns on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Switch {
    On,
    Off,
}

/// What `rycast camera` does: each is also a key or ⌘K action in Open Camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CameraAction {
    /// Show the live preview (summoning the launcher).
    Open,
    /// Take a photo into Pictures (↵).
    Photo,
    /// Take a photo onto the clipboard (⌘C).
    Copy,
    /// Switch to the next camera (⌘N).
    Switch,
    /// Flip the preview and photos left to right (⌘M).
    Mirror,
    /// Leave the preview (Escape).
    Close,
}

/// Everything the running app can be asked to do. Hand-written per action; the CLI table in
/// [`crate::cli::COMMANDS`] lists each one's spelling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "kebab-case")]
pub enum Command {
    /// What the app is doing.
    Status,
    // The launcher panel, through its state machine's own events.
    /// Summon the launcher, optionally with a query typed in.
    Open { query: Option<String> },
    Hide,
    Toggle,
    /// Replace the search field's text (the panel must be open).
    Type { text: String },
    /// Pick row `row` of what's showing.
    Pick { row: usize },
    /// Press Enter on the picked row (or submit the form showing).
    Submit,
    /// Press Escape: back out of a view, or close the panel.
    Back,
    /// The panel's phase, query, top view and rows.
    Launcher,
    // Search and actions.
    /// Root search, ranked as one keystroke ranks it, without opening the panel.
    Search { query: String, limit: Option<usize> },
    /// Every action id the app knows, optionally only those whose id starts with `prefix`.
    Actions { prefix: Option<String> },
    /// Run an action id, as a hotkey or a picked row does. `argument` is the text an item that
    /// takes one runs with ("gh rycast" runs the `gh` quicklink with `rycast`).
    Run {
        action: String,
        query: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        argument: Option<String>,
    },
    // Hotkeys.
    HotkeysList,
    HotkeysBind { action: String, chord: String },
    HotkeysUnbind { action: String },
    HotkeysReset { action: String },
    // Aliases and usage.
    AliasesList,
    /// Set an alias; an empty alias removes it.
    AliasesSet { action: String, alias: String },
    /// Forget usage history for one action, or for all.
    UsageReset { action: Option<String> },
    // Plugins.
    PluginsList,
    PluginsReload,
    PrefsList,
    /// Set a plugin preference (secrets are refused: they go to the keychain from Settings).
    PrefsSet { plugin: String, id: String, value: serde_json::Value },
    PermissionsList,
    PermissionsSet { plugin: String, permission: String, grant: GrantChoice },
    // App.
    /// Open the Settings window, optionally on a tab (`general`, `hotkeys`, `extensions`, `aliases`).
    SettingsOpen { tab: Option<String> },
    AppsRescan,
    /// Whether Rycast launches at login; `Some` turns it on or off (Settings → General).
    Login { set: Option<Switch> },
    /// Open Camera and its actions.
    Camera { action: CameraAction },
    Quit,
}

impl Command {
    /// The command's wire name. Exhaustive: adding a [`Command`] forces a name here, and
    /// `cargo run -p rycast-control -- --check` fails until [`crate::cli::COMMANDS`] spells it.
    pub fn name(&self) -> &'static str {
        match self {
            Command::Status => "status",
            Command::Open { .. } => "open",
            Command::Hide => "hide",
            Command::Toggle => "toggle",
            Command::Type { .. } => "type",
            Command::Pick { .. } => "pick",
            Command::Submit => "submit",
            Command::Back => "back",
            Command::Launcher => "launcher",
            Command::Search { .. } => "search",
            Command::Actions { .. } => "actions",
            Command::Run { .. } => "run",
            Command::HotkeysList => "hotkeys-list",
            Command::HotkeysBind { .. } => "hotkeys-bind",
            Command::HotkeysUnbind { .. } => "hotkeys-unbind",
            Command::HotkeysReset { .. } => "hotkeys-reset",
            Command::AliasesList => "aliases-list",
            Command::AliasesSet { .. } => "aliases-set",
            Command::UsageReset { .. } => "usage-reset",
            Command::PluginsList => "plugins-list",
            Command::PluginsReload => "plugins-reload",
            Command::PrefsList => "prefs-list",
            Command::PrefsSet { .. } => "prefs-set",
            Command::PermissionsList => "permissions-list",
            Command::PermissionsSet { .. } => "permissions-set",
            Command::SettingsOpen { .. } => "settings-open",
            Command::AppsRescan => "apps-rescan",
            Command::Login { .. } => "login",
            Command::Camera { .. } => "camera",
            Command::Quit => "quit",
        }
    }
}

/// Every [`Command::name`], for the `--check` that keeps the CLI table complete.
pub const COMMAND_NAMES: &[&str] = &[
    "status",
    "open",
    "hide",
    "toggle",
    "type",
    "pick",
    "submit",
    "back",
    "launcher",
    "search",
    "actions",
    "run",
    "hotkeys-list",
    "hotkeys-bind",
    "hotkeys-unbind",
    "hotkeys-reset",
    "aliases-list",
    "aliases-set",
    "usage-reset",
    "plugins-list",
    "plugins-reload",
    "prefs-list",
    "prefs-set",
    "permissions-list",
    "permissions-set",
    "settings-open",
    "apps-rescan",
    "login",
    "quit",
];

/// Why a command was refused. Stable strings: scripts match on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    /// No such action, plugin, preference or row.
    NotFound,
    /// The arguments don't make sense (a bad chord, a secret preference).
    Invalid,
    /// The launcher isn't in a state that allows it (typing while it's hidden).
    Busy,
    /// A chord another action holds.
    Conflict,
    /// The app and the CLI speak different protocol versions.
    Outdated,
    /// The app didn't answer in time.
    Timeout,
    /// No running Rycast (CLI only).
    NotRunning,
    /// Anything else.
    Failed,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::NotFound => "not-found",
            ErrorCode::Invalid => "invalid",
            ErrorCode::Busy => "busy",
            ErrorCode::Conflict => "conflict",
            ErrorCode::Outdated => "outdated",
            ErrorCode::Timeout => "timeout",
            ErrorCode::NotRunning => "not-running",
            ErrorCode::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatusReport {
    pub version: String,
    pub protocol: u32,
    pub pid: u32,
    /// `hidden`, `open`, `actions` or `asking`.
    pub launcher: String,
    pub items: usize,
    pub plugins: usize,
    pub plugin_errors: Vec<String>,
    /// Hotkeys the OS refused, as `action: reason`.
    pub refused_hotkeys: Vec<String>,
    /// Milliseconds since the app started.
    pub uptime_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// What picking it runs: an action id, `fallback:<plugin>.<id>`, or `view-item:<n>`.
    pub target: String,
    pub title: String,
    pub detail: String,
    /// The alias or hotkey it shows.
    pub badge: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LauncherReport {
    pub phase: String,
    pub picked: usize,
    pub query: String,
    /// The top plugin view's title, if one is pushed.
    pub view: Option<String>,
    pub depth: usize,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemInfo {
    pub action: String,
    pub title: String,
    pub kind: String,
    pub detail: String,
    pub alias: Option<String>,
    pub hotkey: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HotkeyInfo {
    pub action: String,
    pub title: String,
    pub chord: Option<String>,
    pub default: Option<String>,
    /// Why the OS refused it, if it did.
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AliasInfo {
    pub action: String,
    pub alias: String,
}

/// Where a plugin came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginOrigin {
    /// Ships with Rycast: its permissions are pre-granted.
    BuiltIn,
    /// The user's own plugins folder.
    User,
}

impl PluginOrigin {
    pub fn name(self) -> &'static str {
        match self {
            PluginOrigin::BuiltIn => "built-in",
            PluginOrigin::User => "user",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub origin: PluginOrigin,
    pub commands: Vec<String>,
    pub permissions: Vec<String>,
}

/// What kind of value a plugin preference holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrefType {
    Text,
    Secret,
    Checkbox,
    Dropdown,
}

impl PrefType {
    pub fn name(self) -> &'static str {
        match self {
            PrefType::Text => "text",
            PrefType::Secret => "secret",
            PrefType::Checkbox => "checkbox",
            PrefType::Dropdown => "dropdown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrefInfo {
    pub plugin: String,
    pub id: String,
    pub title: String,
    pub kind: PrefType,
    /// The current value; never a secret's.
    pub value: Option<serde_json::Value>,
}

/// Where one plugin permission stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionState {
    Allowed,
    Denied,
    /// Pre-granted: the plugin ships with Rycast.
    BuiltIn,
    /// No answer yet: the plugin asks on first use.
    Ask,
}

impl PermissionState {
    pub fn name(self) -> &'static str {
        match self {
            PermissionState::Allowed => "allowed",
            PermissionState::Denied => "denied",
            PermissionState::BuiltIn => "built-in",
            PermissionState::Ask => "ask",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PermissionInfo {
    pub plugin: String,
    pub permission: String,
    pub state: PermissionState,
}

/// What the app answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "kebab-case")]
pub enum Reply {
    /// It ran and changed something.
    Done { message: String },
    /// Nothing to do: it was already so.
    Unchanged { message: String },
    Status(Box<StatusReport>),
    Launcher(Box<LauncherReport>),
    /// `micros`: how long ranking took inside the app (one keystroke's work).
    Items { items: Vec<ItemInfo>, micros: u64 },
    Hotkeys { hotkeys: Vec<HotkeyInfo> },
    Aliases { aliases: Vec<AliasInfo> },
    Plugins { plugins: Vec<PluginInfo> },
    Prefs { prefs: Vec<PrefInfo> },
    Permissions { permissions: Vec<PermissionInfo> },
    Error { code: ErrorCode, message: String },
}

impl Reply {
    pub fn done(message: impl Into<String>) -> Self {
        Reply::Done { message: message.into() }
    }

    pub fn unchanged(message: impl Into<String>) -> Self {
        Reply::Unchanged { message: message.into() }
    }

    pub fn error(code: ErrorCode, message: impl Into<String>) -> Self {
        Reply::Error { code, message: message.into() }
    }
}
