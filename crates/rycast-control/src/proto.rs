//! The control protocol: one [`Request`] in, one [`Reply`] out, each a single JSON line.
//! Every action the app can take is a [`Command`] (after Spaceman's `WorkerAction` and Hex's
//! `ControlCommand`): the CLI builds one, Quick AI's tools and plugins' `Rycast.Run` send one, and
//! the running app answers it on its UI thread. A command's wire name is a dotted path of the
//! CLI's words (`rycast hotkeys bind` is `hotkeys.bind`); [`crate::table`] says who may send each.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use crate::reply::*;

/// Bumped on any breaking change to [`Command`] or [`Reply`]. An app and a CLI that disagree
/// answer [`ErrorCode::Outdated`] instead of guessing.
pub const CONTROL_VERSION: u32 = 15;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum GrantChoice {
    Allow,
    Deny,
    /// Forget the answer: the plugin asks again.
    Reset,
}

/// On or off, for a setting the command line turns on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Switch {
    On,
    Off,
}

/// What Open Camera does: each is a `camera.*` command and a key or ⌘K action in the preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraAction {
    /// Show the live preview (summoning the launcher).
    Open,
    /// Take a photo into Pictures (↵).
    Photo,
    /// Take a photo onto the clipboard (⌘C).
    Copy,
    /// Switch to the camera named (by name or id, as Switch Camera… lists them), or with none
    /// to the next one.
    Switch(Option<String>),
    /// Flip the preview and photos left to right (⌘M).
    Mirror,
    /// Leave the preview (Escape).
    Close,
}

/// An answer to OpenCode's own permission request, from Quick AI's approval card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AiDecision {
    /// Allow this once (↵).
    Once,
    /// Allow it from now on, as OpenCode's own "always" does (⌘↵).
    Always,
    /// Refuse (Escape).
    Deny,
}

/// What Quick AI does in its panel: each is an `ai.*` command and a key or ⌘K action. A
/// headless question (`ai.ask`) isn't one: it never touches the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiAction {
    /// Show Quick AI (summoning the launcher). With `prompt`, a new chat asks it (`ask`), or
    /// it's left typed in.
    Open { prompt: Option<String>, ask: bool },
    /// Stop the answer coming in (⌘.): the chat showing's, or chat `chat`'s.
    Stop { chat: Option<String> },
    /// Show the chat running in the background that most needs a look (⌘J).
    Switch,
    /// Start a new, empty chat (⌘N).
    New,
    /// Ask the last question again (⌘R).
    Regenerate,
    /// Answer the approval card showing.
    Allow { decision: AiDecision },
    /// Answer the question OpenCode is asking (its `question` tool, an MCP server's form): an
    /// option's label, or the user's own words.
    Answer { text: String },
    /// Close the question without answering it (Escape).
    Dismiss,
    /// Copy answer `turn` (counted from 1; the last when `None`, ⇧⌘C), as each answer's copy
    /// button does.
    Copy { turn: Option<usize> },
    /// Save the Code Mode program answer `turn` ran (the last one that ran one) as a command
    /// called `title` (its question).
    Save { turn: Option<usize>, title: Option<String> },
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
    /// The models OpenCode offers (⌘P's menu).
    Models,
    /// Ask with `model` from the next question on (a pick in ⌘P's menu).
    Model { model: String },
    /// The MCP servers set up in OpenCode ("Ask Linear", `@linear`).
    Servers,
    /// Show Quick AI with `files` (absolute paths) in the composer, sent with the next question
    /// (as ⌘V of files copied in Finder).
    Attach { files: Vec<String> },
}

/// A step chained after `run`'s action: the view the action opens offers it as its ↵ action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Then {
    /// What ↵ reads in the view ("Join Meeting").
    pub title: String,
    /// The action id ↵ runs.
    pub action: String,
    /// Data that action gets as `props.context`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "any")]
    pub context: Option<serde_json::Value>,
}

/// Everything the running app can be asked to do. Hand-written per action; [`crate::table`]
/// gives each one its CLI spelling and who may send it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "command")]
pub enum Command {
    /// What the app is doing.
    #[serde(rename = "status")]
    Status,
    // The launcher panel, through its state machine's own events.
    /// Summon the launcher, optionally with a query typed in.
    #[serde(rename = "open")]
    Open {
        #[ts(optional)]
        query: Option<String>,
    },
    #[serde(rename = "hide")]
    Hide,
    #[serde(rename = "toggle")]
    Toggle,
    /// Replace the search field's text (the panel must be open).
    #[serde(rename = "type")]
    Type { text: String },
    /// Pick row `row` of what's showing.
    #[serde(rename = "pick")]
    Pick { row: usize },
    /// Pick a choice (by value or title) in the top view's search bar dropdown.
    #[serde(rename = "filter")]
    Filter { value: String },
    /// Press Enter on the picked row (or submit the form showing).
    #[serde(rename = "submit")]
    Submit,
    /// Press Escape: back out of a view, or close the panel.
    #[serde(rename = "back")]
    Back,
    /// Set a field of the form showing, as typing or clicking it does.
    #[serde(rename = "form.set")]
    FormSet { field: String, value: serde_json::Value },
    /// Press ⌘K: open the action panel on the picked row, or close it. While it shows, `pick`
    /// and `submit` choose an action, `back` leaves a submenu.
    #[serde(rename = "panel")]
    Panel,
    /// Press ⌘Y: Quick Look the picked row's file, or close it.
    #[serde(rename = "quicklook")]
    QuickLook,
    /// The panel's phase, query, top view and rows.
    #[serde(rename = "launcher")]
    Launcher,
    // Search and actions.
    /// Root search, ranked as one keystroke ranks it, without opening the panel.
    #[serde(rename = "search")]
    Search {
        query: String,
        #[ts(optional)]
        limit: Option<usize>,
    },
    /// The calculator's answer to `query`, as root search's first row shows it; with `explain`,
    /// every reading it found, ranked.
    #[serde(rename = "calc")]
    Calc {
        query: String,
        #[serde(default)]
        #[ts(as = "Option<bool>", optional)]
        explain: bool,
    },
    /// Draws what the user would see into PNG files, headless, without touching the launcher
    /// showing: a plugin view (`view`: an action id that opens one, with `context` as its props
    /// and `query` typed in its search bar), root search with `query` typed, or built-in screens
    /// (`screens`). `theme` draws with another theme than the one showing, with its changes.
    #[serde(rename = "preview")]
    Preview {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        view: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        query: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        screens: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        theme: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "any")]
        context: Option<Box<serde_json::Value>>,
    },
    /// Every action id the app knows, optionally only those whose id starts with `prefix`.
    #[serde(rename = "actions")]
    Actions {
        #[ts(optional)]
        prefix: Option<String>,
    },
    /// Run an action id, as a hotkey or a picked row does. `argument` is the text an item or
    /// command that takes one runs with ("gh rycast" runs the `gh` quicklink with `rycast`): an
    /// item's text, or a command's first text argument. `arguments` fills a command's arguments by
    /// name, and `context` is data the command gets as `props.context` (a view command, as its
    /// view's props). `then` is a step to take after it: the view the action opens shows
    /// `then.title` as its ↵ action, and pressing it runs `then.action` (check the camera, then
    /// join the meeting).
    #[serde(rename = "run")]
    Run {
        action: String,
        #[ts(optional)]
        query: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        argument: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        arguments: Option<std::collections::BTreeMap<String, String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "any")]
        context: Option<Box<serde_json::Value>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        then: Option<Box<Then>>,
    },
    // Hotkeys.
    #[serde(rename = "hotkeys.list")]
    HotkeysList,
    #[serde(rename = "hotkeys.bind")]
    HotkeysBind { action: String, chord: String },
    #[serde(rename = "hotkeys.unbind")]
    HotkeysUnbind { action: String },
    #[serde(rename = "hotkeys.reset")]
    HotkeysReset { action: String },
    // Aliases and usage.
    #[serde(rename = "aliases.list")]
    AliasesList,
    /// Set an alias; an empty alias removes it.
    #[serde(rename = "aliases.set")]
    AliasesSet { action: String, alias: String },
    // Favorites: the items pinned above Suggestions in root search.
    #[serde(rename = "favorites.list")]
    FavoritesList,
    /// Pin an item to the end of Favorites.
    #[serde(rename = "favorites.add")]
    FavoritesAdd { action: String },
    #[serde(rename = "favorites.remove")]
    FavoritesRemove { action: String },
    /// Move a favorite to `position` (1 is the top).
    #[serde(rename = "favorites.move")]
    FavoritesMove { action: String, position: usize },
    /// Forget usage history for one action, or for all.
    #[serde(rename = "usage.reset")]
    UsageReset {
        #[ts(optional)]
        action: Option<String>,
    },
    // Plugins.
    #[serde(rename = "plugins.list")]
    PluginsList,
    #[serde(rename = "plugins.reload")]
    PluginsReload,
    /// Write a user plugin's files (path in the plugin folder -> text), replacing the folder,
    /// then reload and report what loaded. Refused for a built-in plugin's id.
    #[serde(rename = "plugins.save")]
    PluginsSave { id: String, files: std::collections::BTreeMap<String, String> },
    /// A plugin's text files, built-in or the user's.
    #[serde(rename = "plugins.files")]
    PluginsFiles { id: String },
    /// Uninstall a user plugin: delete its folder, its stored data, preferences and grants, and
    /// reload. Refused for a built-in plugin.
    #[serde(rename = "plugins.uninstall")]
    PluginsUninstall { id: String },
    /// Stop loading a plugin (built-in or the user's), so its commands, items, tasks and
    /// calculator sets go until it is enabled again.
    #[serde(rename = "plugins.disable")]
    PluginsDisable { id: String },
    /// Load a disabled plugin again.
    #[serde(rename = "plugins.enable")]
    PluginsEnable { id: String },
    /// What a plugin logged, toasted and threw lately (cleared by each save).
    #[serde(rename = "plugins.log")]
    PluginsLog { id: String },
    /// Every plugin's background tasks: triggers, state, last and next run.
    #[serde(rename = "tasks.list")]
    TasksList,
    /// Run a background task now (`plugin.id`), with `{ on: "manual", data }`.
    #[serde(rename = "tasks.run")]
    TasksRun {
        id: String,
        #[ts(optional)]
        data: Option<serde_json::Value>,
    },
    /// Switch a background task on or off.
    #[serde(rename = "tasks.switch")]
    TasksSwitch { id: String, on: bool },
    #[serde(rename = "prefs.list")]
    PrefsList,
    /// Set a plugin preference (secrets are refused: they go to the keychain from Settings).
    #[serde(rename = "prefs.set")]
    PrefsSet { plugin: String, id: String, value: serde_json::Value },
    #[serde(rename = "permissions.list")]
    PermissionsList,
    #[serde(rename = "permissions.set")]
    PermissionsSet { plugin: String, permission: String, grant: GrantChoice },
    // App.
    /// Open the Settings window, optionally on a tab (`general`, `hotkeys`, `extensions`, `aliases`).
    #[serde(rename = "settings.open")]
    SettingsOpen {
        #[ts(optional)]
        tab: Option<String>,
    },
    #[serde(rename = "apps.rescan")]
    AppsRescan,
    /// Show the first-run welcome card again, from its first lesson.
    #[serde(rename = "welcome.reset")]
    WelcomeReset,
    /// Put the launcher back at its default spot on every display (Raycast's Reset Window
    /// Position): forget where it was dragged.
    #[serde(rename = "window.reset")]
    WindowReset,
    // Appearance.
    /// The appearance (system, light or dark), the theme each appearance uses, and every theme.
    #[serde(rename = "theme.list")]
    ThemeList,
    /// Use a theme (by id or name) for its appearance.
    #[serde(rename = "theme.set")]
    ThemeSet { theme: String },
    /// Follow the system's appearance (`system`), or always show `light` or `dark`.
    #[serde(rename = "theme.appearance")]
    ThemeAppearance { mode: String },
    /// A theme as it draws (the one showing when left out): every colour, style setting and
    /// text style, and the user's changes to it.
    #[serde(rename = "theme.show")]
    ThemeShow {
        #[ts(optional)]
        theme: Option<String>,
    },
    /// Change only what `set` names in the theme showing (colour tokens, style settings, text
    /// styles), keeping the rest of the theme as it is. Kept until `theme.reset`.
    #[serde(rename = "theme.change")]
    ThemeChange { set: std::collections::BTreeMap<String, serde_json::Value> },
    /// Drop every change to a theme (the one showing when left out), so it draws as it comes.
    #[serde(rename = "theme.reset")]
    ThemeReset {
        #[ts(optional)]
        theme: Option<String>,
    },
    /// Copy the theme an appearance uses (the one showing when left out) into the themes folder
    /// as a file to edit, and use the copy.
    #[serde(rename = "theme.customize")]
    ThemeCustomize {
        #[ts(optional)]
        appearance: Option<String>,
    },
    /// Whether Rycast launches at login; `Some` turns it on or off (Settings → General).
    #[serde(rename = "login")]
    Login {
        #[ts(optional)]
        set: Option<Switch>,
    },
    /// The Hyper Key (one key held acts as ⌃⌥⇧⌘): with nothing, how it is; else choose the key
    /// (`caps-lock`, `left-command`, …, or `off`), whether it includes Shift, and what a quick
    /// press of Caps Lock does (`nothing`, `escape`, `caps-lock`), and whether shortcuts show the chord
    /// as ✦. Settings → Hotkeys.
    #[serde(rename = "hyper")]
    Hyper {
        #[ts(optional)]
        key: Option<String>,
        #[ts(optional)]
        shift: Option<Switch>,
        #[ts(optional)]
        quick_press: Option<String>,
        /// Whether shortcuts draw the chord as ✦.
        #[ts(optional)]
        glyph: Option<Switch>,
    },
    // Open Camera.
    #[serde(rename = "camera.open")]
    CameraOpen,
    #[serde(rename = "camera.photo")]
    CameraPhoto,
    #[serde(rename = "camera.copy")]
    CameraCopy,
    /// Switch to `camera` (a name or id), or to the next camera.
    #[serde(rename = "camera.switch")]
    CameraSwitch {
        #[ts(optional)]
        camera: Option<String>,
    },
    #[serde(rename = "camera.mirror")]
    CameraMirror,
    #[serde(rename = "camera.close")]
    CameraClose,
    // Quick AI.
    /// Show Quick AI. With `prompt`, a new chat asks it (`ask`), or it's left typed in.
    #[serde(rename = "ai.open")]
    AiOpen {
        #[ts(optional)]
        prompt: Option<String>,
        #[serde(default)]
        #[ts(as = "Option<bool>", optional)]
        ask: bool,
    },
    /// Ask `prompt` in a session of its own that never shows, and reply with the whole answer
    /// ([`Reply::Answer`]) once it's done.
    #[serde(rename = "ai.ask")]
    AiAsk { prompt: String },
    /// Stop the answer coming in: the chat showing's, or chat `chat`'s (showing or running in
    /// the background).
    #[serde(rename = "ai.stop")]
    AiStop {
        #[ts(optional)]
        chat: Option<String>,
    },
    /// Show the chat running in the background that most needs a look (⌘J): one waiting on
    /// the user, then one that ended, then the one running longest.
    #[serde(rename = "ai.switch")]
    AiSwitch,
    #[serde(rename = "ai.new")]
    AiNew,
    #[serde(rename = "ai.regenerate")]
    AiRegenerate,
    #[serde(rename = "ai.allow")]
    AiAllow { decision: AiDecision },
    /// Answer the question OpenCode is asking with `text`: an option's label (several, comma
    /// separated, where it takes more than one) or the user's own words.
    #[serde(rename = "ai.answer")]
    AiAnswer { text: String },
    #[serde(rename = "ai.dismiss")]
    AiDismiss,
    /// Copy answer `turn` (counted from 1), or the last one when it's left out.
    #[serde(rename = "ai.copy")]
    AiCopy {
        #[ts(optional)]
        turn: Option<usize>,
    },
    /// Save the Code Mode program answer `turn` ran (counted from 1; the last answer that ran
    /// one when it's left out) as a command called `title` that reruns it with no model.
    #[serde(rename = "ai.save")]
    AiSave {
        #[ts(optional)]
        turn: Option<usize>,
        #[ts(optional)]
        title: Option<String>,
    },
    #[serde(rename = "ai.paste")]
    AiPaste,
    #[serde(rename = "ai.history")]
    AiHistory,
    #[serde(rename = "ai.show")]
    AiShow {
        #[ts(optional)]
        chat: Option<String>,
    },
    #[serde(rename = "ai.resume")]
    AiResume { chat: String },
    /// Delete one chat, or every chat when `chat` is left out.
    #[serde(rename = "ai.delete")]
    AiDelete {
        #[ts(optional)]
        chat: Option<String>,
    },
    #[serde(rename = "ai.status")]
    AiStatus,
    #[serde(rename = "ai.tools")]
    AiTools,
    /// The models OpenCode offers, and the one Quick AI asks with.
    #[serde(rename = "ai.models")]
    AiModels,
    /// Ask with `model` (`provider/model`, or its name) from the next question on; `default`
    /// follows OpenCode's own default.
    #[serde(rename = "ai.model")]
    AiModel { model: String },
    /// Show Quick AI with these files (absolute paths) in the composer, sent with the next
    /// question.
    #[serde(rename = "ai.attach")]
    AiAttach { files: Vec<String> },
    /// The MCP servers set up in OpenCode, which `@name` and "Ask <name>" ask with.
    #[serde(rename = "ai.servers")]
    AiServers,
    #[serde(rename = "quit")]
    Quit,
}

/// How long a headless question may take before the CLI gives up on it.
pub const ASK_TIMEOUT: Duration = Duration::from_secs(300);

/// How long `preview` may take: it starts a headless Rycast for each picture, which waits up to
/// [`PREVIEW_SETTLE`] for a plugin view to answer.
pub const PREVIEW_TIMEOUT: Duration = Duration::from_secs(60);

/// How long a preview waits for a plugin view's `render` before drawing what shows.
pub const PREVIEW_SETTLE: Duration = Duration::from_secs(8);

impl Command {
    /// The command's wire name. Exhaustive: adding a [`Command`] forces a name here, and
    /// [`COMMAND_NAMES`] (checked by `--check`) forces a row in [`crate::table::COMMANDS`].
    pub fn name(&self) -> &'static str {
        match self {
            Command::Status => "status",
            Command::Open { .. } => "open",
            Command::Hide => "hide",
            Command::Toggle => "toggle",
            Command::Type { .. } => "type",
            Command::FormSet { .. } => "form.set",
            Command::Pick { .. } => "pick",
            Command::Filter { .. } => "filter",
            Command::Submit => "submit",
            Command::Back => "back",
            Command::ThemeList => "theme.list",
            Command::ThemeSet { .. } => "theme.set",
            Command::ThemeAppearance { .. } => "theme.appearance",
            Command::ThemeShow { .. } => "theme.show",
            Command::ThemeChange { .. } => "theme.change",
            Command::ThemeReset { .. } => "theme.reset",
            Command::ThemeCustomize { .. } => "theme.customize",
            Command::Panel => "panel",
            Command::QuickLook => "quicklook",
            Command::Launcher => "launcher",
            Command::Search { .. } => "search",
            Command::Calc { .. } => "calc",
            Command::Preview { .. } => "preview",
            Command::Actions { .. } => "actions",
            Command::Run { .. } => "run",
            Command::HotkeysList => "hotkeys.list",
            Command::HotkeysBind { .. } => "hotkeys.bind",
            Command::HotkeysUnbind { .. } => "hotkeys.unbind",
            Command::HotkeysReset { .. } => "hotkeys.reset",
            Command::AliasesList => "aliases.list",
            Command::AliasesSet { .. } => "aliases.set",
            Command::FavoritesList => "favorites.list",
            Command::FavoritesAdd { .. } => "favorites.add",
            Command::FavoritesRemove { .. } => "favorites.remove",
            Command::FavoritesMove { .. } => "favorites.move",
            Command::UsageReset { .. } => "usage.reset",
            Command::PluginsList => "plugins.list",
            Command::PluginsReload => "plugins.reload",
            Command::PluginsSave { .. } => "plugins.save",
            Command::PluginsFiles { .. } => "plugins.files",
            Command::PluginsUninstall { .. } => "plugins.uninstall",
            Command::PluginsDisable { .. } => "plugins.disable",
            Command::PluginsEnable { .. } => "plugins.enable",
            Command::PluginsLog { .. } => "plugins.log",
            Command::TasksList => "tasks.list",
            Command::TasksRun { .. } => "tasks.run",
            Command::TasksSwitch { .. } => "tasks.switch",
            Command::PrefsList => "prefs.list",
            Command::PrefsSet { .. } => "prefs.set",
            Command::PermissionsList => "permissions.list",
            Command::PermissionsSet { .. } => "permissions.set",
            Command::SettingsOpen { .. } => "settings.open",
            Command::AppsRescan => "apps.rescan",
            Command::WelcomeReset => "welcome.reset",
            Command::WindowReset => "window.reset",
            Command::Login { .. } => "login",
            Command::Hyper { .. } => "hyper",
            Command::CameraOpen => "camera.open",
            Command::CameraPhoto => "camera.photo",
            Command::CameraCopy => "camera.copy",
            Command::CameraSwitch { .. } => "camera.switch",
            Command::CameraMirror => "camera.mirror",
            Command::CameraClose => "camera.close",
            Command::AiOpen { .. } => "ai.open",
            Command::AiAsk { .. } => "ai.ask",
            Command::AiStop { .. } => "ai.stop",
            Command::AiSwitch => "ai.switch",
            Command::AiNew => "ai.new",
            Command::AiRegenerate => "ai.regenerate",
            Command::AiAllow { .. } => "ai.allow",
            Command::AiAnswer { .. } => "ai.answer",
            Command::AiDismiss => "ai.dismiss",
            Command::AiCopy { .. } => "ai.copy",
            Command::AiPaste => "ai.paste",
            Command::AiHistory => "ai.history",
            Command::AiShow { .. } => "ai.show",
            Command::AiResume { .. } => "ai.resume",
            Command::AiDelete { .. } => "ai.delete",
            Command::AiStatus => "ai.status",
            Command::AiTools => "ai.tools",
            Command::AiModels => "ai.models",
            Command::AiSave { .. } => "ai.save",
            Command::AiServers => "ai.servers",
            Command::AiModel { .. } => "ai.model",
            Command::AiAttach { .. } => "ai.attach",
            Command::Quit => "quit",
        }
    }

    /// How long the app may take to answer: a headless question waits for its whole answer,
    /// everything else is answered on the next frame.
    pub fn timeout(&self) -> Duration {
        match self {
            Command::AiAsk { .. } => ASK_TIMEOUT,
            Command::Preview { .. } => PREVIEW_TIMEOUT,
            _ => crate::transport::REPLY_TIMEOUT,
        }
    }

    /// The Open Camera action it is, for the `camera.*` commands.
    pub fn camera(&self) -> Option<CameraAction> {
        Some(match self {
            Command::CameraOpen => CameraAction::Open,
            Command::CameraPhoto => CameraAction::Photo,
            Command::CameraCopy => CameraAction::Copy,
            Command::CameraSwitch { camera } => CameraAction::Switch(camera.clone()),
            Command::CameraMirror => CameraAction::Mirror,
            Command::CameraClose => CameraAction::Close,
            _ => return None,
        })
    }

    /// The panel action it is, for the `ai.*` commands other than `ai.ask`.
    pub fn ai(self) -> Result<AiAction, Command> {
        Ok(match self {
            Command::AiOpen { prompt, ask } => AiAction::Open { prompt, ask },
            Command::AiStop { chat } => AiAction::Stop { chat },
            Command::AiSwitch => AiAction::Switch,
            Command::AiNew => AiAction::New,
            Command::AiRegenerate => AiAction::Regenerate,
            Command::AiAllow { decision } => AiAction::Allow { decision },
            Command::AiAnswer { text } => AiAction::Answer { text },
            Command::AiDismiss => AiAction::Dismiss,
            Command::AiCopy { turn } => AiAction::Copy { turn },
            Command::AiPaste => AiAction::Paste,
            Command::AiHistory => AiAction::History,
            Command::AiShow { chat } => AiAction::Show { chat },
            Command::AiResume { chat } => AiAction::Resume { chat },
            Command::AiDelete { chat } => AiAction::Delete { chat },
            Command::AiStatus => AiAction::Status,
            Command::AiTools => AiAction::Tools,
            Command::AiModels => AiAction::Models,
            Command::AiSave { turn, title } => AiAction::Save { turn, title },
            Command::AiServers => AiAction::Servers,
            Command::AiModel { model } => AiAction::Model { model },
            Command::AiAttach { files } => AiAction::Attach { files },
            other => return Err(other),
        })
    }
}

/// Every [`Command::name`], for the `--check` that keeps [`crate::table::COMMANDS`] complete.
pub const COMMAND_NAMES: &[&str] = &[
    "status",
    "open",
    "hide",
    "toggle",
    "type",
    "pick",
    "filter",
    "submit",
    "back",
    "form.set",
    "panel",
    "quicklook",
    "launcher",
    "search",
    "calc",
    "preview",
    "actions",
    "run",
    "hotkeys.list",
    "hotkeys.bind",
    "hotkeys.unbind",
    "hotkeys.reset",
    "aliases.list",
    "aliases.set",
    "favorites.list",
    "favorites.add",
    "favorites.remove",
    "favorites.move",
    "usage.reset",
    "plugins.list",
    "plugins.reload",
    "plugins.save",
    "plugins.files",
    "plugins.uninstall",
    "plugins.disable",
    "plugins.enable",
    "plugins.log",
    "tasks.list",
    "tasks.run",
    "tasks.switch",
    "prefs.list",
    "prefs.set",
    "permissions.list",
    "permissions.set",
    "settings.open",
    "apps.rescan",
    "welcome.reset",
    "window.reset",
    "theme.list",
    "theme.set",
    "theme.appearance",
    "theme.show",
    "theme.change",
    "theme.reset",
    "theme.customize",
    "login",
    "hyper",
    "camera.open",
    "camera.photo",
    "camera.copy",
    "camera.switch",
    "camera.mirror",
    "camera.close",
    "ai.open",
    "ai.ask",
    "ai.stop",
    "ai.switch",
    "ai.new",
    "ai.regenerate",
    "ai.allow",
    "ai.answer",
    "ai.dismiss",
    "ai.copy",
    "ai.paste",
    "ai.history",
    "ai.show",
    "ai.resume",
    "ai.delete",
    "ai.status",
    "ai.tools",
    "ai.models",
    "ai.servers",
    "ai.save",
    "ai.model",
    "ai.attach",
    "quit",
];
