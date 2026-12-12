//! Hold ⌘ for a moment and the first nine rows show ⌘1 to ⌘9; ⌘ and a digit runs that row,
//! held or not (Alfred's ⌘-number hotkeys: a result you can see is one chord away). The hint
//! waits so ⌘K and every other chord don't flash it.

use rune::{KeyEvent, Mods, Tx};

use super::view::dispatch;
use super::{Event as LauncherEvent, Phase};
use crate::App;

/// How long ⌘ is held alone before the numbers show.
const DELAY: f64 = 0.4;

/// The most rows a digit reaches.
pub const REACH: usize = 9;

/// Whether the numbers show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Reveal {
    #[default]
    Idle,
    /// ⌘ is down alone; the numbers show at `until`.
    Holding { until: f64 },
    Shown,
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// ⌘ went down on its own.
    CommandDown { now: f64 },
    /// ⌘ came up, another key went down, or the list went: back to nothing.
    Cancel,
    /// The frame clock ran.
    Tick { now: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// Wake the frame clock at this time.
    WakeAt(f64),
    /// Draw again: the numbers came or went.
    Redraw,
}

pub fn step(r: &mut Reveal, ev: Event) -> Option<Effect> {
    let (next, effect) = match (*r, ev) {
        (Reveal::Idle, Event::CommandDown { now }) => (Reveal::Holding { until: now + DELAY }, Some(Effect::WakeAt(now + DELAY))),
        (Reveal::Holding { until }, Event::Tick { now }) if now >= until => (Reveal::Shown, Some(Effect::Redraw)),
        (Reveal::Shown, Event::Cancel) => (Reveal::Idle, Some(Effect::Redraw)),
        (Reveal::Holding { .. }, Event::Cancel) => (Reveal::Idle, None),
        (state, _) => (state, None),
    };
    *r = next;
    effect
}

const WAKE: rune::WakeKey = rune::WakeKey::new(0x0063_6d64); // "cmd"

/// Steps the reveal and runs its effect; says whether to draw again.
fn send(s: &mut App, ev: Event, tx: &mut Tx) -> bool {
    match step(&mut s.launcher.reveal, ev) {
        Some(Effect::WakeAt(at)) => {
            tx.wake_at_key(WAKE, at);
            false
        }
        Some(Effect::Redraw) => true,
        None => false,
    }
}

/// The modifiers held changed: ⌘ alone starts the wait, anything else ends it.
pub fn mods(s: &mut App, mods: Mods, tx: &mut Tx) {
    // ⌘ is Command on macOS and Ctrl elsewhere; hosts differ in which flags they set for it.
    let (command, other) = if cfg!(target_os = "macos") { (mods.cmd || mods.logo, mods.ctrl) } else { (mods.ctrl || mods.cmd, mods.logo) };
    let only_command = command && !other && !mods.shift && !mods.alt;
    let ev = if only_command && listing(s) { Event::CommandDown { now: tx.clock() } } else { Event::Cancel };
    send(s, ev, tx);
}

/// Any other key while ⌘ is down (⌘K, ⌘1) is a chord, not a hold.
pub fn key(s: &mut App, tx: &mut Tx) {
    send(s, Event::Cancel, tx);
}

/// The frame clock (and the list going away, which [`listing`] sees).
pub fn tick(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let ev = if listing(s) { Event::Tick { now } } else { Event::Cancel };
    let redraw = send(s, ev, tx);
    // The hold caused it, though the clock delivers it: the numbers fade in.
    if redraw {
        tx.animated();
    }
    redraw
}

/// Whether a list of rows shows that digits can reach.
fn listing(s: &App) -> bool {
    matches!(s.launcher.phase, Phase::Open { .. }) && !crate::surfaces::quick_ai::showing(s) && !super::view::keys_from_window(s) && super::view::is_grid(s).is_none()
}

/// The number row `i` shows while ⌘ is held, if any.
pub fn number(s: &App, i: usize) -> Option<usize> {
    (s.launcher.reveal == Reveal::Shown && i < REACH).then_some(i + 1)
}

/// ⌘1 to ⌘9: runs that row. Called after the picked row's own shortcuts, so a plugin's
/// `cmd+1` action still wins.
pub fn run_digit(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !listing(s) {
        return false;
    }
    let Some(n) = ('1'..='9').position(|d| ev.is_command(d)) else { return false };
    let count = super::view::count(s);
    if n >= count {
        return false;
    }
    send(s, Event::Cancel, tx);
    dispatch(s, LauncherEvent::Pick { index: n, count }, tx);
    dispatch(s, LauncherEvent::Submit { count }, tx);
    true
}
