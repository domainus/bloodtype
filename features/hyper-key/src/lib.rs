//! The Hyper Key: one physical key (Caps Lock, or one side of a modifier) held down acts as
//! ⌃⌥⇧⌘ (or ⌃⌥⌘) in every app, so global hotkeys can sit on chords nothing else uses. Ported from
//! Tinycast (`Tinycast/Features/HotKeys/Service/HyperKeyManager.swift` and
//! `Settings/HyperKeySettingsSection.swift`); the engine and the OS work are `rycast-os`'s
//! [`hyper`](rycast_os::hyper) module.
//!
//! It fits the hotkey registry without touching it: the key rewrites the flags of every key
//! pressed while it is held, before any app (or the OS's hotkey matching) sees them, so a chord
//! bound in Settings → Hotkeys as ⌃⌥⇧⌘K fires from Hyper+K, and recording a shortcut while
//! holding Hyper records exactly that chord.
//!
//! Isolated on purpose (Ryan may take it out again): this crate, its adapter
//! (`apps/desktop/src/surfaces/hyper_key.rs`) and `rycast-os`'s `hyper.rs` / `macos/hyper.rs` are
//! the whole feature; the rest is a line or two of wiring (the kernel, the inbox, Settings →
//! Hotkeys' card hook, `rycast hyper`).
//!
//! Turning it on and off is an explicit state machine ([`Phase`], [`step`]): the OS work (the
//! tap, Caps Lock's remap) runs on one worker thread, in order, and lands as [`Event::Started`].

#![forbid(unsafe_code)]

use rycast_control::proto::Switch;
use rycast_control::{ErrorCode, Reply};
use rycast_os::OsError;
use rycast_os::hyper::{Grants, HyperConfig, HyperHandle, HyperKey, QuickPress};
use serde::{Deserialize, Serialize};

/// What the user chose, saved as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// `None`: no Hyper key (the default).
    pub key: Option<HyperKey>,
    pub include_shift: bool,
    pub quick_press: QuickPress,
    /// Shortcuts everywhere draw the chord as ✦ (Raycast's "Replace occurrences of ⌃⌥⇧⌘ with ✦").
    pub glyph: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Choice { key: None, include_shift: true, quick_press: QuickPress::Nothing, glyph: true }
    }
}

impl Choice {
    /// What to run, if anything.
    pub fn config(&self) -> Option<HyperConfig> {
        let quick_press = self.key.filter(|k| k.has_quick_press()).map_or(QuickPress::Nothing, |_| self.quick_press);
        self.key.map(|key| HyperConfig { key, include_shift: self.include_shift, quick_press })
    }

    /// The chord Hyper sends, as glyphs.
    pub fn glyphs(&self) -> &'static str {
        if self.include_shift { "⌃⌥⇧⌘" } else { "⌃⌥⌘" }
    }

    /// What shortcuts draw as ✦: `Some(include_shift)` while a key is chosen and the glyph is on.
    pub fn glyph_chord(&self) -> Option<bool> {
        (self.key.is_some() && self.glyph).then_some(self.include_shift)
    }

    /// The same choice with another key. A quick press means nothing for a different key, so it
    /// goes back to Nothing (Tinycast's `hyperKeySelection`).
    pub fn with_key(self, key: Option<HyperKey>) -> Choice {
        if key == self.key { self } else { Choice { key, quick_press: QuickPress::Nothing, ..self } }
    }
}

/// Whether the Hyper key runs.
#[derive(Default)]
pub enum Phase {
    #[default]
    Off,
    /// The worker is starting `config`. `asked`: the user just chose it, so a missing grant shows
    /// the OS's Accessibility prompt.
    Starting { config: HyperConfig, asked: bool },
    Active { config: HyperConfig, handle: Box<dyn HyperHandle> },
    /// Rycast lacks Accessibility or Input Monitoring; waiting for the grants to start `config`.
    /// `grants`: which it has, as the watcher last saw them (none until its first look).
    NeedsAccess { config: HyperConfig, grants: Grants },
    /// It couldn't start `config` (Caps Lock's remap was refused, or the platform has no Hyper
    /// key yet).
    Failed { config: HyperConfig, why: String },
}

#[derive(Default)]
pub struct HyperKeyState {
    pub choice: Choice,
    pub phase: Phase,
}

pub enum Event {
    /// The saved choice, read at startup.
    Loaded(Choice),
    /// Settings or `rycast hyper` changed it.
    Chose(Choice),
    /// The worker finished starting `config`.
    Started { config: HyperConfig, result: Result<Box<dyn HyperHandle>, OsError> },
    /// The watcher saw the grants change (its first look counts as a change).
    Grants(Grants),
}

/// What the caller does after a transition. [`step`] performs no I/O.
pub enum Effect {
    /// On the worker thread, in order: drop `stop` (the key goes back to normal), then start
    /// `start` and send [`Event::Started`].
    Swap { stop: Option<Box<dyn HyperHandle>>, start: Option<HyperConfig> },
    /// Watch the grants (Accessibility, Input Monitoring) and send [`Event::Grants`] when they
    /// change, until all are in; `prompt` shows the OS's prompt for the first one missing.
    WaitForAccess { prompt: bool },
    Save(Choice),
}

/// The one transition function.
pub fn step(st: &mut HyperKeyState, ev: Event) -> Vec<Effect> {
    match ev {
        Event::Loaded(choice) => {
            st.choice = choice;
            converge(st, false)
        }
        Event::Chose(choice) if choice == st.choice => vec![],
        Event::Chose(choice) => {
            st.choice = choice;
            let mut out = vec![Effect::Save(choice)];
            out.extend(converge(st, true));
            out
        }
        Event::Started { config, result } => {
            let asked = match std::mem::take(&mut st.phase) {
                Phase::Starting { asked, .. } => asked,
                // Nothing else starts one, but a handle that turns up anyway is dropped.
                other => {
                    st.phase = other;
                    return result.ok().map(|h| vec![Effect::Swap { stop: Some(h), start: None }]).unwrap_or_default();
                }
            };
            let wanted = st.choice.config() == Some(config);
            match result {
                Ok(handle) => st.phase = Phase::Active { config, handle },
                Err(_) if !wanted => {}
                Err(OsError::Denied(_)) => {
                    st.phase = Phase::NeedsAccess { config, grants: Grants::default() };
                    return vec![Effect::WaitForAccess { prompt: asked }];
                }
                Err(e) => {
                    st.phase = Phase::Failed { config, why: e.to_string() };
                    return vec![];
                }
            }
            // The user may have changed it while it started.
            converge(st, asked)
        }
        Event::Grants(now) => match &mut st.phase {
            Phase::NeedsAccess { .. } if now.all() => {
                st.phase = Phase::Off;
                converge(st, false)
            }
            Phase::NeedsAccess { grants, .. } => {
                *grants = now;
                vec![]
            }
            _ => vec![],
        },
    }
}

/// Moves toward what [`HyperKeyState::choice`] asks for.
fn converge(st: &mut HyperKeyState, asked: bool) -> Vec<Effect> {
    let want = st.choice.config();
    let stop = match std::mem::take(&mut st.phase) {
        // One start at a time; [`Event::Started`] converges again.
        phase @ Phase::Starting { .. } => {
            st.phase = phase;
            return vec![];
        }
        Phase::Active { config, handle } if Some(config) == want => {
            st.phase = Phase::Active { config, handle };
            return vec![];
        }
        // Still waiting for the grant for the same thing: the watcher will say.
        Phase::NeedsAccess { config, grants } if Some(config) == want && !asked => {
            st.phase = Phase::NeedsAccess { config, grants };
            return vec![];
        }
        Phase::Active { handle, .. } => Some(handle),
        Phase::Off | Phase::NeedsAccess { .. } | Phase::Failed { .. } => None,
    };
    if let Some(config) = want {
        st.phase = Phase::Starting { config, asked };
    }
    if stop.is_none() && want.is_none() { vec![] } else { vec![Effect::Swap { stop, start: want }] }
}

/// What the feature needs from its host. Object-safe: take `&mut dyn HyperKeyHost`.
pub trait HyperKeyHost {
    fn hyper_key(&self) -> &HyperKeyState;
    fn hyper_key_mut(&mut self) -> &mut HyperKeyState;
    /// Runs [`Effect::Swap`] on the Hyper key's worker thread.
    fn swap_hyper_key(&mut self, stop: Option<Box<dyn HyperHandle>>, start: Option<HyperConfig>);
    /// Runs [`Effect::WaitForAccess`].
    fn wait_for_access(&mut self, prompt: bool);
    fn save_hyper_key(&mut self, choice: Choice);
}

/// Feeds the state machine and runs its effects.
pub fn send(h: &mut dyn HyperKeyHost, ev: Event) {
    for effect in step(h.hyper_key_mut(), ev) {
        match effect {
            Effect::Swap { stop, start } => h.swap_hyper_key(stop, start),
            Effect::WaitForAccess { prompt } => h.wait_for_access(prompt),
            Effect::Save(choice) => h.save_hyper_key(choice),
        }
    }
}

/// How it's doing, for Settings and the command line.
pub enum Status<'a> {
    Off,
    Starting,
    Active,
    /// Which grants Rycast has so far.
    NeedsAccess(Grants),
    Failed(&'a str),
}

pub fn status(st: &HyperKeyState) -> Status<'_> {
    match &st.phase {
        Phase::Off => Status::Off,
        Phase::Starting { .. } => Status::Starting,
        Phase::Active { .. } => Status::Active,
        Phase::NeedsAccess { grants, .. } => Status::NeedsAccess(*grants),
        Phase::Failed { why, .. } => Status::Failed(why),
    }
}

/// One line on the Hyper key, as `rycast hyper` prints it.
pub fn describe(st: &HyperKeyState) -> String {
    let c = st.choice;
    let Some(key) = c.key else { return "hyper key: off".into() };
    let state = match status(st) {
        Status::Off | Status::Starting => "starting".to_owned(),
        Status::Active => "on".to_owned(),
        Status::NeedsAccess(g) => {
            let mark = |on: bool| if on { "granted" } else { "missing" };
            format!(
                "Rycast requires Accessibility ({}) and Input Monitoring ({}): System Settings → Privacy & Security; if both are on, quit and reopen Rycast",
                mark(g.accessibility),
                mark(g.input_monitoring)
            )
        }
        Status::Failed(why) => format!("failed: {why}"),
    };
    let mut out = format!("hyper key: {} sends {} ({state})", key.title(), c.glyphs());
    if key.has_quick_press() {
        out.push_str(&format!("; a quick press: {}", c.quick_press));
    }
    if c.glyph {
        out.push_str("; shown as ✦");
    }
    // What the tap has seen, for when the key seems to do nothing.
    if let Phase::Active { handle, .. } = &st.phase {
        out.push_str(&format!("\n{}", handle.report()));
    }
    out
}

/// `rycast hyper [<key>|off] [shift on|off] [quick-press <what>] [glyph on|off]`: the same change Settings makes.
pub fn control(h: &mut dyn HyperKeyHost, key: Option<&str>, shift: Option<Switch>, quick_press: Option<&str>, glyph: Option<Switch>) -> Reply {
    let mut choice = h.hyper_key().choice;
    if let Some(key) = key {
        let key = match key {
            "off" | "none" => None,
            k => match k.parse::<HyperKey>() {
                Ok(k) => Some(k),
                Err(e) => return Reply::error(ErrorCode::Invalid, format!("{e}, or off")),
            },
        };
        choice = choice.with_key(key);
    }
    if let Some(shift) = shift {
        choice.include_shift = shift == Switch::On;
    }
    if let Some(glyph) = glyph {
        choice.glyph = glyph == Switch::On;
    }
    if let Some(q) = quick_press {
        match q.parse::<QuickPress>() {
            Ok(q) if q == QuickPress::Nothing || choice.key.is_some_and(HyperKey::has_quick_press) => choice.quick_press = q,
            Ok(_) => return Reply::error(ErrorCode::Invalid, "only Caps Lock has a quick press"),
            Err(e) => return Reply::error(ErrorCode::Invalid, e),
        }
    }
    if choice == h.hyper_key().choice {
        return Reply::unchanged(describe(h.hyper_key()));
    }
    send(h, Event::Chose(choice));
    Reply::done(describe(h.hyper_key()))
}
