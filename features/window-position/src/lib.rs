//! Where the launcher opens: its default spot, dragging it by the search bar or the foot with
//! dotted guides it snaps to, and the spot it was dropped at, kept per display (also across
//! relaunches) until Reset Window Position or a drop back home.
//!
//! Behaviour follows Tinycast (`Tinycast/Palette/PalettePlacement.swift`,
//! `PaletteWindowController.swift`'s Dragging section and `PaletteDropGuideView.swift`), and
//! Raycast's guides, which are the same three lines: the home spot's left and right edges, top to
//! bottom of the screen, and its top edge across it. Differences, each on purpose:
//! - The default top is 18% of the display's full height. Tinycast takes 18% of the area under
//!   the menu bar; Raycast measured at 18% of the full height (258 pt on a 1440 pt display).
//! - Tinycast also snaps to "expanded window centred on screen" on the centre line. Raycast has
//!   no such spot and no guide shows it, so an unseen detent is left out.
//! - Tinycast has no reset command (only a drop back home); Raycast's Reset Window Position is
//!   here as `cmd:window.reset` and `rycast window reset`.
//!
//! All geometry is in points local to one display (origin at its top-left, y down). The adapter
//! (`apps/desktop/src/surfaces/window_position.rs`) maps the pointer to a display, moves the
//! window, draws [`guides`] in a click-through overlay and saves [`Saved`].

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use rune::{Color, Cx, El, el};
use serde::{Deserialize, Serialize};

/// The default spot's top, as a fraction of the display's height (Tinycast's
/// `Theme.Size.paletteTopMarginFraction`; Raycast measured the same).
pub const TOP_FRACTION: f32 = 0.18;
/// How near the centre line (or the home height on it) a drag has to come to snap
/// (Tinycast's `paletteSnapDistance`).
pub const SNAP: f32 = 8.0;
/// A drag faster than this (points a second) passes a guide without latching onto it, so a fling
/// across the screen isn't caught (Tinycast's `maxSnapEntrySpeedPointsPerSecond`).
pub const MAX_ENTRY_SPEED: f32 = 600.0;
/// A remembered spot is dropped once less than this much of the search bar would show, so the
/// window can always be grabbed again (Tinycast's `paletteMinimumVisible`).
pub const MIN_VISIBLE: f32 = 44.0;
/// How long a guide lights up when the window snaps onto it (Tinycast: twice `dropGuide`).
pub const FLASH: f64 = 0.48;
/// A guide's look (Tinycast's `dropGuideWidth`, `dropGuideDash`, `dropGuideGap`, which
/// Raycast's match).
pub const LINE: f32 = 2.0;
pub const DASH: f32 = 8.0;
pub const GAP: f32 = 12.0;
/// Guides fade once the window is this far from them, over [`FADE_OVER`] more.
pub const FADE_FROM: f32 = 36.0;
pub const FADE_OVER: f32 = 180.0;

/// A display, as the feature needs it: what to save a spot under, and its size in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub key: String,
    pub size: (f32, f32),
}

/// The launcher window's size in points, and how tall its search bar is (the part that has to
/// stay on screen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub size: (f32, f32),
    pub bar: f32,
}

/// The untouched spot: centred, its top [`TOP_FRACTION`] of the way down.
pub fn home(screen: &Screen, w: Window) -> (f32, f32) {
    ((screen.size.0 - w.size.0) / 2.0, (screen.size.1 * TOP_FRACTION).round())
}

/// Dropped spots, by display, as the window's top-left. Saved in the store.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub spots: BTreeMap<String, [f32; 2]>,
}

/// Where the launcher opens on `screen`: its dropped spot while enough of the search bar would
/// show (Tinycast's `PalettePlacement.restored`), else home.
pub fn opening(saved: &Saved, screen: &Screen, w: Window) -> (f32, f32) {
    let Some(&[x, y]) = saved.spots.get(&screen.key) else { return home(screen, w) };
    let shown_w = (x + w.size.0).min(screen.size.0) - x.max(0.0);
    let shown_h = (y + w.bar).min(screen.size.1) - y.max(0.0);
    if shown_w >= MIN_VISIBLE && shown_h >= MIN_VISIBLE { (x, y) } else { home(screen, w) }
}

/// Which guides the window sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
    #[default]
    Free,
    /// On the centre line: x is home's.
    Centred,
    /// Home: x and y are home's. A drop here forgets the display's spot.
    Home,
}

/// Which guides light up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lit {
    Sides,
    Top,
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Flash {
    #[default]
    Off,
    On { lit: Lit, until: f64 },
}

/// A drag in progress, on `screen`.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub screen: Screen,
    /// The pointer's offset in the window when it was pressed.
    pub grab: (f32, f32),
    /// Where the window was when the drag began: Escape puts it back.
    pub from: (f32, f32),
    pub from_screen: Screen,
    /// Where the window is now (snapped).
    pub at: (f32, f32),
    pub snap: Snap,
    /// The last pointer sample (where, and when), for its speed.
    pub last: ((f32, f32), f64),
    pub flash: Flash,
}

/// The feature's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Resting,
    /// Pressed on a drag handle; the window hasn't moved yet.
    Pressed(Drag),
    Dragging(Drag),
}

#[derive(Default)]
pub struct WindowPositionState {
    pub phase: Phase,
    pub saved: Saved,
}

#[derive(Clone, Debug)]
pub enum WindowPositionEvent {
    /// A press on a drag handle, `grab` into the window, which sits at `at` on `screen`.
    Press { screen: Screen, at: (f32, f32), grab: (f32, f32), now: f64 },
    /// The pointer is at `pointer` on `screen`.
    Move { screen: Screen, pointer: (f32, f32), now: f64 },
    /// Let go: keep the spot.
    Release,
    /// The drag was called off (Escape, focus lost): put the window back.
    Cancel,
    /// The frame clock, for a guide's flash.
    Tick { now: f64 },
    /// Reset Window Position: forget every display's spot.
    Reset,
}

/// What the caller does after a transition. [`step`] performs no I/O.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowPositionEffect {
    /// Move the window's top-left to `at` on `screen`.
    Place { screen: Screen, at: (f32, f32) },
    /// Redraw the guides, first showing them over `show_on` when they aren't there yet.
    Guides { show_on: Option<Screen>, guides: Guides },
    HideGuides,
    /// Write [`Saved`] to the store.
    Save,
    /// Wake the frame clock at this time (a flash ends).
    WakeAt(f64),
    /// The window sits where the launcher opens on its display: place it there again
    /// (after a reset, if it shows).
    Replace,
}

/// The feature's one transition function.
pub fn step(st: &mut WindowPositionState, w: Window, event: WindowPositionEvent) -> Vec<WindowPositionEffect> {
    use WindowPositionEffect as Fx;
    use WindowPositionEvent as Ev;
    match (std::mem::take(&mut st.phase), event) {
        (_, Ev::Press { screen, at, grab, now }) => {
            // Already on a guide counts as on it, so a drag that starts home doesn't flash.
            let h = home(&screen, w);
            let on = |a: f32, b: f32| (a - b).abs() < 1.0;
            let snap = match (on(at.0, h.0), on(at.1, h.1)) {
                (true, true) => Snap::Home,
                (true, false) => Snap::Centred,
                _ => Snap::Free,
            };
            let pointer = (at.0 + grab.0, at.1 + grab.1);
            st.phase = Phase::Pressed(Drag { from_screen: screen.clone(), screen, grab, from: at, at, snap, last: (pointer, now), flash: Flash::Off });
            vec![]
        }
        (Phase::Pressed(d), Ev::Move { screen, pointer, now }) => moved(st, w, d, true, screen, pointer, now),
        (Phase::Dragging(d), Ev::Move { screen, pointer, now }) => moved(st, w, d, false, screen, pointer, now),
        (Phase::Pressed(_), Ev::Release | Ev::Cancel) => vec![],
        (Phase::Dragging(d), Ev::Release) => {
            match d.snap {
                Snap::Home => st.saved.spots.remove(&d.screen.key),
                _ => st.saved.spots.insert(d.screen.key.clone(), [d.at.0, d.at.1]),
            };
            vec![Fx::HideGuides, Fx::Save]
        }
        (Phase::Dragging(d), Ev::Cancel) => vec![Fx::Place { screen: d.from_screen, at: d.from }, Fx::HideGuides],
        (Phase::Dragging(mut d), Ev::Tick { now }) => {
            let ended = matches!(d.flash, Flash::On { until, .. } if now >= until);
            if ended {
                d.flash = Flash::Off;
            }
            let out = if ended { vec![Fx::Guides { show_on: None, guides: guides_for(&d, w) }] } else { vec![] };
            st.phase = Phase::Dragging(d);
            out
        }
        (phase, Ev::Reset) => {
            st.phase = phase;
            st.saved.spots.clear();
            vec![Fx::Save, Fx::Replace]
        }
        (phase, Ev::Move { .. } | Ev::Release | Ev::Cancel | Ev::Tick { .. }) => {
            st.phase = phase;
            vec![]
        }
    }
}

/// A pointer move during a drag (`first` when the window hasn't moved yet).
fn moved(st: &mut WindowPositionState, w: Window, mut d: Drag, first: bool, screen: Screen, pointer: (f32, f32), now: f64) -> Vec<WindowPositionEffect> {
    use WindowPositionEffect as Fx;
    let dt = (now - d.last.1).max(0.001) as f32;
    let speed = ((pointer.0 - d.last.0.0).powi(2) + (pointer.1 - d.last.0.1).powi(2)).sqrt() / dt;
    d.last = (pointer, now);
    // The guides appear with the first move, and follow the drag onto another display.
    let mut show_on = first.then(|| d.screen.clone());
    if screen.key != d.screen.key {
        // Onto another display: its own guides, nothing latched yet.
        d.screen = screen;
        d.snap = Snap::Free;
        d.flash = Flash::Off;
        show_on = Some(d.screen.clone());
    }
    let raw = (pointer.0 - d.grab.0, pointer.1 - d.grab.1);
    let h = home(&d.screen, w);
    let snap = snapped(raw, h, d.snap, speed);
    d.at = match snap {
        Snap::Free => raw,
        Snap::Centred => (h.0, raw.1),
        Snap::Home => h,
    };
    let mut out = vec![Fx::Place { screen: d.screen.clone(), at: d.at }];
    // A guide lights as the window lands on it (Tinycast's `flash`).
    let lit = match (d.snap, snap) {
        (Snap::Free, Snap::Centred) => Some(Lit::Sides),
        (Snap::Free, Snap::Home) => Some(Lit::Both),
        (Snap::Centred, Snap::Home) => Some(Lit::Top),
        _ => None,
    };
    if let Some(lit) = lit {
        d.flash = Flash::On { lit, until: now + FLASH };
        out.push(Fx::WakeAt(now + FLASH));
    }
    d.snap = snap;
    out.push(Fx::Guides { show_on, guides: guides_for(&d, w) });
    st.phase = Phase::Dragging(d);
    out
}

/// Tinycast's `PalettePlacement.snapped`, without its centred-height detent: the centre line
/// catches within [`SNAP`] (and holds to twice that once caught); home's height only on it. A
/// fast drag passes a guide it isn't already on.
fn snapped(raw: (f32, f32), home: (f32, f32), was: Snap, speed: f32) -> Snap {
    let entering = speed <= MAX_ENTRY_SPEED;
    let centred = was != Snap::Free;
    let near_x = (raw.0 - home.0).abs() <= SNAP * if centred { 2.0 } else { 1.0 };
    if !near_x || !(centred || entering) {
        return Snap::Free;
    }
    let near_y = (raw.1 - home.1).abs() <= SNAP;
    if near_y && (entering || was == Snap::Home) { Snap::Home } else { Snap::Centred }
}

/// What the guide overlay draws, in the display's points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guides {
    pub screen_size: (f32, f32),
    pub home: (f32, f32),
    pub width: f32,
    /// The window, which the lines pass under.
    pub window: [f32; 4],
    pub sides: f32,
    pub top: f32,
    pub lit: Option<Lit>,
}

fn guides_for(d: &Drag, w: Window) -> Guides {
    let h = home(&d.screen, w);
    let fade = |dist: f32| (1.0 - (dist - FADE_FROM).max(0.0) / FADE_OVER).clamp(0.0, 1.0);
    let sides = fade((d.at.0 - h.0).abs());
    let top = sides.min(fade((d.at.1 - h.1).abs()));
    let lit = match d.flash {
        Flash::On { lit, .. } => Some(lit),
        Flash::Off => None,
    };
    Guides { screen_size: d.screen.size, home: h, width: w.size.0, window: [d.at.0, d.at.1, w.size.0, w.size.1], sides, top, lit }
}

/// The guides' colours: a quiet grey, and the accent while a guide is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideColors {
    pub line: Color,
    pub lit: Color,
}

impl Default for GuideColors {
    fn default() -> Self {
        Self { line: Color::WHITE.alpha(0.35), lit: Color::WHITE }
    }
}

/// The overlay's view: three dashed lines (home's left and right edges, top to bottom, and its
/// top edge, side to side) that stop where the window covers them.
pub fn guides(g: &Guides, c: GuideColors) -> El {
    let mut root = el().w_full().h_full();
    let lit_sides = matches!(g.lit, Some(Lit::Sides | Lit::Both));
    let lit_top = matches!(g.lit, Some(Lit::Top | Lit::Both));
    let [wx, wy, ww, wh] = g.window;
    let (screen_w, screen_h) = g.screen_size;
    // Each line's dashes are phased so one is centred where the lines cross (Tinycast's
    // `strokeStyle(dash:crossing:)`).
    let period = DASH + GAP;
    if g.sides > 0.0 {
        let color = fade(if lit_sides { c.lit } else { c.line }, g.sides);
        for x in [g.home.0 - LINE, g.home.0 + g.width] {
            let covered = x + LINE > wx && x < wx + ww;
            let mut y = (g.home.1 - DASH / 2.0).rem_euclid(period) - period;
            while y < screen_h {
                let (top, bottom) = (y.max(0.0), (y + DASH).min(screen_h));
                if bottom > top && !(covered && bottom > wy && top < wy + wh) {
                    root = root.child(el().absolute(x, top).size(LINE, bottom - top).fill(color));
                }
                y += period;
            }
        }
    }
    if g.top > 0.0 {
        let color = fade(if lit_top { c.lit } else { c.line }, g.top);
        let y = g.home.1 - LINE / 2.0;
        let covered = y + LINE > wy && y < wy + wh;
        let mut x = (g.home.0 - LINE / 2.0 - DASH / 2.0).rem_euclid(period) - period;
        while x < screen_w {
            let (left, right) = (x.max(0.0), (x + DASH).min(screen_w));
            if right > left && !(covered && right > wx && left < wx + ww) {
                root = root.child(el().absolute(left, y).size(right - left, LINE).fill(color));
            }
            x += period;
        }
    }
    root
}

fn fade(c: Color, by: f32) -> Color {
    c.alpha(c.a * by)
}

/// The overlay's view function, for an `OverlaySpec`.
pub fn view(v: &(Guides, GuideColors), _cx: &mut Cx<(Guides, GuideColors)>) -> El {
    guides(&v.0, v.1)
}

/// What the feature needs from its host. Object-safe: take `&mut dyn WindowPositionHost`.
pub trait WindowPositionHost {
    fn window_position(&self) -> &WindowPositionState;
    fn window_position_mut(&mut self) -> &mut WindowPositionState;
}
