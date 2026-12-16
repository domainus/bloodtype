//! Diagnostic capture: when something on screen looks wrong, Save Diagnostic Capture
//! (`cmd:diag.capture`, `rycast diag capture [PATH]`) writes a `.runecap` file to send along. It
//! holds the launcher's last 30 seconds of motion (Rune's Rewind, recording from launch: the
//! rectangles and opacity of keyed elements, frame by frame), its element tree, frame timings and
//! this build's version, and no text: Rune's strict privacy policy leaves out labels, typed text,
//! paths and keys at capture time. `rune capture inspect FILE` reads one; `rune capture diff A B`
//! compares two. After anomalyco/opencode packages/desktop `docs/diagnostic-capture.md`.
//!
//! The capture is taken from the next frame the launcher draws (`drawn`, the window's
//! `on_frame_drawn`), so a hidden launcher is opened first; it is encoded and written off the UI
//! thread, and the answer comes back through the inbox ([`Saved`]).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use rune::rewind::Rewind;
use rune::rewind::capture::{CaptureOptions, encode_runecap, prepare_from_runtime};
use rune::{Runtime, Tx};
use rycast_control::transport::Responder;
use rycast_control::{ErrorCode, Reply};

use crate::App;
use crate::shell::core::{Inbox, Msg, core};

/// Who asked, and so who hears when the file is written.
pub enum Answer {
    /// `rycast diag capture`: the reply names the file.
    Cli(Responder),
    /// The launcher's command: a toast, and the file shown in the file manager.
    Launcher,
}

/// One capture asked for.
pub struct Ask {
    to: PathBuf,
    answer: Answer,
    inbox: Inbox,
}

/// Where a capture is.
enum Phase {
    Idle,
    /// Waiting for the launcher's next drawn frame.
    Wanted(Ask),
    /// Being encoded and written off the UI thread.
    Saving,
}

enum Event {
    Asked(Ask),
    /// The launcher drew a frame.
    Drawn,
    Saved,
}

enum Effect {
    /// Another capture is under way: tell the asker.
    Busy(Answer),
    /// Take the capture from this frame and write it.
    Take(Ask),
}

fn step(phase: &mut Phase, event: Event) -> Option<Effect> {
    match (std::mem::replace(phase, Phase::Idle), event) {
        (Phase::Idle, Event::Asked(ask)) => {
            *phase = Phase::Wanted(ask);
            None
        }
        (busy @ (Phase::Wanted(_) | Phase::Saving), Event::Asked(ask)) => {
            *phase = busy;
            Some(Effect::Busy(ask.answer))
        }
        (Phase::Wanted(ask), Event::Drawn) => {
            *phase = Phase::Saving;
            Some(Effect::Take(ask))
        }
        (_, Event::Saved) => None,
        (other, Event::Drawn) => {
            *phase = other;
            None
        }
    }
}

static PHASE: Mutex<Phase> = Mutex::new(Phase::Idle);
/// Frames drawn so far, for the capture's frame number.
static FRAMES: AtomicU64 = AtomicU64::new(0);

fn send(event: Event) -> Option<Effect> {
    step(&mut PHASE.lock().unwrap_or_else(PoisonError::into_inner), event)
}

/// What a finished capture reports to the UI thread.
pub struct Saved {
    to: PathBuf,
    answer: Answer,
    result: Result<usize, String>,
}

/// Starts Rewind on the launcher (once) and asks for a frame while a capture waits for one.
/// Runs on the frame clock (`shell::core::poll`).
pub fn poll(tx: &mut Tx) -> bool {
    static REWIND: OnceLock<Rewind> = OnceLock::new();
    if REWIND.get().is_none() {
        tx.record_rewind(Some(REWIND.get_or_init(Rewind::new)));
    }
    matches!(*PHASE.lock().unwrap_or_else(PoisonError::into_inner), Phase::Wanted(_))
}

/// Save Diagnostic Capture: to `to`, or a new file in Rycast's data folder.
pub fn ask(s: &mut App, to: Option<PathBuf>, answer: Answer, tx: &mut Tx) {
    let to = to.unwrap_or_else(|| core(s).paths.data.join("captures").join(format!("rycast-{}.runecap", rycast_platform::wall_ms())));
    if let Some(Effect::Busy(answer)) = send(Event::Asked(Ask { to, answer, inbox: core(s).inbox.clone() })) {
        tell(s, answer, Err("a capture is already being saved".into()), tx);
        return;
    }
    // The capture comes from the next frame the launcher draws: a hidden one draws none.
    crate::control::launcher::open(s, None, tx);
    crate::plugin_host::toast(s, "Saving diagnostic capture…".into());
}

/// After each drawn frame: takes a waiting capture from it.
pub fn drawn(rt: &Runtime<App>) {
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    let Some(Effect::Take(ask)) = send(Event::Drawn) else { return };
    let opts = CaptureOptions { build_id: Some(crate::VERSION.to_owned()), window_label: Some("launcher".into()), ..CaptureOptions::default() };
    let mut cap = prepare_from_runtime(rt, None, frame, &opts);
    let spawned = rune::task::spawn("rycast-capture", move || {
        let result = encode_runecap(&mut cap, opts.max_bytes).map_err(|e| format!("can't encode the capture: {e}")).and_then(|bytes| {
            if let Some(dir) = ask.to.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
            }
            std::fs::write(&ask.to, &bytes).map(|()| bytes.len()).map_err(|e| format!("can't write {}: {e}", ask.to.display()))
        });
        ask.inbox.send(Msg::Diag(Saved { to: ask.to, answer: ask.answer, result }));
    });
    if let Err(e) = spawned {
        eprintln!("rycast: can't save a diagnostic capture: {e}");
        send(Event::Saved);
    }
}

/// A capture was written (or failed): tell whoever asked.
pub fn saved(s: &mut App, done: Saved, tx: &mut Tx) {
    send(Event::Saved);
    let result = done.result.map(|bytes| (done.to, bytes));
    tell(s, done.answer, result, tx);
}

fn tell(s: &mut App, answer: Answer, result: Result<(PathBuf, usize), String>, tx: &mut Tx) {
    match (answer, result) {
        (Answer::Cli(r), Ok((to, bytes))) => r.respond(Reply::done(format!("saved {} ({} KB): `rune capture inspect` reads it", to.display(), bytes.div_ceil(1024)))),
        (Answer::Cli(r), Err(e)) => r.respond(Reply::error(ErrorCode::Failed, e)),
        (Answer::Launcher, Ok((to, _))) => {
            crate::plugin_host::toast(s, "Diagnostic capture saved".into());
            if let Err(e) = crate::shell::opens::reveal(tx, &to) {
                eprintln!("rycast: can't show {}: {e:?}", to.display());
            }
        }
        (Answer::Launcher, Err(e)) => crate::plugin_host::toast(s, format!("Couldn't save a diagnostic capture: {e}")),
    }
}
