//! The engines behind plugin services that run on their own: the clipboard watcher (for
//! `AddBackgroundTask({ on: "clipboard" })`), the key monitor (for `AddTextTrigger`), and the
//! route every asynchronous service call takes: through the permission gate ([`super::gate`]),
//! maybe a question to the user, then [`super::exec`].
//!
//! Each engine runs only while some plugin needs it, and is an explicit [`Engine`] state.

use std::sync::{Arc, Mutex, PoisonError};

use rune::Tx;
use rycast_os::clipboard::{ClipContent, Watch};
use rycast_os::keys::{Expander, MonitorHandle};
use rycast_plugin_runtime::{Call, HostEvent, Target, TaskTrigger};

use super::done::Done;

use super::gate::{self, Decision, PromptEffect, PromptEvent};
use super::{Purpose, state, state_mut};
use crate::App;
use crate::shell::core::{Msg, core};

/// What background engines (and the services object) send the UI thread.
pub enum EngineEvent {
    /// An asynchronous service call, to gate and run.
    Call(Call, Done),
    /// The clipboard changed to this text (concealed entries never get here).
    Clipboard(String),
    /// Text trigger `index` (into [`Engines::triggers`]) was just typed; `chars` were typed for it.
    Expand { index: usize, chars: usize },
    /// Something only needs a redraw (a toast).
    Redraw,
    /// A built-in action failed: show why at the launcher's foot.
    Toast(String),
    /// A built-in action worked.
    ActionDone(super::done::After),
}

/// One engine's state: off, running (holding what stops it when dropped), or failed to start.
#[derive(Default)]
pub enum Engine<H> {
    #[default]
    Off,
    Running(H),
    /// It could not start; the reason is shown in Settings → Extensions.
    Failed(String),
}

impl<H> Engine<H> {
    pub fn status(&self) -> Option<&str> {
        match self {
            Engine::Off => None,
            Engine::Running(_) => Some("running"),
            Engine::Failed(e) => Some(e),
        }
    }
}

/// A text trigger as the key engine keeps it.
#[derive(Clone, Debug)]
pub struct Trigger {
    pub plugin: String,
    pub keyword: String,
    /// Fixed text, or `None` to call the plugin's `expand()`.
    pub text: Option<String>,
}

#[derive(Default)]
pub struct Engines {
    pub clipboard: Engine<Watch>,
    pub keys: Engine<Box<dyn MonitorHandle>>,
    pub triggers: Vec<Trigger>,
    expander: Arc<Mutex<Expander>>,
}

/// Starts or stops each engine to match what the loaded plugins contribute.
pub fn sync(s: &mut App) {
    let (os, inbox) = {
        let c = core(s);
        (c.os.clone(), c.inbox.clone())
    };
    let st = state_mut(s);
    let wants_clipboard = st.snapshots.iter().flat_map(|p| &p.tasks).any(|t| t.trigger == TaskTrigger::On(HostEvent::Clipboard));
    match (&st.engines.clipboard, wants_clipboard) {
        (Engine::Running(_), false) => st.engines.clipboard = Engine::Off,
        (Engine::Off, true) => {
            let inbox = inbox.clone();
            st.engines.clipboard = match rycast_os::clipboard::watch(os.clipboard.clone(), move |text| {
                inbox.send(Msg::Engine(EngineEvent::Clipboard(text)));
            }) {
                Ok(w) => Engine::Running(w),
                Err(e) => Engine::Failed(format!("clipboard watcher: {e}")),
            };
        }
        _ => {}
    }

    st.engines.triggers = st
        .snapshots
        .iter()
        .flat_map(|p| p.triggers.iter().map(|t| Trigger { plugin: p.plugin.clone(), keyword: t.keyword.clone(), text: t.text.clone() }))
        .collect();
    let keywords: Vec<String> = st.engines.triggers.iter().map(|t| t.keyword.clone()).collect();
    let wants_keys = !keywords.is_empty();
    st.engines.expander.lock().unwrap_or_else(PoisonError::into_inner).set_keywords(keywords);
    match (&st.engines.keys, wants_keys) {
        (Engine::Running(_), false) => st.engines.keys = Engine::Off,
        (Engine::Off, true) => {
            let expander = st.engines.expander.clone();
            let sink = Box::new(move |stroke| {
                let fired = expander.lock().unwrap_or_else(PoisonError::into_inner).feed(stroke);
                if let Some(f) = fired {
                    inbox.send(Msg::Engine(EngineEvent::Expand { index: f.index, chars: f.chars }));
                }
            });
            st.engines.keys = match os.keys.start(sink) {
                Ok(h) => Engine::Running(h),
                Err(e) => {
                    eprintln!("rycast: text expansion is off: {e}");
                    Engine::Failed(format!("text expansion: {e}"))
                }
            };
        }
        _ => {}
    }
}

/// Handles one engine event on the UI thread.
pub fn handle(s: &mut App, ev: EngineEvent, tx: &mut Tx) {
    match ev {
        EngineEvent::Call(call, done) => gate_call(s, call, done, tx),
        EngineEvent::Clipboard(text) => super::scheduler::clipboard(s, &text),
        EngineEvent::Expand { index, chars } => {
            let Some(t) = state(s).engines.triggers.get(index).cloned() else { return };
            match t.text {
                Some(text) => expand(s, chars, text),
                None => match s.plugins.invoke(&t.plugin, &Target::Trigger(t.keyword), Vec::new()) {
                    Ok(id) => {
                        state_mut(s).calls.insert(id, Purpose::Expand { chars });
                    }
                    Err(e) => eprintln!("rycast: {e}"),
                },
            }
        }
        EngineEvent::Redraw => {}
        EngineEvent::Toast(message) => super::toast(s, message),
        EngineEvent::ActionDone(after) => {
            if let Some(message) = after.toast {
                super::toast(s, message);
            }
            if after.reload {
                super::render(s, super::Ask::Render);
            }
        }
    }
}

/// Replaces the `chars` just typed with `text`: delete them, paste the text through the
/// clipboard, then put the clipboard back. Off the UI thread. Both writes are transient, so the
/// clipboard watcher (and clipboard history) never records them.
pub fn expand(s: &App, chars: usize, text: String) {
    let os = core(s).os.clone();
    let spawned = rune::task::spawn("rycast-expand", move || {
        let before = os.clipboard.read().ok().and_then(ClipContent::readable_text);
        let result = os
            .input
            .backspace(chars)
            .and_then(|()| os.clipboard.write_transient(&text))
            .and_then(|()| os.input.paste());
        if let Err(e) = result {
            eprintln!("rycast: text expansion failed: {e}");
        }
        // Give the target app time to read the clipboard before restoring it.
        std::thread::sleep(std::time::Duration::from_millis(250));
        if let Some(prev) = before {
            os.clipboard.write_transient(&prev).ok();
        }
    });
    if let Err(e) = spawned {
        eprintln!("rycast: {e}");
    }
}

/// Checks a call against the gate: runs it, refuses it, or parks it behind a question.
pub fn gate_call(s: &mut App, call: Call, done: Done, tx: &mut Tx) {
    let decision = match s.plugins.manifest(&call.plugin) {
        Some(m) => {
            gate::decide(&state(s).grants, m, super::origin(s, &call.plugin), &call)
        }
        None => Decision::Refuse(format!("no plugin `{}`", call.plugin)),
    };
    match decision {
        Decision::Allow => super::exec::run(s, call, done, tx),
        Decision::Refuse(e) => done.reject(e),
        Decision::Ask(permission) => {
            let name = super::name(s, &call.plugin);
            let plugin = call.plugin.clone();
            prompt(s, PromptEvent::Need { plugin, name, permission, call, done }, tx);
        }
    }
}

/// The user answered the permission question.
pub fn answer(s: &mut App, grant: gate::Grant, tx: &mut Tx) {
    prompt(s, PromptEvent::Answer(grant), tx);
    if matches!(state(s).prompt, gate::Prompt::Idle) {
        crate::launcher::view::dispatch(s, crate::launcher::Event::Answered, tx);
    }
}

/// A grant was set outside the question (Settings, `rycast permissions`): answer a showing or
/// queued question for it, so its waiting calls run instead of hanging until Escape denies them.
pub fn settled(s: &mut App, plugin: &str, permission: rycast_plugin_spec::Permission, grant: gate::Grant, tx: &mut Tx) {
    let showing = matches!(&state(s).prompt, gate::Prompt::Asking { current, .. } if current.plugin == plugin && current.permission == permission);
    prompt(s, PromptEvent::Settled { plugin: plugin.to_owned(), permission, grant }, tx);
    if showing && matches!(state(s).prompt, gate::Prompt::Idle) {
        crate::launcher::view::dispatch(s, crate::launcher::Event::Answered, tx);
    }
}

fn prompt(s: &mut App, ev: PromptEvent, tx: &mut Tx) {
    let effects = gate::step(&mut state_mut(s).prompt, ev);
    for effect in effects {
        match effect {
            PromptEffect::Show => crate::launcher::view::dispatch(s, crate::launcher::Event::Ask, tx),
            PromptEffect::Decided { plugin, permission, grant, waiting } => {
                let st = state_mut(s);
                st.grants.set(&plugin, &permission, Some(grant));
                core(s).store.write(&crate::plugin_host::gate::GRANTS, &state(s).grants);
                for (call, done) in waiting {
                    match grant {
                        gate::Grant::Granted => super::exec::run(s, call, done, tx),
                        gate::Grant::Denied => done.reject(format!("the user denied `{permission}`")),
                    }
                }
            }
        }
    }
}

/// The question showing now: (plugin name, permission, what the permission allows).
pub fn question(s: &App) -> Option<(String, String, String)> {
    match &state(s).prompt {
        gate::Prompt::Asking { current, .. } => {
            Some((current.name.clone(), current.permission.to_string(), current.permission.doc().to_owned()))
        }
        gate::Prompt::Idle => None,
    }
}
