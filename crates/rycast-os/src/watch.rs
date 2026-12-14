//! Watching a folder for changes the user (or Quick AI) makes by hand: theme files, plugins'
//! store files. The OS reports them (FSEvents on macOS, inotify on Linux), so nothing polls and an
//! idle Rycast does no work, as Tinycast's `SnippetsStore` watches its folder with
//! `DispatchSource.makeFileSystemObjectSource` (`Tinycast/Features/Snippets/Model/SnippetsStore.swift`).

use std::path::{Path, PathBuf};

use notify::{RecursiveMode, Watcher};

/// A running watch; dropping it stops it.
pub struct FolderWatch(#[allow(dead_code)] notify::RecommendedWatcher);

/// Calls `on_change` (on the watcher's own thread) with the paths of each batch of changes in
/// `dir`, and in its subfolders when `recursive`. Creates `dir` if it is missing, so a folder
/// that appears later is still watched.
pub fn folder(dir: &Path, recursive: bool, mut on_change: impl FnMut(Vec<PathBuf>) + Send + 'static) -> std::io::Result<FolderWatch> {
    std::fs::create_dir_all(dir)?;
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event {
            // Reads alone change nothing.
            if !matches!(event.kind, notify::EventKind::Access(_)) && !event.paths.is_empty() {
                on_change(event.paths);
            }
        }
    })
    .map_err(std::io::Error::other)?;
    let mode = if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
    watcher.watch(dir, mode).map_err(std::io::Error::other)?;
    Ok(FolderWatch(watcher))
}
