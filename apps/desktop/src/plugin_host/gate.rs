//! The permission gate: whether a plugin's service call may run, and the prompt that asks the
//! user. Follows the design's permission states: undeclared (never reaches here: the runtime
//! refuses it), unasked, asking, granted, denied. Built-in plugins are pre-granted; permissions
//! the contract marks `prompt: false` need no answer.

use std::collections::{BTreeMap, VecDeque};

use rycast_control::proto::PluginOrigin;
use rycast_plugin_runtime::Call;

use super::done::Done;
use rycast_plugin_spec::{Manifest, Need, Permission};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grant {
    Granted,
    Denied,
}

/// Where [`Grants`] are saved.
pub const GRANTS: rycast_store::Doc<Grants> = rycast_store::Doc::new("grants");

/// The user's answers: plugin → permission → grant. Saved as `grants.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Grants(pub BTreeMap<String, BTreeMap<Permission, Grant>>);

impl Grants {
    pub fn get(&self, plugin: &str, permission: &Permission) -> Option<Grant> {
        self.0.get(plugin).and_then(|m| m.get(permission)).copied()
    }

    pub fn set(&mut self, plugin: &str, permission: &Permission, grant: Option<Grant>) {
        let m = self.0.entry(plugin.to_owned()).or_default();
        match grant {
            Some(g) => {
                m.insert(permission.clone(), g);
            }
            None => {
                m.remove(permission);
            }
        }
    }
}

/// What to do with one call.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Refuse(String),
    /// Ask the user for this permission first.
    Ask(Permission),
}

/// The permission a call needs, resolved (a host permission gets the URL's host; `Rycast.Run`
/// needs `rycast` for a command that changes something, nothing for one that only reads).
pub fn needed(call: &Call) -> Result<Option<Permission>, String> {
    if call.method == rycast_plugin_spec::Method::BloodTypeRun {
        let name = call.args.first().and_then(|d| d.as_str()).unwrap_or_default();
        return match rycast_control::plugins::allowed(name) {
            Some(def) if def.plugin == rycast_control::proto::Policy::Act => Ok(Some(Permission::Bloodtype)),
            Some(_) => Ok(None),
            None => Err(format!("`{name}` isn't a command plugins may run")),
        };
    }
    match call.method.need() {
        None => Ok(None),
        Some(Need::AnyHost(kind)) => {
            let url = call.args.first().and_then(|d| d.as_str()).unwrap_or_default();
            let host = rycast_os::net::host_of(url).ok_or_else(|| format!("not an http(s) URL: {url}"))?;
            Ok(Some(kind.with(host)))
        }
        Some(Need::Permission(p)) => Ok(Some(p)),
    }
}

pub fn decide(grants: &Grants, manifest: &Manifest, origin: PluginOrigin, call: &Call) -> Decision {
    let permission = match needed(call) {
        Ok(None) => return Decision::Allow,
        Ok(Some(p)) => p,
        Err(e) => return Decision::Refuse(e),
    };
    if !manifest.permissions.contains(&permission) {
        return Decision::Refuse(format!("`{permission}` is not in {}'s plugin.toml permissions", manifest.id));
    }
    if origin == PluginOrigin::BuiltIn || !permission.prompt() {
        return Decision::Allow;
    }
    match grants.get(&manifest.id, &permission) {
        Some(Grant::Granted) => Decision::Allow,
        Some(Grant::Denied) => Decision::Refuse(format!("{} was denied `{permission}` (Settings → Extensions resets it)", manifest.id)),
        None => Decision::Ask(permission),
    }
}

/// Calls parked behind one question.
pub struct Ask {
    pub plugin: String,
    pub name: String,
    pub permission: Permission,
    pub waiting: Vec<(Call, Done)>,
}

/// The prompt's state: idle, or asking one question with more queued behind it.
#[derive(Default)]
pub enum Prompt {
    #[default]
    Idle,
    Asking { current: Ask, queued: VecDeque<Ask> },
}

#[allow(clippy::large_enum_variant)] // Short-lived: built and stepped at once.
pub enum PromptEvent {
    Need { plugin: String, name: String, permission: Permission, call: Call, done: Done },
    Answer(Grant),
    /// The grant was set somewhere else (Settings, `rycast permissions`): settle the question
    /// for that plugin and permission if one is showing or queued.
    Settled { plugin: String, permission: Permission, grant: Grant },
}

pub enum PromptEffect {
    /// Show the question (summon the launcher if it is hidden).
    Show,
    /// Record the answer and run (or reject) the parked calls.
    Decided { plugin: String, permission: Permission, grant: Grant, waiting: Vec<(Call, Done)> },
}

pub fn step(prompt: &mut Prompt, ev: PromptEvent) -> Vec<PromptEffect> {
    match (std::mem::take(prompt), ev) {
        (Prompt::Idle, PromptEvent::Need { plugin, name, permission, call, done }) => {
            *prompt = Prompt::Asking { current: Ask { plugin, name, permission, waiting: vec![(call, done)] }, queued: VecDeque::new() };
            vec![PromptEffect::Show]
        }
        (Prompt::Asking { mut current, mut queued }, PromptEvent::Need { plugin, name, permission, call, done }) => {
            if current.plugin == plugin && current.permission == permission {
                current.waiting.push((call, done));
            } else if let Some(q) = queued.iter_mut().find(|q| q.plugin == plugin && q.permission == permission) {
                q.waiting.push((call, done));
            } else {
                queued.push_back(Ask { plugin, name, permission, waiting: vec![(call, done)] });
            }
            *prompt = Prompt::Asking { current, queued };
            vec![]
        }
        (Prompt::Asking { current, mut queued }, PromptEvent::Answer(grant)) => {
            let mut effects =
                vec![PromptEffect::Decided { plugin: current.plugin, permission: current.permission, grant, waiting: current.waiting }];
            if let Some(next) = queued.pop_front() {
                *prompt = Prompt::Asking { current: next, queued };
                effects.push(PromptEffect::Show);
            }
            effects
        }
        (Prompt::Asking { current, queued }, PromptEvent::Settled { plugin, permission, grant })
            if current.plugin == plugin && current.permission == permission =>
        {
            *prompt = Prompt::Asking { current, queued };
            step(prompt, PromptEvent::Answer(grant))
        }
        (Prompt::Asking { current, mut queued }, PromptEvent::Settled { plugin, permission, grant }) => {
            let found = queued.iter().position(|q| q.plugin == plugin && q.permission == permission).and_then(|i| queued.remove(i));
            let effects = match found {
                Some(ask) => vec![PromptEffect::Decided { plugin: ask.plugin, permission: ask.permission, grant, waiting: ask.waiting }],
                None => vec![],
            };
            *prompt = Prompt::Asking { current, queued };
            effects
        }
        (Prompt::Idle, PromptEvent::Answer(_) | PromptEvent::Settled { .. }) => vec![],
    }
}
