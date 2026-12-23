//! The control protocol's replies: one [`Reply`] for every [`Command`](crate::Command), and the
//! reports they carry. Each derives `TS`, so plugins get them typed (`Rycast.Run`, generated into
//! `plugins/bloodtype.d.ts` by `rycast-plugin-spec`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why a command was refused. Stable strings: scripts match on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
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
    #[ts(type = "number")]
    pub uptime_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Row {
    /// What picking it runs: an action id, `fallback:<plugin>.<id>`, or `view-item:<n>`.
    pub target: String,
    pub title: String,
    pub detail: String,
    /// The alias or hotkey it shows.
    pub badge: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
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
    /// With the action panel open: its actions (`detail` is the section, `badge` the
    /// shortcut), which `pick` and `submit` choose among.
    pub actions: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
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
    #[ts(type = "number")]
    pub micros: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct CalcReading {
    /// The reading, fully bracketed, phrases written `id(…)`.
    pub text: String,
    pub phrase_words: usize,
    pub phrases: usize,
    /// Its value, or why it failed.
    pub result: Result<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ItemInfo {
    pub action: String,
    pub title: String,
    pub kind: String,
    pub detail: String,
    /// The app's bundle or the file it opens, for items that open one.
    pub path: Option<String>,
    pub alias: Option<String>,
    pub hotkey: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct HotkeyInfo {
    pub action: String,
    pub title: String,
    pub chord: Option<String>,
    pub default: Option<String>,
    /// Why the OS refused it, if it did.
    pub refused: Option<String>,
}

/// A theme (`rycast theme`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ThemeInfo {
    /// What `theme.set` takes: the file name without `.toml`, or a built-in theme's id.
    pub id: String,
    pub name: String,
    /// `light` or `dark`.
    pub appearance: String,
    /// A file in the themes folder (not built in).
    pub user: bool,
    /// The theme its appearance uses now.
    pub current: bool,
    /// The user changed it (`theme.change`, Settings): `theme.reset` brings back the original.
    pub changed: bool,
}

/// One theme as it draws (`rycast theme show`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ThemeReport {
    pub id: String,
    pub name: String,
    /// `light` or `dark`.
    pub appearance: String,
    /// The theme its appearance uses now.
    pub current: bool,
    /// Every colour, style setting and text style it draws with, the user's changes included,
    /// as a theme file (TOML) with a comment on each.
    pub theme: String,
    /// The user's changes to it, as a theme file's tables (TOML); empty when there are none.
    pub changes: String,
}

/// The appearance and themes (`rycast theme`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ThemesReport {
    /// `system`, `light` or `dark`.
    pub appearance: String,
    /// Where the user's theme files live.
    pub folder: String,
    pub themes: Vec<ThemeInfo>,
    /// Theme files that could not be read, and why.
    pub broken: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AliasInfo {
    pub action: String,
    pub alias: String,
}

/// Where a plugin came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub origin: PluginOrigin,
    /// Off plugins aren't loaded: they list no commands.
    pub enabled: bool,
    pub commands: Vec<String>,
    pub permissions: Vec<String>,
}

/// What a plugin save (or delete) left loaded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct LogEntry {
    /// Unix time in milliseconds.
    #[ts(type = "number")]
    pub at_ms: u64,
    pub kind: LogKind,
    pub text: String,
}

/// What kind of value a plugin preference holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PrefInfo {
    pub plugin: String,
    pub id: String,
    pub title: String,
    pub kind: PrefType,
    /// The current value; never a secret's.
    pub value: Option<serde_json::Value>,
}

/// Where one plugin permission stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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

/// One background task (`tasks.list`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TaskInfo {
    /// `plugin.id`.
    pub id: String,
    pub plugin: String,
    /// When it runs, in words, one per trigger.
    pub triggers: Vec<String>,
    pub on: bool,
    /// What it is doing (`waiting`, `running`), or why it is off.
    pub status: String,
    /// When its last run ended, in local time.
    #[ts(optional)]
    pub last_run: Option<String>,
    /// When it next runs on the clock, if it does.
    #[ts(optional)]
    pub next_run: Option<String>,
    /// Why its last run failed, if it did.
    #[ts(optional)]
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PermissionInfo {
    pub plugin: String,
    pub permission: String,
    pub state: PermissionState,
}

/// Where Quick AI is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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
    /// OpenCode is asking the user a question (`question` says what).
    Asking,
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
            AiState::Asking => "asking",
            AiState::Failed => "failed",
        }
    }
}

/// Whether OpenCode can call Rycast's tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AiBridge {
    /// Not connected (no service yet, or between retries).
    Detached,
    /// OpenCode listed the tools.
    Attached,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AiReport {
    pub state: AiState,
    pub message: Option<String>,
    /// The service's address, once found.
    pub service: Option<String>,
    pub bridge: AiBridge,
    pub chat: Option<ChatInfo>,
    /// The model questions go to (`provider/model`), once OpenCode's list is in or one was
    /// picked; before that, OpenCode's default.
    pub model: Option<String>,
    pub turns: Vec<TurnInfo>,
    /// What OpenCode is asking to do, while [`AiState::Approving`].
    pub permission: Option<String>,
    /// The question OpenCode is asking and its options, while [`AiState::Asking`].
    #[serde(default)]
    pub question: Option<String>,
    /// Chats answering in the background, or that ended there unseen (each with its `state`),
    /// in the order `ai switch` visits them.
    #[serde(default)]
    pub background: Vec<ChatInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ChatInfo {
    pub id: String,
    pub title: String,
    #[ts(type = "number")]
    pub updated_ms: u64,
    pub turns: usize,
    /// Where a chat still answering, or one that ended in the background unseen, is; none for
    /// the rest.
    #[serde(default)]
    #[ts(optional)]
    pub state: Option<AiState>,
}

/// How a turn's answer ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum TurnEnd {
    Open,
    Done,
    Stopped,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct TurnInfo {
    pub prompt: String,
    pub answer: String,
    /// Tool calls, as `name (state)`.
    pub tools: Vec<String>,
    pub end: TurnEnd,
}

/// Who may run a command, per caller (Quick AI's tools, plugins' `Rycast.Run`): [`Policy::Read`]
/// commands only read, [`Policy::Act`] commands change something, [`Policy::Hidden`] ones aren't
/// offered at all (`crate::table`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Policy {
    Read,
    Act,
    Hidden,
}

/// A model OpenCode offers Quick AI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ModelInfo {
    /// `provider/model`, as `rycast ai model` takes it.
    pub id: String,
    pub name: String,
    pub provider: String,
    /// Questions go to it.
    pub picked: bool,
    /// OpenCode's own default.
    pub default: bool,
}

/// An MCP server set up in OpenCode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ServerInfo {
    /// Its name in OpenCode's config: what `@` and `ask:<name>` take.
    pub name: String,
    pub title: String,
    /// `connected`, `pending`, `disabled`, `failed` or `needs_auth`.
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ToolInfo {
    pub name: String,
    pub policy: Policy,
    pub description: String,
}

/// One picture `preview` drew.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Shot {
    /// What it shows: `view plugin:<id>.<view>`, `search "<query>"` or `screen <name>`.
    pub shows: String,
    /// The PNG's absolute path; absent when drawing failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image: Option<String>,
    /// Why it couldn't be drawn, or what went wrong while it was (a plugin's thrown error, a
    /// view still loading when the picture was taken).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub problems: Vec<String>,
}

/// What the app answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "reply", rename_all = "kebab-case")]
pub enum Reply {
    /// It ran and changed something.
    Done { message: String },
    /// Nothing to do: it was already so.
    Unchanged { message: String },
    Status(Box<StatusReport>),
    Launcher(Box<LauncherReport>),
    /// `micros`: how long ranking took inside the app (one keystroke's work).
    Items {
        items: Vec<ItemInfo>,
        #[ts(type = "number")]
        micros: u64,
    },
    Calc(Box<CalcReport>),
    Hotkeys { hotkeys: Vec<HotkeyInfo> },
    Aliases { aliases: Vec<AliasInfo> },
    /// The favorites, top first.
    Favorites { favorites: Vec<ItemInfo> },
    Themes(Box<ThemesReport>),
    Theme(Box<ThemeReport>),
    Plugins { plugins: Vec<PluginInfo> },
    Plugin(Box<PluginReport>),
    PluginFiles { id: String, origin: PluginOrigin, files: std::collections::BTreeMap<String, String> },
    PluginLog { id: String, entries: Vec<LogEntry> },
    Prefs { prefs: Vec<PrefInfo> },
    Permissions { permissions: Vec<PermissionInfo> },
    Tasks { tasks: Vec<TaskInfo> },
    Ai(Box<AiReport>),
    Chats { chats: Vec<ChatInfo> },
    Tools { tools: Vec<ToolInfo> },
    /// `picked_default`: the pick is "Default", following OpenCode's.
    Models { models: Vec<ModelInfo>, picked_default: bool },
    /// OpenCode's MCP servers (`ai.servers`): the last list it gave, and why the newest ask
    /// failed, if it did.
    Servers {
        servers: Vec<ServerInfo>,
        #[ts(optional)]
        error: Option<String>,
    },
    /// A headless question's whole answer (`ai.ask`).
    Answer { text: String },
    /// The pictures `preview` drew, one per thing asked for.
    Preview { shots: Vec<Shot> },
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
