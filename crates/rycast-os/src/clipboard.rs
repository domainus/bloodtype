//! The system clipboard: read, write, and a watcher thread that reports each change.
//!
//! Password managers mark what they copy as concealed (macOS: the `org.nspasteboard.ConcealedType`
//! and `TransientType` conventions from nspasteboard.org). The watcher drops those entries itself,
//! so neither a plugin nor the store ever sees them. Writes the host makes only for a moment
//! (text expansion pastes through the clipboard, then puts the old text back) are
//! [`Clipboard::write_transient`]: the watcher skips them and keeps remembering what was there
//! before, so they never reach clipboard history either.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::OsResult;
use crate::image::Rgba;

/// What the clipboard holds now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipContent {
    pub text: Option<String>,
    pub origin: ClipOrigin,
}

/// How what's on the clipboard got there, as far as recording it goes (nspasteboard.org's
/// markers). Concealed wins when an app sets both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipOrigin {
    /// An ordinary copy.
    #[default]
    Normal,
    /// A password manager (or another app) asked that this not be recorded.
    Concealed,
    /// A momentary write (Rycast's own text expansion, or an app's `TransientType`): not
    /// recorded, and not a change from what was there before.
    Transient,
}

impl ClipContent {
    /// The text, unless the app that copied it asked for it to stay unread.
    pub fn readable_text(self) -> Option<String> {
        match self.origin {
            ClipOrigin::Concealed => None,
            ClipOrigin::Normal | ClipOrigin::Transient => self.text,
        }
    }
}

/// A platform's clipboard.
pub trait Clipboard: Send + Sync {
    /// A counter that moves whenever the clipboard changes (macOS `changeCount`), or `None`
    /// where the platform has none and the watcher compares contents instead.
    fn change_count(&self) -> Option<i64>;
    fn read(&self) -> OsResult<ClipContent>;
    fn write_text(&self, text: &str) -> OsResult<()>;
    /// Writes text that is only there for a moment; [`read`](Self::read) reports it as
    /// `transient` until something else is copied.
    fn write_transient(&self, text: &str) -> OsResult<()>;
    /// Replaces the clipboard with an image (a camera still). The watcher records text only, so
    /// it never reaches clipboard history.
    fn write_image(&self, image: &Rgba) -> OsResult<()>;
}

/// How often the watcher looks. Raycast and Tinycast both poll; nothing pushes clipboard
/// changes on macOS.
pub const WATCH_INTERVAL: Duration = Duration::from_millis(500);

/// Stops the watcher thread when dropped.
pub struct Watch {
    stop: Arc<AtomicBool>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What the watcher remembers between polls: an explicit two-state machine.
enum Seen {
    /// Nothing read yet: the first poll records what is there without reporting it (it was
    /// copied before Rycast started).
    Unprimed,
    Primed { count: Option<i64>, text: Option<String> },
}

/// Starts a thread that calls `on_change` with each new, non-concealed text on the clipboard.
pub fn watch(clipboard: Arc<dyn Clipboard>, mut on_change: impl FnMut(String) + Send + 'static) -> std::io::Result<Watch> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::Builder::new().name("rycast-clipboard".into()).spawn(move || {
        let mut seen = Seen::Unprimed;
        while !flag.load(Ordering::Relaxed) {
            let count = clipboard.change_count();
            let unchanged = matches!(&seen, Seen::Primed { count: Some(c), .. } if count == Some(*c));
            if !unchanged {
                let content = clipboard.read().unwrap_or_default();
                let before = match std::mem::replace(&mut seen, Seen::Unprimed) {
                    Seen::Unprimed => None,
                    Seen::Primed { text, .. } => Some(text),
                };
                let report = match &before {
                    None => None,
                    Some(text) => content.text.clone().filter(|t| content.origin == ClipOrigin::Normal && Some(t) != text.as_ref()),
                };
                // A concealed entry is remembered as nothing, so copying the same text again later
                // (unconcealed) still reports. A transient one leaves the memory as it was, so the
                // text put back after it isn't reported as new.
                let text = match content.origin {
                    ClipOrigin::Concealed => None,
                    ClipOrigin::Transient => before.flatten(),
                    ClipOrigin::Normal => content.text,
                };
                seen = Seen::Primed { count, text };
                if let Some(t) = report.filter(|t| !t.trim().is_empty()) {
                    on_change(t);
                }
            }
            std::thread::sleep(WATCH_INTERVAL);
        }
    })?;
    Ok(Watch { stop })
}
