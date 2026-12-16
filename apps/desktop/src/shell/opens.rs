//! The one door for opening anything outside Rycast: a link, a file or folder, an app, Open With,
//! a reveal in the file manager. In a run that only looks at the app (Rune's tooling flags such as
//! `--snap`, `--script` or `--video`, a `rycast preview` child, or `RYCAST_OPENS` set) an open is
//! recorded instead of performed, so checking a change never opens the person's browser, Finder or
//! apps. Each record is a `rycast: open (recorded) …` line on stderr and, with `RYCAST_OPENS=FILE`,
//! one JSON line in that file. After anomalyco/opencode packages/desktop `crates/harness-log`.
//!
//! Calling `Tx::open_url` / `open_path` / `reveal_path` or `rycast_os::process::open` anywhere else
//! is refused by `clippy.toml` and `scripts/guardrails/external-open.mjs`. App launches, Open With
//! and reveals go through [`apps`], which wraps the OS engine once at startup, so their callers
//! need nothing.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use rune::Tx;
use rycast_os::apps::{AppRecord, AppSource};
use rycast_os::OsResult;

/// Whether opens happen or are recorded, decided once per process.
enum Doors {
    Live,
    Recorded { log: Option<PathBuf> },
}

fn doors() -> &'static Doors {
    static DOORS: OnceLock<Doors> = OnceLock::new();
    DOORS.get_or_init(|| {
        let log = rycast_platform::opens_log();
        let looking = std::env::args().skip(1).any(|a| a.starts_with("--")) || rycast_platform::preview_spec().is_some();
        if looking || log.is_some() { Doors::Recorded { log } } else { Doors::Live }
    })
}

/// What was opened, for the record.
#[derive(Clone, Copy)]
enum Kind {
    Url,
    Path,
    Reveal,
    App,
    OpenWith,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Url => "url",
            Kind::Path => "path",
            Kind::Reveal => "reveal",
            Kind::App => "app",
            Kind::OpenWith => "open-with",
        }
    }
}

/// Records the open when this run records; `true` when it did (the caller then opens nothing).
fn recorded(kind: Kind, target: &str, app: Option<&Path>) -> bool {
    let Doors::Recorded { log } = doors() else { return false };
    let with = app.map(|a| format!(" with {}", a.display())).unwrap_or_default();
    eprintln!("rycast: open (recorded) {} {target}{with}", kind.name());
    if let Some(log) = log {
        let line = serde_json::json!({ "kind": kind.name(), "target": target, "app": app.map(|a| a.display().to_string()), "ms": rycast_platform::wall_ms() });
        let wrote = std::fs::OpenOptions::new().create(true).append(true).open(log).and_then(|mut f| writeln!(f, "{line}"));
        if let Err(e) = wrote {
            eprintln!("rycast: can't record an open in {}: {e}", log.display());
        }
    }
    true
}

/// Opens a web or mail link in its default app.
#[allow(clippy::disallowed_methods)] // The door itself.
pub fn url(tx: &mut Tx, url: &str) -> Result<(), rune::OpenUrlError> {
    if recorded(Kind::Url, url, None) {
        return Ok(());
    }
    tx.open_url(url)
}

/// Opens a file or folder in its default app.
#[allow(clippy::disallowed_methods)] // The door itself.
pub fn path(tx: &mut Tx, path: &Path) -> Result<(), rune::OpenPathError> {
    if recorded(Kind::Path, &path.display().to_string(), None) {
        return Ok(());
    }
    tx.open_path(path)
}

/// Shows a file or folder in the file manager.
#[allow(clippy::disallowed_methods)] // The door itself.
pub fn reveal(tx: &mut Tx, path: &Path) -> Result<(), rune::OpenPathError> {
    if recorded(Kind::Reveal, &path.display().to_string(), None) {
        return Ok(());
    }
    tx.reveal_path(path)
}

/// Opens a URL of any scheme (or a file) through the OS (`open` / `xdg-open`), off the UI thread:
/// for schemes Rune's `open_url` refuses.
#[allow(clippy::disallowed_methods)] // The door itself.
pub fn external(target: &str) -> OsResult<()> {
    if recorded(Kind::Url, target, None) {
        return Ok(());
    }
    rycast_os::process::open(target)
}

/// The OS app engine, behind the door when this run records.
pub fn apps(real: Arc<dyn AppSource>) -> Arc<dyn AppSource> {
    match doors() {
        Doors::Live => real,
        Doors::Recorded { .. } => Arc::new(RecordedApps(real)),
    }
}

/// Scans like the real engine; records launches, Open With and reveals.
struct RecordedApps(Arc<dyn AppSource>);

impl AppSource for RecordedApps {
    fn scan(&self) -> Vec<AppRecord> {
        self.0.scan()
    }
    fn launch(&self, path: &Path) -> OsResult<()> {
        recorded(Kind::App, &path.display().to_string(), None);
        Ok(())
    }
    fn open_with(&self, app: &Path, target: &str) -> OsResult<()> {
        recorded(Kind::OpenWith, target, Some(app));
        Ok(())
    }
    fn reveal(&self, path: &Path) -> OsResult<()> {
        recorded(Kind::Reveal, &path.display().to_string(), None);
        Ok(())
    }
}
