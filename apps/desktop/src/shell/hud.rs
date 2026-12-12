//! The HUD (Raycast's `showHUD`): a small pill near the bottom of the screen, for a command
//! that finishes out of sight (the launcher closes first). It is a Rune overlay, created hidden
//! with the window: transparent, click-through, never taking focus. Its timer is an explicit
//! state ([`Hud`]) on the frame clock. Headless runs don't draw overlays.

use rune::{Align, Color, Cx, El, OverlayHandle, OverlaySpec, ScreenEdge, Tx, row, text};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_ui::Palette;

use crate::App;

/// How long the HUD shows (Raycast's is about two seconds).
const SECONDS: f64 = 2.0;
/// The overlay's size: the pill is centred inside it, the rest stays clear.
const SIZE: (f32, f32) = (560.0, 80.0);
/// The HUD's text.
const HUD_TEXT: rune::tok::TextStyle = rune::tok::TextStyle::new(14.0, 500.0);

/// What the overlay draws.
#[derive(Clone, Debug)]
pub struct HudView {
    pub text: String,
    pub fill: Color,
    pub ink: Color,
    pub border: Color,
    pub shadow: Color,
}

impl Default for HudView {
    fn default() -> Self {
        Self { text: String::new(), fill: Color::BLACK, ink: Color::WHITE, border: Color::TRANSPARENT, shadow: Color::TRANSPARENT }
    }
}

fn view(v: &HudView, _cx: &mut Cx<HudView>) -> El {
    // Raycast's HUD: a tall dark pill, a hairline border, and medium-weight text.
    // Never wider than the overlay, so a long message truncates instead of being cut at both sides.
    let pill = row().key("hud").h(46.0).max_w(SIZE.0 - 32.0).px(22.0).center_y().radius(23.0).fill(v.fill).border(1.0, v.border).shadow(6.0, 20.0, v.shadow).child(text(v.text.as_str()).font(HUD_TEXT).color(v.ink).truncate());
    row().w_full().h_full().center().child(pill)
}

/// The overlay's spec, for `shell::window` to create once with the window.
pub fn spec() -> OverlaySpec<HudView> {
    OverlaySpec { name: "Rycast HUD", size: SIZE, edge: ScreenEdge::Bottom, margin: 140.0, align: Align::Center, inset: 0.0, interactive: false, view }
}

/// The HUD's timer.
#[derive(Default)]
pub enum Hud {
    #[default]
    Hidden,
    /// Shown, not yet seen by the frame clock, which starts its timer.
    Shown,
    Until(f64),
}

pub struct HudState {
    pub phase: Hud,
    /// The overlay, once the window made it (`None` in headless runs and before setup).
    pub overlay: Option<OverlayHandle<HudView>>,
}

impl Default for HudState {
    fn default() -> Self {
        Self { phase: Hud::Hidden, overlay: None }
    }
}

pub static HUD: Slot<HudState> = Slot::new();

pub struct HudFeature;

impl Feature<App> for HudFeature {
    fn id(&self) -> &'static str {
        "hud"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&HUD);
    }
}

/// Hands the HUD its overlay (at startup).
pub fn install(s: &mut App, overlay: OverlayHandle<HudView>) {
    s.kernel.slots.get_mut(&HUD).overlay = Some(overlay);
}

/// Shows `text` for [`SECONDS`], in the theme's colours.
pub fn show(s: &mut App, text: String) {
    let p: Palette = crate::theme::palette(s, crate::theme::showing(s) == rycast_ui::Appearance::Dark);
    let st = s.kernel.slots.get_mut(&HUD);
    st.phase = Hud::Shown;
    let Some(overlay) = &st.overlay else {
        eprintln!("rycast: HUD: {text}");
        return;
    };
    let v = HudView { text, fill: p.raised.alpha(0.96), ink: p.text, border: p.border, shadow: p.shadow };
    overlay.update(move |hv, _tx| *hv = v);
    // Eases in and out rather than blinking (macOS fades the window; elsewhere it cuts).
    overlay.fade_in(std::time::Duration::from_millis(140));
}

/// The frame clock: starts the timer, and hides the HUD when it runs out.
pub fn tick(s: &mut App, now: f64, tx: &mut Tx) {
    let st = s.kernel.slots.get_mut(&HUD);
    match st.phase {
        Hud::Hidden => {}
        Hud::Shown => {
            st.phase = Hud::Until(now + SECONDS);
            tx.wake_at_key(HUD_WAKE, now + SECONDS);
        }
        Hud::Until(at) if now >= at => {
            st.phase = Hud::Hidden;
            if let Some(o) = &st.overlay {
                o.fade_out(std::time::Duration::from_millis(260));
            }
        }
        Hud::Until(_) => {}
    }
}

const HUD_WAKE: rune::WakeKey = rune::WakeKey::new(0x0068_7564); // "hud"
