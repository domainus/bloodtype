//! Launching a plugin command: its arguments filled from what the launch carries (typed text,
//! named values, a dropdown's first choice), the launcher's fields when some are missing and
//! whoever started it is at the launcher, then `run(props)` with `LaunchProps`. A command added
//! by `AddView` opens its view with the launch's `context` as props.

use std::collections::BTreeMap;

use rune::Tx;
use rycast_plugin_runtime::{ArgumentInfo, ArgumentKind, CommandInfo, Data, Target};
use serde_json::Value as Json;

use super::{Purpose, invoke, push, state};
use crate::App;
use crate::shell::actions::{ActionId, Launch};

/// What a launch's values make of a command's arguments.
enum Filled {
    /// Every value, by name.
    Ready(BTreeMap<String, String>),
    /// This required argument has no value.
    Missing(String),
}

fn fill(specs: &[ArgumentInfo], launch: &Launch) -> Result<Filled, String> {
    if let Some(unknown) = launch.arguments.keys().find(|k| !specs.iter().any(|a| &a.name == *k)) {
        return Err(format!("no argument `{unknown}`"));
    }
    let mut text = launch.text.clone();
    let mut out = BTreeMap::new();
    for a in specs {
        let given = launch.arguments.get(&a.name).cloned();
        let value = match &a.kind {
            ArgumentKind::Dropdown(choices) => match given {
                Some(v) if choices.iter().any(|(_, value)| *value == v) => v,
                Some(v) => return Err(format!("`{v}` isn't one of `{}`'s choices", a.name)),
                None => choices.first().map(|(_, v)| v.clone()).unwrap_or_default(),
            },
            ArgumentKind::Text => given.or_else(|| text.take()).unwrap_or_default(),
            ArgumentKind::Password => given.unwrap_or_default(),
        };
        if a.required && value.trim().is_empty() {
            return Ok(Filled::Missing(a.name.clone()));
        }
        out.insert(a.name.clone(), value);
    }
    Ok(Filled::Ready(out))
}

fn command(s: &App, id: &str) -> Option<CommandInfo> {
    state(s).snapshots.iter().flat_map(|p| &p.commands).find(|c| c.id == id).cloned()
}

/// Runs plugin command `id` (`plugin.local`).
pub fn run_command(s: &mut App, plugin: &str, id: &str, launch: Launch, tx: &mut Tx) -> Result<(), String> {
    let info = command(s, id).ok_or_else(|| format!("no command `{id}`"))?;
    if let Some(view) = &info.opens_view {
        push(s, plugin, view, launch.context.unwrap_or(Json::Null), tx);
        return Ok(());
    }
    // From the launcher or a hotkey, a command with arguments shows its fields unless the
    // launch already filled them (Raycast does the same).
    let nothing_given = launch.text.is_none() && launch.arguments.is_empty();
    let ask = launch.how.can_ask() && !info.arguments.is_empty();
    let values = match fill(&info.arguments, &launch)? {
        Filled::Ready(_) if ask && nothing_given => return open(s, info, launch, tx),
        Filled::Ready(v) => v,
        Filled::Missing(_) if ask => return open(s, info, launch, tx),
        Filled::Missing(name) => return Err(format!("`{id}` needs its `{name}` argument")),
    };
    let props = Data::Map(
        [
            ("arguments".to_owned(), Data::Map(values.into_iter().map(|(k, v)| (k, Data::String(v))).collect())),
            ("launchType".to_owned(), Data::String(launch.how.name().to_owned())),
            ("context".to_owned(), launch.context.as_ref().map_or(Data::Nil, Data::from_json)),
        ]
        .into_iter()
        .collect(),
    );
    let plugin = plugin.to_owned();
    invoke(s, &plugin, Target::Command(id.to_owned()), vec![props], Purpose::Root { plugin: plugin.clone() });
    Ok(())
}

fn open(s: &mut App, info: CommandInfo, launch: Launch, tx: &mut Tx) -> Result<(), String> {
    let action = ActionId::plugin_command(&info.id);
    crate::launcher::arguments::open(s, action, info, launch, tx);
    Ok(())
}

/// Command `action`, when it runs with arguments to fill (the launcher shows them inline).
pub fn arguments_of(s: &App, action: &ActionId) -> Option<CommandInfo> {
    let ActionId::PluginCommand { id, .. } = action else { return None };
    command(s, id).filter(|info| !info.arguments.is_empty() && info.opens_view.is_none())
}

/// Whether any plugin command takes arguments: root search looks for them only then.
pub fn any_arguments(s: &App) -> bool {
    state(s).snapshots.iter().flat_map(|p| &p.commands).any(|c| !c.arguments.is_empty())
}
