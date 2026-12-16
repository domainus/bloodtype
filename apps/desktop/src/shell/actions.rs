//! Runs an action by id: what a picked launcher row, a hotkey, or a plugin's navigation asks
//! for. Ids travel as text through hotkey files, saved rankings and the CLI; [`ActionId`] parses
//! that text once, where it comes in, and everything past that point matches on the enum.

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use rune::Tx;

use crate::App;
use crate::shell::core::{core, core_mut};

/// [`ActionId::Summon`] as text, for the kernel's hotkey defaults.
pub const SUMMON: &str = "launcher.summon";

/// What an action id names. Written out (`Display`) as the catalog key and saved text:
/// `launcher.summon`, `app:<bundle id or path>`, `cmd:<command>`, `plugin:<plugin>.<command>`,
/// `item:<plugin>/<group>/<item>`, `fallback:<plugin>.<fallback>`, `file:<absolute path>`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ActionId {
    /// Summons the launcher.
    Summon,
    /// An app: its bundle id, or its path when it has none.
    App(String),
    /// A built-in command, by its kernel id (`settings.open`).
    Command(String),
    /// A plugin command. `id` is the runtime's qualified id (`<plugin>.<command>`).
    PluginCommand { plugin: String, id: String },
    /// An `AddItems` row.
    PluginItem { plugin: String, group: String, item: String },
    /// A plugin fallback, run with the query.
    Fallback { plugin: String, fallback: String },
    /// A file or folder, opened in its default app (root search's file rows).
    File(PathBuf),
    /// "Ask Linear": Quick AI with only that MCP server's tools, by its OpenCode name.
    Ask(String),
}

impl ActionId {
    /// The plugin command whose qualified id is `id` (`<plugin>.<command>`).
    pub fn plugin_command(id: &str) -> Self {
        let plugin = id.split_once('.').map_or(id, |(p, _)| p);
        ActionId::PluginCommand { plugin: plugin.to_owned(), id: id.to_owned() }
    }

}

/// Whether running `action` from the launcher closes the launcher: apps do, and built-in
/// commands unless they show a view of their own ([`rycast_kernel::After::Stay`]); a plugin
/// decides for itself with its navigation.
pub fn dismisses(s: &App, action: &ActionId) -> bool {
    match action {
        ActionId::App(_) | ActionId::File(_) => true,
        ActionId::Ask(_) => false,
        ActionId::Command(id) => s.kernel.commands.get(id).is_none_or(|c| c.after == rycast_kernel::After::Close),
        ActionId::Summon | ActionId::PluginCommand { .. } | ActionId::PluginItem { .. } | ActionId::Fallback { .. } => false,
    }
}

impl fmt::Display for ActionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActionId::Summon => f.write_str(SUMMON),
            ActionId::App(id) => write!(f, "app:{id}"),
            ActionId::Command(id) => write!(f, "cmd:{id}"),
            ActionId::PluginCommand { id, .. } => write!(f, "plugin:{id}"),
            ActionId::PluginItem { plugin, group, item } => write!(f, "item:{plugin}/{group}/{item}"),
            ActionId::Fallback { plugin, fallback } => write!(f, "fallback:{plugin}.{fallback}"),
            ActionId::File(path) => write!(f, "file:{}", path.display()),
            ActionId::Ask(server) => write!(f, "ask:{server}"),
        }
    }
}

impl FromStr for ActionId {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let bad = || format!("no action `{text}`");
        if text == SUMMON {
            return Ok(ActionId::Summon);
        }
        let (kind, rest) = text.split_once(':').filter(|(_, r)| !r.is_empty()).ok_or_else(bad)?;
        let owned = |s: &str| s.to_owned();
        match kind {
            "app" => Ok(ActionId::App(owned(rest))),
            "cmd" => Ok(ActionId::Command(owned(rest))),
            "plugin" => Ok(ActionId::plugin_command(rest)),
            "item" => {
                let mut parts = rest.splitn(3, '/');
                match (parts.next(), parts.next(), parts.next()) {
                    (Some(plugin), Some(group), Some(item)) => Ok(ActionId::PluginItem { plugin: owned(plugin), group: owned(group), item: owned(item) }),
                    _ => Err(bad()),
                }
            }
            "file" if rest.starts_with('/') => Ok(ActionId::File(PathBuf::from(rest))),
            "ask" => Ok(ActionId::Ask(owned(rest))),
            "fallback" => {
                let (plugin, fallback) = rest.split_once('.').ok_or_else(bad)?;
                Ok(ActionId::Fallback { plugin: owned(plugin), fallback: owned(fallback) })
            }
            _ => Err(bad()),
        }
    }
}

/// Whether `action` names something that can run now.
pub fn exists(s: &App, action: &ActionId) -> bool {
    match action {
        ActionId::Summon => true,
        ActionId::Command(id) => s.kernel.commands.get(id).is_some(),
        ActionId::Fallback { .. } => crate::plugin_host::fallbacks(s).iter().any(|f| f.action == *action),
        ActionId::File(path) => path.exists(),
        ActionId::Ask(server) => rycast_feature_quick_ai::servers::exists(s, server),
        // A hidden plugin command isn't in the catalog (root search leaves it out) but runs.
        ActionId::PluginCommand { id, .. } => core(s).catalog.get(&action.to_string()).is_some() || crate::plugin_host::has_command(s, id),
        ActionId::App(_) | ActionId::PluginItem { .. } => core(s).catalog.get(&action.to_string()).is_some(),
    }
}

/// How an action was started: plugin commands read it as `launchType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchType {
    /// Picked in the launcher.
    Launcher,
    Hotkey,
    /// `rycast run` on the command line.
    Cli,
    /// A Quick AI tool call.
    Ai,
    /// A plugin's `Rycast.Run("run", …)`.
    Plugin,
}

impl LaunchType {
    /// The contract's spelling (`LaunchType`).
    pub fn name(self) -> &'static str {
        match self {
            LaunchType::Launcher => "launcher",
            LaunchType::Hotkey => "hotkey",
            LaunchType::Cli => "cli",
            LaunchType::Ai => "ai",
            LaunchType::Plugin => "plugin",
        }
    }

    /// Whether whoever started it is at the launcher, so missing arguments can be asked for there.
    pub fn can_ask(self) -> bool {
        matches!(self, LaunchType::Launcher | LaunchType::Hotkey)
    }
}

/// What an action runs with besides its id.
#[derive(Clone, Debug)]
pub struct Launch {
    pub how: LaunchType,
    /// What the search field held when a launcher row was picked (it steers frecency).
    pub query: Option<String>,
    /// The text typed after an item's or command's keyword ("gh rycast"): an item's text, or a
    /// command's first text argument.
    pub text: Option<String>,
    /// A command's arguments by name.
    pub arguments: std::collections::BTreeMap<String, String>,
    /// Data for the command (`props.context`; a view command's view props).
    pub context: Option<serde_json::Value>,
}

impl Launch {
    pub fn new(how: LaunchType) -> Self {
        Self { how, query: None, text: None, arguments: Default::default(), context: None }
    }

    pub fn query(mut self, query: &str) -> Self {
        self.query = Some(query.to_owned());
        self
    }
}

/// Runs `action`. Refuses an id nothing answers to, and text for an action that takes none.
pub fn run(s: &mut App, action: &ActionId, launch: Launch, tx: &mut Tx) -> Result<(), String> {
    if !exists(s, action) {
        return Err(format!("no action `{action}`"));
    }
    let key = action.to_string();
    if launch.text.is_some() && core(s).catalog.get(&key).is_none_or(|i| i.argument.is_none()) {
        return Err(format!("`{action}` takes no text"));
    }
    if core(s).catalog.get(&key).is_some() {
        let c = core_mut(s);
        c.catalog.visit(&key, launch.query.as_deref().filter(|q| !q.trim().is_empty()), rycast_platform::wall_ms());
        crate::shell::core::save_catalog(c);
    }
    let (query, argument) = (launch.query.clone(), launch.text.clone());
    let (query, argument) = (query.as_deref(), argument.as_deref());
    match action {
        ActionId::Summon => crate::launcher::view::dispatch(s, crate::launcher::Event::Summon, tx),
        ActionId::Command(id) => {
            if let Some(run) = s.kernel.commands.get(id).map(|c| c.run) {
                run(s, tx);
            }
        }
        ActionId::App(_) => launch_app(s, &key),
        ActionId::PluginCommand { plugin, id } => crate::plugin_host::run_command(s, plugin, id, launch, tx)?,
        ActionId::PluginItem { plugin, group, item } => crate::plugin_host::run_item(s, plugin, group, item, argument),
        ActionId::Fallback { plugin, fallback } => crate::plugin_host::run_fallback(s, plugin, fallback, query.unwrap_or_default()),
        ActionId::File(path) => crate::shell::opens::path(tx, path).map_err(|e| format!("can't open {}: {e:?}", path.display()))?,
        ActionId::Ask(server) => crate::surfaces::quick_ai::menus::ask(s, server, argument, tx),
    }
    Ok(())
}

/// Launches an app off the UI thread (`open` or the `.desktop` Exec line).
fn launch_app(s: &App, key: &str) {
    let c = core(s);
    let Some(path) = c.catalog.get(key).and_then(|i| i.target.clone()) else {
        eprintln!("rycast: no app `{key}`");
        return;
    };
    let apps = c.os.apps.clone();
    let spawned = rune::task::spawn("rycast-launch", move || {
        if let Err(e) = apps.launch(&path) {
            eprintln!("rycast: can't open {}: {e}", path.display());
        }
    });
    if let Err(e) = spawned {
        eprintln!("rycast: {e}");
    }
}

/// Shows the app in the file manager.
pub fn reveal(s: &App, key: &str) {
    let c = core(s);
    if let Some(path) = c.catalog.get(key).and_then(|i| i.target.clone()) {
        let apps = c.os.apps.clone();
        rune::task::spawn("rycast-reveal", move || {
            if let Err(e) = apps.reveal(&path) {
                eprintln!("rycast: {e}");
            }
        })
        .ok();
    }
}
