//! The host side of every plugin service. Synchronous methods (`Store`, `Preferences.Get`,
//! `Toast`, `Log`, `Apps.List`) answer at once from [`PluginShared`]; every asynchronous one goes
//! to the UI thread through the inbox, where the permission gate checks it (and may ask the
//! user) and `engines::exec` runs it, off the UI thread where it blocks.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use rycast_plugin_runtime::{Call, Completer, Data, Services};
use rycast_store::Store;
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
    /// The newest `Toast.Show` text.
    pub toast: Option<String>,
    /// (action id, name, path) of every installed app, for `Apps.List`.
    pub apps: Vec<(String, String, String)>,
}

impl PluginShared {
    pub fn new(store: Store, inbox: Inbox) -> Self {
        let prefs = store.read("preferences");
        Self { store, inbox, data: HashMap::new(), prefs, defaults: HashMap::new(), toast: None, apps: Vec::new() }
    }

    fn data(&mut self, plugin: &str) -> &mut BTreeMap<String, Json> {
        let store = &self.store;
        self.data.entry(plugin.to_owned()).or_insert_with(|| store.scope("plugins").scope(plugin).read("store"))
    }

    fn save_data(&mut self, plugin: &str) {
        let data = self.data(plugin).clone();
        self.store.scope("plugins").scope(plugin).write("store", &data);
    }

    /// A preference's value: the user's, else the plugin's default.
    pub fn pref(&self, plugin: &str, id: &str) -> Option<Json> {
        self.prefs.get(plugin).and_then(|m| m.get(id)).or_else(|| self.defaults.get(plugin).and_then(|m| m.get(id))).cloned()
    }

    pub fn set_pref(&mut self, plugin: &str, id: &str, value: Json) {
        self.prefs.entry(plugin.to_owned()).or_default().insert(id.to_owned(), value);
        self.store.write("preferences", &self.prefs);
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
        match (call.service.as_str(), call.method.as_str()) {
            ("Log", m) => {
                let msg = call.args.first().map(|d| d.as_str().map_or_else(|| d.to_json().to_string(), str::to_owned)).unwrap_or_default();
                eprintln!("[plugin {p}] {}{msg}", if m == "Warn" { "warning: " } else { "" });
                Ok(Data::Nil)
            }
            ("Store", "Get") => Ok(sh.data(p).get(&arg_str(&call, 0)).map(Data::from_json).unwrap_or_default()),
            ("Store", "Set") => {
                let value = call.args.get(1).map(Data::to_json).unwrap_or(Json::Null);
                sh.data(p).insert(arg_str(&call, 0), value);
                sh.save_data(p);
                Ok(Data::Nil)
            }
            ("Store", "Delete") => {
                sh.data(p).remove(&arg_str(&call, 0));
                sh.save_data(p);
                Ok(Data::Nil)
            }
            ("Store", "Keys") => Ok(Data::List(sh.data(p).keys().map(|k| Data::String(k.clone())).collect())),
            ("Preferences", "Get") => Ok(sh.pref(p, &arg_str(&call, 0)).as_ref().map(Data::from_json).unwrap_or_default()),
            ("Toast", "Show") => {
                sh.toast = Some(arg_str(&call, 0));
                let inbox = sh.inbox.clone();
                drop(sh);
                inbox.send(Msg::Engine(EngineEvent::Redraw));
                Ok(Data::Nil)
            }
            ("Apps", "List") => Ok(Data::List(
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
            (s, m) => Err(format!("{s}.{m} is not a synchronous method")),
        }
    }

    fn call(&self, call: Call, done: Completer) {
        let inbox = self.0.borrow().inbox.clone();
        inbox.send(Msg::Engine(EngineEvent::Call(call, done)));
    }
}
