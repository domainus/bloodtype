//! The first-run welcome: a card at the top of root search (with nothing typed) that teaches the
//! four things that make Rycast fast: ⌘K for actions, aliases, global hotkeys and Quick AI. Each
//! lesson ticks off as it is used, the card goes once all four are or when it is closed, and it
//! stays gone (the tour's state is saved).
//!
//! Tinycast and Raycast have no such card (Raycast teaches with a separate onboarding window);
//! this one teaches in place, where the keys work, and asks for nothing.
//!
//! `apps/desktop/src/surfaces/welcome.rs` is the thin adapter: its slot, the [`WelcomeHost`]
//! impl (what the app has seen: aliases, hotkeys, chats) and saving.

#![forbid(unsafe_code)]

use rune::{El, Tx, col, el, row, spacer, text};
use rycast_ui::widgets::{done_mark, keys, mark};
use rycast_ui::{Palette, type_};
use serde::{Deserialize, Serialize};

/// How far the tour has got: the one lesson only the tour can see (the action panel was
/// opened) is remembered here; the others are read off the app each time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tour {
    /// Nothing learned yet that the app wouldn't show.
    #[default]
    Fresh,
    /// The action panel has been opened.
    ActionsSeen,
    /// Every lesson learned: the card says so on this summon, then goes.
    Finished,
    /// Closed, or finished and seen: the card never shows again.
    Done,
}

/// The feature's state.
#[derive(Default)]
pub struct WelcomeState {
    pub tour: Tour,
}

/// One thing the card teaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    Actions,
    Alias,
    Hotkey,
    QuickAi,
}

pub const LESSONS: [Lesson; 4] = [Lesson::Actions, Lesson::Alias, Lesson::Hotkey, Lesson::QuickAi];

impl Lesson {
    fn title(self) -> &'static str {
        match self {
            Lesson::Actions => "Actions for any row",
            Lesson::Alias => "Give an app an alias",
            Lesson::Hotkey => "Bind a global hotkey",
            Lesson::QuickAi => "Ask Quick AI anything",
        }
    }

    /// The keys that do it, as the action bar writes them, and what to pick after them.
    fn how(self) -> (&'static str, Option<&'static str>) {
        match self {
            Lesson::Actions => ("⌘K", None),
            Lesson::Alias => ("⌘K", Some("Set Alias…")),
            Lesson::Hotkey => ("⌘K", Some("Set Hotkey…")),
            Lesson::QuickAi => ("⇥", None),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum WelcomeEvent {
    /// The action panel opened.
    OpenedActions,
    /// The launcher was summoned, and the app has seen every lesson used (`all`) or not.
    Summoned { all: bool },
    /// The card's ✕.
    Close,
    /// `rycast welcome reset`: start over.
    Restart,
}

/// What the caller does after a transition. [`step`] performs no I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeEffect {
    /// Write [`Tour`] to the store.
    Save,
}

/// The feature's one transition function.
pub fn step(state: &mut WelcomeState, event: WelcomeEvent) -> Vec<WelcomeEffect> {
    let next = match (state.tour, event) {
        (_, WelcomeEvent::Restart) => Tour::Fresh,
        (Tour::Done, _) => return Vec::new(),
        (_, WelcomeEvent::Close) => Tour::Done,
        (Tour::Fresh, WelcomeEvent::OpenedActions) => Tour::ActionsSeen,
        // All four learned: the next summon shows the card finished, the one after hides it.
        (Tour::Fresh | Tour::ActionsSeen, WelcomeEvent::Summoned { all: true }) => Tour::Finished,
        (Tour::Finished, WelcomeEvent::Summoned { .. }) => Tour::Done,
        (Tour::Finished, WelcomeEvent::OpenedActions) => return Vec::new(),
        (Tour::Fresh | Tour::ActionsSeen, _) => return Vec::new(),
    };
    state.tour = next;
    vec![WelcomeEffect::Save]
}

/// What the feature needs from its host. Object-safe: take `&mut dyn WelcomeHost`.
pub trait WelcomeHost {
    fn welcome(&self) -> &WelcomeState;
    fn welcome_mut(&mut self) -> &mut WelcomeState;
    /// Whether the app shows `lesson` used: an alias set, a hotkey bound, a chat asked.
    /// ([`Lesson::Actions`] is the tour's own.)
    fn shows_learned(&self, lesson: Lesson) -> bool;
    /// Writes the tour to the store.
    fn save_tour(&mut self, tour: Tour);
}

/// Steps the tour and runs its effects.
pub fn send(h: &mut dyn WelcomeHost, event: WelcomeEvent) {
    for effect in step(h.welcome_mut(), event) {
        match effect {
            WelcomeEffect::Save => {
                let tour = h.welcome().tour;
                h.save_tour(tour);
            }
        }
    }
}

/// Whether `lesson` is learned.
pub fn learned(h: &dyn WelcomeHost, lesson: Lesson) -> bool {
    match lesson {
        Lesson::Actions => h.welcome().tour != Tour::Fresh,
        // Finished stays finished for its last showing, whatever changed since.
        _ if h.welcome().tour == Tour::Finished => true,
        other => h.shows_learned(other),
    }
}

/// Whether every lesson is learned.
pub fn all_learned(h: &dyn WelcomeHost) -> bool {
    LESSONS.iter().all(|&l| learned(h, l))
}

/// The card, or nothing once the tour is done.
pub fn card<H: WelcomeHost + 'static>(h: &H, p: &Palette) -> Option<El> {
    if h.welcome().tour == Tour::Done {
        return None;
    }
    let done = LESSONS.iter().filter(|&&l| learned(h, l)).count();
    let finished = h.welcome().tour == Tour::Finished;
    let close = row()
        .key("welcome-close")
        .size(20.0, 20.0)
        .radius(10.0)
        .center()
        .hover_fill(p.control)
        .press_scale(0.9)
        .help("Hide these tips")
        .child(text("✕").font(type_::LABEL()).color(p.secondary_text))
        .on_press_tx(|s: &mut H, _tx: &mut Tx| send(s, WelcomeEvent::Close));
    let head = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(mark(18.0))
        .child(text(if finished { "You know your way around Rycast" } else { "Get to know Rycast" }).font(type_::BODY()).color(p.text))
        .child(spacer())
        .child(text(if finished { "All done".to_owned() } else { format!("{done} of {}", LESSONS.len()) }).font(type_::LABEL()).color(if finished { p.accent } else { p.tertiary_text }))
        .child(close);
    let cell = |l: Lesson| {
        let ok = learned(h, l);
        // Keyed by state, so a lesson just learned pops its tick in.
        let tick = if ok {
            rycast_ui::motion::pop(done_mark(p.accent.alpha(1.0)).key(format!("tick-{l:?}")))
        } else {
            el().key(format!("todo-{l:?}")).size(16.0, 16.0).radius(8.0).border(1.5, p.tertiary_text)
        };
        let (chord, then) = l.how();
        let mut how = row().gap(5.0).center_y().child(keys(chord, p));
        if let Some(t) = then {
            how = how.child(text(format!("then {t}")).font(type_::LABEL()).color(p.secondary_text));
        }
        let words = col().gap(4.0).min_w(0.0).child(text(l.title()).font(type_::LABEL()).color(if ok { p.secondary_text } else { p.text }).truncate()).child(how);
        row().w_frac(0.5).min_w(0.0).gap(10.0).items_start().child(tick.mt(1.0)).child(words)
    };
    let grid = col().w_full().gap(12.0).child(row().w_full().gap(12.0).child(cell(LESSONS[0])).child(cell(LESSONS[1]))).child(row().w_full().gap(12.0).child(cell(LESSONS[2])).child(cell(LESSONS[3])));
    Some(
        col()
            .key("welcome")
            .gap(12.0)
            .padding(12.0)
            .radius(10.0)
            .fill(p.accent.alpha(p.accent.a * 0.06))
            .border(1.0, p.accent.alpha(p.accent.a * 0.25))
            .child(head)
            .child(grid),
    )
}
