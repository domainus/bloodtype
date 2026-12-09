//! Installed apps: discovery and launching.
//!
//! Discovery follows Tinycast's folder walk (`Tinycast/Features/Launcher/Model/SearchScopes.swift`,
//! `Tinycast/Features/Launcher/Service/AppIndex.swift`): a fixed list of scopes, one subfolder
//! deep, re-run in the background each time the launcher opens. It is a plain directory read,
//! cheap enough to repeat, and never asks a system index (Spotlight, LaunchServices) that can lag
//! behind an install.

use std::path::PathBuf;

use crate::OsResult;

/// One installed app, as its platform describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppRecord {
    /// The bundle (`/Applications/Safari.app`) or the `.desktop` file. The icon comes from it.
    pub path: PathBuf,
    /// What the launcher lists (Finder's rule on macOS: the file name, without `.app`).
    pub name: String,
    /// Other names that rank like the title (a display name that differs, a generic name).
    pub alternate_names: Vec<String>,
    /// Names that find it but never rank it (`Keywords=` in a `.desktop` file).
    pub keywords: Vec<String>,
    /// The stable identity usage and hotkeys key on: the bundle id, or the desktop file id.
    pub id: Option<String>,
    /// A version string, shown only to tell two copies of one app apart.
    pub version: Option<String>,
}

impl AppRecord {
    /// What tells this app apart from every other: its id, or its path when it has none.
    pub fn ident(&self) -> String {
        match &self.id {
            Some(id) => id.clone(),
            None => self.path.display().to_string(),
        }
    }
}

/// A platform's app discovery and launching.
pub trait AppSource: Send + Sync {
    /// Every app in the platform's scopes, deduplicated by id (the first scope wins), sorted by
    /// name. Blocking: a directory walk.
    fn scan(&self) -> Vec<AppRecord>;
    /// Opens (or brings forward) the app.
    fn launch(&self, path: &std::path::Path) -> OsResult<()>;
    /// Opens `target` (a URL, file or folder) in the app at `app`.
    fn open_with(&self, app: &std::path::Path, target: &str) -> OsResult<()>;
    /// Shows the app in the file manager.
    fn reveal(&self, path: &std::path::Path) -> OsResult<()>;
}

/// Sorts by name (case-insensitive), then path, and drops repeated ids after the first.
pub(crate) fn finish(mut found: Vec<AppRecord>) -> Vec<AppRecord> {
    let mut seen = std::collections::HashSet::new();
    found.retain(|a| a.id.as_ref().is_none_or(|id| seen.insert(id.clone())));
    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
    found
}
