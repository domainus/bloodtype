//! The toast at the launcher's foot (Raycast's `showToast`): a style, a title and message, and up
//! to two buttons whose press settles the plugin's `Toast.Show` Promise. An explicit state ([`Toasts`])
//! with one transition function ([`step`]); its timer runs on the frame clock.

use rune::{Chord, KeyEvent};
use rycast_plugin_runtime::Data;

use super::done::Done;

/// How a toast looks (`ToastStyle`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Plain,
    Success,
    Failure,
    /// Still working: a spinner, and no timer.
    Animated,
}

/// A toast's button (`ToastAction`).
#[derive(Clone, Debug)]
pub struct Button {
    pub id: String,
    pub title: String,
    /// The chord that presses it while the toast shows.
    pub chord: Option<Chord>,
    /// The chord as text, for the button's keycaps.
    pub keys: Option<String>,
}

/// One toast. `plugin` is `None` for the host's own messages.
pub struct Toast {
    pub plugin: Option<String>,
    pub id: Option<String>,
    pub title: String,
    pub message: Option<String>,
    pub style: Style,
    pub buttons: Vec<Button>,
    /// Who hears which button was pressed, or that it went away.
    done: Option<Done>,
}

/// The primary button's chord when the plugin names none (T for toast).
const PRIMARY_KEYS: &str = "cmd+t";

impl Toast {
    /// A host message.
    pub fn host(text: String) -> Self {
        Toast { plugin: None, id: None, title: text, message: None, style: Style::Plain, buttons: Vec::new(), done: None }
    }

    /// A host message that something worked (a tick before it).
    pub fn host_done(text: String) -> Self {
        Toast { style: Style::Success, ..Self::host(text) }
    }

    /// A plugin's `Toast.Show` argument: a string, or a `ToastSpec`. Read once, here.
    pub fn from_call(plugin: &str, arg: &Data, done: Done) -> Result<Self, (Done, String)> {
        let text = |d: &Data, k: &str| d.get(k).as_str().map(str::to_owned);
        if let Some(t) = arg.as_str() {
            return Ok(Toast { plugin: Some(plugin.to_owned()), id: None, title: t.to_owned(), message: None, style: Style::Plain, buttons: Vec::new(), done: Some(done) });
        }
        let Some(title) = text(arg, "title") else { return Err((done, "Toast.Show needs a string or a `title`".into())) };
        let style = match text(arg, "style").as_deref() {
            None => Style::Plain,
            Some("success") => Style::Success,
            Some("failure") => Style::Failure,
            Some("animated") => Style::Animated,
            Some(other) => return Err((done, format!("Toast.Show: unknown style `{other}` (success, failure, animated)"))),
        };
        let mut buttons = Vec::new();
        for (key, default) in [("primaryAction", Some(PRIMARY_KEYS)), ("secondaryAction", None)] {
            let b = arg.get(key);
            if *b == Data::Nil {
                continue;
            }
            let (Some(id), Some(title)) = (text(b, "id"), text(b, "title")) else { return Err((done, format!("Toast.Show: `{key}` needs an `id` and a `title`"))) };
            // `cmd` is ⌘ on macOS and Ctrl elsewhere, as in action shortcuts (`launcher::actions`).
            let keys = text(b, "shortcut").or(default.map(str::to_owned)).map(|k| {
                k.split('+').map(|t| match t.trim().to_ascii_lowercase().as_str() {
                    "cmd" | "command" | "⌘" => "mod".to_owned(),
                    other => other.to_owned(),
                }).collect::<Vec<_>>().join("+")
            });
            let chord = match keys.as_deref().map(Chord::parse) {
                None => None,
                Some(Ok(c)) => Some(c),
                Some(Err(e)) => return Err((done, format!("Toast.Show: `{key}` has a bad shortcut: {e}"))),
            };
            let shown = keys.map(|k| crate::shell::keycaps(&k.replace("mod", if cfg!(target_os = "macos") { "cmd" } else { "ctrl" })));
            buttons.push(Button { id, title, chord, keys: shown });
        }
        Ok(Toast { plugin: Some(plugin.to_owned()), id: text(arg, "id"), title, message: text(arg, "message"), style, buttons, done: Some(done) })
    }

    /// How long it shows, in seconds; `None` until it is replaced or hidden.
    fn lasts(&self) -> Option<f64> {
        match (self.style, self.buttons.is_empty()) {
            (Style::Animated, _) => None,
            (_, true) => Some(3.0),
            (_, false) => Some(8.0),
        }
    }

    /// Settles its Promise: with the pressed button's id, or `undefined`.
    fn settle(mut self, pressed: Option<String>) {
        if let Some(done) = self.done.take() {
            done.complete(pressed.map_or(Data::Nil, Data::String));
        }
    }
}

/// The timer of the toast showing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clock {
    /// Set, not yet seen by the frame clock, which starts its timer.
    Unstarted,
    Until(f64),
    /// An animated toast: until replaced or hidden.
    Forever,
}

#[derive(Default)]
pub enum Toasts {
    #[default]
    Hidden,
    Showing { toast: Toast, clock: Clock },
}

pub enum Event {
    Show(Toast),
    /// `Toast.Hide(id?)` from `plugin`.
    Hide { plugin: String, id: Option<String> },
    /// Button `index` was pressed (clicked, or its chord).
    Press(usize),
    /// The launcher opened or closed.
    Clear,
    Tick(f64),
}

/// What [`step`] asks of the frame clock.
pub struct Outcome {
    /// Wake at this time.
    pub wake: Option<f64>,
    pub changed: bool,
}

/// The one transition function. Settling a Promise only queues its result, so it happens here.
pub fn step(t: &mut Toasts, ev: Event) -> Outcome {
    let unchanged = Outcome { wake: None, changed: false };
    match (std::mem::take(t), ev) {
        (old, Event::Show(toast)) => {
            if let Toasts::Showing { toast: before, .. } = old {
                before.settle(None);
            }
            *t = Toasts::Showing { clock: if toast.lasts().is_some() { Clock::Unstarted } else { Clock::Forever }, toast };
            Outcome { wake: None, changed: true }
        }
        (Toasts::Showing { toast, clock }, Event::Hide { plugin, id }) => {
            let mine = toast.plugin.as_deref() == Some(plugin.as_str()) && (id.is_none() || id == toast.id);
            if mine {
                toast.settle(None);
                return Outcome { wake: None, changed: true };
            }
            *t = Toasts::Showing { toast, clock };
            unchanged
        }
        (Toasts::Showing { toast, clock }, Event::Press(i)) => match toast.buttons.get(i).map(|b| b.id.clone()) {
            Some(id) => {
                toast.settle(Some(id));
                Outcome { wake: None, changed: true }
            }
            None => {
                *t = Toasts::Showing { toast, clock };
                unchanged
            }
        },
        (Toasts::Showing { toast, .. }, Event::Clear) => {
            toast.settle(None);
            Outcome { wake: None, changed: true }
        }
        (Toasts::Showing { toast, clock: Clock::Unstarted }, Event::Tick(now)) => {
            let until = now + toast.lasts().unwrap_or_default();
            *t = Toasts::Showing { toast, clock: Clock::Until(until) };
            Outcome { wake: Some(until), changed: true }
        }
        (Toasts::Showing { toast, clock: Clock::Until(until) }, Event::Tick(now)) if now >= until => {
            toast.settle(None);
            Outcome { wake: None, changed: true }
        }
        (Toasts::Showing { toast, clock }, Event::Tick(_)) => {
            let wake = match clock {
                Clock::Until(until) => Some(until),
                _ => None,
            };
            *t = Toasts::Showing { toast, clock };
            Outcome { wake, changed: false }
        }
        (Toasts::Hidden, Event::Hide { .. } | Event::Press(_) | Event::Clear | Event::Tick(_)) => unchanged,
    }
}

impl Toasts {
    pub fn showing(&self) -> Option<&Toast> {
        match self {
            Toasts::Showing { toast, .. } => Some(toast),
            Toasts::Hidden => None,
        }
    }

    /// The button whose chord `ev` is, if a toast shows one.
    pub fn button_for(&self, ev: &KeyEvent) -> Option<usize> {
        self.showing()?.buttons.iter().position(|b| b.chord.is_some_and(|c| c.matches(ev)))
    }
}
