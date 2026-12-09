//! macOS apps: `.app` bundles in Tinycast's default scopes
//! (`Tinycast/Features/Launcher/Model/SearchScopes.swift`), one subfolder deep, plus the
//! embedded-app folders Xcode uses. Names follow Finder's rule (the file name without `.app`);
//! the bundle's display name, when it differs, ranks as an alternate title.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::apps::{AppRecord, AppSource};
use crate::{Env, OsResult, process};

/// Tinycast's defaults, in its order (the scan keeps the first copy of a bundle id).
const SCOPES: &[&str] = &[
    "/Applications",
    "/Applications/Utilities",
    "/System/Applications",
    "/System/Applications/Utilities",
    "/System/Library/CoreServices/Applications",
    "/System/Volumes/Preboot/Cryptexes/App/System/Applications",
    "/System/Library/CoreServices/Finder.app",
    "~/Applications",
];

const EMBEDDED: &[&str] = &["Contents/Applications", "Contents/Developer/Applications"];

pub struct Bundles {
    pub env: Arc<Env>,
}

impl AppSource for Bundles {
    fn scan(&self) -> Vec<AppRecord> {
        let mut bundles = Vec::new();
        for scope in SCOPES {
            let path = match (scope.strip_prefix("~/"), &self.env.home) {
                (Some(rest), Some(home)) => home.join(rest),
                (Some(_), None) => continue,
                (None, _) => PathBuf::from(scope),
            };
            if is_app(&path) {
                with_embedded(&path, &mut bundles);
            } else {
                walk(&path, 1, &mut bundles);
            }
        }
        let mut seen = std::collections::HashSet::new();
        bundles.retain(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())));
        crate::apps::finish(bundles.iter().filter_map(|p| record(p)).collect())
    }

    fn launch(&self, path: &Path) -> OsResult<()> {
        process::run_ok("open", &[&path.to_string_lossy()]).map(drop)
    }

    fn open_with(&self, app: &Path, target: &str) -> OsResult<()> {
        process::run_ok("open", &["-a", &app.to_string_lossy(), target]).map(drop)
    }

    fn reveal(&self, path: &Path) -> OsResult<()> {
        process::run_ok("open", &["-R", &path.to_string_lossy()]).map(drop)
    }
}

fn is_app(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "app") && path.is_dir()
}

fn with_embedded(app: &Path, out: &mut Vec<PathBuf>) {
    out.push(app.to_owned());
    for sub in EMBEDDED {
        walk(&app.join(sub), 0, out);
    }
}

/// Every `.app` directly in `dir`, and in its subfolders `depth` levels down. An `.app` is never
/// descended into except for its embedded-app folders.
fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if hidden || !path.is_dir() {
            continue;
        }
        if is_app(&path) {
            with_embedded(&path, out);
        } else if depth > 0 {
            walk(&path, depth - 1, out);
        }
    }
}

fn record(path: &Path) -> Option<AppRecord> {
    let file_name = path.file_name()?.to_string_lossy();
    let name = file_name.strip_suffix(".app").unwrap_or(&file_name).to_owned();
    let info: Option<plist::Dictionary> = plist::Value::from_file(path.join("Contents/Info.plist")).ok().and_then(plist::Value::into_dictionary);
    let get = |k: &str| info.as_ref().and_then(|d| d.get(k)).and_then(|v| v.as_string()).map(str::to_owned);
    let mut alternate_names = Vec::new();
    for key in ["CFBundleDisplayName", "CFBundleName"] {
        if let Some(n) = get(key).filter(|n| !n.is_empty() && *n != name && !alternate_names.contains(n)) {
            alternate_names.push(n);
        }
    }
    Some(AppRecord {
        path: path.to_owned(),
        name,
        alternate_names,
        keywords: Vec::new(),
        id: get("CFBundleIdentifier"),
        version: get("CFBundleShortVersionString"),
    })
}
