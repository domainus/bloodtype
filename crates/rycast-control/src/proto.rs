//! The control protocol: one [`Request`] in, one [`Reply`] out, each a single JSON line.
//! Every launcher action the app can take is a [`Command`] (after Spaceman's `WorkerAction` and
//! Hex's `ControlCommand`): the CLI builds one, the running app answers it on its UI thread.

use serde::{Deserialize, Serialize};

/// Bumped on any breaking change to [`Command`] or [`Reply`]. An app and a CLI that disagree
/// answer [`ErrorCode::Outdated`] instead of guessing.
pub const CONTROL_VERSION: u32 = 4;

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

/// An answer to OpenCode's own permission request, from Quick AI's approval card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiDecision {
    /// Allow this once (↵).
    Once,
    /// Allow it from now on, as OpenCode's own "always" does (⌘↵).
    Always,
    /// Refuse (Escape).
    Deny,
}

/// What `rycast ai` does: each is also a key or ⌘K action in Quick AI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum AiAction {
    /// Show Quick AI (summoning the launcher) on the current chat, with `draft` typed in.
    Open { draft: Option<String> },
    /// Ask `text` in the current chat (↵ in Quick AI).
    Ask { text: String },
    /// Stop the answer coming in (⌘.).
    Stop,
    /// Start a new, empty chat (⌘N).
    New,
    /// Ask the last question again (⌘R).
    Regenerate,
    /// Answer the approval card showing.
    Allow { decision: AiDecision },
    /// Copy the last answer (⇧⌘C).
    Copy,
    /// Paste the last answer into the app in front (⌘↵).
    Paste,
    /// Every chat, newest first.
    History,
    /// A chat's transcript (the current one when `chat` is `None`).
    Show { chat: Option<String> },
    /// Make chat `chat` the current one, and show it.
    Resume { chat: String },
    /// Delete chat `chat`, or every chat when `None`.
    Delete { chat: Option<String> },
    /// The OpenCode service, the tool bridge and the current chat.
    Status,
    /// The tools Quick AI offers OpenCode.
    Tools,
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
    /// The calculator's answer to `query`, as root search's first row shows it; with `explain`,
    /// every reading it found, ranked.
    Calc {
        query: String,
        #[serde(default)]
        explain: bool,
    },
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
    /// Write a user plugin's files (path in the plugin folder -> text), replacing the folder,
    /// then reload and report what loaded. Refused for a built-in plugin's id.
    PluginSave { id: String, files: std::collections::BTreeMap<String, String> },
    /// A plugin's text files, built-in or the user's.
    PluginFiles { id: String },
    /// Delete a user plugin's folder and reload. Refused for a built-in plugin.
    PluginDelete { id: String },
    /// What a plugin logged, toasted and threw lately (cleared by each save).
    PluginLog { id: String },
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
    /// Quick AI and its actions.
    Ai { ai: AiAction },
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
            Command::Calc { .. } => "calc",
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
            Command::PluginSave { .. } => "plugin-save",
            Command::PluginFiles { .. } => "plugin-files",
            Command::PluginDelete { .. } => "plugin-delete",
            Command::PluginLog { .. } => "plugin-log",
            Command::PrefsList => "prefs-list",
            Command::PrefsSet { .. } => "prefs-set",
            Command::PermissionsList => "permissions-list",
            Command::PermissionsSet { .. } => "permissions-set",
            Command::SettingsOpen { .. } => "settings-open",
            Command::AppsRescan => "apps-rescan",
            Command::Login { .. } => "login",
            Command::Camera { .. } => "camera",
            Command::Ai { .. } => "ai",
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
    "calc",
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
    "plugin-save",
    "plugin-files",
    "plugin-delete",
    "plugin-log",
    "prefs-list",
    "prefs-set",
    "permissions-list",
    "permissions-set",
    "settings-open",
    "apps-rescan",
    "login",
    "camera",
    "ai",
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
    /// The top view's state when it isn't a plain list: `loading`, `failed: …`, or a detail
    /// view's markdown and metadata.
    pub screen: Option<String>,
    /// The permission question showing now: "Plugin wants `net:host`: what it allows".
    pub asking: Option<String>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalcReport {
    pub query: String,
    /// The answer row's text (`1,628.89 usd`), or `None` when the query gets no row.
    pub answer: Option<String>,
    /// What ↵ copies.
    pub copy: Option<String>,
    /// "fx as of 2026-12-09" for each dated table the answer used.
    pub as_of: Vec<String>,
    /// Why there is no row (`nothing to do`, the first reading's error, …).
    pub silence: Option<String>,
    /// With `explain`: the words it read, and every reading, best first.
    pub tokens: Vec<String>,
    pub readings: Vec<CalcReading>,
    /// How long the answer took inside the app.
    pub micros: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalcReading {
    /// The reading, fully bracketed, phrases written `id(…)`.
    pub text: String,
    pub phrase_words: usize,
    pub phrases: usize,
    /// Its value, or why it failed.
    pub result: Result<String, String>,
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

/// What a plugin save (or delete) left loaded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginReport {
    pub id: String,
    /// Whether the plugin is loaded now (its setup ran without throwing).
    pub loaded: bool,
    /// Why it isn't loaded, or what went wrong while loading.
    pub errors: Vec<String>,
    /// Calculator sets that were rejected, as `set: reason`.
    pub calc_errors: Vec<String>,
    /// Action ids of its commands and views (`plugin:<id>.<command>`).
    pub commands: Vec<String>,
    pub calc_sets: Vec<String>,
    pub fallbacks: Vec<String>,
    /// Background tasks, as `id: every 10s` or `id: on clipboard`.
    pub tasks: Vec<String>,
    /// Preferences, as `id (kind): title` (`rycast prefs set PLUGIN ID VALUE` sets one).
    pub prefs: Vec<String>,
    /// Text triggers' keywords.
    pub triggers: Vec<String>,
    pub permissions: Vec<String>,
    /// The files written.
    pub files: Vec<String>,
}

/// One line of a plugin's journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LogKind {
    /// `Log.Info`.
    Info,
    /// `Log.Warn`.
    Warning,
    /// `Toast.Show`.
    Toast,
    /// `Notify.Show`.
    Notification,
    /// A command, action, view or background task threw (or rejected).
    Error,
}

impl LogKind {
    pub fn name(self) -> &'static str {
        match self {
            LogKind::Info => "info",
            LogKind::Warning => "warning",
            LogKind::Toast => "toast",
            LogKind::Notification => "notify",
            LogKind::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Unix time in milliseconds.
    pub at_ms: u64,
    pub kind: LogKind,
    pub text: String,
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
    /// Declared, but this permission never asks (`clipboard.write`, `storage`, …).
    NoPrompt,
}

impl PermissionState {
    pub fn name(self) -> &'static str {
        match self {
            PermissionState::Allowed => "allowed",
            PermissionState::Denied => "denied",
            PermissionState::BuiltIn => "built-in",
            PermissionState::Ask => "ask",
            PermissionState::NoPrompt => "never asks",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PermissionInfo {
    pub plugin: String,
    pub permission: String,
    pub state: PermissionState,
}

/// Where Quick AI is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiState {
    /// Finding or starting the OpenCode service.
    Connecting,
    /// No service to talk to (`message` says why).
    Unavailable,
    /// Ready for a question.
    Idle,
    /// A question is on its way.
    Sending,
    /// The answer is coming in.
    Answering,
    /// OpenCode is asking permission (`permission` says for what).
    Approving,
    /// The last question failed (`message` says why).
    Failed,
}

impl AiState {
    pub fn name(self) -> &'static str {
        match self {
            AiState::Connecting => "connecting",
            AiState::Unavailable => "unavailable",
            AiState::Idle => "idle",
            AiState::Sending => "sending",
            AiState::Answering => "answering",
            AiState::Approving => "approving",
            AiState::Failed => "failed",
        }
    }
}

/// Whether OpenCode can call Rycast's tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiBridge {
    /// Not connected (no service yet, or between retries).
    Detached,
    /// OpenCode listed the tools.
    Attached,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiReport {
    pub state: AiState,
    pub message: Option<String>,
    /// The service's address, once found.
    pub service: Option<String>,
    pub bridge: AiBridge,
    pub chat: Option<ChatInfo>,
    pub turns: Vec<TurnInfo>,
    /// What OpenCode is asking to do, while [`AiState::Approving`].
    pub permission: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChatInfo {
    pub id: String,
    pub title: String,
    pub updated_ms: u64,
    pub turns: usize,
}

/// How a turn's answer ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TurnEnd {
    Open,
    Done,
    Stopped,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TurnInfo {
    pub prompt: String,
    pub answer: String,
    /// Tool calls, as `name (state)`.
    pub tools: Vec<String>,
    pub end: TurnEnd,
}

/// Who may call a tool: [`ToolPolicy::Read`] tools only read, [`ToolPolicy::Act`] tools change
/// something. Hidden commands (summoning, typing into the panel, quitting) aren't tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolPolicy {
    Read,
    Act,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolInfo {
    pub name: String,
    pub policy: ToolPolicy,
    pub description: String,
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
    Calc(Box<CalcReport>),
    Hotkeys { hotkeys: Vec<HotkeyInfo> },
    Aliases { aliases: Vec<AliasInfo> },
    Plugins { plugins: Vec<PluginInfo> },
    Plugin(Box<PluginReport>),
    PluginFiles { id: String, origin: PluginOrigin, files: std::collections::BTreeMap<String, String> },
    PluginLog { id: String, entries: Vec<LogEntry> },
    Prefs { prefs: Vec<PrefInfo> },
    Permissions { permissions: Vec<PermissionInfo> },
    Ai(Box<AiReport>),
    Chats { chats: Vec<ChatInfo> },
    Tools { tools: Vec<ToolInfo> },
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
