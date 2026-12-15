//! `Alert.Confirm` (Raycast's `confirmAlert`): a plugin's question that covers the launcher until
//! the user answers it, and resolves the plugin's Promise with the answer. It shares the
//! launcher's question phase (`Phase::Asking`) with the permission prompt: a permission question
//! shows first, then the plugins' questions one at a time, in the order they were asked.

use std::collections::VecDeque;

use rune::Tx;
use rycast_catalog::Icon;
use rycast_plugin_runtime::{Call, Data};

use super::done::Done;
use super::{gate, state, state_mut};
use crate::App;

/// How a button looks: `destructive` is red.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Default,
    Destructive,
}

/// One of an alert's buttons.
#[derive(Clone, Debug)]
pub struct Button {
    pub title: String,
    pub tone: Tone,
}

/// One plugin's question.
pub struct Alert {
    /// The asking plugin's name and icon (Raycast's alert shows the extension's).
    pub name: String,
    pub icon: Icon,
    pub title: String,
    pub message: Option<String>,
    pub primary: Button,
    pub dismiss: Button,
    then: Then,
}

/// Who hears the answer.
enum Then {
    /// A plugin's `Alert.Confirm`: its Promise resolves with the answer.
    Plugin(Done),
    /// The host's "Uninstall Plugin…": yes uninstalls this plugin.
    Uninstall(String),
}

impl Alert {
    /// Reads an `AlertSpec` once, here.
    fn read(name: String, icon: Icon, spec: &Data, done: Done) -> Result<Self, (Done, String)> {
        let text = |d: &Data, k: &str| d.get(k).as_str().map(str::to_owned);
        let Some(title) = text(spec, "title") else { return Err((done, "Alert.Confirm needs a `title`".into())) };
        let button = |key: &str, default: &str| -> Result<Button, String> {
            let b = spec.get(key);
            let tone = match text(b, "style").as_deref() {
                None | Some("default") => Tone::Default,
                Some("destructive") => Tone::Destructive,
                Some(other) => return Err(format!("Alert.Confirm: `{key}` has unknown style `{other}` (default, destructive)")),
            };
            Ok(Button { title: text(b, "title").unwrap_or_else(|| default.to_owned()), tone })
        };
        let (primary, dismiss) = match (button("primaryAction", "Confirm"), button("dismissAction", "Cancel")) {
            (Ok(p), Ok(d)) => (p, d),
            (Err(e), _) | (_, Err(e)) => return Err((done, e)),
        };
        Ok(Alert { name, icon, title, message: text(spec, "message"), primary, dismiss, then: Then::Plugin(done) })
    }

    /// Rycast's own question before uninstalling plugin `id` (named `name`).
    pub fn uninstall(name: String, icon: Icon, id: String) -> Self {
        Alert {
            title: format!("Uninstall {name}?"),
            message: Some("Its commands go, along with its saved data, preferences and permissions. This can't be undone.".into()),
            primary: Button { title: "Uninstall".into(), tone: Tone::Destructive },
            dismiss: Button { title: "Cancel".into(), tone: Tone::Default },
            name,
            icon,
            then: Then::Uninstall(id),
        }
    }
}

/// The plugins' questions waiting their turn; the first is the one showing (when no permission
/// question is).
#[derive(Default)]
pub struct Alerts(VecDeque<Alert>);

/// The question covering the launcher.
pub enum Question<'a> {
    /// A permission: (plugin name, permission, what it allows).
    Permission { name: String, icon: Icon, permission: String, doc: String },
    Confirm(&'a Alert),
}

/// `Alert.Confirm`: queues the question and shows it (opening the launcher if it is hidden).
pub fn confirm(s: &mut App, call: Call, done: Done, tx: &mut Tx) {
    let name = super::name(s, &call.plugin);
    let icon = asking_icon(s, &call.plugin);
    let spec = call.args.first().cloned().unwrap_or_default();
    match Alert::read(name, icon, &spec, done) {
        Ok(alert) => ask(s, alert, tx),
        Err((done, e)) => done.reject(e),
    }
}

/// Queues `alert` and shows it (opening the launcher if it is hidden).
pub fn ask(s: &mut App, alert: Alert, tx: &mut Tx) {
    state_mut(s).alerts.0.push_back(alert);
    crate::launcher::view::dispatch(s, crate::launcher::Event::Ask, tx);
}

/// The question showing now: a permission first, then the oldest plugin question.
pub fn question(s: &App) -> Option<Question<'_>> {
    let st = state(s);
    match &st.prompt {
        gate::Prompt::Asking { current, .. } => {
            Some(Question::Permission { name: current.name.clone(), icon: asking_icon(s, &current.plugin), permission: current.permission.to_string(), doc: current.permission.doc().to_owned() })
        }
        gate::Prompt::Idle => st.alerts.0.front().map(Question::Confirm),
    }
}

/// The icon an alert from `plugin` shows: the picked row's when it is one of that plugin's
/// commands (the one that is asking, run from root search), else the plugin's.
fn asking_icon(s: &App, plugin: &str) -> Icon {
    use crate::launcher::Phase;
    use crate::launcher::items::{Target, rows};
    use crate::shell::actions::ActionId;
    let picked = match s.launcher.phase {
        Phase::Open { picked } | Phase::Asking { picked } => picked,
        _ => return super::icon(s, plugin),
    };
    match rows(s).into_iter().nth(picked) {
        Some(r) if matches!(&r.target, Target::Action(ActionId::PluginCommand { plugin: p, .. }) if p == plugin) && r.icon != Icon::None => r.icon,
        _ => super::icon(s, plugin),
    }
}

/// The user answered the question showing: yes (↵, the primary button) or no (esc).
pub fn answer(s: &mut App, yes: bool, tx: &mut Tx) {
    match question(s) {
        Some(Question::Permission { .. }) => super::engines::answer(s, if yes { gate::Grant::Granted } else { gate::Grant::Denied }, tx),
        Some(Question::Confirm(_)) => {
            let then = state_mut(s).alerts.0.pop_front().map(|a| a.then);
            answered(s, tx);
            match then {
                Some(Then::Plugin(done)) => done.complete(Data::Bool(yes)),
                Some(Then::Uninstall(id)) if yes => {
                    let reply = super::install::uninstall(s, &id);
                    super::install::toast(s, reply, false);
                }
                Some(Then::Uninstall(_)) | None => {}
            }
        }
        None => {}
    }
}

/// After any answer: the launcher leaves its question phase once nothing more is waiting.
pub fn answered(s: &mut App, tx: &mut Tx) {
    if question(s).is_none() {
        crate::launcher::view::dispatch(s, crate::launcher::Event::Answered, tx);
    }
}
