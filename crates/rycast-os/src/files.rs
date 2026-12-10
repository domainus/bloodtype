//! File search over the OS's own index, after Nanolight's `src/files.zig`
//! (github.com/justrach/nanolight, MIT): Spotlight owns the index on macOS and this module only
//! asks it bounded, cancellable questions, from the strictest to the loosest; the caller ranks
//! the names it gets back. A query that reads as a path lists that one folder instead.
//!
//! Linux asks `plocate` (or `locate`) once, which is only as fresh as its daily `updatedb`. Both
//! are stopgaps: a Tinycast-style index of our own (`Tinycast/Features/FileSearch/`, see
//! `docs/roadmap.md`) is the likely replacement.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::{OsError, OsResult};

/// The most lines read from one index query: enough to rank well, never a flood.
const MAX_LINES: usize = 256;
/// The longest one tier may take, and the whole search (Nanolight's 500 ms and 2 s).
const TIER_BUDGET: Duration = Duration::from_millis(500);
const SEARCH_BUDGET: Duration = Duration::from_secs(2);
/// The most entries looked at in one folder when completing a path.
const MAX_LISTED: usize = 2048;

/// Folders whose insides a search for one's own files never wants (Nanolight's list, plus
/// Rust's `target` and Python's virtualenvs). Matched as whole path components.
const SKIPPED_NAMES: &[&str] = &["node_modules", ".git", ".cache", ".Trash", ".zig-cache", "zig-cache", "zig-out", "target", ".venv", "__pycache__", "DerivedData"];

/// What a path is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    File,
    Folder,
}

/// What a typed query asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query {
    /// Too short, too long, or holding control characters: nothing is asked.
    Ignored,
    /// File names matching this text.
    Name(String),
    /// A path (`/…`, `~`, `~/…`), home already expanded: that entry, or its folder's children
    /// starting with its last part.
    Path(PathBuf),
}

impl Query {
    /// Reads typed text, expanding a leading `~` with `home`.
    pub fn parse(text: &str, home: Option<&Path>) -> Self {
        let text = text.trim();
        if text.chars().any(char::is_control) || text.len() > 256 {
            return Query::Ignored;
        }
        if let Some(rest) = text.strip_prefix('~') {
            return match (home, rest) {
                (Some(h), "") => Query::Path(h.to_owned()),
                (Some(h), r) if r.starts_with('/') => Query::Path(PathBuf::from(format!("{}{r}", h.display()))),
                _ => Query::Ignored,
            };
        }
        if text.starts_with('/') {
            return Query::Path(PathBuf::from(text));
        }
        if text.chars().count() < 2 { Query::Ignored } else { Query::Name(text.to_owned()) }
    }
}

/// Where a name search looks, and what it leaves out.
#[derive(Clone, Debug, Default)]
pub struct Scope {
    /// The folders searched (Spotlight's `-onlyin`); none searches nothing.
    pub folders: Vec<PathBuf>,
    /// Never listed: `~/Library` (its caches and app data drown one's own files).
    library: Option<PathBuf>,
    /// The user's own skips: whole paths, and folder names matched as path components.
    skip_paths: Vec<PathBuf>,
    skip_names: Vec<String>,
}

impl Scope {
    /// `folders` and `skips` as the user wrote them (`~` allowed); a skip that is a path skips
    /// what is under it, any other skips every folder of that name.
    pub fn new(folders: &[String], skips: &[String], home: Option<&Path>) -> Self {
        let expand = |s: &str| match Query::parse(s, home) {
            Query::Path(p) => Some(p),
            _ => None,
        };
        let mut scope = Scope { library: home.map(|h| h.join("Library")), ..Scope::default() };
        scope.folders = folders.iter().filter_map(|f| expand(f)).collect();
        for s in skips.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            match expand(s) {
                Some(p) => scope.skip_paths.push(p),
                None => scope.skip_names.push(s.trim_end_matches('/').to_owned()),
            }
        }
        scope
    }

    /// Whether `path` is left out of results.
    pub fn skips(&self, path: &Path) -> bool {
        if self.library.as_deref().is_some_and(|l| path.starts_with(l)) || self.skip_paths.iter().any(|p| path.starts_with(p)) {
            return true;
        }
        path.components().any(|c| {
            let c = c.as_os_str().to_string_lossy();
            SKIPPED_NAMES.contains(&c.as_ref()) || self.skip_names.iter().any(|n| *n == c)
        })
    }
}

/// How loosely a tier matches a name (Nanolight's `Tier`), strictest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Exact,
    Prefix,
    WordStart,
    InOrder,
}

impl Tier {
    const ALL: [Tier; 4] = [Tier::Exact, Tier::Prefix, Tier::WordStart, Tier::InOrder];

    /// A literal Spotlight predicate: case- and diacritic-insensitive (`cd`), the text escaped,
    /// never shell text.
    fn predicate(self, text: &str) -> String {
        let mut p = String::from("kMDItemFSName == \"");
        match self {
            Tier::WordStart => p.push_str("* "),
            Tier::InOrder => p.push('*'),
            Tier::Exact | Tier::Prefix => {}
        }
        for c in text.chars() {
            if matches!(c, '"' | '*' | '\\' | '?') {
                p.push('\\');
            }
            p.push(c);
            if self == Tier::InOrder {
                p.push('*');
            }
        }
        if matches!(self, Tier::Prefix | Tier::WordStart) {
            p.push('*');
        }
        p.push_str("\"cd");
        p
    }
}

/// Paths whose name matches `text`, from the OS index, inside `scope` and not skipped, in the
/// order the tiers found them (unranked), without duplicates. Stops early once `want` exact
/// names are in, when `stop` says a newer query replaced this one (returning what it has), or
/// at the time budget.
pub fn find(text: &str, scope: &Scope, want: usize, stop: &dyn Fn() -> bool) -> OsResult<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = Vec::new();
    if scope.folders.is_empty() {
        return Ok(found);
    }
    let deadline = Instant::now() + SEARCH_BUDGET;
    let keep = |path: PathBuf, found: &mut Vec<PathBuf>| {
        if path.is_absolute() && !scope.skips(&path) && !found.contains(&path) {
            found.push(path);
        }
    };
    if cfg!(target_os = "macos") {
        let mut args: Vec<String> = Vec::new();
        for f in &scope.folders {
            args.push("-onlyin".into());
            args.push(f.display().to_string());
        }
        for tier in Tier::ALL {
            let now = Instant::now();
            if stop() || now >= deadline {
                break;
            }
            let mut tier_args = args.clone();
            tier_args.push(tier.predicate(text));
            for line in lines("mdfind", &tier_args, (now + TIER_BUDGET).min(deadline), stop)? {
                keep(PathBuf::from(line), &mut found);
            }
            // Exact names fill every place: nothing a looser tier finds would rank above them.
            if tier == Tier::Exact && found.len() >= want {
                break;
            }
        }
    } else {
        let n = MAX_LINES.to_string();
        let args: Vec<String> = ["-i", "-b", "-l", &n, text].iter().map(|s| (*s).to_owned()).collect();
        let out = match lines("plocate", &args, deadline, stop) {
            Err(OsError::Unsupported(_)) => lines("locate", &args, deadline, stop).map_err(|_| OsError::Unsupported("file search needs `plocate` or `locate`".into()))?,
            other => other?,
        };
        for line in out {
            let path = PathBuf::from(line);
            if scope.folders.iter().any(|f| path.starts_with(f)) {
                keep(path, &mut found);
            }
        }
    }
    Ok(found)
}

/// A path query's entries: the path itself when it exists, then (when it names nothing, or ends
/// in `/`) its folder's children whose name starts with the last part. Hidden entries only when
/// that part starts with a dot. No recursive walk.
pub fn complete(path: &Path, limit: usize) -> Vec<PathBuf> {
    let typed_slash = path.as_os_str().len() > 1 && path.as_os_str().to_string_lossy().ends_with('/');
    let mut out = Vec::new();
    if path.exists() {
        out.push(path.to_owned());
        if !typed_slash {
            return out;
        }
    }
    let (dir, prefix) = if typed_slash { (path.to_owned(), String::new()) } else { (path.parent().map(Path::to_owned).unwrap_or_default(), path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) };
    let Ok(entries) = std::fs::read_dir(&dir) else { return out };
    let lower = prefix.to_lowercase();
    let mut kids: Vec<PathBuf> = entries
        .take(MAX_LISTED)
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            name.starts_with(&lower) && (!name.starts_with('.') || lower.starts_with('.'))
        })
        .map(|e| e.path())
        .collect();
    kids.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    out.extend(kids.into_iter().take(limit.saturating_sub(out.len())));
    out
}

/// What `path` is now, or `None` when nothing is there.
pub fn entry(path: &Path) -> Option<Entry> {
    std::fs::metadata(path).ok().map(|m| if m.is_dir() { Entry::Folder } else { Entry::File })
}

/// Runs `program` and reads its output lines until it ends, `MAX_LINES` are in, `deadline`
/// passes or `stop` says so; the program is killed and reaped however this returns.
fn lines(program: &str, args: &[String], deadline: Instant, stop: &dyn Fn() -> bool) -> OsResult<Vec<String>> {
    let mut child = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => OsError::Unsupported(format!("`{program}` is not installed")),
        _ => OsError::Failed(format!("{program}: {e}")),
    })?;
    let (send, recv) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let mut got = Vec::new();
    while got.len() < MAX_LINES && !stop() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match recv.recv_timeout(left.min(Duration::from_millis(20))) {
            Ok(line) if !line.is_empty() => got.push(line),
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    child.kill().ok();
    child.wait().ok();
    Ok(got)
}

/// The files and folders selected in Finder's front window (Raycast's `getSelectedFinderItems`),
/// asked of Finder through AppleScript. The first ask may show macOS's prompt to let Rycast
/// control Finder. Linux has no file manager to ask.
pub fn finder_selection() -> OsResult<Vec<PathBuf>> {
    if !cfg!(target_os = "macos") {
        return Err(OsError::Unsupported("the file manager's selection on Linux".into()));
    }
    const SCRIPT: &str = "tell application \"Finder\"\nset out to \"\"\nrepeat with f in (get selection)\nset out to out & POSIX path of (f as alias) & linefeed\nend repeat\nreturn out\nend tell";
    let out = crate::process::run_ok("osascript", &["-e", SCRIPT])?;
    Ok(out.text().lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect())
}
