//! Plugins' `Store` data changed outside Rycast (Quick AI, or the user, editing
//! `plugins/<id>/store.json`): the OS reports the change ([`rycast_os::watch`]), and the plugin is loaded again over the
//! new data, so what it published (snippet rows, text triggers) follows without a restart.
//!
//! Rycast's own writes land on disk a moment after `Store.Set`, and the watcher sees those too.
//! [`PluginShared`](super::services::PluginShared) remembers what it wrote (see
//! [`Outside`](super::services::Outside)), so only someone else's change reloads a plugin.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value as Json;

use super::engines::EngineEvent;
use super::services::Outside;
use super::{render, state, state_mut, Ask};
use crate::App;
use crate::launcher::views::Source;
use crate::shell::core::{core, Inbox, Msg};

/// One plugin's store file as it is on disk now.
pub struct Changed {
    pub plugin: String,
    /// The file's bytes, which tell Rycast's own writes from anyone else's.
    pub bytes: Vec<u8>,
    pub data: BTreeMap<String, Json>,
}

/// Starts the watch on `<data>/plugins` (once the window exists, so its messages wake it). The OS
/// reports changes; nothing polls.
pub fn watch(s: &mut App) {
    let (dir, inbox) = (core(s).store.scope("plugins").dir().to_path_buf(), core(s).inbox.clone());
    match rycast_os::watch::folder(&dir, true, move |paths| changed(&paths, &inbox)) {
        Ok(w) => state_mut(s).store_watch = Some(w),
        Err(e) => eprintln!("rycast: can't watch plugins' store files: {e}"),
    }
}

/// On the watcher's thread: reads each store file named in a batch of changes and hands it to
/// the UI thread.
fn changed(paths: &[PathBuf], inbox: &Inbox) {
    let mut seen: Vec<&PathBuf> = Vec::new();
    for path in paths.iter().filter(|p| p.file_name().is_some_and(|n| n == "store.json")) {
        if seen.contains(&path) {
            continue;
        }
        seen.push(path);
        let Some(plugin) = path.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()) else { continue };
        let Ok(bytes) = std::fs::read(path) else { continue };
        // A file broken by hand waits for the next good save.
        let Ok(data) = serde_json::from_slice(&bytes) else { continue };
        inbox.send(Msg::Engine(EngineEvent::Stored(Changed { plugin, bytes, data })));
    }
}

/// The watcher saw a store file change: if someone else changed it, reload that plugin over it.
pub fn landed(s: &mut App, changed: Changed) {
    let Some(shared) = state(s).shared.clone() else { return };
    let outside = shared.borrow_mut().outside(&changed.plugin, &changed.bytes, changed.data);
    if outside != Outside::Changed {
        return;
    }
    let Some(source) = s.plugins.source(&changed.plugin).cloned() else { return };
    eprintln!("rycast: {}'s store changed outside Rycast; reloading it", changed.plugin);
    s.plugins.load(source);
    super::sync_now(s);
    // A view of that plugin on screen shows the new data too.
    let showing = s.launcher.stack.last().is_some_and(|f| matches!(&f.source, Source::Plugin { plugin, .. } if *plugin == changed.plugin));
    if showing {
        render(s, Ask::Render);
    }
}
