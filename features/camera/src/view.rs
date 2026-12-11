//! The camera's look: the live feed filling the panel's body (cropped, as Tinycast's
//! `resizeAspectFill` stage is), or a line saying why there is none.

use rune::{El, SurfaceFit, col, el, text};
use rycast_os::OsError;
use rycast_ui::{Palette, type_};

use crate::{Camera, Phase};

/// The preview stage, in place of the panel's rows.
pub fn stage(c: &Camera, p: &Palette, area: El) -> El {
    let has_frame = c.surface.latest().is_some();
    let message = match &c.phase {
        Phase::Unavailable(e) => Some(why(e)),
        Phase::Starting { .. } | Phase::Off if !has_frame => Some("Starting the camera…".to_owned()),
        // Live always draws the surface, frame or not: frames wake the window as they land, and
        // the view isn't built again for each one.
        Phase::Starting { .. } | Phase::Off | Phase::Live { .. } => None,
    };
    let area = area.padding(0.0).gap(0.0);
    match message {
        Some(m) => area.child(
            col().key("camera-empty").w_full().grow(1.0).center().gap(10.0).child(text("◉").font(type_::TITLE).color(p.secondary_text)).child(
                text(m).font(type_::BODY).color(p.secondary_text).wrap().px(40.0),
            ),
        ),
        None => area.child(el().key("camera-stage").w_full().grow(1.0).native_surface(&c.surface, SurfaceFit::Fill)),
    }
}

/// Why the camera can't show, as the panel says it.
fn why(e: &OsError) -> String {
    match e {
        OsError::Denied(s) | OsError::Failed(s) => s.clone(),
        OsError::Unsupported(s) => format!("Not available yet: {s}"),
    }
}
