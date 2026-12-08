//! Runs an action by id: what a picked launcher row, a hotkey, or a plugin's navigation asks
//! for. Ids are the catalog's keys (`app:…`, `cmd:…`, `plugin:…`, `item:…`) plus a few shell
//! actions (`launcher.summon`, `settings.open`).

use rune::Tx;

use crate::App;
use crate::shell::core::{core, core_mut};

/// Summons the launcher.
pub const SUMMON: &str = "launcher.summon";

/// Runs `action`. `query` is what the search field held when a launcher row was picked (it
/// steers frecency), `None` from a hotkey.
pub fn run(s: &mut App, action: &str, query: Option<&str>, tx: &mut Tx) {
    if action == SUMMON {
        crate::launcher::view::dispatch(s, crate::launcher::Event::Summon, tx);
        return;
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
        crate::plugin_host::run_item(s, rest, tx);
    } else if let Some(rest) = action.strip_prefix("fallback:") {
        crate::plugin_host::run_fallback(s, rest, query.unwrap_or_default(), tx);
    } else {
        eprintln!("rycast: no action `{action}`");
    }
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
