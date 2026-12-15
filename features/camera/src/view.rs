//! The camera's look: the live feed filling the panel's body (cropped, as Tinycast's
//! `resizeAspectFill` stage is), or a line saying why there is none.

use rune::{El, SurfaceFit, col, el};
use rycast_os::OsError;
use rycast_ui::Palette;

use crate::{Camera, Phase};

/// The preview stage, in place of the panel's rows.
pub fn stage(c: &Camera, p: &Palette, area: El) -> El {
    let has_frame = c.surface.latest().is_some();
    let message = match &c.phase {
        Phase::Unavailable(e) => Some((headline(e), Some(why(e)))),
        Phase::Starting { .. } | Phase::Off if !has_frame => Some(("Starting the Camera…", None)),
        // Live always draws the surface, frame or not: frames wake the window as they land, and
        // the view isn't built again for each one.
        Phase::Starting { .. } | Phase::Off | Phase::Live { .. } => None,
    };
    let area = area.padding(0.0).gap(0.0);
    match message {
        // As the launcher's other empty states: the outline on a soft tile, a headline, why.
        Some((title, detail)) => {
            let tile = rycast_ui::widgets::empty_tile(glyph(30.0, p), p);
            area.child(rycast_ui::widgets::empty_state(Some(tile), title, detail.as_deref(), p))
        }
        // A framed viewfinder: inset from the panel's edges, its corners rounded like the panel's.
        None => {
            let stage = el().key("camera-stage").w_full().grow(1.0).radius(12.0).clip_rounded(12.0).native_surface(&c.surface, SurfaceFit::Fill);
            // Each photo flashes the viewfinder white and fades back, like a shutter. Keyed by
            // the count, so a new photo replays it; at rest it holds at nothing.
            static FLASH: &[rune::Beat] = &[rune::Beat::new(0.0).opacity(0.85), rune::Beat::new(0.4).opacity(0.0).easing(rune::Easing::EASE_OUT)];
            let flash = (c.shots > 0).then(|| el().key(format!("flash-{}", c.shots)).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(12.0).fill(rune::Color::WHITE).opacity(1.0).sequence(rune::Sequence::new(FLASH)));
            let mut frame = col().w_full().grow(1.0).child(stage);
            if let Some(f) = flash {
                frame = frame.child(f);
            }
            area.px(10.0).pt(2.0).child(frame)
        }
    }
}

/// The headline over [`why`].
fn headline(e: &OsError) -> &'static str {
    match e {
        OsError::Denied(_) => "Camera Access Is Off",
        OsError::Failed(_) => "The Camera Didn't Start",
        OsError::Unsupported(_) => "No Camera Here Yet",
    }
}

/// Why the camera can't show, as the panel says it.
fn why(e: &OsError) -> String {
    match e {
        OsError::Denied(s) | OsError::Failed(s) => s.clone(),
        OsError::Unsupported(s) => format!("Rycast can't use {s} yet."),
    }
}

/// The camera outline, `size` points, in the quiet ink: the launcher's foot leads with it.
pub fn glyph(size: f32, p: &Palette) -> El {
    rycast_ui::lucide::draw("camera", size, p.secondary_text).unwrap_or_else(|| rune::el().size(size, size))
}

