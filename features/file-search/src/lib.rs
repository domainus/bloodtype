//! File search, after Nanolight (`src/files.zig`, `src/files_live.zig` in
//! github.com/justrach/nanolight): the OS index (`rycast_os::files`) answers, Rycast's own
//! matcher ranks the names, and up to [`ROOT_ROWS`] files list under root search's other rows.
//! The Files plugin (`plugins/files`) owns the settings, as its preferences, and the Search Files
//! screen, through the `Files.Search` service, which runs [`search`] too.
//!
//! Root search asks off the UI thread once typing pauses, one lookup at a time; a newer query
//! ends an older one early (an explicit state machine, [`Lookup`] and [`step`]). Spotlight is a
//! stopgap: see `docs/roadmap.md` for the Tinycast-style index that likely replaces it, and for
//! Linux, where `plocate` is only as fresh as its daily `updatedb`.
//!
//! The index itself is `rycast_os::files`; this crate is the feature on top, behind
//! [`FileSearchHost`]. Its desktop adapter is `apps/desktop/src/surfaces/file_search.rs`.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rycast_catalog::{Aliases, Catalog, Icon, Item, Kind};
use rycast_os::files::{self, Entry, Query, Scope};
use rycast_search::Visits;
use serde_json::Value as Json;


/// The plugin whose preferences hold file search's settings.
pub const PLUGIN: &str = "files";
/// The most file rows root search shows (Nanolight's `max_rows`).
pub const ROOT_ROWS: usize = 5;
/// How long typing must pause before root search asks the index (Nanolight's `pause_ms`).
const PAUSE: Duration = Duration::from_millis(90);

/// One file or folder found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub path: PathBuf,
    pub name: String,
    pub entry: Entry,
    /// The folder it is in, home written `~`.
    pub place: String,
}

impl Hit {
    /// What is at `path` now, or `None` when nothing is.
    fn at(path: &Path, home: Option<&Path>) -> Option<Self> {
        // Drops a typed trailing slash, so `~/Documents/` and `~/Documents` are one hit.
        let path: PathBuf = path.components().collect();
        let entry = files::entry(&path)?;
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let parent = path.parent().unwrap_or(Path::new("/"));
        let place = match home.and_then(|h| parent.strip_prefix(h).ok()) {
            Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Some(rest) => format!("~/{}", rest.display()),
            None => parent.display().to_string(),
        };
        Some(Hit { path, name, entry, place })
    }

    /// The row icon: a picture shows itself, small and rounded (Finder's and Raycast's file
    /// rows); anything else has the file's own icon on macOS, a glyph where the OS gives none.
    pub fn icon(&self) -> Icon {
        let plain = match self.entry {
            _ if cfg!(target_os = "macos") => Icon::File(self.path.clone()),
            Entry::Folder => Icon::Glyph("📁".into()),
            Entry::File => Icon::Glyph("📄".into()),
        };
        if self.entry == Entry::File && is_picture(&self.path) {
            return Icon::Image(Box::new(rycast_catalog::Image {
                source: rycast_catalog::Source::File(self.path.clone()),
                dark: Icon::None,
                mask: Some(rycast_catalog::Mask::RoundedRectangle),
                tint: None,
                fallback: plain,
            }));
        }
        plain
    }
}

/// Whether `path` names a picture Rycast can draw as a thumbnail.
fn is_picture(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg"))
}

/// File search's settings: the Files plugin's preferences (Settings → Extensions → Files, or
/// `rycast prefs set files …`).
pub struct Settings {
    /// Whether root search lists files.
    pub in_root: bool,
    pub scope: Scope,
}

/// A preference's text split into entries (commas or new lines).
fn entries(value: Option<Json>) -> Vec<String> {
    let text = value.as_ref().and_then(Json::as_str).unwrap_or_default().to_owned();
    text.split([',', '\n']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// The settings now. Without the Files plugin, root search lists no files and a plugin's
/// `Files.Search` looks in the home folder.
pub fn settings(h: &dyn FileSearchHost) -> Settings {
    let home = h.home();
    let pref = |id: &str| h.pref(id);
    let mut folders = entries(pref("folders"));
    if folders.is_empty() {
        folders.push("~".into());
    }
    let in_root = pref("rootSearch").and_then(|v| v.as_bool()).unwrap_or(false);
    Settings { in_root, scope: Scope::new(&folders, &entries(pref("skip")), home.as_deref()) }
}

/// Runs one search to the end (call it off the UI thread): a path query lists that path, a name
/// query asks the index and ranks the names with Rycast's matcher. At most `limit` hits, each
/// checked to exist; stops early, with what it has, once `stop` says a newer query replaced it.
pub fn search(text: &str, scope: &Scope, home: Option<&Path>, limit: usize, stop: &dyn Fn() -> bool) -> Result<Vec<Hit>, String> {
    let paths = match Query::parse(text, home) {
        Query::Ignored => return Ok(Vec::new()),
        Query::Path(path) => files::complete(&path, limit),
        Query::Name(name) => rank(&name, files::find(&name, scope, limit, stop).map_err(|e| e.to_string())?),
    };
    Ok(paths.iter().filter_map(|p| Hit::at(p, home)).take(limit).collect())
}

/// `paths` ranked by how well their names match `text` (the index's own order says nothing),
/// then the ones the matcher can't score (Spotlight also folds diacritics) in the index's order.
fn rank(text: &str, paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let names: Vec<String> = paths.iter().map(|p| p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())).collect();
    let mut order = matching(text, &names.iter().map(String::as_str).collect::<Vec<_>>());
    let ranked: std::collections::HashSet<usize> = order.iter().copied().collect();
    order.extend((0..paths.len()).filter(|i| !ranked.contains(i)));
    let mut slots: Vec<Option<PathBuf>> = paths.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

/// The newest `Files.Search` call; an older one still running stops early.
static SERVICE_LATEST: AtomicU64 = AtomicU64::new(0);

/// Starts a `Files.Search` call: a check that says whether a newer call has replaced it.
pub fn service_ticket() -> impl Fn() -> bool + Send + 'static {
    let ticket = SERVICE_LATEST.fetch_add(1, Ordering::AcqRel) + 1;
    move || SERVICE_LATEST.load(Ordering::Acquire) != ticket
}

/// Root search's file lookup.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Lookup {
    /// No file rows: file search is off for root search, the query asks nothing, or the panel
    /// closed.
    #[default]
    Empty,
    /// Asked the index for `query` (`ticket`); until it answers, the last answer's hits that
    /// still match show.
    Asking { ticket: u64, query: String, previous: Vec<Hit> },
    /// The index's answer for `query`.
    Answered { query: String, hits: Vec<Hit> },
}

#[derive(Clone, Debug)]
pub enum Event {
    /// Root search's text changed to `query`, which asks the index.
    Typed { query: String, ticket: u64 },
    /// The query asks nothing, file search is off for root search, or the panel closed.
    Cleared,
    /// Lookup `ticket` finished.
    Found { ticket: u64, hits: Vec<Hit> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Look `query` up off the UI thread, once typing has paused.
    Start { ticket: u64, query: String },
    /// End any running lookup early.
    Cancel,
}

/// The lookup's one transition function.
pub fn step(l: &mut Lookup, ev: Event) -> Vec<Effect> {
    match (std::mem::take(l), ev) {
        (state @ (Lookup::Asking { .. } | Lookup::Answered { .. }), Event::Typed { query, .. }) if state.query() == Some(query.as_str()) => {
            *l = state;
            vec![]
        }
        (state, Event::Typed { query, ticket }) => {
            let previous = match state {
                Lookup::Answered { hits, .. } => hits,
                Lookup::Asking { previous, .. } => previous,
                Lookup::Empty => Vec::new(),
            };
            *l = Lookup::Asking { ticket, query: query.clone(), previous };
            vec![Effect::Start { ticket, query }]
        }
        (_, Event::Cleared) => vec![Effect::Cancel],
        (Lookup::Asking { ticket, query, .. }, Event::Found { ticket: t, hits }) if t == ticket => {
            *l = Lookup::Answered { query, hits };
            vec![]
        }
        (state, Event::Found { .. }) => {
            *l = state;
            vec![]
        }
    }
}

impl Lookup {
    fn query(&self) -> Option<&str> {
        match self {
            Lookup::Empty => None,
            Lookup::Asking { query, .. } | Lookup::Answered { query, .. } => Some(query),
        }
    }
}

/// What file search needs from the app.
pub trait FileSearchHost {
    fn file_search(&self) -> &FileState;
    fn file_search_mut(&mut self) -> &mut FileState;
    /// The home folder, if there is one.
    fn home(&self) -> Option<PathBuf>;
    /// One of the Files plugin's ([`PLUGIN`]) preferences, `None` without the plugin.
    fn pref(&self, id: &str) -> Option<Json>;
    /// Hands an event back to the UI thread, which feeds it to [`dispatch`].
    fn post(&self) -> Post;
}

/// Sends an [`Event`] to the UI thread from any thread.
pub type Post = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Default)]
pub struct FileState {
    pub lookup: Lookup,
    /// The newest ticket handed out; a running lookup whose ticket differs stops.
    latest: Arc<AtomicU64>,
}

/// Root search's text changed (or the panel closed, `query` empty).
pub fn typed(h: &mut dyn FileSearchHost, query: &str) {
    let asks = !matches!(Query::parse(query, h.home().as_deref()), Query::Ignored);
    let ev = if asks && settings(h).in_root {
        let ticket = h.file_search().latest.load(Ordering::Acquire) + 1;
        Event::Typed { query: query.trim().to_owned(), ticket }
    } else {
        Event::Cleared
    };
    dispatch(h, ev);
}

/// Feeds `ev` to the lookup and runs its effects.
pub fn dispatch(h: &mut dyn FileSearchHost, ev: Event) {
    let effects = step(&mut h.file_search_mut().lookup, ev);
    for effect in effects {
        match effect {
            Effect::Cancel => {
                h.file_search().latest.fetch_add(1, Ordering::AcqRel);
            }
            Effect::Start { ticket, query } => start(h, ticket, query),
        }
    }
}

fn start(h: &mut dyn FileSearchHost, ticket: u64, query: String) {
    let latest = h.file_search().latest.clone();
    latest.store(ticket, Ordering::Release);
    let Settings { scope, .. } = settings(h);
    let (home, post) = (h.home(), h.post());
    let spawned = rune::task::spawn("rycast-files", move || {
        let stale = || latest.load(Ordering::Acquire) != ticket;
        std::thread::sleep(PAUSE);
        if stale() {
            return;
        }
        let hits = search(&query, &scope, home.as_deref(), ROOT_ROWS, &stale).unwrap_or_else(|e| {
            eprintln!("rycast: file search: {e}");
            Vec::new()
        });
        if !stale() {
            post(Event::Found { ticket, hits });
        }
    });
    if let Err(e) = spawned {
        eprintln!("rycast: {e}");
    }
}

/// The file rows root search shows for `query` now: the answer for it, or, while it is asked,
/// the last answer's hits whose names still match.
pub fn root_hits(h: &dyn FileSearchHost, query: &str) -> Vec<Hit> {
    match &h.file_search().lookup {
        Lookup::Empty => Vec::new(),
        Lookup::Answered { query: q, hits } if q == query.trim() => hits.clone(),
        Lookup::Answered { hits: previous, .. } | Lookup::Asking { previous, .. } => {
            let names: Vec<&str> = previous.iter().map(|h| h.name.as_str()).collect();
            matching(query.trim(), &names).into_iter().map(|i| previous[i].clone()).collect()
        }
    }
}

/// The indices of `names` the matcher accepts for `text`, best first.
fn matching(text: &str, names: &[&str]) -> Vec<usize> {
    let items = names.iter().enumerate().map(|(i, n)| Item::new(i.to_string(), *n, Kind::PluginItem)).collect();
    let mut index = Catalog::new(Visits::new(), Aliases::default());
    index.set("files", items);
    index.rank(text, 0, names.len()).into_iter().filter_map(|it| it.key.parse().ok()).collect()
}
