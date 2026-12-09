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
        ActionId::App(_) | ActionId::PluginCommand { .. } | ActionId::PluginItem { .. } => core(s).catalog.get(&action.to_string()).is_some(),
    }
}

/// Runs `action`. `query` is what the search field held when a launcher row was picked (it
/// steers frecency), `None` from a hotkey or the CLI. Refuses an id nothing answers to.
/// `argument` is the text typed after an item's or command's keyword ("gh rycast"), for one that
/// takes text; any other action refuses it.
pub fn run(s: &mut App, action: &ActionId, query: Option<&str>, argument: Option<&str>, tx: &mut Tx) -> Result<(), String> {
    if !exists(s, action) {
        return Err(format!("no action `{action}`"));
    }
    let key = action.to_string();
    if argument.is_some() && core(s).catalog.get(&key).is_none_or(|i| i.argument.is_none()) {
        return Err(format!("`{action}` takes no text"));
    }
    if core(s).catalog.get(&key).is_some() {
        let c = core_mut(s);
        c.catalog.visit(&key, query.filter(|q| !q.trim().is_empty()), rycast_platform::wall_ms());
        crate::shell::core::save_catalog(c);
    }
    match action {
        ActionId::Summon => crate::launcher::view::dispatch(s, crate::launcher::Event::Summon, tx),
        ActionId::Command(id) => {
            if let Some(run) = s.kernel.commands.get(id).map(|c| c.run) {
                run(s, tx);
            }
        }
        ActionId::App(_) => launch_app(s, &key),
        ActionId::PluginCommand { plugin, id } => crate::plugin_host::run_command(s, plugin, id, argument, tx),
        ActionId::PluginItem { plugin, group, item } => crate::plugin_host::run_item(s, plugin, group, item, argument),
        ActionId::Fallback { plugin, fallback } => crate::plugin_host::run_fallback(s, plugin, fallback, query.unwrap_or_default()),
        ActionId::File(path) => tx.open_path(path).map_err(|e| format!("can't open {}: {e:?}", path.display()))?,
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
