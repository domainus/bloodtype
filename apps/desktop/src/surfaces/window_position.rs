//! Desktop adapter for `rycast-feature-window-position`: its kernel slot, the guide overlay, the
//! drag handler the search bar and foot use, where `shell::window::show` puts the launcher, and
//! the saved spots.

use rune::{Display, DisplayTarget, Drag, OverlayHandle, OverlayPlacement, OverlaySpec, Phase, ScreenEdge, Tx};
use rycast_feature_window_position::{
    GuideColors, Guides, Screen, Window, WindowPositionEffect as Fx, WindowPositionEvent as Ev, WindowPositionState,
};
use rycast_kernel::{CommandEntry, Feature, KernelBuilder, Slot};
use rycast_store::Doc;
use rycast_ui::metrics;

use crate::App;
use crate::shell::core::core;

/// What the guide overlay draws.
pub type GuideView = (Guides, GuideColors);

#[derive(Default)]
pub struct PositionState {
    pub feature: WindowPositionState,
    /// The overlay, once the window made it (`None` in headless runs and before setup).
    pub overlay: Option<OverlayHandle<GuideView>>,
    /// The displays as a drag began: read once per drag, not per move.
    pub displays: Vec<Display>,
}

static POSITION: Slot<PositionState> = Slot::new();

const SAVED: Doc<rycast_feature_window_position::Saved> = Doc::new("window-position");

const FLASH_WAKE: rune::WakeKey = rune::WakeKey::new(0x0067_7569_6465); // "guide"

pub struct WindowPositionFeature;

impl Feature<App> for WindowPositionFeature {
    fn id(&self) -> &'static str {
        "window-position"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&POSITION);
        // Raycast's command of the same name.
        b.add_command(
            CommandEntry::new("window.reset", "Reset Window Position", |s: &mut App, tx| reset(s, tx))
                .keywords(&["move", "drag", "center", "centre", "default", "place"])
                .symbol("move"),
        );
    }
}

impl rycast_feature_window_position::WindowPositionHost for App {
    fn window_position(&self) -> &WindowPositionState {
        &self.kernel.slots.get(&POSITION).feature
    }

    fn window_position_mut(&mut self) -> &mut WindowPositionState {
        &mut self.kernel.slots.get_mut(&POSITION).feature
    }
}

fn st(s: &mut App) -> &mut PositionState {
    s.kernel.slots.get_mut(&POSITION)
}

fn window() -> Window {
    Window { size: (metrics::PANEL.0, metrics::PANEL_OPEN_H), bar: metrics::search_height() }
}

/// The overlay's spec, for `shell::window` to create once with the window. Click-through; it is
/// placed over the whole display a drag is on.
pub fn spec() -> OverlaySpec<GuideView> {
    OverlaySpec {
        name: "Rycast Guides",
        size: (1.0, 1.0),
        edge: ScreenEdge::Top,
        margin: 0.0,
        align: rune::Align::Center,
        inset: 0.0,
        interactive: false,
        view: rycast_feature_window_position::view,
    }
}

/// Hands the feature its overlay (at startup).
pub fn install(s: &mut App, overlay: OverlayHandle<GuideView>) {
    st(s).overlay = Some(overlay);
}

/// Reads the saved spots (at startup).
pub fn load(s: &mut App) {
    let saved = core(s).store.read(&SAVED);
    st(s).feature.saved = saved;
}

/// A display's top-left in the space [`rycast_os::pointer::location`] and Rune's drag points
/// use (`Display::native_bounds`: points on macOS, desktop pixels elsewhere), and how many of
/// those units make a point.
fn origin(d: &Display) -> ((f64, f64), f64) {
    let [x, y, w, _] = d.native_bounds();
    let points = f64::from(d.size.0) / if d.scale > 0.0 { d.scale } else { 1.0 };
    ((x, y), if points > 0.0 && w > 0.0 { w / points } else { 1.0 })
}

/// What a display is saved under: its name (stable across replugs), else its id.
fn screen(d: &Display) -> Screen {
    let key = d.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| match d.native_id() {
        Some(id) => format!("{id:?}"),
        None => "display".to_owned(),
    });
    let scale = if d.scale > 0.0 { d.scale } else { 1.0 };
    Screen { key, size: ((f64::from(d.size.0) / scale) as f32, (f64::from(d.size.1) / scale) as f32) }
}

fn target(d: &Display) -> DisplayTarget {
    match &d.id {
        Some(id) => DisplayTarget::Id(id.clone()),
        None => DisplayTarget::Primary,
    }
}

fn place(s: &App, d: Option<&Display>, at: (f32, f32)) {
    let Some(me) = &s.me else { return };
    let (w, h) = window().size;
    let target = d.map_or(DisplayTarget::Primary, target);
    me.place(target, OverlayPlacement::Rect { x: at.0, y: at.1, width: w, height: h });
}

/// Puts the launcher where it opens on the primary display: its dropped spot, else home.
pub fn place_for_show(s: &App) {
    let Some(me) = &s.me else { return };
    let displays = rune::displays();
    let Some(d) = displays.iter().find(|d| d.primary).or(displays.first()) else {
        // No display known (yet): home's top on a typical screen.
        me.place(DisplayTarget::Primary, OverlayPlacement::Edge { edge: ScreenEdge::Top, margin: 180.0, align: rune::Align::Center, inset: 0.0 });
        return;
    };
    let at = rycast_feature_window_position::opening(&s.kernel.slots.get(&POSITION).feature.saved, &screen(d), window());
    place(s, Some(d), at);
}

/// The display a desktop point (in [`origin`]'s space) is on, and the point in its local points.
fn locate(displays: &[Display], p: (f64, f64)) -> Option<(&Display, (f32, f32))> {
    displays.iter().find_map(|d| {
        let ((x, y), k) = origin(d);
        let scale = if d.scale > 0.0 { d.scale } else { 1.0 };
        let (w, h) = (f64::from(d.size.0) / scale, f64::from(d.size.1) / scale);
        let local = ((p.0 - x) / k, (p.1 - y) / k);
        (local.0 >= 0.0 && local.1 >= 0.0 && local.0 < w && local.1 < h).then_some((d, (local.0 as f32, local.1 as f32)))
    })
}

/// Seconds on one monotonic clock for every drag event: a handler's `Tx::clock` is the last
/// frame's, which stands still while the pointer moves between frames.
fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// Where the pointer is: asked of the OS where it can say (macOS), else the drag's own point,
/// which lags a window that moves under it.
fn pointer(d: Option<&Drag>) -> Option<(f64, f64)> {
    rycast_os::pointer::location().or_else(|| d.and_then(Drag::screen_point).map(|(x, y)| (f64::from(x), f64::from(y))))
}

/// The search bar's and the foot's drag: moves the window, with guides. Where neither the OS nor
/// the window can place the pointer on the desktop (Wayland, headless runs) nothing moves.
pub fn drag(s: &mut App, d: &mut Drag, tx: &mut Tx) {
    let event = match d.phase {
        Phase::Down => {
            let displays = rune::displays();
            let Some(p) = pointer(Some(d)) else { return };
            let Some((display, at)) = locate(&displays, p) else { return };
            let grab = (d.window_point()[0], d.window_point()[1]);
            let event = Ev::Press { screen: screen(display), at: (at.0 - grab.0, at.1 - grab.1), grab, now: now() };
            st(s).displays = displays;
            // The frame clock follows the pointer from here (`tick`).
            tx.wake_after_key(FOLLOW_WAKE, FOLLOW);
            event
        }
        Phase::Move => match moved(s, Some(d)) {
            Some(event) => event,
            None => return,
        },
        Phase::Up if d.cancelled() => Ev::Cancel,
        Phase::Up => Ev::Release,
    };
    send(s, event, tx);
}

/// A move to wherever the pointer is now, on the display it's over.
fn moved(s: &mut App, d: Option<&Drag>) -> Option<Ev> {
    let p = pointer(d)?;
    let (display, at) = locate(&st(s).displays, p)?;
    Some(Ev::Move { screen: screen(display), pointer: at, now: now() })
}

/// How often the frame clock samples the pointer during a drag.
const FOLLOW: std::time::Duration = std::time::Duration::from_millis(8);
const FOLLOW_WAKE: rune::WakeKey = rune::WakeKey::new(0x0000_666f_6c6c_6f77); // "follow"

/// The frame clock: during a drag the window follows the pointer (the window's own events stop
/// once it moves along under the pointer), and a lit guide goes back to grey.
pub fn tick(s: &mut App, _now: f64, tx: &mut Tx) {
    use rycast_feature_window_position::Phase as P;
    let hidden = matches!(s.launcher.phase, crate::launcher::Phase::Hidden);
    match s.kernel.slots.get(&POSITION).feature.phase {
        P::Resting => return,
        // Dismissed mid-drag (focus lost): no release will come.
        _ if hidden => {
            send(s, Ev::Cancel, tx);
            return;
        }
        // A press becomes a drag past Rune's slop, which its own `Move` reports.
        P::Pressed(_) => {}
        P::Dragging(_) => {
            if rycast_os::pointer::location().is_some()
                && let Some(event) = moved(s, None)
            {
                send(s, event, tx);
            }
        }
    }
    send(s, Ev::Tick { now: now() }, tx);
    tx.wake_after_key(FOLLOW_WAKE, FOLLOW);
}

/// Reset Window Position (`cmd:window.reset`, `rycast window reset`): every display's spot is
/// forgotten, and an open launcher moves home.
pub fn reset(s: &mut App, tx: &mut Tx) {
    send(s, Ev::Reset, tx);
}

fn send(s: &mut App, event: Ev, tx: &mut Tx) {
    let effects = rycast_feature_window_position::step(&mut st(s).feature, window(), event);
    for fx in effects {
        match fx {
            Fx::Place { screen: sc, at } => {
                let display = st(s).displays.iter().find(|d| screen(d).key == sc.key).cloned();
                place(s, display.as_ref(), at);
            }
            Fx::Guides { show_on, guides } => show_guides(s, show_on.as_ref(), guides),
            Fx::HideGuides => {
                st(s).displays.clear();
                if let Some(o) = &st(s).overlay {
                    o.fade_out(std::time::Duration::from_millis(240));
                }
            }
            Fx::Save => {
                let saved = st(s).feature.saved.clone();
                core(s).store.write(&SAVED, &saved);
            }
            Fx::WakeAt(at) => tx.wake_after_key(FLASH_WAKE, std::time::Duration::from_secs_f64((at - now()).max(0.0))),
            Fx::Replace => {
                if !matches!(s.launcher.phase, crate::launcher::Phase::Hidden) {
                    place_for_show(s);
                }
            }
        }
    }
}

/// Redraws the guides in the theme's colours, first putting them over `show_on`'s display.
fn show_guides(s: &mut App, show_on: Option<&Screen>, g: Guides) {
    let p = crate::theme::palette_now(s);
    let colors = GuideColors { line: p.secondary_text.alpha(0.6), lit: p.accent };
    let display = show_on.and_then(|sc| st(s).displays.iter().find(|d| screen(d).key == sc.key).cloned());
    let Some(o) = &st(s).overlay else { return };
    if show_on.is_some() {
        o.set_display(display.as_ref().map_or(DisplayTarget::Primary, target));
        o.set_placement(Some(OverlayPlacement::FullScreen));
    }
    o.update(move |gv, _tx| *gv = (g, colors));
    if show_on.is_some() {
        o.fade_in(std::time::Duration::from_millis(240));
    }
}
