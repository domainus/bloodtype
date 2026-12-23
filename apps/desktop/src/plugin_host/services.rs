//! The host side of every plugin service. Synchronous methods (`Store`, `Preferences.Get`,
//! `Toast.Hide`, `HUD`, `Environment`, `Log`) answer at once from [`PluginShared`]; every asynchronous one goes
//! to the UI thread through the inbox, where the permission gate checks it (and may ask the
//! user) and `engines::exec` runs it, off the UI thread where it blocks.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use rycast_plugin_runtime::{Call, Completer, Data, Services};
use rycast_plugin_spec::Method;
use rycast_store::{Doc, Store};

/// The users' preference values: plugin → preference id → value.
const PREFS: Doc<HashMap<String, BTreeMap<String, Json>>> = Doc::new("preferences");
/// One plugin's `Store` data, in its own folder.
const DATA: Doc<BTreeMap<String, Json>> = Doc::new("store");
use serde_json::Value as Json;

use super::engines::EngineEvent;
use crate::shell::core::{Inbox, Msg};

/// What synchronous service calls read and write. Shared by the services object (inside each
/// plugin VM's closures) and the desktop's plugin state.
pub struct PluginShared {
    pub store: Store,
    pub inbox: Inbox,
    /// Each plugin's `Store` data, read from disk on first use.
    data: HashMap<String, BTreeMap<String, Json>>,
    /// Hashes of the store files Rycast wrote lately, per plugin, so the watcher can tell them
    /// from someone else's ([`super::stored`]).
    written: HashMap<String, std::collections::VecDeque<u64>>,
    /// Each plugin's non-secret preference values (`Settings → Extensions`).
    pub prefs: HashMap<String, BTreeMap<String, Json>>,
    /// Each plugin's preference defaults, from `AddPreference`.
    pub defaults: HashMap<String, BTreeMap<String, Json>>,
    /// The toast at the launcher's foot.
    pub toast: super::toast::Toasts,
    pub facts: Facts,
    /// What plugins logged, toasted and threw lately, oldest first (`rycast plugins log`).
    pub journal: std::collections::VecDeque<(String, rycast_control::proto::LogEntry)>,
}

/// How many journal lines are kept, across all plugins.
const JOURNAL: usize = 500;

/// How many of its own writes to one store file Rycast remembers: a burst of `Store.Set`s lands
/// as fewer files than that, so the watcher never mistakes one of them for someone else's.
const WRITTEN: usize = 16;

/// What a store file the watcher read is to the data Rycast holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside {
    /// The same data, or one of Rycast's own writes landing late.
    Ours,
    /// Someone else changed it; Rycast holds the new data now.
    Changed,
}

fn hash(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// What `Environment.Get` reads that only the UI thread knows, refreshed on the frame clock.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub dark: bool,
    pub theme: String,
    /// The data folder; each plugin's support folder is `plugins/<id>/support` in it.
    pub data: std::path::PathBuf,
    pub builtin: std::collections::HashSet<String>,
}

impl PluginShared {
    pub fn new(store: Store, inbox: Inbox) -> Self {
        let prefs = store.read(&PREFS);
        Self { store, inbox, data: HashMap::new(), written: HashMap::new(), prefs, defaults: HashMap::new(), toast: super::toast::Toasts::Hidden, facts: Facts::default(), journal: std::collections::VecDeque::new() }
    }

    /// Notes a plugin's log line, toast or error for `rycast plugins log`.
    pub fn note(&mut self, plugin: &str, kind: rycast_control::proto::LogKind, text: String) {
        let at_ms = rycast_platform::wall_ms();
        if self.journal.len() == JOURNAL {
            self.journal.pop_front();
        }
        self.journal.push_back((plugin.to_owned(), rycast_control::proto::LogEntry { at_ms, kind, text }));
    }

    fn data(&mut self, plugin: &str) -> &mut BTreeMap<String, Json> {
        let store = &self.store;
        self.data.entry(plugin.to_owned()).or_insert_with(|| store.scope("plugins").scope(plugin).read(&DATA))
    }

    fn save_data(&mut self, plugin: &str) {
        let data = self.data(plugin).clone();
        // The bytes `Store::write` puts on disk, remembered so the watcher knows them.
        if let Ok(bytes) = serde_json::to_vec_pretty(&data) {
            let written = self.written.entry(plugin.to_owned()).or_default();
            if written.len() == WRITTEN {
                written.pop_front();
            }
            written.push_back(hash(&bytes));
        }
        self.store.scope("plugins").scope(plugin).write(&DATA, &data);
    }

    /// Drops every plugin's `Store` data, so the next read comes from disk (a plugin reload
    /// picks up a file changed outside Rycast). Waits for pending writes first.
    pub fn forget_data(&mut self) {
        self.store.flush();
        self.data.clear();
        self.written.clear();
    }

    /// The watcher read plugin `plugin`'s store file: `bytes`, parsed as `data`. Someone else's
    /// change replaces what Rycast holds.
    pub fn outside(&mut self, plugin: &str, bytes: &[u8], data: BTreeMap<String, Json>) -> Outside {
        if self.written.get(plugin).is_some_and(|w| w.contains(&hash(bytes))) {
            return Outside::Ours;
        }
        // Not loaded yet: the plugin's first read gets the file as it is now.
        let Some(held) = self.data.get_mut(plugin) else { return Outside::Ours };
        if *held == data {
            return Outside::Ours;
        }
        *held = data;
        self.written.remove(plugin);
        Outside::Changed
    }

    /// A preference's value: the user's, else the plugin's default.
    pub fn pref(&self, plugin: &str, id: &str) -> Option<Json> {
        self.prefs.get(plugin).and_then(|m| m.get(id)).or_else(|| self.defaults.get(plugin).and_then(|m| m.get(id))).cloned()
    }

    /// Forgets an uninstalled plugin: its preferences, held data and log.
    pub fn forget_plugin(&mut self, plugin: &str) {
        if self.prefs.remove(plugin).is_some() {
            self.store.write(&PREFS, &self.prefs);
        }
        self.data.remove(plugin);
        self.written.remove(plugin);
        self.defaults.remove(plugin);
        self.journal.retain(|(p, _)| p != plugin);
    }

    pub fn set_pref(&mut self, plugin: &str, id: &str, value: Json) {
        self.prefs.entry(plugin.to_owned()).or_default().insert(id.to_owned(), value);
        self.store.write(&PREFS, &self.prefs);
    }
}

pub struct HostServices(pub Rc<RefCell<PluginShared>>);

fn arg_str(call: &Call, i: usize) -> String {
    call.args.get(i).and_then(Data::as_str).unwrap_or_default().to_owned()
}

impl Services for HostServices {
    fn call_sync(&self, call: Call) -> Result<Data, String> {
        let mut sh = self.0.borrow_mut();
        let p = call.plugin.as_str();
        match call.method {
            Method::LogInfo | Method::LogWarn => {
                let msg = call.args.first().map(|d| d.as_str().map_or_else(|| d.to_json().to_string(), str::to_owned)).unwrap_or_default();
                eprintln!("[plugin {p}] {}{msg}", if call.method == Method::LogWarn { "warning: " } else { "" });
                let kind = if call.method == Method::LogWarn { rycast_control::proto::LogKind::Warning } else { rycast_control::proto::LogKind::Info };
                sh.note(p, kind, msg);
                Ok(Data::Nil)
            }
            Method::StoreGet => Ok(sh.data(p).get(&arg_str(&call, 0)).map(Data::from_json).unwrap_or_default()),
            Method::StoreSet => {
                let value = call.args.get(1).map(Data::to_json).unwrap_or(Json::Null);
                sh.data(p).insert(arg_str(&call, 0), value);
                sh.save_data(p);
                Ok(Data::Nil)
            }
            Method::StoreDelete => {
                sh.data(p).remove(&arg_str(&call, 0));
                sh.save_data(p);
                Ok(Data::Nil)
            }
            Method::StoreKeys => Ok(Data::List(sh.data(p).keys().map(|k| Data::String(k.clone())).collect())),
            Method::PreferencesGet => Ok(sh.pref(p, &arg_str(&call, 0)).as_ref().map(Data::from_json).unwrap_or_default()),
            Method::ToastHide => {
                let id = call.args.first().and_then(Data::as_str).map(str::to_owned);
                let out = super::toast::step(&mut sh.toast, super::toast::Event::Hide { plugin: p.to_owned(), id });
                let inbox = sh.inbox.clone();
                drop(sh);
                if out.changed {
                    inbox.send(Msg::Engine(EngineEvent::Redraw));
                }
                Ok(Data::Nil)
            }
            Method::HUDShow => {
                sh.note(p, rycast_control::proto::LogKind::Toast, arg_str(&call, 0));
                let inbox = sh.inbox.clone();
                drop(sh);
                inbox.send(Msg::Engine(EngineEvent::Hud(arg_str(&call, 0))));
                Ok(Data::Nil)
            }
            Method::EnvironmentGet => {
                let f = &sh.facts;
                let support = f.data.join("plugins").join(p).join("support");
                std::fs::create_dir_all(&support).map_err(|e| format!("can't make {}: {e}", support.display()))?;
                let text = |t: &str| Data::String(t.to_owned());
                Ok(Data::Map(
                    [
                        ("appearance", text(if f.dark { "dark" } else { "light" })),
                        ("theme", text(&f.theme)),
                        ("bloodtypeVersion", text(env!("CARGO_PKG_VERSION"))),
                        ("rycastVersion", text(env!("CARGO_PKG_VERSION"))),
                        ("platform", text(if cfg!(target_os = "macos") { "macos" } else { "linux" })),
                        ("supportPath", Data::String(support.display().to_string())),
                        ("builtIn", Data::Bool(f.builtin.contains(p))),
                    ]
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), v))
                    .collect(),
                ))
            }
            m => Err(format!("{m} is not a synchronous method")),
        }
    }

    fn call(&self, call: Call, done: Completer) {
        let inbox = self.0.borrow().inbox.clone();
        inbox.send(Msg::Engine(EngineEvent::Call(call, super::done::Done::Js(done))));
    }
}
