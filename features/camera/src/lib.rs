//! Open Camera: a mirrored live preview inside the launcher panel. ↵ saves a photo to Pictures,
//! ⌘C copies one, ⌘K lists Switch Camera… (every camera, searchable, as Raycast's) and Mirror
//! (`rycast camera …` does each from the command line).
//!
//! After Tinycast's camera (`Tinycast/Features/Camera/UI/CameraCoordinator.swift`): the camera
//! starts when the preview shows and stops the moment it goes (Escape, the panel closing), so
//! the camera light never outlives the preview; it reopens on the camera last switched to (kept
//! across launches, as Tinycast keeps it in `UserDefaults`); a
//! still follows the preview's mirroring. Unlike Tinycast, it lives in the launcher panel (as
//! Raycast's does) rather than a panel of its own, and a photo is saved to Pictures (⌘C copies,
//! which is Tinycast's ↵), since an image never reaches Rycast's text-only clipboard history.
//!
//! Capture is `rycast_os::camera` on a worker thread; frames go straight from the camera's
//! thread into a Rune [`NativeSurface`], so the UI thread never touches them. Everything with
//! phases is [`Phase`], changed only by [`step`].
//!
//! The app reaches the camera through [`CameraHost`] (`apps/desktop/src/surfaces/camera.rs`):
//! its state, a toast, and the handles background work needs ([`Services`]). Showing the
//! preview, its ⌘K actions and its keys belong to the launcher, so they stay in that adapter.

#![forbid(unsafe_code)]

mod run;
mod view;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use rune::NativeSurface;
use rycast_control::transport::Responder;
use rycast_control::{ErrorCode, Reply};
use rycast_os::OsError;
use rycast_os::camera::{Device, Session};
use rycast_os::image::Rgba;
use serde::{Deserialize, Serialize};

pub use run::{dispatch, follow, toggle_mirror};
pub use view::{glyph, stage};

/// The camera command's kernel id (`cmd:camera.open`).
pub const OPEN: &str = "camera.open";

/// What the camera needs from the app. Object-safe: everything takes `&mut dyn CameraHost`.
pub trait CameraHost {
    fn camera(&self) -> &Camera;
    fn camera_mut(&mut self) -> &mut Camera;
    /// Shows a short message in the launcher.
    fn toast(&mut self, message: String);
    /// Handles for work off the UI thread.
    fn services(&self) -> Services;
}

/// What the camera's background work needs, cloned for each job.
pub struct Services {
    pub camera: Arc<dyn rycast_os::camera::Camera>,
    pub clipboard: Arc<dyn rycast_os::clipboard::Clipboard>,
    pub pictures: Option<std::path::PathBuf>,
    pub store: rycast_store::Store,
    /// Hands an event back to the UI thread, which feeds it to [`dispatch`].
    pub post: Post,
}

/// Sends an [`Event`] to the UI thread from any thread.
pub type Post = Arc<dyn Fn(Event) + Send + Sync>;

/// The camera last shown, by its stable id, so the next launch opens on it.
#[derive(Default, Serialize, Deserialize)]
struct Remembered {
    camera: Option<String>,
}

const REMEMBERED: rycast_store::Doc<Remembered> = rycast_store::Doc::new("camera");

pub struct Camera {
    pub phase: Phase,
    /// The preview. Frames land here from the camera's own thread; mirrored by default, as
    /// Tinycast and Raycast show you. Kept for the whole run, so Mirror is remembered.
    pub surface: NativeSurface,
    /// The camera last shown this run, reopened next time unless it has been unplugged. Before
    /// the first start, the one remembered from the last run.
    last: Option<Device>,
    /// Counts starts, so a start that lands after the preview closed (or switched again) is
    /// recognised and stopped.
    attempts: u64,
    /// The camera's thread hands its next frame over as a still when this is set: the
    /// one-way handoff of [`Shot::Taking`] to that thread.
    grab: Arc<AtomicBool>,
    /// Photos taken this run: the shutter's flash is keyed by it, so each shot plays it once.
    pub shots: u64,
}

impl Default for Camera {
    fn default() -> Self {
        let surface = NativeSurface::new();
        surface.set_mirrored(true);
        Self { phase: Phase::Off, surface, last: None, attempts: 0, grab: Arc::new(AtomicBool::new(false)), shots: 0 }
    }
}

/// What the camera is doing.
pub enum Phase {
    Off,
    /// Asking for access (the first time), then waiting for frames. A previous frame may still
    /// show (switching cameras).
    Starting { attempt: u64 },
    /// `cameras` is every camera the machine offered when this one started: what Switch
    /// Camera… lists.
    Live { session: Session, cameras: Vec<Device>, shot: Shot },
    /// It can't start: no access, no camera, or not on this platform yet.
    Unavailable(OsError),
}

/// A photo in progress.
pub enum Shot {
    Idle,
    /// Waiting for the camera's next frame; `reply` is a `rycast camera photo|copy` waiting.
    Taking { keep: Keep, reply: Option<Responder> },
}

/// Where a photo goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// A PNG in Pictures (↵).
    Save,
    /// The clipboard (⌘C).
    Copy,
}

/// Where a photo ended up.
pub enum Kept {
    Saved(std::path::PathBuf),
    Copied,
}

/// Which camera a start opens.
pub enum Pick {
    /// The one last shown (or, the first time, last run's), or the default.
    Last(Option<Device>),
    /// The one after this (`rycast camera switch` with no camera named).
    After(Device),
    /// This one (a row of Switch Camera…).
    This(Device),
}

pub enum Event {
    /// The preview showed.
    Open,
    /// The preview went (popped, or the panel closed).
    Close,
    Started { attempt: u64, result: Result<(Session, Vec<Device>), OsError> },
    /// Switch to the camera named (by id or name), or to the next one.
    Switch { to: Option<String>, reply: Option<Responder> },
    Shoot { keep: Keep, reply: Option<Responder> },
    /// The camera's thread handed over a still.
    Grabbed(Rgba),
    /// A photo was saved or copied, or wasn't.
    Kept { result: Result<Kept, String>, reply: Option<Responder> },
}

pub enum Effect {
    /// Start a camera off the UI thread, stopping `replacing` first.
    Start { attempt: u64, pick: Pick, replacing: Option<Session> },
    /// Stop a feed off the UI thread (stopping can block).
    Stop(Session),
    /// Ask the camera's thread for its next frame.
    Grab,
    Keep { image: Rgba, keep: Keep, reply: Option<Responder> },
    /// Drop the last frame, so the next preview doesn't open on a stale one.
    Clear,
    Toast(String),
    Reply(Responder, Reply),
    /// Keep this camera for the next launch.
    Remember(Device),
}

fn refuse(reply: Option<Responder>, code: ErrorCode, message: &str) -> Vec<Effect> {
    match reply {
        Some(r) => vec![Effect::Reply(r, Reply::error(code, message))],
        None => vec![Effect::Toast(message.to_owned())],
    }
}

/// The camera's one transition function.
pub fn step(c: &mut Camera, ev: Event) -> Vec<Effect> {
    match (std::mem::replace(&mut c.phase, Phase::Off), ev) {
        (Phase::Off, Event::Open) => {
            c.attempts += 1;
            c.phase = Phase::Starting { attempt: c.attempts };
            vec![Effect::Start { attempt: c.attempts, pick: Pick::Last(c.last.clone()), replacing: None }]
        }
        (phase, Event::Open) => {
            c.phase = phase;
            vec![]
        }
        (Phase::Starting { attempt }, Event::Started { attempt: landed, result }) if attempt == landed => match result {
            Ok((session, cameras)) => {
                let device = session.device.clone();
                let changed = c.last.as_ref().is_none_or(|d| d.id != device.id);
                c.last = Some(device.clone());
                c.phase = Phase::Live { session, cameras, shot: Shot::Idle };
                if changed { vec![Effect::Remember(device)] } else { vec![] }
            }
            Err(e) => {
                c.phase = Phase::Unavailable(e);
                vec![Effect::Clear]
            }
        },
        // Landed after the preview closed or switched again: stop it at once.
        (phase, Event::Started { result, .. }) => {
            c.phase = phase;
            result.map(|(session, _)| Effect::Stop(session)).into_iter().collect()
        }
        (Phase::Live { session, shot, .. }, Event::Close) => {
            let mut effects = vec![Effect::Stop(session), Effect::Clear];
            if let Shot::Taking { reply: Some(r), .. } = shot {
                effects.push(Effect::Reply(r, Reply::error(ErrorCode::Failed, "the camera closed before the photo")));
            }
            effects
        }
        (Phase::Off | Phase::Starting { .. } | Phase::Unavailable(_), Event::Close) => vec![Effect::Clear],
        (Phase::Live { session, cameras, shot: Shot::Idle }, Event::Switch { to, reply }) => {
            let pick = match to {
                None if cameras.len() > 1 => Pick::After(session.device.clone()),
                None => {
                    c.phase = Phase::Live { session, cameras, shot: Shot::Idle };
                    return refuse(reply, ErrorCode::Failed, "There's no other camera");
                }
                Some(name) => match find(&cameras, &name) {
                    Some(d) if d.id == session.device.id => {
                        let done = format!("already on {}", d.name);
                        c.phase = Phase::Live { session, cameras, shot: Shot::Idle };
                        return reply.map(|r| Effect::Reply(r, Reply::done(done))).into_iter().collect();
                    }
                    Some(d) => Pick::This(d),
                    None => {
                        let names = cameras.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ");
                        c.phase = Phase::Live { session, cameras, shot: Shot::Idle };
                        return refuse(reply, ErrorCode::NotFound, &format!("No camera called \"{name}\" (there's {names})"));
                    }
                },
            };
            c.attempts += 1;
            c.phase = Phase::Starting { attempt: c.attempts };
            let mut effects = vec![Effect::Start { attempt: c.attempts, pick, replacing: Some(session) }];
            effects.extend(reply.map(|r| Effect::Reply(r, Reply::done("switching camera"))));
            effects
        }
        (phase, Event::Switch { reply, .. }) => {
            let message = match &phase {
                Phase::Live { .. } => "Still taking the last photo",
                Phase::Starting { .. } => "The camera is still starting",
                Phase::Off | Phase::Unavailable(_) => "The camera isn't on",
            };
            c.phase = phase;
            refuse(reply, ErrorCode::Busy, message)
        }
        (Phase::Live { session, cameras, shot: Shot::Idle }, Event::Shoot { keep, reply }) => {
            c.phase = Phase::Live { session, cameras, shot: Shot::Taking { keep, reply } };
            c.shots += 1;
            vec![Effect::Grab]
        }
        (phase, Event::Shoot { reply, .. }) => {
            let message = match &phase {
                Phase::Live { .. } => "Still taking the last photo",
                _ => "The camera isn't on",
            };
            c.phase = phase;
            refuse(reply, ErrorCode::Busy, message)
        }
        (Phase::Live { session, cameras, shot: Shot::Taking { keep, reply } }, Event::Grabbed(image)) => {
            c.phase = Phase::Live { session, cameras, shot: Shot::Idle };
            vec![Effect::Keep { image, keep, reply }]
        }
        (phase, Event::Grabbed(_)) => {
            c.phase = phase;
            vec![]
        }
        (phase, Event::Kept { result, reply }) => {
            c.phase = phase;
            let (toast, answer) = match result {
                Ok(Kept::Saved(path)) => ("Saved to Pictures".to_owned(), Reply::done(format!("saved {}", path.display()))),
                Ok(Kept::Copied) => ("Photo copied".to_owned(), Reply::done("photo copied")),
                Err(e) => (format!("Couldn't keep the photo: {e}"), Reply::error(ErrorCode::Failed, e)),
            };
            let mut effects = vec![Effect::Toast(toast)];
            effects.extend(reply.map(|r| Effect::Reply(r, answer)));
            effects
        }
    }
}

/// The camera `name` names: its id, else its name (any case).
fn find(cameras: &[Device], name: &str) -> Option<Device> {
    let name = name.trim();
    cameras.iter().find(|d| d.id == name).or_else(|| cameras.iter().find(|d| d.name.eq_ignore_ascii_case(name))).cloned()
}

