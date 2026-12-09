//! Linux apps: every `.desktop` file under `<data dir>/applications/` (XDG Desktop Entry spec),
//! the user's data dir first so a user override hides the system entry with the same id.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::apps::{AppRecord, AppSource};
use crate::{Env, OsError, OsResult, process};

pub struct DesktopApps {
    pub env: Arc<Env>,
}

impl AppSource for DesktopApps {
    fn scan(&self) -> Vec<AppRecord> {
        let mut seen_ids = HashSet::new();
        let mut found = Vec::new();
        for dir in &self.env.data_dirs {
            let root = dir.join("applications");
            let mut files = Vec::new();
            collect(&root, &root, 0, &mut files);
            files.sort();
            for (id, path) in files {
                // A desktop file id seen in an earlier (higher-priority) dir shadows this one, even
                // when the earlier one is hidden.
                if !seen_ids.insert(id.clone()) {
                    continue;
                }
                if let Some(app) = parse(&path, &id, &self.env.desktops) {
                    found.push(app);
                }
            }
        }
        crate::apps::finish(found)
    }

    fn launch(&self, path: &Path) -> OsResult<()> {
        start(path, None)
    }

    fn open_with(&self, app: &Path, target: &str) -> OsResult<()> {
        start(app, Some(target))
    }

    fn reveal(&self, path: &Path) -> OsResult<()> {
        let dir = path.parent().unwrap_or(path).display().to_string();
        process::spawn_detached("xdg-open", &[dir])
    }
}

/// Starts the app a desktop file describes, handing it `file` (a path or URL) when given: in
/// place of its Exec line's `%f`/`%F`/`%u`/`%U`, or after the arguments when it has none.
fn start(path: &Path, file: Option<&str>) -> OsResult<()> {
    let text = std::fs::read_to_string(path)?;
    let entry = Entry::parse(&text);
    let exec = entry.get("Exec").ok_or_else(|| OsError::Failed(format!("{} has no Exec line", path.display())))?;
    let mut argv = split_exec(exec, file);
    if argv.is_empty() {
        return Err(OsError::Failed(format!("{} has an empty Exec line", path.display())));
    }
    if entry.get("Terminal") == Some("true") {
        argv.splice(0..0, ["x-terminal-emulator".to_owned(), "-e".to_owned()]);
    }
    let program = argv.remove(0);
    process::spawn_detached(&program, &argv)
}

/// Every `*.desktop` under `dir`, with its desktop file id (`kde/foo.desktop` → `kde-foo.desktop`).
fn collect(root: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    if depth > 3 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        if path.is_dir() {
            collect(root, &path, depth + 1, out);
        } else if path.extension().is_some_and(|x| x == "desktop") {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('/', "-");
            out.push((rel, path));
        }
    }
}

/// The `[Desktop Entry]` group's keys (unlocalized).
struct Entry<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Entry<'a> {
    fn parse(text: &'a str) -> Self {
        let mut keys = Vec::new();
        let mut in_entry = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
            } else if in_entry && let Some((k, v)) = line.split_once('=') {
                keys.push((k.trim(), v.trim()));
            }
        }
        Self(keys)
    }

    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    fn list(&self, key: &str) -> Vec<String> {
        self.get(key).map(|v| v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()).unwrap_or_default()
    }
}

fn parse(path: &Path, id: &str, desktops: &[String]) -> Option<AppRecord> {
    let text = std::fs::read_to_string(path).ok()?;
    let e = Entry::parse(&text);
    if e.get("Type") != Some("Application") || e.get("NoDisplay") == Some("true") || e.get("Hidden") == Some("true") {
        return None;
    }
    let only = e.list("OnlyShowIn");
    if !only.is_empty() && !only.iter().any(|d| desktops.contains(d)) {
        return None;
    }
    if e.list("NotShowIn").iter().any(|d| desktops.contains(d)) {
        return None;
    }
    e.get("Exec")?;
    let name = e.get("Name")?.to_owned();
    let mut alternate_names = Vec::new();
    if let Some(generic) = e.get("GenericName").filter(|g| *g != name) {
        alternate_names.push(generic.to_owned());
    }
    Some(AppRecord {
        path: path.to_owned(),
        name,
        alternate_names,
        keywords: e.list("Keywords"),
        id: Some(id.trim_end_matches(".desktop").to_owned()),
        version: None,
    })
}

/// Splits an `Exec` value into argv: quoting per the spec, field codes (`%f`, `%U`, …) dropped,
/// `%%` kept as `%`.
fn split_exec(exec: &str, file: Option<&str>) -> Vec<String> {
    let mut args = Vec::new();
    let mut handed = false;
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = exec.chars().peekable();
    let mut started = false;
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if quoted => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ' ' | '\t' if !quoted => {
                if started {
                    args.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            '%' => match chars.next() {
                Some('%') => {
                    cur.push('%');
                    started = true;
                }
                Some('f' | 'F' | 'u' | 'U') if let Some(f) = file.filter(|_| !handed) => {
                    cur.push_str(f);
                    started = true;
                    handed = true;
                }
                _ => {}
            },
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(cur);
    }
    args.retain(|a| !a.is_empty());
    if let Some(f) = file.filter(|_| !handed) {
        args.push(f.to_owned());
    }
    args
}
