//! `rycast preview` (and Quick AI's `preview` tool): draws what the user would see into PNG
//! files without touching the launcher on their screen, so Quick AI can look at a plugin or a
//! theme change it just made and fix what's plainly wrong before the user ever sees it.
//!
//! The live app answers on the UI thread with a plan ([`start`]), then a worker thread starts one
//! headless Rycast per picture (`rycast --snap OUT.png --settle --scene preview`, Rune's own
//! tooling) with [`rycast_platform::PREVIEW_ENV`] holding a [`Spec`], and answers once they all
//! exit. That run reads the user's plugins, themes, permissions and preferences as they are, and
//! changes none of them: its store drops every write ([`rycast_store::Store::read_only`]) and it
//! starts no background tasks, clipboard watcher or key monitor.
//!
//! Inside it, [`scene`] sets the theme, and the first frame's [`poll`] opens what the spec names
//! with the same functions `rycast open`, `rycast run` and `rycast type` call. Rune's `--settle`
//! waits on [`ready`] (up to [`rycast_control::proto::PREVIEW_SETTLE`]) before the snapshot.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};
use std::sync::{Mutex, Once, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use rune::Tx;
use rycast_control::proto::{ErrorCode, Reply, Shot};
use rycast_control::transport::Responder;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::App;
use crate::launcher::Phase;
use crate::launcher::views::Content;
use crate::shell::actions::{ActionId, Launch, LaunchType};

/// What one headless run draws.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Target {
    /// One of the app's scenes (`shell::window`), by name.
    Screen { name: String },
    /// Root search with `query` typed.
    Search { query: String },
    /// A plugin view, opened by running `action` with `context` as its props, then `query` typed
    /// in its search bar.
    View { action: String, context: Option<Json>, query: Option<String> },
}

impl Target {
    fn shows(&self) -> String {
        match self {
            Target::Screen { name } => format!("screen {name}"),
            Target::Search { query } => format!("search {query:?}"),
            Target::View { action, query: None, .. } => format!("view {action}"),
            Target::View { action, query: Some(q), .. } => format!("view {action} {q:?}"),
        }
    }
}

/// What the live app hands a preview run, as JSON in [`rycast_platform::PREVIEW_ENV`].
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Spec {
    target: Target,
    /// The appearance the live app shows: a headless run can't ask the system, so it is fixed
    /// to this.
    appearance: rycast_ui::Appearance,
    /// Another theme to draw with (id), instead of the one showing.
    theme: Option<String>,
}

/// The screens drawn when nothing else is asked for: what a theme change touches most.
const TOUR: &[&str] = &["search", "actions", "detail", "form"];

/// Scenes that aren't screens of the app: this one.
const NOT_SCREENS: &[&str] = &["preview"];

/// How long one headless run may take before it is stopped.
const RUN_LIMIT: Duration = Duration::from_secs(40);

/// Pictures kept in the folder; older ones are deleted as new ones are drawn.
const KEEP: usize = 40;

/// Printed once the picture's content is in, so the live app can tell a view still loading.
const DRAWN: &str = "rycast preview: drawn";

/// `preview`: checks what to draw, then draws it off the UI thread and answers `responder`.
pub struct Ask {
    pub view: Option<String>,
    pub query: Option<String>,
    pub screens: Vec<String>,
    pub theme: Option<String>,
    pub context: Option<Json>,
}

pub fn start(s: &App, ask: Ask, from: LaunchType, responder: Responder) {
    match plan(s, ask) {
        Ok(specs) => {
            let folder = folder(s, from);
            let spawned = std::thread::Builder::new().name("rycast-preview".into()).spawn(move || {
                responder.respond(draw(&folder, specs));
            });
            if let Err(e) = spawned {
                eprintln!("rycast: preview: {e}");
            }
        }
        Err(reply) => responder.respond(reply),
    }
}

/// The runs `ask` needs, or why it can't be drawn.
fn plan(s: &App, ask: Ask) -> Result<Vec<Spec>, Reply> {
    let invalid = |m: String| Reply::error(ErrorCode::Invalid, m);
    let theme = match &ask.theme {
        Some(t) => Some(crate::theme::find(s, Some(t))?.id.clone()),
        None => None,
    };
    let mut targets = Vec::new();
    if let Some(action) = ask.view {
        let id: ActionId = action.parse().map_err(|e: String| invalid(e))?;
        if !crate::plugin_host::opens_view(s, &id) {
            return Err(invalid(format!(
                "`{action}` doesn't open a view (preview draws plugin views: `plugin:<id>.<command>` for a command added with AddView). Try a command with `run`, then read `plugins_log`"
            )));
        }
        targets.push(Target::View { action, context: ask.context, query: ask.query.filter(|q| !q.is_empty()) });
    } else if let Some(query) = ask.query.filter(|q| !q.trim().is_empty()) {
        targets.push(Target::Search { query });
    }
    for name in &ask.screens {
        if NOT_SCREENS.contains(&name.as_str()) || crate::shell::window::scene(name).is_none() {
            return Err(invalid(format!("no screen `{name}` (screens: {})", screens().join(", "))));
        }
        targets.push(Target::Screen { name: name.clone() });
    }
    if targets.is_empty() {
        targets.extend(TOUR.iter().map(|n| Target::Screen { name: (*n).to_owned() }));
    }
    let appearance = crate::theme::showing(s);
    Ok(targets.into_iter().map(|target| Spec { target, appearance, theme: theme.clone() }).collect())
}

fn screens() -> Vec<&'static str> {
    crate::shell::window::scene_names().filter(|n| !NOT_SCREENS.contains(n)).collect()
}

/// Where the pictures go: inside Quick AI's workspace when it asks, so OpenCode reads them
/// without asking the user for a folder outside it; else the cache.
fn folder(s: &App, from: LaunchType) -> PathBuf {
    match from {
        LaunchType::Ai => rycast_feature_quick_ai::workspace_dir(s).join("previews"),
        _ => crate::shell::core::core(s).paths.cache.join("previews"),
    }
}

/// Runs every spec at once and gathers the pictures, in order.
fn draw(folder: &Path, specs: Vec<Spec>) -> Reply {
    if let Err(e) = std::fs::create_dir_all(folder) {
        return Reply::error(ErrorCode::Failed, format!("can't make {}: {e}", folder.display()));
    }
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return Reply::error(ErrorCode::Failed, format!("can't find Rycast's own program: {e}")),
    };
    let stamp = rycast_platform::wall_ms();
    let runs: Vec<_> = specs
        .into_iter()
        .enumerate()
        .map(|(i, spec)| {
            let (exe, out) = (exe.clone(), folder.join(format!("{stamp}-{}-{}.png", i + 1, slug(&spec.target.shows()))));
            std::thread::spawn(move || shoot(&exe, &out, &spec))
        })
        .collect();
    let shots = runs.into_iter().map(|r| r.join().unwrap_or_else(|_| Shot { shows: "?".into(), image: None, problems: vec!["the preview thread panicked".into()] })).collect();
    prune(folder);
    Reply::Preview { shots }
}

/// One headless run: its picture, and what went wrong.
fn shoot(exe: &Path, out: &Path, spec: &Spec) -> Shot {
    let shows = spec.target.shows();
    let fail = |m: String| Shot { shows: shows.clone(), image: None, problems: vec![m] };
    let json = match serde_json::to_string(spec) {
        Ok(j) => j,
        Err(e) => return fail(e.to_string()),
    };
    let child = Process::new(exe)
        .args(["--snap".as_ref(), out.as_os_str(), "--settle".as_ref(), "--scene".as_ref(), "preview".as_ref()])
        .env(rycast_platform::PREVIEW_ENV, json)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return fail(format!("can't start a headless Rycast: {e}")),
    };
    let mut stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(err) = stderr.as_mut() {
            err.read_to_string(&mut text).ok();
        }
        text
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if started.elapsed() > RUN_LIMIT => {
                child.kill().ok();
                child.wait().ok();
                break Err(format!("stopped after {} s", RUN_LIMIT.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(e) => break Err(e.to_string()),
        }
    };
    let log = reader.join().unwrap_or_default();
    let mut problems: Vec<String> = log.lines().filter(|l| said_by_rycast(l)).map(str::to_owned).take(12).collect();
    match status {
        Ok(st) if st.success() && out.exists() => {
            if !log.contains(DRAWN) {
                problems.insert(0, format!("still loading after {} s: the picture shows the view before it answered", rycast_control::proto::PREVIEW_SETTLE.as_secs()));
            }
            Shot { shows, image: Some(out.display().to_string()), problems }
        }
        Ok(st) => {
            problems.insert(0, format!("the headless run failed ({st})"));
            problems.extend(log.lines().rev().take(4).map(str::to_owned));
            Shot { shows, image: None, problems }
        }
        Err(e) => {
            problems.insert(0, e);
            Shot { shows, image: None, problems }
        }
    }
}

/// Lines every run prints that say nothing about what it drew.
const ROUTINE: &[&str] = &["rycast: loaded ", "rycast: scanned ", "rycast: calculator: ", "rycast: first frame drawn", DRAWN];

/// A line a plugin or Rycast printed about what it drew (not Rune's frame timings, nor the
/// startup lines every run prints).
fn said_by_rycast(line: &str) -> bool {
    line.starts_with("rycast") && !ROUTINE.iter().any(|r| line.starts_with(r))
}

fn slug(text: &str) -> String {
    let s: String = text.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).take(6).collect::<Vec<_>>().join("-")
}

/// Keeps the newest [`KEEP`] pictures.
fn prune(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut pngs: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    pngs.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (_, path) in pngs.into_iter().skip(KEEP) {
        std::fs::remove_file(path).ok();
    }
}

// The headless run's side.

/// Where a preview run is: the spec waits for the first frame (which has a `Tx` to open it with
/// the launcher's own functions), then the picture waits for what opened to draw.
enum Run {
    /// Not a preview run.
    Off,
    Due(Target),
    Opened,
}

static RUN: Mutex<Run> = Mutex::new(Run::Off);

fn spec() -> Option<&'static Spec> {
    static SPEC: OnceLock<Option<Spec>> = OnceLock::new();
    SPEC.get_or_init(|| {
        let json = rycast_platform::preview_spec()?;
        serde_json::from_str(&json).map_err(|e| eprintln!("rycast: preview: bad {}: {e}", rycast_platform::PREVIEW_ENV)).ok()
    })
    .as_ref()
}

/// Whether this run only draws a preview for the live app: it writes nothing and runs no
/// background work.
pub fn previewing() -> bool {
    spec().is_some()
}

/// The `preview` scene: the theme the spec asks for; what it shows opens on the first frame.
pub fn scene(s: &mut App) {
    let Some(spec) = spec() else {
        eprintln!("rycast: the preview scene draws only for `rycast preview`");
        return;
    };
    crate::theme::set_mode(s, match spec.appearance {
        rycast_ui::Appearance::Dark => crate::theme::Mode::Dark,
        rycast_ui::Appearance::Light => crate::theme::Mode::Light,
    });
    if let Some(theme) = &spec.theme {
        crate::theme::set_theme(s, theme);
    }
    *RUN.lock().unwrap_or_else(PoisonError::into_inner) = Run::Due(spec.target.clone());
}

/// The frame-clock poll: opens what the spec names, once. Returns whether it did.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let due = {
        let mut run = RUN.lock().unwrap_or_else(PoisonError::into_inner);
        match std::mem::replace(&mut *run, Run::Off) {
            Run::Due(target) => {
                *run = Run::Opened;
                target
            }
            other => {
                *run = other;
                return false;
            }
        }
    };
    let reply = match due {
        Target::Screen { name } => {
            if let Some(scene) = crate::shell::window::scene(&name) {
                scene(s);
            }
            Reply::done("drawn")
        }
        Target::Search { query } => super::launcher::open(s, Some(query), tx),
        Target::View { action, context, query } => {
            super::launcher::open(s, None, tx);
            let launch = Launch { context, ..Launch::new(LaunchType::Ai) };
            match super::launcher::run(s, &action, launch, tx) {
                Reply::Error { message, .. } => Reply::error(ErrorCode::Failed, message),
                _ => query.map_or_else(|| Reply::done("opened"), |q| super::launcher::type_text(s, q, tx)),
            }
        }
    };
    if let Reply::Error { message, .. } = reply {
        eprintln!("rycast: preview: {message}");
    }
    true
}

/// Whether the picture can be taken (Rune's `--settle` asks): what the spec opened has drawn,
/// or a permission question covers it.
pub fn ready(s: &App) -> bool {
    let drawn = match *RUN.lock().unwrap_or_else(PoisonError::into_inner) {
        Run::Off => true,
        Run::Due(_) => false,
        Run::Opened => matches!(s.launcher.phase, Phase::Asking { .. }) || s.launcher.stack.last().is_none_or(|f| !matches!(f.content, Content::Loading)),
    };
    if drawn && previewing() {
        static SAID: Once = Once::new();
        SAID.call_once(|| {
            eprintln!("{DRAWN}");
            // Said in words too, so a failure is plain without reading the picture.
            if let Some(Content::Failed(why)) = s.launcher.stack.last().map(|f| &f.content) {
                eprintln!("rycast: the view couldn't open: {}", why.replace('\n', " "));
            }
            match crate::plugin_host::alert::question(s) {
                Some(crate::plugin_host::alert::Question::Permission { name, permission, .. }) => {
                    eprintln!("rycast: {name} asks the user for permission `{permission}`: they'll see this question first");
                }
                Some(crate::plugin_host::alert::Question::Confirm(_)) => eprintln!("rycast: a confirm alert covers the view"),
                None => {}
            }
        });
    }
    drawn
}
