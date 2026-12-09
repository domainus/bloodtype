//! The host side of every plugin service. Synchronous methods (`Store`, `Preferences.Get`,
//! `Toast`, `Log`, `Apps.List`) answer at once from [`PluginShared`]; every asynchronous one goes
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
    /// Each plugin's non-secret preference values (`Settings → Extensions`).
    pub prefs: HashMap<String, BTreeMap<String, Json>>,
    /// Each plugin's preference defaults, from `AddPreference`.
    pub defaults: HashMap<String, BTreeMap<String, Json>>,
    /// The newest `Toast.Show` (or host) message.
    pub toast: Toast,
    /// (action id, name, path) of every installed app, for `Apps.List`.
    pub apps: Vec<(String, String, String)>,
    /// What plugins logged, toasted and threw lately, oldest first (`rycast plugins log`).
    pub journal: std::collections::VecDeque<(String, rycast_control::proto::LogEntry)>,
}

/// How many journal lines are kept, across all plugins.
const JOURNAL: usize = 500;

/// The message at the launcher's foot: an explicit state, timed on the frame clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Toast {
    #[default]
    Hidden,
    /// Set, and not yet seen by the frame clock (which starts its timer).
    New(String),
    /// Showing until the clock reaches `until` (seconds).
    Showing { text: String, until: f64 },
}

impl Toast {
    /// How long a message shows.
    pub const SECONDS: f64 = 3.0;

    pub fn text(&self) -> Option<&str> {
        match self {
            Toast::Hidden => None,
            Toast::New(t) | Toast::Showing { text: t, .. } => Some(t),
        }
    }

    /// Advances the timer; returns the time to wake at, if any, and whether anything changed.
    pub fn tick(&mut self, now: f64) -> (Option<f64>, bool) {
        match self {
            Toast::Hidden => (None, false),
            Toast::New(text) => {
                let until = now + Self::SECONDS;
                *self = Toast::Showing { text: std::mem::take(text), until };
                (Some(until), true)
            }
            Toast::Showing { until, .. } if now >= *until => {
                *self = Toast::Hidden;
                (None, true)
            }
            Toast::Showing { until, .. } => (Some(*until), false),
        }
    }
}

impl PluginShared {
    pub fn new(store: Store, inbox: Inbox) -> Self {
        let prefs = store.read(&PREFS);
        Self { store, inbox, data: HashMap::new(), prefs, defaults: HashMap::new(), toast: Toast::Hidden, apps: Vec::new(), journal: std::collections::VecDeque::new() }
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
        self.store.scope("plugins").scope(plugin).write(&DATA, &data);
    }

    /// A preference's value: the user's, else the plugin's default.
    pub fn pref(&self, plugin: &str, id: &str) -> Option<Json> {
        self.prefs.get(plugin).and_then(|m| m.get(id)).or_else(|| self.defaults.get(plugin).and_then(|m| m.get(id))).cloned()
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
            Method::ToastShow => {
                sh.note(p, rycast_control::proto::LogKind::Toast, arg_str(&call, 0));
                sh.toast = Toast::New(arg_str(&call, 0));
                let inbox = sh.inbox.clone();
                drop(sh);
                inbox.send(Msg::Engine(EngineEvent::Redraw));
                Ok(Data::Nil)
            }
            Method::AppsList => Ok(Data::List(
                sh.apps
                    .iter()
                    .map(|(id, name, path)| {
                        Data::Map(BTreeMap::from([
                            ("id".to_owned(), Data::String(id.clone())),
                            ("name".to_owned(), Data::String(name.clone())),
                            ("path".to_owned(), Data::String(path.clone())),
                        ]))
                    })
                    .collect(),
            )),
            m => Err(format!("{m} is not a synchronous method")),
        }
    }

    fn call(&self, call: Call, done: Completer) {
        let inbox = self.0.borrow().inbox.clone();
        inbox.send(Msg::Engine(EngineEvent::Call(call, done)));
    }
}
