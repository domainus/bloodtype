//! Turning plugins off and on, and uninstalling the user's own (Ryan, Dec 15: a one-shot plugin
//! you don't like shouldn't stay forever). After Raycast's root-search actions "Disable
//! Command" and "Uninstall Extension" and its Extensions settings.
//!
//! - **Disable** works on any plugin, built-in or the user's: an off plugin isn't loaded at all,
//!   so its commands, items, fallbacks, background tasks, text triggers and calculator sets go
//!   with it. Its files and data stay. The set of off plugins is the store document
//!   [`DISABLED`]; Settings → Extensions and `rycast plugins enable` turn one back on.
//! - **Uninstall** is only for the user's plugins (Quick AI's, `saved-commands`, any folder in
//!   `<config>/plugins`): built-in plugins are part of Rycast (Ryan, Dec 9: read-only). It
//!   deletes the folder, the plugin's `Store` data, preferences, permission answers, and the
//!   hotkeys, aliases and Favorites of its commands. Keychain secrets stay (the OS keychain is
//!   the user's to clear). From the launcher it asks first, with an alert.

use std::collections::BTreeSet;

use rune::Tx;
use rycast_control::proto::{ErrorCode, PluginOrigin, Reply};
use rycast_store::Doc;

use super::{state, state_mut};
use crate::App;
use crate::shell::core::{core, core_mut};

/// The ids of the plugins that are off, built-in or the user's.
pub const DISABLED: Doc<BTreeSet<String>> = Doc::new("disabled-plugins");

/// An installed plugin that is off: what Settings and `rycast plugins` list for it, since it has
/// no snapshot.
#[derive(Clone, Debug)]
pub struct Off {
    pub id: String,
    pub name: String,
    pub origin: PluginOrigin,
}

/// Whether `id` is a plugin Rycast knows: loaded, off, built-in, or a folder of the user's.
fn installed(s: &App, id: &str) -> bool {
    let st = state(s);
    st.builtin.contains(id) || st.off.iter().any(|o| o.id == id) || st.snapshots.iter().any(|p| p.plugin == id) || user_dir(s, id).is_some()
}

/// The user plugin `id`'s folder, if it has one.
fn user_dir(s: &App, id: &str) -> Option<std::path::PathBuf> {
    let dir = core(s).paths.user_plugins().join(id);
    (super::authoring::valid_id(id) && dir.is_dir()).then_some(dir)
}

/// A plugin's name, loaded or off.
pub fn name(s: &App, id: &str) -> String {
    match state(s).off.iter().find(|o| o.id == id) {
        Some(off) => off.name.clone(),
        None => super::name(s, id),
    }
}

/// Turns plugin `id` off or on, saves that, and reloads.
pub fn set_enabled(s: &mut App, id: &str, on: bool) -> Reply {
    if !installed(s, id) {
        return Reply::error(ErrorCode::NotFound, format!("no plugin `{id}` (rycast plugins lists them)"));
    }
    let name = name(s, id);
    let store = core(s).store.clone();
    let mut off = store.read(&DISABLED);
    let changed = if on { off.remove(id) } else { off.insert(id.to_owned()) };
    if !changed {
        return Reply::unchanged(format!("{name} is already {}", if on { "on" } else { "off" }));
    }
    store.write(&DISABLED, &off);
    super::reload(s);
    super::sync_now(s);
    Reply::done(if on { format!("Enabled {name}") } else { format!("Disabled {name}") })
}

/// Uninstalls the user plugin `id`: its folder, data, preferences, grants, and its commands'
/// hotkeys, aliases and Favorites; then reloads.
pub fn uninstall(s: &mut App, id: &str) -> Reply {
    if state(s).builtin.contains(id) {
        return Reply::error(ErrorCode::Invalid, format!("`{id}` is a built-in plugin: built-in plugins can't be uninstalled (rycast plugins disable {id} turns it off)"));
    }
    let Some(dir) = user_dir(s, id) else {
        return Reply::error(ErrorCode::NotFound, format!("no user plugin `{id}` (rycast plugins lists them)"));
    };
    let name = name(s, id);
    // Pending `Store` writes land first, so none recreates the folder after it's gone.
    if let Some(shared) = &state(s).shared {
        let mut sh = shared.borrow_mut();
        sh.forget_data();
        sh.forget_plugin(id);
    }
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        return Reply::error(ErrorCode::Failed, format!("deleting {id}: {e}"));
    }
    let data = core(s).store.scope("plugins").scope(id).dir().to_path_buf();
    if data.exists()
        && let Err(e) = std::fs::remove_dir_all(&data)
    {
        eprintln!("rycast: uninstalling {id}: can't delete its data at {}: {e}", data.display());
    }
    let store = core(s).store.clone();
    let mut off = store.read(&DISABLED);
    if off.remove(id) {
        store.write(&DISABLED, &off);
    }
    let st = state_mut(s);
    if st.grants.0.remove(id).is_some() {
        let grants = st.grants.clone();
        store.write(&super::gate::GRANTS, &grants);
    }
    forget_commands(s, id);
    super::reload(s);
    super::sync_now(s);
    Reply::done(format!("Uninstalled {name}"))
}

/// Drops the hotkeys, aliases and Favorites of plugin `id`'s commands and items.
fn forget_commands(s: &mut App, id: &str) {
    let ours = |key: &str| key.strip_prefix("plugin:").or_else(|| key.strip_prefix("fallback:")).is_some_and(|k| k.split_once('.').is_some_and(|(p, _)| p == id)) || key.strip_prefix("item:").is_some_and(|k| k.split_once('/').is_some_and(|(p, _)| p == id));
    let bound: Vec<String> = s.kernel.hotkeys.overrides().keys().filter(|k| ours(k)).cloned().collect();
    for action in bound {
        if let Err(e) = crate::shell::hotkeys::bind(s, &action, None) {
            eprintln!("rycast: uninstalling {id}: can't clear {action}'s hotkey: {e}");
        }
    }
    let c = core_mut(s);
    let aliased: Vec<String> = c.catalog.aliases().iter().map(|(k, _)| k).filter(|k| ours(k)).map(str::to_owned).collect();
    let favorites: Vec<String> = c.catalog.favorites().iter().filter(|k| ours(k)).map(str::to_owned).collect();
    if aliased.is_empty() && favorites.is_empty() {
        return;
    }
    for key in aliased {
        c.catalog.set_alias(&key, "");
    }
    for key in favorites {
        c.catalog.favorites_mut().remove(&key);
    }
    crate::shell::core::save_catalog(c);
}

/// ⌘K "Uninstall Plugin…": asks first, with the plugin's name and icon, then uninstalls.
pub fn ask_uninstall(s: &mut App, id: &str, tx: &mut Tx) {
    let alert = super::alert::Alert::uninstall(name(s, id), super::icon(s, id), id.to_owned());
    super::alert::ask(s, alert, tx);
}

/// What the launcher toasts after turning a plugin off, or the reply's own words otherwise.
pub fn toast(s: &mut App, reply: Reply, disabled: bool) {
    let message = match reply {
        Reply::Done { message } if disabled => format!("{message}. Turn it back on in Settings → Extensions"),
        Reply::Done { message } | Reply::Unchanged { message } | Reply::Error { message, .. } => message,
        _ => return,
    };
    super::toast(s, message);
}
