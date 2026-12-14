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
    /// The user's calendars or events changed.
    Calendar,
    /// A button on the banner was pressed.
    Banner(crate::shell::banner::Press),
    /// Text trigger `index` (into [`Engines::triggers`]) was just typed; `chars` were typed for it.
    Expand { index: usize, chars: usize },
    /// Something only needs a redraw (a toast).
    Redraw,
    /// A built-in action failed: show why at the launcher's foot.
    Toast(String),
    /// `HUD.Show`: close the launcher and float this message.
    Hud(String),
    /// A built-in action worked.
    ActionDone(super::done::After),
    /// A plugin's store file changed on disk.
    Stored(super::stored::Changed),
    /// A text trigger's keyword is erased: open the launcher where its `expand()` asked.
    Opened { plugin: String, nav: crate::launcher::views::Nav },
}

/// What a text trigger's `expand()` answered.
#[derive(Debug)]
pub enum Expansion {
    /// Replace the keyword with `text`, then put the caret `cursor` characters before its end.
    Text { text: String, cursor: usize },
    /// Erase the keyword and open the launcher on a plugin view (a snippet's argument prompt).
    Open(crate::launcher::views::Nav),
    /// Leave the keyword as typed.
    Keep,
}

impl Expansion {
    /// A string, `{ text, cursor }`, or a `Nav` that pushes a view; anything else keeps the keyword.
    pub fn decode(data: &rycast_plugin_runtime::Data) -> Self {
        use rycast_plugin_runtime::Data;
        match data {
            Data::String(text) => Expansion::Text { text: text.clone(), cursor: 0 },
            Data::Map(_) => match data.get("text").as_str() {
                Some(text) => Expansion::Text { text: text.to_owned(), cursor: data.get("cursor").as_f64().map_or(0, |c| c.max(0.0) as usize) },
                None => match data.decode::<crate::launcher::views::Nav>() {
                    Ok(nav) if matches!(nav.go, crate::launcher::views::Go::Push { .. }) => Expansion::Open(nav),
                    _ => Expansion::Keep,
                },
            },
            _ => Expansion::Keep,
        }
    }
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
    /// As Settings → Extensions shows it; nothing while it's off.
    pub fn status(&self) -> Option<rycast_feature_settings::Service> {
        match self {
            Engine::Off => None,
            Engine::Running(_) => Some(rycast_feature_settings::Service::Running),
            Engine::Failed(e) => Some(rycast_feature_settings::Service::Failed(e.clone())),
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
    pub calendar: Engine<rycast_os::calendar::WatchHandle>,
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

    let wants_calendar = st.snapshots.iter().flat_map(|p| &p.tasks).any(|t| t.trigger == TaskTrigger::On(HostEvent::Calendar));
    match (&st.engines.calendar, wants_calendar) {
        (Engine::Running(_) | Engine::Failed(_), false) => st.engines.calendar = Engine::Off,
        // Watching needs access; asking is the plugin's job, from something the user did, so
        // until then the watch waits (a later sync, after a grant, starts it).
        (Engine::Off | Engine::Failed(_), true) if os.calendar.access() == rycast_os::calendar::Access::Granted => {
            let inbox = inbox.clone();
            st.engines.calendar = match os.calendar.watch(Box::new(move || inbox.send(Msg::Engine(EngineEvent::Calendar)))) {
                Ok(w) => Engine::Running(w),
                Err(e) => Engine::Failed(format!("calendar watch: {e}")),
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
        // Access may have just been granted: start the watch, then tell the plugins.
        EngineEvent::Calendar => {
            sync(s);
            super::scheduler::calendar(s, None);
        }
        EngineEvent::Banner(press) => crate::shell::banner::handle(s, crate::shell::banner::Event::Pressed(press), tx),
        EngineEvent::Expand { index, chars } => {
            let Some(t) = state(s).engines.triggers.get(index).cloned() else { return };
            match t.text {
                Some(text) => expand(s, chars, Expansion::Text { text, cursor: 0 }, &t.plugin),
                None => match s.plugins.invoke(&t.plugin, &Target::Trigger(t.keyword), Vec::new()) {
                    Ok(id) => {
                        state_mut(s).calls.insert(id, Purpose::Expand { plugin: t.plugin, chars });
                    }
                    Err(e) => eprintln!("rycast: {e}"),
                },
            }
        }
        EngineEvent::Redraw => {}
        EngineEvent::Opened { plugin, nav } => super::navigate(s, &plugin, nav, tx),
        EngineEvent::Stored(changed) => super::stored::landed(s, changed),
        EngineEvent::Toast(message) => super::toast(s, message),
        EngineEvent::Hud(text) => {
            crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
            crate::shell::hud::show(s, text);
        }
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
pub fn expand(s: &App, chars: usize, expansion: Expansion, plugin: &str) {
    let (os, inbox) = {
        let c = core(s);
        (c.os.clone(), c.inbox.clone())
    };
    let plugin = plugin.to_owned();
    let spawned = rune::task::spawn("rycast-expand", move || match expansion {
        Expansion::Keep => {}
        // The keyword goes first, then the launcher opens over the app it was typed in, so the
        // view's paste lands where the keyword was.
        Expansion::Open(nav) => match os.input.backspace(chars) {
            Ok(()) => inbox.send(Msg::Engine(EngineEvent::Opened { plugin, nav })),
            Err(e) => eprintln!("rycast: text expansion failed: {e}"),
        },
        Expansion::Text { text, cursor } => {
            let before = os.clipboard.read().ok().and_then(ClipContent::readable_text);
            let result = os
                .input
                .backspace(chars)
                .and_then(|()| os.clipboard.write_transient(&text))
                .and_then(|()| os.input.paste())
                .and_then(|()| caret_back(&*os.input, cursor));
            if let Err(e) = result {
                eprintln!("rycast: text expansion failed: {e}");
            }
            // Give the target app time to read the clipboard before restoring it.
            std::thread::sleep(std::time::Duration::from_millis(250));
            if let Some(prev) = before {
                os.clipboard.write_transient(&prev).ok();
            }
        }
    });
    if let Err(e) = spawned {
        eprintln!("rycast: {e}");
    }
}

/// After a paste, moves the caret `count` characters back (a snippet's `{cursor}`). The target
/// app handles ⌘V before the arrows that follow it in the event stream, but a short pause keeps
/// apps that paste asynchronously (Electron) from taking the arrows first.
pub fn caret_back(input: &dyn rycast_os::input::Input, count: usize) -> rycast_os::OsResult<()> {
    if count == 0 {
        return Ok(());
    }
    std::thread::sleep(std::time::Duration::from_millis(60));
    input.left(count)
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
    super::alert::answered(s, tx);
}

/// A grant was set outside the question (Settings, `rycast permissions`): answer a showing or
/// queued question for it, so its waiting calls run instead of hanging until Escape denies them.
pub fn settled(s: &mut App, plugin: &str, permission: rycast_plugin_spec::Permission, grant: gate::Grant, tx: &mut Tx) {
    let showing = matches!(&state(s).prompt, gate::Prompt::Asking { current, .. } if current.plugin == plugin && current.permission == permission);
    prompt(s, PromptEvent::Settled { plugin: plugin.to_owned(), permission, grant }, tx);
    if showing {
        super::alert::answered(s, tx);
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
