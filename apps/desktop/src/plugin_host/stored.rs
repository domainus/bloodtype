//! Plugins' `Store` data changed outside Rycast (Quick AI, or the user, editing
//! `plugins/<id>/store.json`): a watcher thread notices, and the plugin is loaded again over the
//! new data, so what it published (snippet rows, text triggers) follows without a restart.
//!
//! Rycast's own writes land on disk a moment after `Store.Set`, and the watcher sees those too.
//! [`PluginShared`](super::services::PluginShared) remembers what it wrote (see
//! [`Outside`](super::services::Outside)), so only someone else's change reloads a plugin.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::Value as Json;

use super::engines::EngineEvent;
use super::services::Outside;
use super::{render, state, Ask};
use crate::App;
use crate::launcher::views::Source;
use crate::shell::core::{core, Inbox, Msg};

/// How often the watcher looks (the theme folder's pace).
const WATCH_EVERY: Duration = Duration::from_millis(500);

/// One plugin's store file as it is on disk now.
pub struct Changed {
    pub plugin: String,
    /// The file's bytes, which tell Rycast's own writes from anyone else's.
    pub bytes: Vec<u8>,
    pub data: BTreeMap<String, Json>,
}

/// Starts the watcher (once the window exists, so its messages wake it).
pub fn watch(s: &App) {
    let (dir, inbox) = (core(s).store.scope("plugins").dir().to_path_buf(), core(s).inbox.clone());
    let spawned = std::thread::Builder::new().name("rycast-plugin-store".into()).spawn(move || watcher(&dir, &inbox));
    if let Err(e) = spawned {
        eprintln!("rycast: plugin store watcher: {e}");
    }
}

fn watcher(dir: &Path, inbox: &Inbox) {
    let mut seen = stamp(dir);
    loop {
        std::thread::sleep(WATCH_EVERY);
        let now = stamp(dir);
        for (plugin, (path, len, modified)) in &now {
            if seen.get(plugin).is_some_and(|(_, l, m)| l == len && m == modified) {
                continue;
            }
            let Ok(bytes) = std::fs::read(path) else { continue };
            // A file caught half-written, or broken by hand, waits for the next good save.
            let Ok(data) = serde_json::from_slice(&bytes) else { continue };
            inbox.send(Msg::Engine(EngineEvent::Stored(Changed { plugin: plugin.clone(), bytes, data })));
        }
        seen = now;
    }
}

/// Each plugin's store file, size and modified time.
fn stamp(dir: &Path) -> BTreeMap<String, (PathBuf, u64, Option<SystemTime>)> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path().join("store.json");
            let meta = path.metadata().ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), (path, meta.len(), meta.modified().ok())))
        })
        .collect()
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
