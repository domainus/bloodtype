//! The installed-app slice: scanned off the UI thread every time the launcher opens, as
//! Tinycast's `AppIndex.refresh` does (`Tinycast/Features/Launcher/Service/AppIndex.swift`: "re-scan
//! on every open; reopens collapse, and an unchanged set does no UI work"), with the last scan
//! saved to disk so the first frame after launch already lists apps.

use rycast_catalog::{Icon, Item, Kind, Prepared};
use rycast_os::apps::AppRecord;
use rycast_store::Doc;
use serde::{Deserialize, Serialize};

use crate::App;
use crate::shell::core::{Msg, core, core_mut};
use crate::shell::core::CORE;

/// The scan's state. Explicit, so an open during a scan never starts a second walk and never
/// gets lost: it marks the running scan stale, and a stale scan runs once more when it lands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scan {
    #[default]
    Idle,
    Running,
    /// Running, and another open arrived meanwhile.
    RunningStale,
}

#[derive(Clone, Copy, Debug)]
pub enum ScanEvent {
    /// The launcher opened (or the app started).
    Requested,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanEffect {
    Start,
    Publish,
}

pub fn step(scan: &mut Scan, ev: ScanEvent) -> Vec<ScanEffect> {
    match (*scan, ev) {
        (Scan::Idle, ScanEvent::Requested) => {
            *scan = Scan::Running;
            vec![ScanEffect::Start]
        }
        (Scan::Running | Scan::RunningStale, ScanEvent::Requested) => {
            *scan = Scan::RunningStale;
            vec![]
        }
        (Scan::Running, ScanEvent::Finished) => {
            *scan = Scan::Idle;
            vec![ScanEffect::Publish]
        }
        (Scan::RunningStale, ScanEvent::Finished) => {
            *scan = Scan::Running;
            vec![ScanEffect::Publish, ScanEffect::Start]
        }
        (Scan::Idle, ScanEvent::Finished) => vec![],
    }
}

/// The last scan, shown at startup before the next scan lands.
const APPS: Doc<Vec<Saved>> = Doc::new("apps");

/// One app as the snapshot on disk keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Saved {
    path: std::path::PathBuf,
    name: String,
    #[serde(default)]
    alternate_names: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    version: Option<String>,
}

impl From<&AppRecord> for Saved {
    fn from(a: &AppRecord) -> Self {
        Self {
            path: a.path.clone(),
            name: a.name.clone(),
            alternate_names: a.alternate_names.clone(),
            keywords: a.keywords.clone(),
            id: a.id.clone(),
            version: a.version.clone(),
        }
    }
}

impl From<Saved> for AppRecord {
    fn from(a: Saved) -> Self {
        Self { path: a.path, name: a.name, alternate_names: a.alternate_names, keywords: a.keywords, id: a.id, version: a.version }
    }
}

/// What one scan hands back: the folded slice and the records to snapshot.
pub struct ScanResult {
    prepared: Vec<Prepared>,
    saved: Vec<Saved>,
}

/// The catalog item for an app.
fn item(a: &AppRecord) -> Item {
    let mut item = Item::new(crate::shell::actions::ActionId::App(a.ident()).to_string(), a.name.clone(), Kind::App);
    item.alternate_titles = a.alternate_names.clone();
    item.keywords = a.keywords.clone();
    item.icon = Icon::File(a.path.clone());
    item.target = Some(a.path.clone());
    item
}

/// Two copies of one app name get their folder (and version) as a subtitle, so the rows differ
/// (Tinycast does the same for duplicate installs).
fn items(apps: &[AppRecord]) -> Vec<Item> {
    let mut items: Vec<Item> = apps.iter().map(item).collect();
    for i in 0..apps.len() {
        if apps.iter().filter(|o| o.name == apps[i].name).count() > 1 {
            let folder = apps[i].path.parent().map(|p| p.display().to_string()).unwrap_or_default();
            items[i].subtitle = Some(match &apps[i].version {
                Some(v) => format!("{v} · {folder}"),
                None => folder,
            });
        }
    }
    items
}

/// Publishes the snapshot from the last run, before any scan (the instant first frame).
pub fn load_snapshot(s: &mut App) {
    let c = core_mut(s);
    let saved: Vec<Saved> = c.store.read(&APPS);
    let apps: Vec<AppRecord> = saved.into_iter().map(AppRecord::from).collect();
    c.catalog.set("apps", items(&apps));
    crate::plugin_host::publish_apps(s);
}

/// Feeds the scan machine and runs its effects.
pub fn request(s: &mut App) {
    dispatch(s, ScanEvent::Requested, None);
}

pub fn finished(s: &mut App, result: ScanResult) {
    dispatch(s, ScanEvent::Finished, Some(result));
}

fn dispatch(s: &mut App, ev: ScanEvent, mut result: Option<ScanResult>) {
    let scan = &mut s.kernel.slots.get_mut(&SCAN).0;
    for effect in step(scan, ev) {
        match effect {
            ScanEffect::Start => start(s),
            ScanEffect::Publish => {
                if let Some(r) = result.take() {
                    let c = s.kernel.slots.get_mut(&CORE);
                    if c.catalog.set_prepared("apps", r.prepared) {
                        c.store.write(&APPS, &r.saved);
                        crate::plugin_host::publish_apps(s);
                    }
                }
            }
        }
    }
}

/// The scan machine's slot.
#[derive(Default)]
pub struct ScanSlot(pub Scan);

pub static SCAN: rycast_kernel::Slot<ScanSlot> = rycast_kernel::Slot::new();

fn start(s: &App) {
    let c = core(s);
    let (apps, inbox) = (c.os.apps.clone(), c.inbox.clone());
    let spawned = rune::task::spawn("rycast-app-scan", move || {
        let started = std::time::Instant::now();
        let found = apps.scan();
        let saved = found.iter().map(Saved::from).collect();
        // Folded here, off the UI thread: romanizing names is the costly part.
        let prepared = rycast_catalog::prepare(items(&found));
        eprintln!("rycast: scanned {} apps in {:.1} ms", found.len(), started.elapsed().as_secs_f64() * 1e3);
        inbox.send(Msg::Scanned(ScanResult { prepared, saved }));
    });
    if let Err(e) = spawned {
        eprintln!("rycast: can't start the app scan: {e}");
    }
}
