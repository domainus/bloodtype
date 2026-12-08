//! The permission gate: whether a plugin's service call may run, and the prompt that asks the
//! user. Follows the design's permission states: undeclared (never reaches here: the runtime
//! refuses it), unasked, asking, granted, denied. Built-in plugins are pre-granted; permissions
//! the contract marks `prompt: false` need no answer.

use std::collections::{BTreeMap, VecDeque};

use rycast_plugin_runtime::{Call, Completer};
use rycast_plugin_spec::Manifest;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grant {
    Granted,
    Denied,
}

/// The user's answers: plugin → permission → grant. Saved as `grants.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Grants(pub BTreeMap<String, BTreeMap<String, Grant>>);

impl Grants {
    pub fn get(&self, plugin: &str, permission: &str) -> Option<Grant> {
        self.0.get(plugin).and_then(|m| m.get(permission)).copied()
    }

    pub fn set(&mut self, plugin: &str, permission: &str, grant: Option<Grant>) {
        let m = self.0.entry(plugin.to_owned()).or_default();
        match grant {
            Some(g) => {
                m.insert(permission.to_owned(), g);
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
    Ask(String),
}

/// The permission a call needs, resolved (`net` becomes `net:<the URL's host>`).
pub fn needed(call: &Call) -> Result<Option<String>, String> {
    match call.permission.as_deref() {
        None => Ok(None),
        Some("net") => {
            let url = call.args.first().and_then(|d| d.as_str()).unwrap_or_default();
            let host = rycast_os::net::host_of(url).ok_or_else(|| format!("not an http(s) URL: {url}"))?;
            Ok(Some(format!("net:{host}")))
        }
        Some(p) => Ok(Some(p.to_owned())),
    }
}

pub fn decide(grants: &Grants, manifest: &Manifest, builtin: bool, call: &Call) -> Decision {
    let permission = match needed(call) {
        Ok(None) => return Decision::Allow,
        Ok(Some(p)) => p,
        Err(e) => return Decision::Refuse(e),
    };
    if !manifest.declares(&permission) {
        return Decision::Refuse(format!("`{permission}` is not in {}'s plugin.toml permissions", manifest.id));
    }
    let prompts = rycast_plugin_spec::permission(&permission).is_none_or(|p| p.prompt);
    if builtin || !prompts {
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
    pub permission: String,
    pub waiting: Vec<(Call, Completer)>,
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
    Need { plugin: String, name: String, permission: String, call: Call, done: Completer },
    Answer(bool),
}

pub enum PromptEffect {
    /// Show the question (summon the launcher if it is hidden).
    Show,
    /// Record the answer and run (or reject) the parked calls.
    Decided { plugin: String, permission: String, allow: bool, waiting: Vec<(Call, Completer)> },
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
        (Prompt::Asking { current, mut queued }, PromptEvent::Answer(allow)) => {
            let mut effects =
                vec![PromptEffect::Decided { plugin: current.plugin, permission: current.permission, allow, waiting: current.waiting }];
            if let Some(next) = queued.pop_front() {
                *prompt = Prompt::Asking { current: next, queued };
                effects.push(PromptEffect::Show);
            }
            effects
        }
        (Prompt::Idle, PromptEvent::Answer(_)) => vec![],
    }
}
