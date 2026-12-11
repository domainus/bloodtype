//! The camera's look: the live feed filling the panel's body (cropped, as Tinycast's
//! `resizeAspectFill` stage is), or a line saying why there is none, and its keys.

use rune::{El, KeyEvent, SurfaceFit, Tx, col, el, text};
use rycast_control::proto::CameraAction;
use rycast_os::OsError;
use rycast_ui::{Palette, type_};

use super::{Phase, state};
use crate::App;
use crate::launcher::actions::{Action, Kind};

/// The preview stage, in place of the panel's rows.
pub fn stage(s: &App, p: &Palette, area: El) -> El {
    let c = state(s);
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

/// The ⌘K actions while the camera shows. ↵ is Take Photo.
pub fn actions(s: &App) -> Vec<Action> {
    let action = |title: &str, shortcut: &str, a: CameraAction| crate::launcher::actions::action(title, Some(shortcut), Kind::Camera(a));
    // Switch Camera… lists every camera, searchable, as Raycast's camera does (and ⌘N opens it);
    // the one showing is ticked. Until a camera is live there's no list yet, so it says why.
    let switch = match &state(s).phase {
        Phase::Live { session, cameras, .. } => {
            let row = |d: &rycast_os::camera::Device| {
                let mut a = crate::launcher::actions::action(&d.name, None, Kind::Camera(CameraAction::Switch(Some(d.id.clone()))));
                if d.id == session.device.id {
                    a.icon = rycast_catalog::Icon::Glyph("✓".into());
                }
                a
            };
            crate::launcher::actions::action("Switch Camera…", Some("cmd+n"), Kind::Submenu(cameras.iter().map(row).collect()))
        }
        _ => action("Switch Camera…", "cmd+n", CameraAction::Switch(None)),
    };
    vec![action("Take Photo", "↵", CameraAction::Photo), action("Copy Photo", "cmd+c", CameraAction::Copy), switch, action("Mirror", "cmd+m", CameraAction::Mirror)]
}

/// Keys while the camera shows. Its view has no text field to take them, so the window hands
/// them here first: ↵ takes a photo, and everything else (⌘K, action shortcuts, Escape, the
/// arrows in the action panel) goes where the launcher's search field would send it.
pub fn keys(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !super::showing(s) {
        return false;
    }
    let m = ev.mods;
    if ev.key == rune::Key::Enter && !m.cmd && !m.ctrl && !m.alt {
        crate::launcher::view::on_enter(s, tx);
        return true;
    }
    crate::launcher::view::on_key(s, ev, tx)
}
