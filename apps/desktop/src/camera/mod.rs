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

pub mod view;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rune::native_surface::{ByteFrame, ColorInfo, Format, Matrix as SurfaceMatrix, Transfer};
use rune::{NativeSurface, Tx};
use rycast_control::proto::CameraAction;
use rycast_control::transport::Responder;
use rycast_control::{ErrorCode, Reply};
use rycast_kernel::{CommandEntry, Feature, KernelBuilder, Slot};
use rycast_os::OsError;
use rycast_os::camera::{Device, Facing, Frame as CameraFrame, Matrix, Session};
use rycast_os::image::Rgba;
use serde::{Deserialize, Serialize};

use crate::App;
use crate::launcher::views::{Frame, Source};
use crate::shell::core::{Msg, core};

pub static CAMERA: Slot<Camera> = Slot::new();

/// The camera command's kernel id (`cmd:camera.open`).
pub const OPEN: &str = "camera.open";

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
                .glyph("◉")
                .stays_open(),
        );
    }
}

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
}

impl Default for Camera {
    fn default() -> Self {
        let surface = NativeSurface::new();
        surface.set_mirrored(true);
        Self { phase: Phase::Off, surface, last: None, attempts: 0, grab: Arc::new(AtomicBool::new(false)) }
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

pub fn state(s: &App) -> &Camera {
    s.kernel.slots.get(&CAMERA)
}

fn state_mut(s: &mut App) -> &mut Camera {
    s.kernel.slots.get_mut(&CAMERA)
}

/// Whether the camera's view is the one showing.
pub fn showing(s: &App) -> bool {
    !matches!(s.launcher.phase, crate::launcher::Phase::Hidden) && s.launcher.stack.last().is_some_and(|f| f.source == Source::Camera)
}

/// Whether the camera is starting (the first time, macOS is asking the user for access).
pub fn starting(s: &App) -> bool {
    matches!(state(s).phase, Phase::Starting { .. })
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
    let on = !matches!(state(s).phase, Phase::Off);
    match (showing(s), on) {
        (true, false) => dispatch(s, Event::Open),
        (false, true) => dispatch(s, Event::Close),
        _ => {}
    }
}

/// Flips the preview (and the photos after it) left to right.
pub fn toggle_mirror(s: &mut App) -> String {
    let surface = &state(s).surface;
    let mirrored = !surface.is_mirrored();
    surface.set_mirrored(mirrored);
    let message = if mirrored { "Mirrored" } else { "Not mirrored" };
    crate::plugin_host::toast(s, message.into());
    message.into()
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
        CameraAction::Photo => dispatch(s, Event::Shoot { keep: Keep::Save, reply }),
        CameraAction::Copy => dispatch(s, Event::Shoot { keep: Keep::Copy, reply }),
        CameraAction::Switch(to) => dispatch(s, Event::Switch { to, reply }),
        CameraAction::Mirror => {
            let message = toggle_mirror(s);
            answer(reply, Reply::done(message.to_lowercase()));
        }
    }
}

/// Feeds the machine and runs its effects.
pub fn dispatch(s: &mut App, ev: Event) {
    for effect in step(state_mut(s), ev) {
        match effect {
            Effect::Start { attempt, pick, replacing } => start(s, attempt, pick, replacing),
            Effect::Stop(session) => {
                if rune::task::spawn("rycast-camera-stop", move || drop(session)).is_err() {
                    eprintln!("rycast: couldn't start a thread to stop the camera");
                }
            }
            Effect::Grab => state(s).grab.store(true, Ordering::Release),
            Effect::Keep { image, keep, reply } => keep_photo(s, image, keep, reply),
            Effect::Clear => state(s).surface.clear(),
            Effect::Toast(message) => crate::plugin_host::toast(s, message),
            Effect::Reply(r, reply) => r.respond(reply),
            Effect::Remember(device) => core(s).store.write(&REMEMBERED, &Remembered { camera: Some(device.id) }),
        }
    }
}

/// Opens a camera off the UI thread. Its frames go from the camera's thread straight into the
/// preview surface; a wanted still goes through the inbox.
fn start(s: &App, attempt: u64, pick: Pick, replacing: Option<Session>) {
    let c = core(s);
    let (camera, inbox) = (c.os.camera.clone(), c.inbox.clone());
    let (surface, grab, store) = (state(s).surface.clone(), state(s).grab.clone(), c.store.clone());
    grab.store(false, Ordering::Release);
    let job = move || {
        drop(replacing);
        let devices = camera.devices();
        // A camera unplugged since is passed over for the default.
        let present = |id: &str| devices.iter().find(|d| d.id == id).cloned();
        let device = match pick {
            Pick::Last(Some(last)) => present(&last.id),
            Pick::Last(None) => store.read(&REMEMBERED).camera.and_then(|id| present(&id)),
            Pick::After(current) => rycast_os::camera::next(&devices, Some(&current)),
            Pick::This(device) => present(&device.id),
        };
        let sink_inbox = inbox.clone();
        let mut id = 0u64;
        let sink = Box::new(move |frame: CameraFrame| {
            if !frame.is_whole() {
                return;
            }
            if grab.swap(false, Ordering::AcqRel) {
                let facing = if surface.is_mirrored() { Facing::Mirrored } else { Facing::AsShot };
                sink_inbox.send(Msg::Camera(Event::Grabbed(frame.still(facing))));
            }
            id += 1;
            if let Err(e) = surface.push_bytes(byte_frame(frame), id) {
                eprintln!("rycast: camera frame dropped: {e}");
            }
        });
        let result = camera.start(device.as_ref(), sink).map(|session| (session, devices));
        inbox.send(Msg::Camera(Event::Started { attempt, result }));
    };
    if rune::task::spawn("rycast-camera", job).is_err() {
        core(s).inbox.send(Msg::Camera(Event::Started { attempt, result: Err(OsError::Failed("couldn't start a thread for the camera".into())) }));
    }
}

/// A camera frame as the surface takes it: full-range NV12.
fn byte_frame(f: CameraFrame) -> ByteFrame {
    let (matrix, transfer) = match f.matrix {
        Matrix::Bt601 => (SurfaceMatrix::Bt601, Transfer::Srgb),
        Matrix::Bt709 => (SurfaceMatrix::Bt709, Transfer::Bt709),
    };
    ByteFrame { width: f.width, height: f.height, format: Format::Nv12Full, color: ColorInfo { matrix, transfer, ..ColorInfo::default() }, planes: [f.luma, f.chroma] }
}

/// Saves the photo to Pictures or copies it, off the UI thread.
fn keep_photo(s: &mut App, image: Rgba, keep: Keep, reply: Option<Responder>) {
    let c = core(s);
    let (clipboard, pictures, inbox) = (c.os.clipboard.clone(), c.os.env.pictures.clone(), c.inbox.clone());
    let job = move || {
        let result = match keep {
            Keep::Copy => clipboard.write_image(&image).map(|()| Kept::Copied).map_err(|e| e.to_string()),
            Keep::Save => save(&image, pictures),
        };
        inbox.send(Msg::Camera(Event::Kept { result, reply }));
    };
    // A reply left in the dropped job reads as a failure on the command line.
    if let Err(e) = rune::task::spawn("rycast-photo", job) {
        crate::plugin_host::toast(s, format!("Couldn't keep the photo: {e}"));
    }
}

/// Writes a PNG named like a macOS screenshot ("Rycast Photo 2026-12-09 at 10.15.32.png").
fn save(image: &Rgba, pictures: Option<std::path::PathBuf>) -> Result<Kept, String> {
    let folder = pictures.ok_or("there's no Pictures folder")?;
    let t = rune::LocalTime::at(rycast_platform::wall_ms() as i64);
    let name = format!("Rycast Photo {:04}-{:02}-{:02} at {:02}.{:02}.{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second);
    let png = image.png().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // Two photos in the same second: "… (2).png", as macOS names screenshots.
    let path = (1..).map(|n| if n == 1 { folder.join(format!("{name}.png")) } else { folder.join(format!("{name} ({n}).png")) }).find(|p| !p.exists()).unwrap_or_else(|| folder.join(format!("{name}.png")));
    std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Kept::Saved(path))
}
