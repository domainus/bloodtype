//! The desktop's plugin host: loads Psychoscript JS plugins (built-in ones from the repository's
//! `plugins/` in debug builds, embedded by `build.rs` in release builds, then the user's own from
//! `<config>/plugins/<id>/`), publishes what they contribute into the catalog, calls their
//! functions and acts on the results (navigation, view data), runs their background tasks, and
//! answers their service calls (`services`, `gate`, `engines`).

pub mod authoring;
mod calendar;
pub mod done;
pub mod engines;
pub mod exec;
mod rycast;
pub mod gate;
pub mod install;
pub mod live;
mod launch;
pub mod services;
pub mod stored;
pub mod tasks;
pub mod toast;
pub mod alert;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::Tx;
use rycast_catalog::{Icon, Item, Kind};
use rycast_control::proto::PluginOrigin;
use rycast_kernel::Slot;
use rycast_platform::Paths;
use rycast_plugin_runtime::{CallId, Data, PluginHost, Snapshot, Target, ViewHook};
use serde_json::Value as Json;

use crate::App;
use crate::launcher::views::{Frame, Go, Nav, Source, ViewData};
use crate::shell::actions::ActionId;
use crate::shell::core::{core, core_mut};
use services::{HostServices, PluginShared};
pub use launch::{any_arguments, arguments_of, run_command};

#[cfg_attr(debug_assertions, allow(dead_code))] // Debug builds read plugins/ from disk.
mod builtin {
    include!(concat!(env!("OUT_DIR"), "/builtin_plugins.rs"));
}

/// Why a plugin function was called, so its result lands in the right place.
#[derive(Clone, Debug)]
pub enum Purpose {
    /// A view action: the result may be a [`Nav`].
    Nav { plugin: String },
    /// A root-search command, item or fallback: the result may be a [`Nav`]; with none, the
    /// launcher closes once it settles. The panel stays up until then, so a view it pushes
    /// lands in the open panel (hiding and re-showing lost the view to the old window's late
    /// focus-out), and a failure's toast can be read.
    Root { plugin: String },
    /// A view's `render` (or `onSearch`, `onLoadMore`) for the frame at `depth`, generation
    /// `generation`, asked with the search text `query`.
    Render { depth: usize, generation: u64, query: String },
    /// Run number `run` of a background task.
    Task { plugin: String, id: String, run: u64 },
    /// A text trigger's `expand()`: delete `chars` typed characters, then paste the result (or
    /// open the view it names).
    Expand { plugin: String, chars: usize },
}

pub struct PluginState {
    pub shared: Option<Rc<RefCell<PluginShared>>>,
    pub calls: HashMap<CallId, Purpose>,
    /// The plugin host revision last published into the catalog.
    pub seen: Option<u64>,
    pub snapshots: Vec<Snapshot>,
    /// Plugins loaded from the built-in set: pre-granted what they list.
    pub builtin: HashSet<String>,
    /// Installed plugins that are off, so not loaded ([`install`]).
    pub off: Vec<install::Off>,
    pub grants: gate::Grants,
    pub prompt: gate::Prompt,
    /// Plugins' `Alert.Confirm` questions, oldest first.
    pub alerts: alert::Alerts,
    pub tasks: tasks::Tasks,
    pub engines: engines::Engines,
    pub runs: rycast::RunBudget,
    /// The watch on plugins' store files ([`stored`]), once the window is up.
    pub store_watch: Option<rycast_os::watch::FolderWatch>,
}

impl Default for PluginState {
    fn default() -> Self {
        Self {
            shared: None,
            calls: HashMap::new(),
            seen: None,
            snapshots: Vec::new(),
            builtin: HashSet::new(),
            off: Vec::new(),
            grants: gate::Grants::default(),
            prompt: gate::Prompt::Idle,
            alerts: alert::Alerts::default(),
            tasks: tasks::Tasks::default(),
            engines: engines::Engines::default(),
            runs: rycast::RunBudget::default(),
            store_watch: None,
        }
    }
}

pub static PLUGINS: Slot<PluginState> = Slot::new();

/// Where plugin `id` came from.
pub fn origin(s: &App, id: &str) -> PluginOrigin {
    if state(s).builtin.contains(id) { PluginOrigin::BuiltIn } else { PluginOrigin::User }
}

pub fn state(s: &App) -> &PluginState {
    s.kernel.slots.get(&PLUGINS)
}

pub fn state_mut(s: &mut App) -> &mut PluginState {
    s.kernel.slots.get_mut(&PLUGINS)
}

/// Builds the host (with its services object) and loads every plugin.
pub fn load(kernel: &mut rycast_kernel::Kernel<App>, paths: &Paths) -> PluginHost {
    let (store, inbox) = {
        let c = kernel.slots.get(&crate::shell::core::CORE);
        (c.store.clone(), c.inbox.clone())
    };
    let st = kernel.slots.get_mut(&PLUGINS);
    let shared = st.shared.get_or_insert_with(|| Rc::new(RefCell::new(PluginShared::new(store.clone(), inbox)))).clone();
    st.grants = store.read(&crate::plugin_host::gate::GRANTS);
    let disabled = store.read(&install::DISABLED);
    let mut host = PluginHost::new(Rc::new(HostServices(shared)));
    let mut times = Vec::new();
    let mut off = Vec::new();
    let builtin = load_builtin(&mut host, &disabled, &mut off, &mut times);
    let (user, errors) = rycast_plugin_runtime::discover(&paths.user_plugins());
    host.record_errors(errors);
    for source in user {
        // Built-in plugins are read-only (Ryan, Dec 9): a user folder with a built-in's id
        // never replaces it.
        if builtin.contains(&source.manifest.id) {
            let message = "a built-in plugin has this id; built-in plugins can't be replaced, so rename this plugin".to_owned();
            host.record_errors([rycast_plugin_runtime::PluginError { plugin: source.manifest.id.clone(), message }]);
            continue;
        }
        if disabled.contains(&source.manifest.id) {
            off.push(install::Off { id: source.manifest.id.clone(), name: source.manifest.name.clone(), origin: PluginOrigin::User });
            continue;
        }
        timed(&mut host, source, &mut times);
    }
    // Plugins load on the UI thread before the first frame: keep their cost visible.
    let total: f64 = times.iter().map(|(_, ms)| ms).sum();
    if let Some((slowest, ms)) = times.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
        eprintln!("rycast: loaded {} plugins in {total:.1} ms (slowest: {slowest}, {ms:.1} ms)", times.len());
    }
    for e in host.errors() {
        eprintln!("rycast: {e}");
    }
    let st = kernel.slots.get_mut(&PLUGINS);
    if let Some(sh) = &st.shared {
        let mut sh = sh.borrow_mut();
        sh.facts.data = paths.data.clone();
        sh.facts.builtin = builtin.clone();
    }
    st.builtin = builtin;
    off.sort_by_key(|a| a.name.to_lowercase());
    st.off = off;
    st.seen = None;
    st.calls.clear();
    st.tasks.loads += 1;
    host
}

/// Loads built-in plugin `source`, or notes it in `off` when it is `disabled`.
fn builtin_one(host: &mut PluginHost, source: rycast_plugin_runtime::PluginSource, disabled: &std::collections::BTreeSet<String>, off: &mut Vec<install::Off>, times: &mut Vec<(String, f64)>) {
    if disabled.contains(&source.manifest.id) {
        off.push(install::Off { id: source.manifest.id.clone(), name: source.manifest.name.clone(), origin: PluginOrigin::BuiltIn });
    } else {
        timed(host, source, times);
    }
}

/// Loads one plugin (runs its setup), noting how long it took.
fn timed(host: &mut PluginHost, source: rycast_plugin_runtime::PluginSource, times: &mut Vec<(String, f64)>) {
    let id = source.manifest.id.clone();
    let start = std::time::Instant::now();
    host.load(source);
    times.push((id, start.elapsed().as_secs_f64() * 1000.0));
}

/// Debug builds read the repository's `plugins/` so a plugin edit needs no Rust build.
#[cfg(debug_assertions)]
fn load_builtin(host: &mut PluginHost, disabled: &std::collections::BTreeSet<String>, off: &mut Vec<install::Off>, times: &mut Vec<(String, f64)>) -> HashSet<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    let (found, errors) = rycast_plugin_runtime::discover(&dir);
    host.record_errors(errors);
    let ids = found.iter().map(|s| s.manifest.id.clone()).collect();
    for source in found {
        builtin_one(host, source, disabled, off, times);
    }
    ids
}

#[cfg(not(debug_assertions))]
fn load_builtin(host: &mut PluginHost, disabled: &std::collections::BTreeSet<String>, off: &mut Vec<install::Off>, times: &mut Vec<(String, f64)>) -> HashSet<String> {
    let mut ids = HashSet::new();
    for (manifest, files, assets) in builtin::BUILTIN {
        match rycast_plugin_runtime::embedded(manifest, files, assets) {
            Ok(source) => {
                ids.insert(source.manifest.id.clone());
                builtin_one(host, source, disabled, off, times);
            }
            Err(message) => host.record_errors([rycast_plugin_runtime::PluginError { plugin: "<embedded>".into(), message }]),
        }
    }
    ids
}

/// Reloads every plugin (the "Reload Plugins" command).
pub fn reload(s: &mut App) {
    let paths = core(s).paths.clone();
    // Store data changed outside Rycast (Quick AI editing a plugin's store) loads with it.
    if let Some(shared) = &state(s).shared {
        shared.borrow_mut().forget_data();
    }
    // Plugin views can't outlive their VMs: drop the first one and everything over it. Views the
    // host owns stay, so Quick AI saving a plugin keeps its chat on screen.
    let keep = s.launcher.stack.iter().position(|f| matches!(f.source, crate::launcher::views::Source::Plugin { .. })).unwrap_or(s.launcher.stack.len());
    s.launcher.stack.truncate(keep);
    s.plugins = load(&mut s.kernel, &paths);
}

/// The frame-clock poll: publishes changed contributions, lands finished calls, runs due
/// background tasks, then lets the VMs run their timers. Returns whether to redraw.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let mut redraw = sync(s);
    for (id, result) in s.plugins.take_results() {
        redraw = true;
        let Some(purpose) = state_mut(s).calls.remove(&id) else { continue };
        landed(s, purpose, result, tx);
    }
    redraw |= tasks::tick(s, now, tx);
    live::tick(s, now, tx);
    if let Some(shared) = state(s).shared.clone() {
        let out = toast::step(&mut shared.borrow_mut().toast, toast::Event::Tick(now));
        if let Some(at) = out.wake {
            tx.wake_at_key(TOAST_WAKE, at);
        }
        redraw |= out.changed;
        // What `Environment.Get` answers from, as of this frame.
        let theme = crate::theme::name(s);
        let mut sh = shared.borrow_mut();
        sh.facts.dark = crate::theme::showing(s) == rycast_ui::Appearance::Dark;
        if sh.facts.theme != theme {
            sh.facts.theme = theme;
        }
    }
    crate::shell::hud::tick(s, now, tx);
    crate::shell::banner::tick(s, now, tx);
    crate::surfaces::window_position::tick(s, now, tx);
    redraw | s.plugins.poll(now, tx)
}

const TOAST_WAKE: rune::WakeKey = rune::WakeKey::new(0x0074_6f61_7374); // "toast"

/// Publishes a reload's contributions (and rebuilds the calculator) right away rather than on
/// the next frame, so a plugin save can report what loaded.
pub fn sync_now(s: &mut App) {
    sync(s);
}

/// Republishes plugin commands and items into the catalog when the host's revision moved, and
/// restarts the engines the plugins need.
fn sync(s: &mut App) -> bool {
    let rev = s.plugins.revision();
    if state(s).seen == Some(rev) {
        return false;
    }
    let snaps = s.plugins.snapshots();
    {
        // Drop only the slices of plugins that went away: `Catalog::set` skips a slice whose
        // items didn't change, so one plugin re-adding its items (a snippet saved) doesn't refold
        // every other plugin's (two thousand emoji).
        let gone: Vec<String> = state(s).snapshots.iter().filter(|o| !snaps.iter().any(|n| n.plugin == o.plugin)).map(|o| o.plugin.clone()).collect();
        let c = core_mut(s);
        for plugin in gone {
            c.catalog.remove(&slice(&plugin));
        }
        for snap in &snaps {
            let mut items: Vec<Item> = snap
                .commands
                .iter()
                .filter(|cmd| !cmd.hidden)
                .map(|cmd| {
                    let mut item = Item::new(ActionId::plugin_command(&cmd.id).to_string(), cmd.title.clone(), Kind::PluginCommand);
                    item.subtitle = Some(cmd.subtitle.clone().unwrap_or_else(|| snap.name.clone()));
                    item.keywords = cmd.keywords.clone();
                    item.icon = cmd.icon.clone();
                    // The first text argument can be typed after a keyword ("weather oslo").
                    item.argument = cmd.arguments.iter().find(|a| matches!(a.kind, rycast_plugin_runtime::ArgumentKind::Text)).map(|a| a.placeholder.clone());
                    item
                })
                .collect();
            for g in &snap.groups {
                items.extend(g.items.iter().map(|it| {
                    let id = ActionId::PluginItem { plugin: snap.plugin.clone(), group: g.id.clone(), item: it.id.clone() };
                    let mut item = Item::new(id.to_string(), it.title.clone(), Kind::PluginItem);
                    item.subtitle = Some(it.subtitle.clone().unwrap_or_else(|| snap.name.clone()));
                    item.keywords = it.keywords.clone();
                    item.icon = it.icon.clone();
                    item.argument = it.argument.clone();
                    item
                }));
            }
            c.catalog.set(&slice(&snap.plugin), items);
        }
    }
    let st = state_mut(s);
    if let Some(shared) = &st.shared {
        let mut sh = shared.borrow_mut();
        sh.defaults = snaps
            .iter()
            .map(|snap| {
                let d = snap.prefs.iter().filter(|p| p.default != Data::Nil).map(|p| (p.id.clone(), p.default.to_json())).collect();
                (snap.plugin.clone(), d)
            })
            .collect();
    }
    st.snapshots = snaps;
    st.seen = Some(rev);
    // A preview run only draws: no background tasks, watchers or key monitor.
    let live = !crate::control::preview::previewing();
    if live {
        engines::sync(s);
    }
    let snaps = std::mem::take(&mut state_mut(s).snapshots);
    if live {
        tasks::sync(s, &snaps);
    }
    crate::surfaces::calculator::sync(s, &snaps);
    state_mut(s).snapshots = snaps;
    true
}

/// Whether a loaded plugin has command `id` (`plugin.local`), hidden ones included.
pub fn has_command(s: &App, id: &str) -> bool {
    state(s).snapshots.iter().flat_map(|p| &p.commands).any(|c| c.id == id)
}

/// A plugin's display name.
pub fn name(s: &App, plugin: &str) -> String {
    state(s).snapshots.iter().find(|p| p.plugin == plugin).map_or_else(|| plugin.to_owned(), |p| p.name.clone())
}

/// The icon of the command that opens `view` of `plugin`, else the plugin's.
pub fn view_icon(s: &App, plugin: &str, view: &str) -> Icon {
    let snap = state(s).snapshots.iter().find(|p| p.plugin == plugin);
    snap.and_then(|p| p.commands.iter().find(|c| c.opens_view.as_deref() == Some(view) && c.icon != Icon::None)).map_or_else(|| icon(s, plugin), |c| c.icon.clone())
}

/// A plugin's icon: its first command's that has one (the plugin itself has none).
pub fn icon(s: &App, plugin: &str) -> Icon {
    let snap = state(s).snapshots.iter().find(|p| p.plugin == plugin);
    snap.and_then(|p| p.commands.iter().find(|c| c.icon != Icon::None)).map_or(Icon::None, |c| c.icon.clone())
}

fn invoke(s: &mut App, plugin: &str, target: Target, args: Vec<Data>, purpose: Purpose) {
    match s.plugins.invoke(plugin, &target, args) {
        Ok(id) => {
            state_mut(s).calls.insert(id, purpose);
        }
        Err(e) => {
            if let Some(shared) = &state(s).shared {
                shared.borrow_mut().note(plugin, rycast_control::proto::LogKind::Error, e.to_string());
            }
            toast(s, format!("{e}"));
        }
    }
}

/// Shows a message at the foot of the launcher.
pub fn toast(s: &mut App, message: String) {
    eprintln!("rycast: {message}");
    toast_event(s, toast::Event::Show(toast::Toast::host(message)));
}

/// Steps the toast's state machine.
pub fn toast_event(s: &App, ev: toast::Event) {
    if let Some(shared) = &state(s).shared {
        toast::step(&mut shared.borrow_mut().toast, ev);
    }
}

/// Reads the toast showing now, if any.
pub fn with_toast<R>(s: &App, f: impl FnOnce(Option<&toast::Toast>) -> R) -> R {
    match &state(s).shared {
        Some(sh) => f(sh.borrow().toast.showing()),
        None => f(None),
    }
}

/// Clears the toast (the panel opened or closed).
pub fn clear_toast(s: &App) {
    toast_event(s, toast::Event::Clear);
}

/// Runs an `AddItems` row: `run(itemId, argument)`.
pub fn run_item(s: &mut App, plugin: &str, group: &str, item: &str, argument: Option<&str>) {
    let plugin = plugin.to_owned();
    let mut args = vec![Data::String(item.to_owned())];
    if let Some(text) = argument {
        args.push(Data::String(text.to_owned()));
    }
    invoke(s, &plugin, Target::Group(group.to_owned()), args, Purpose::Root { plugin: plugin.clone() });
}

/// Runs a fallback with the query.
pub fn run_fallback(s: &mut App, plugin: &str, id: &str, query: &str) {
    let plugin = plugin.to_owned();
    invoke(s, &plugin, Target::Fallback(id.to_owned()), vec![Data::String(query.trim().to_owned())], Purpose::Root { plugin: plugin.clone() });
}

/// The catalog slice holding one plugin's commands and items.
fn slice(plugin: &str) -> String {
    format!("plugin {plugin}")
}

pub struct FallbackRow {
    pub action: ActionId,
    pub title: String,
    pub icon: Icon,
    pub plugin_name: String,
}

pub fn fallbacks(s: &App) -> Vec<FallbackRow> {
    state(s)
        .snapshots
        .iter()
        .flat_map(|p| {
            p.fallbacks.iter().map(|f| FallbackRow {
                action: ActionId::Fallback { plugin: p.plugin.clone(), fallback: f.id.clone() },
                title: f.title.clone(),
                icon: f.icon.clone(),
                plugin_name: p.name.clone(),
            })
        })
        .collect()
}

/// Pushes a plugin view and asks it to render.
pub fn push(s: &mut App, plugin: &str, view: &str, props: Json, tx: &mut Tx) {
    let title = state(s)
        .snapshots
        .iter()
        .find(|p| p.plugin == plugin)
        .and_then(|p| p.views.iter().find(|v| v.id == view))
        .map_or_else(|| view.to_owned(), |v| v.title.clone());
    let picked = match s.launcher.phase {
        crate::launcher::Phase::Open { picked } => picked,
        _ => 0,
    };
    let saved = s.launcher.query.text.clone();
    s.launcher.query.clear();
    s.launcher.stack.push(Frame::plugin(plugin, view, title, props, saved, picked));
    if matches!(s.launcher.phase, crate::launcher::Phase::Hidden) {
        crate::launcher::view::dispatch(s, crate::launcher::Event::Summon, tx);
    }
    crate::launcher::view::dispatch(s, crate::launcher::Event::Pushed, tx);
    render(s, Ask::Render);
}

/// Whether `action` is a plugin command that opens a view (one added with `AddView`).
pub fn opens_view(s: &App, action: &ActionId) -> bool {
    let ActionId::PluginCommand { id, .. } = action else { return false };
    state(s).snapshots.iter().flat_map(|p| &p.commands).any(|c| &c.id == id && c.opens_view.is_some())
}

/// What a render of the top frame asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// `render(props, query, filter)`.
    Render,
    /// A searchable view's `onSearch(query, props, filter)`.
    Search,
    /// `onLoadMore(props, query, filter)`.
    LoadMore,
}

/// Asks the top frame for its data again, with the search text showing now.
pub fn render(s: &mut App, ask: Ask) {
    let depth = s.launcher.stack.len();
    let query = s.launcher.query.text.clone();
    let Some(frame) = s.launcher.stack.last_mut() else { return };
    let Source::Plugin { plugin, view } = frame.source.clone() else { return };
    frame.generation += 1;
    let generation = frame.generation;
    let props = Data::from_json(&frame.props);
    let filter = frame.live.filter.clone().map_or(Data::Nil, Data::String);
    let q = Data::String(query.clone());
    let (hook, args) = match ask {
        Ask::Render => (ViewHook::Render, vec![props, q, filter]),
        Ask::Search => (ViewHook::Search, vec![q, props, filter]),
        Ask::LoadMore => (ViewHook::LoadMore, vec![props, q, filter]),
    };
    invoke(s, &plugin, Target::View(view, hook), args, Purpose::Render { depth, generation, query });
}

/// Runs an action of the top view: `onAction(actionId, itemId, props)` (with the date a
/// PickDate action picked), or `onSubmit(values)`.
pub fn view_action(s: &mut App, action: &str, item: Option<String>, date: Option<String>) {
    let Some(frame) = s.launcher.stack.last() else { return };
    let Source::Plugin { plugin, view } = frame.source.clone() else { return };
    let props = Data::from_json(&frame.props);
    let is_submit = frame.data().is_some_and(ViewData::is_form) && item.is_none() && date.is_none();
    let (hook, args) = if is_submit {
        let values = Data::from_json(&Json::Object(frame.values()));
        crate::launcher::form::submitted(s);
        (ViewHook::Submit, vec![values, props])
    } else {
        let mut args = vec![Data::String(action.to_owned()), item.map_or(Data::Nil, Data::String), props];
        args.extend(date.map(Data::String));
        (ViewHook::Action, args)
    };
    invoke(s, &plugin.clone(), Target::View(view, hook), args, Purpose::Nav { plugin });
}

/// A field of the top form changed: `onChange(fieldId, values, props)`, when the view has one.
pub fn view_change(s: &mut App, field: &str) {
    let Some(frame) = s.launcher.stack.last() else { return };
    let Source::Plugin { plugin, view } = frame.source.clone() else { return };
    let listens = state(s).snapshots.iter().find(|p| p.plugin == plugin).and_then(|p| p.views.iter().find(|v| v.id == view)).is_some_and(|v| v.hooks.contains(&ViewHook::Change));
    if !listens {
        return;
    }
    let args = vec![Data::String(field.to_owned()), Data::from_json(&Json::Object(frame.values())), Data::from_json(&frame.props)];
    invoke(s, &plugin.clone(), Target::View(view, ViewHook::Change), args, Purpose::Nav { plugin });
}

fn landed(s: &mut App, purpose: Purpose, result: Result<Data, String>, tx: &mut Tx) {
    if let Err(e) = &result {
        // Who failed, and where, for `rycast plugins log`.
        let who: Option<(String, Option<String>)> = match &purpose {
            Purpose::Nav { plugin } | Purpose::Root { plugin } => Some((plugin.clone(), None)),
            // The task's own state machine logs its failures, timeouts included.
            Purpose::Task { .. } => None,
            Purpose::Render { depth, .. } => s.launcher.stack.get(depth.wrapping_sub(1)).and_then(|f| match &f.source {
                Source::Plugin { plugin, view } => Some((plugin.clone(), Some(format!("view {view}")))),
                _ => None,
            }),
            Purpose::Expand { .. } => None,
        };
        if let (Some((plugin, place)), Some(shared)) = (who, &state(s).shared) {
            let text = place.map_or_else(|| e.clone(), |w| format!("{w}: {e}"));
            shared.borrow_mut().note(&plugin, rycast_control::proto::LogKind::Error, text);
        }
    }
    match (purpose, result) {
        (Purpose::Render { depth, generation, query }, result) => {
            let Some(frame) = s.launcher.stack.get(depth.wrapping_sub(1)) else { return };
            if frame.generation != generation {
                return;
            }
            // Image assets name files in the plugin's own folder.
            let plugin = match &frame.source {
                Source::Plugin { plugin, .. } => plugin.clone(),
                _ => String::new(),
            };
            let decoded = result.and_then(|mut d| {
                rycast_plugin_runtime::qualify_assets(&mut d, &plugin);
                d.decode::<ViewData>().map_err(|e| format!("render returned bad data: {e}"))
            });
            let first = !matches!(frame.content, crate::launcher::views::Content::Ready { .. });
            let source = frame.source.clone();
            match decoded {
                Ok(data) => {
                    // A form's first render starts from its stored values and draft.
                    let form = data.is_form();
                    let seeds = match (&source, form && first) {
                        (Source::Plugin { plugin, view }, true) => crate::launcher::form::seeds(s, plugin, view, &data),
                        _ => Default::default(),
                    };
                    let top = depth == s.launcher.stack.len();
                    let Some(frame) = s.launcher.stack.get_mut(depth - 1) else { return };
                    frame.land_seeded(data, &seeds);
                    // An `autoFocus` field that isn't text takes focus on a form's first render.
                    let focus = match &frame.content {
                        crate::launcher::views::Content::Ready { data, fields, .. } if first => crate::launcher::form::focus_key(data.fields(), fields),
                        _ => None,
                    };
                    // A form's fields take the typing; anything else gives it back to the search
                    // field (a list pushed by a form's submit, say).
                    if top {
                        s.launcher.query.focused = !form;
                        if let Some(key) = focus {
                            tx.focus(key, false);
                        }
                        live::landed(s, &query, tx);
                    }
                }
                Err(e) => {
                    if let Some(frame) = s.launcher.stack.get_mut(depth - 1) {
                        frame.content = crate::launcher::views::Content::Failed(e);
                    }
                }
            }
        }
        (Purpose::Nav { plugin }, Ok(data)) => {
            let nav: Nav = data.decode().unwrap_or_default();
            navigate(s, &plugin, nav, tx);
        }
        (Purpose::Root { plugin }, Ok(data)) => {
            let nav: Nav = data.decode().unwrap_or_default();
            let opens = matches!(nav.go, Go::Push { .. });
            navigate(s, &plugin, nav, tx);
            if !opens && s.launcher.stack.is_empty() {
                crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
            }
        }
        (Purpose::Task { plugin, id, run }, result) => tasks::settled(s, &plugin, &id, run, result),
        (Purpose::Expand { plugin, chars }, Ok(data)) => engines::expand(s, chars, engines::Expansion::decode(&data), &plugin),
        (_, Err(e)) => toast(s, e),
    }
}

/// Acts on a [`Nav`] a plugin returned.
pub fn navigate(s: &mut App, plugin: &str, nav: Nav, tx: &mut Tx) {
    // Where to go first: popping restores the query below, which `clearSearchBar` then empties.
    match nav.go {
        Go::Push { view, props } => push(s, plugin, &view, props, tx),
        Go::Pop => crate::launcher::view::pop(s, tx),
        Go::PopToRoot => crate::launcher::view::pop_to_root(s, tx),
        Go::Close => crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx),
        Go::Reload => render(s, Ask::Render),
        Go::Stay => {}
    }
    if nav.clear_search {
        crate::launcher::view::clear_search(s, tx);
    }
}

/// Every preference a plugin declared, for Settings.
pub fn prefs(s: &App) -> Vec<(String, String, rycast_plugin_runtime::PreferenceInfo)> {
    state(s).snapshots.iter().flat_map(|p| p.prefs.iter().map(|pr| (p.plugin.clone(), p.name.clone(), pr.clone()))).collect()
}
