//! The watchers behind background tasks' triggers: the clipboard, the calendar, the computer's
//! own changes (wake, sleep, lock, apps), power, the network, and folders. Each runs only while
//! some task that is on needs it (an explicit [`Engine`] each), and reports to the UI thread as an
//! [`EngineEvent::Task`]; nothing polls but the clipboard, which macOS has no change event for.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rycast_os::clipboard::Watch;
use rycast_os::events::{Network, Power, SystemEvent};
use rycast_plugin_runtime::{SystemChange, Trigger};

use super::machine::Fire;
use crate::App;
use crate::plugin_host::engines::{Engine, EngineEvent};
use crate::plugin_host::{state, state_mut};
use crate::shell::core::{Msg, core};

/// What a watcher reported.
pub enum Source {
    Clipboard(String),
    Calendar,
    System(SystemEvent),
    Power(Power),
    Network(Network),
    /// Files changed in a watched folder.
    Files { folder: PathBuf, paths: Vec<PathBuf> },
}

#[derive(Default)]
pub struct Sources {
    pub clipboard: Engine<Watch>,
    pub calendar: Engine<rycast_os::calendar::WatchHandle>,
    pub system: Engine<rycast_os::events::Handle>,
    pub power: Engine<rycast_os::events::Handle>,
    pub network: Engine<rycast_os::events::Handle>,
    /// One watch per folder a trigger names, by its full path.
    pub files: BTreeMap<PathBuf, Engine<rycast_os::watch::FolderWatch>>,
    /// The last power and network reports: a trigger fires on a change from these.
    last_power: Option<Power>,
    last_network: Option<Network>,
}

impl Sources {
    /// Each watcher in use and its state, for Settings → Extensions.
    pub fn statuses(&self) -> Vec<(String, Option<rycast_feature_settings::Service>)> {
        let mut out = vec![
            ("Clipboard watcher".to_owned(), self.clipboard.status()),
            ("Calendar changes".to_owned(), self.calendar.status()),
            ("Wake, sleep, lock and app changes".to_owned(), self.system.status()),
            ("Power changes".to_owned(), self.power.status()),
            ("Network changes".to_owned(), self.network.status()),
        ];
        out.extend(self.files.iter().map(|(dir, e)| (format!("Files in {}", dir.display()), e.status())));
        out
    }
}

/// A folder as a trigger names it, with `~` for the home folder.
pub fn full_path(folder: &str, home: Option<&Path>) -> PathBuf {
    match (folder.strip_prefix('~'), home) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(folder),
    }
}

/// Which triggers a report fires: each trigger to its run's event, or none.
pub type Fires = Box<dyn Fn(&Trigger) -> Option<Fire>>;

/// Starts or stops each watcher to match the triggers of the tasks that are on.
pub fn sync(s: &mut App) {
    let (os, inbox) = {
        let c = core(s);
        (c.os.clone(), c.inbox.clone())
    };
    let on: Vec<&Trigger> = state(s).tasks.list.iter().filter(|t| !t.is_off()).flat_map(|t| &t.triggers).collect();
    let wants = |f: fn(&Trigger) -> bool| on.iter().any(|t| f(t));
    let clipboard = wants(|t| matches!(t, Trigger::Clipboard));
    let calendar = wants(|t| matches!(t, Trigger::Calendar));
    // Timed tasks hear the computer wake too, to run what came due while it slept.
    let system = wants(|t| matches!(t, Trigger::System(_) | Trigger::App { .. })) || state(s).tasks.list.iter().any(|t| !t.is_off() && t.timed());
    let power = wants(|t| matches!(t, Trigger::Power | Trigger::Battery { .. }));
    let network = wants(|t| matches!(t, Trigger::Network));
    let folders: Vec<PathBuf> = on
        .iter()
        .filter_map(|t| match t {
            Trigger::Files { folder, .. } => Some(full_path(folder, os.env.home.as_deref())),
            _ => None,
        })
        .collect();

    let send = move |inbox: &crate::shell::core::Inbox, src: Source| inbox.send(Msg::Engine(EngineEvent::Task(src)));
    let src = &mut state_mut(s).tasks.sources;

    toggle(&mut src.clipboard, clipboard, || {
        let inbox = inbox.clone();
        rycast_os::clipboard::watch(os.clipboard.clone(), move |text| send(&inbox, Source::Clipboard(text))).map_err(|e| format!("clipboard watcher: {e}"))
    });

    // Watching the calendar needs access; asking is the plugin's job, from something the user
    // did, so until then the watch waits (a later sync, after a grant, starts it).
    match (&src.calendar, calendar) {
        (Engine::Running(_) | Engine::Failed(_), false) => src.calendar = Engine::Off,
        (Engine::Off | Engine::Failed(_), true) if os.calendar.access() == rycast_os::calendar::Access::Granted => {
            let inbox = inbox.clone();
            src.calendar = match os.calendar.watch(Box::new(move || send(&inbox, Source::Calendar))) {
                Ok(w) => Engine::Running(w),
                Err(e) => Engine::Failed(format!("calendar watch: {e}")),
            };
        }
        _ => {}
    }

    toggle(&mut src.system, system, || {
        let inbox = inbox.clone();
        os.events.system(Box::new(move |ev| send(&inbox, Source::System(ev)))).map_err(|e| e.to_string())
    });
    if !power {
        src.last_power = None;
    }
    toggle(&mut src.power, power, || {
        let inbox = inbox.clone();
        os.events.power(Box::new(move |p| send(&inbox, Source::Power(p)))).map_err(|e| e.to_string())
    });
    if !network {
        src.last_network = None;
    }
    toggle(&mut src.network, network, || {
        let inbox = inbox.clone();
        os.events.network(Box::new(move |n| send(&inbox, Source::Network(n)))).map_err(|e| e.to_string())
    });

    src.files.retain(|dir, _| folders.contains(dir));
    for dir in folders {
        let engine = src.files.entry(dir.clone()).or_default();
        toggle(engine, true, || {
            let inbox = inbox.clone();
            let folder = dir.clone();
            let batch = settle(move |paths| send(&inbox, Source::Files { folder: folder.clone(), paths }));
            rycast_os::watch::folder(&dir, true, batch).map_err(|e| format!("watching {}: {e}", dir.display()))
        });
    }
}

/// Gathers a folder's change reports until it has been quiet for a moment, so saving or copying
/// one file (created, then written several times) is one run with its path once. A thread waits
/// on the reports and ends when the watch (and so the returned sender) drops; nothing polls.
fn settle(report: impl Fn(Vec<PathBuf>) + Send + 'static) -> impl FnMut(Vec<PathBuf>) + Send + 'static {
    const QUIET: std::time::Duration = std::time::Duration::from_millis(300);
    let (tx, rx) = std::sync::mpsc::channel::<Vec<PathBuf>>();
    let spawned = std::thread::Builder::new().name("rycast-files".into()).spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut paths = first;
            while let Ok(more) = rx.recv_timeout(QUIET) {
                paths.extend(more);
            }
            let mut seen = std::collections::HashSet::new();
            paths.retain(|p| seen.insert(p.clone()));
            report(paths);
        }
    });
    if let Err(e) = spawned {
        eprintln!("rycast: {e}");
    }
    move |paths| {
        tx.send(paths).ok();
    }
}

/// Starts an engine that is wanted and off, stops one that isn't wanted. A failed one stays
/// failed (with its reason for Settings) until it is no longer wanted.
fn toggle<H>(engine: &mut Engine<H>, wanted: bool, start: impl FnOnce() -> Result<H, String>) {
    match (&*engine, wanted) {
        (Engine::Running(_) | Engine::Failed(_), false) => *engine = Engine::Off,
        (Engine::Off, true) => {
            *engine = match start() {
                Ok(h) => Engine::Running(h),
                Err(e) => {
                    eprintln!("rycast: {e}");
                    Engine::Failed(e)
                }
            }
        }
        _ => {}
    }
}

/// Which triggers a report fires, as a function from each trigger to its run's event.
pub fn fires(s: &mut App, src: Source) -> Option<Fires> {
    let home = core(s).os.env.home.clone();
    let sources = &mut state_mut(s).tasks.sources;
    Some(match src {
        Source::Clipboard(text) => Box::new(move |t| matches!(t, Trigger::Clipboard).then(|| Fire::Clipboard(text.clone()))),
        Source::Calendar => Box::new(|t| matches!(t, Trigger::Calendar).then_some(Fire::Calendar)),
        Source::System(SystemEvent::App { change, bundle_id, name }) => {
            let change = match change {
                rycast_os::events::AppEvent::Launched => rycast_plugin_runtime::AppChange::Launched,
                rycast_os::events::AppEvent::Quit => rycast_plugin_runtime::AppChange::Quit,
                rycast_os::events::AppEvent::Activated => rycast_plugin_runtime::AppChange::Activated,
            };
            Box::new(move |t| match t {
                Trigger::App { change: c, bundle } if *c == change && bundle.as_ref().is_none_or(|b| *b == bundle_id) => {
                    Some(Fire::App { change, bundle_id: bundle_id.clone(), name: name.clone() })
                }
                _ => None,
            })
        }
        Source::System(ev) => {
            let change = match ev {
                SystemEvent::Wake => SystemChange::Wake,
                SystemEvent::Sleep => SystemChange::Sleep,
                SystemEvent::Lock => SystemChange::Lock,
                SystemEvent::Unlock => SystemChange::Unlock,
                SystemEvent::App { .. } => return None,
            };
            Box::new(move |t| (*t == Trigger::System(change)).then_some(Fire::System(change)))
        }
        // The first report only says how things stand; triggers fire on a change from it.
        Source::Power(now) => {
            let before = sources.last_power.replace(now)?;
            Box::new(move |t| match t {
                Trigger::Power if before.on_battery != now.on_battery => Some(Fire::Power(now)),
                Trigger::Battery { below } => match (before.level, now.level) {
                    (Some(was), Some(is)) if f64::from(was) >= *below && f64::from(is) < *below => Some(Fire::Battery(now)),
                    _ => None,
                },
                _ => None,
            })
        }
        Source::Network(now) => {
            let before = sources.last_network.replace(now)?;
            if before == now {
                return None;
            }
            Box::new(move |t| matches!(t, Trigger::Network).then_some(Fire::Network(now)))
        }
        Source::Files { folder, paths } => Box::new(move |t| match t {
            Trigger::Files { folder: f, glob } if full_path(f, home.as_deref()) == folder => {
                let hit: Vec<String> = paths.iter().filter(|p| glob.as_deref().is_none_or(|g| named(p, g))).map(|p| p.display().to_string()).collect();
                (!hit.is_empty()).then_some(Fire::Files(hit))
            }
            _ => None,
        }),
    })
}

/// Whether the file's name matches `glob` (`*` any run of characters, `?` any one; case ignored).
fn named(path: &Path, glob: &str) -> bool {
    let name: Vec<char> = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default().chars().collect();
    let pat: Vec<char> = glob.to_lowercase().chars().collect();
    // The classic two-pointer match with one backtrack point for the last `*`.
    let (mut n, mut p, mut star, mut mark) = (0, 0, None, 0);
    while n < name.len() {
        if p < pat.len() && (pat[p] == '?' || pat[p] == name[n]) {
            n += 1;
            p += 1;
        } else if p < pat.len() && pat[p] == '*' {
            star = Some(p);
            mark = n;
            p += 1;
        } else if let Some(sp) = star {
            p = sp + 1;
            mark += 1;
            n = mark;
        } else {
            return false;
        }
    }
    pat[p..].iter().all(|&c| c == '*')
}
