//! Desktop adapter for `rycast-feature-camera` (Open Camera): its kernel slot, command and host
//! impl, plus the parts that belong to the launcher: pushing the preview onto the panel's back
//! stack, its ⌘K actions, its keys and `rycast camera …`.

use rune::{KeyEvent, Tx};
use rycast_control::proto::CameraAction;
use rycast_control::transport::Responder;
use rycast_control::{ErrorCode, Reply};
use rycast_feature_camera::{Camera, CameraHost, Event, Keep, OPEN, Phase, Services};
use rycast_kernel::{CommandEntry, Feature, KernelBuilder, Slot};

use crate::App;
use crate::launcher::actions::{Action, Kind};
use crate::launcher::views::{Frame, Source};
use crate::shell::core::{Msg, core};

pub static CAMERA: Slot<Camera> = Slot::new();

pub struct CameraFeature;

impl Feature<App> for CameraFeature {
    fn id(&self) -> &'static str {
        "camera"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&CAMERA);
        b.add_command(
            CommandEntry::new(OPEN, "Open Camera", |s: &mut App, tx| open(s, tx))
                .keywords(&["photo", "selfie", "webcam", "facetime", "mirror"])
                .symbol("camera")
                .stays_open(),
        );
    }
}

impl CameraHost for App {
    fn camera(&self) -> &Camera {
        self.kernel.slots.get(&CAMERA)
    }

    fn camera_mut(&mut self) -> &mut Camera {
        self.kernel.slots.get_mut(&CAMERA)
    }

    fn toast(&mut self, message: String) {
        crate::plugin_host::toast(self, message);
    }

    fn services(&self) -> Services {
        let c = core(self);
        let inbox = c.inbox.clone();
        Services {
            camera: c.os.camera.clone(),
            clipboard: c.os.clipboard.clone(),
            pictures: c.os.env.pictures.clone(),
            store: c.store.clone(),
            post: std::sync::Arc::new(move |ev| inbox.send(Msg::Camera(ev))),
        }
    }
}

pub fn state(s: &App) -> &Camera {
    s.camera()
}

/// Whether the camera's view is the one showing.
pub fn showing(s: &App) -> bool {
    !matches!(s.launcher.phase, crate::launcher::Phase::Hidden) && s.launcher.stack.last().is_some_and(|f| f.source == Source::Camera)
}

/// Whether the camera is starting (the first time, macOS is asking the user for access).
pub fn starting(s: &App) -> bool {
    matches!(s.camera().phase, Phase::Starting { .. })
}

/// Open Camera: summons the launcher if it's hidden, then shows the preview.
pub fn open(s: &mut App, tx: &mut Tx) {
    use crate::launcher::{Event as LauncherEvent, Phase as LauncherPhase, view};
    if matches!(s.launcher.phase, LauncherPhase::Hidden) {
        view::dispatch(s, LauncherEvent::Summon, tx);
    }
    if showing(s) {
        return;
    }
    let picked = match s.launcher.phase {
        LauncherPhase::Open { picked } | LauncherPhase::Actions { row: picked, .. } | LauncherPhase::Dropdown { row: picked, .. } => picked,
        _ => 0,
    };
    let saved = s.launcher.query.text.clone();
    s.launcher.query.clear();
    s.launcher.query.focused = false;
    s.launcher.stack.push(Frame::camera(saved, picked));
    view::dispatch(s, LauncherEvent::Pushed, tx);
}

/// Starts or stops the camera to match what the launcher shows. Runs after every launcher
/// transition.
pub fn follow(s: &mut App) {
    let showing = showing(s);
    rycast_feature_camera::follow(s, showing);
}

/// A camera action from ⌘K, a key or `rycast camera`.
pub fn act(s: &mut App, action: CameraAction, reply: Option<Responder>, tx: &mut Tx) {
    let answer = |reply: Option<Responder>, r: Reply| {
        if let Some(responder) = reply {
            responder.respond(r);
        }
    };
    match action {
        CameraAction::Open => {
            open(s, tx);
            answer(reply, Reply::done("camera open"));
        }
        _ if !showing(s) => answer(reply, Reply::error(ErrorCode::Busy, "the camera isn't open (`rycast camera open`)")),
        CameraAction::Close => {
            crate::launcher::view::pop(s, tx);
            answer(reply, Reply::done("camera closed"));
        }
        CameraAction::Photo => rycast_feature_camera::dispatch(s, Event::Shoot { keep: Keep::Save, reply }),
        CameraAction::Copy => rycast_feature_camera::dispatch(s, Event::Shoot { keep: Keep::Copy, reply }),
        CameraAction::Switch(to) => rycast_feature_camera::dispatch(s, Event::Switch { to, reply }),
        CameraAction::Mirror => {
            let message = rycast_feature_camera::toggle_mirror(s);
            answer(reply, Reply::done(message.to_lowercase()));
        }
    }
}

/// The ⌘K actions while the camera shows. ↵ is Take Photo.
pub fn actions(s: &App) -> Vec<Action> {
    let action = |title: &str, shortcut: &str, a: CameraAction| crate::launcher::actions::action(title, Some(shortcut), Kind::Camera(a));
    // Switch Camera… lists every camera, searchable, as Raycast's camera does (and ⌘N opens it);
    // the one showing is ticked. Until a camera is live there's no list yet, so it says why.
    let switch = match &s.camera().phase {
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
    if !showing(s) {
        return false;
    }
    let m = ev.mods;
    if ev.key == rune::Key::Enter && !m.cmd && !m.ctrl && !m.alt {
        crate::launcher::view::on_enter(s, tx);
        return true;
    }
    crate::launcher::view::on_key(s, ev, tx)
}
