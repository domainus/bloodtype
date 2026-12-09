//! Runs an action by id: what a picked launcher row, a hotkey, or a plugin's navigation asks
//! for. Ids are the catalog's keys (`app:…`, `cmd:…`, `plugin:…`, `item:…`) plus a few shell
//! actions (`launcher.summon`, `settings.open`).

use rune::Tx;

use crate::App;
use crate::shell::core::{core, core_mut};

/// Summons the launcher.
pub const SUMMON: &str = "launcher.summon";

/// Whether `action` names something that can run now.
pub fn exists(s: &App, action: &str) -> bool {
    action == SUMMON
        || core(s).catalog.get(action).is_some()
        || action.strip_prefix("cmd:").is_some_and(|id| s.kernel.commands.get(id).is_some())
        || (action.starts_with("fallback:") && crate::plugin_host::fallbacks(s).iter().any(|f| f.key == action))
}

/// Runs `action`. `query` is what the search field held when a launcher row was picked (it
/// steers frecency), `None` from a hotkey or the CLI. Refuses an id nothing answers to.
/// `argument` is the text typed after an item's keyword ("gh rycast"), for an `item:` that takes
/// one; any other action refuses it.
pub fn run(s: &mut App, action: &str, query: Option<&str>, argument: Option<&str>, tx: &mut Tx) -> Result<(), String> {
    if !exists(s, action) {
        return Err(format!("no action `{action}`"));
    }
    if argument.is_some() && core(s).catalog.get(action).is_none_or(|i| i.argument.is_none()) {
        return Err(format!("`{action}` takes no text"));
    }
    if action == SUMMON {
        crate::launcher::view::dispatch(s, crate::launcher::Event::Summon, tx);
        return Ok(());
    }
    if core(s).catalog.get(action).is_some() {
        let c = core_mut(s);
        c.catalog.visit(action, query.filter(|q| !q.trim().is_empty()), rycast_platform::wall_ms());
        crate::shell::core::save_catalog(c);
    }
    if let Some(id) = action.strip_prefix("cmd:") {
        if let Some(run) = s.kernel.commands.get(id).map(|c| c.run) {
            run(s, tx);
        }
    } else if action.starts_with("app:") {
        launch_app(s, action);
    } else if let Some(id) = action.strip_prefix("plugin:") {
        crate::plugin_host::run_command(s, id, tx);
    } else if let Some(rest) = action.strip_prefix("item:") {
        crate::plugin_host::run_item(s, rest, argument);
    } else if let Some(rest) = action.strip_prefix("fallback:") {
        crate::plugin_host::run_fallback(s, rest, query.unwrap_or_default());
    } else {
        return Err(format!("no action `{action}`"));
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
