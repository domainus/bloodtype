//! The system clipboard: read, write, and a watcher thread that reports each change.
//!
//! Password managers mark what they copy as concealed (macOS: the `org.nspasteboard.ConcealedType`
//! and `TransientType` conventions from nspasteboard.org). The watcher drops those entries itself,
//! so neither a plugin nor the store ever sees them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::OsResult;

/// What the clipboard holds now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipContent {
    pub text: Option<String>,
    /// A password manager (or another app) asked that this not be recorded.
    pub concealed: bool,
}

/// A platform's clipboard.
pub trait Clipboard: Send + Sync {
    /// A counter that moves whenever the clipboard changes (macOS `changeCount`), or `None`
    /// where the platform has none and the watcher compares contents instead.
    fn change_count(&self) -> Option<i64>;
    fn read(&self) -> OsResult<ClipContent>;
    fn write_text(&self, text: &str) -> OsResult<()>;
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
                let report = match &seen {
                    Seen::Unprimed => None,
                    Seen::Primed { text, .. } => content.text.clone().filter(|t| !content.concealed && Some(t) != text.as_ref()),
                };
                // A concealed entry is remembered as nothing, so copying the same text again later
                // (unconcealed) still reports.
                let text = if content.concealed { None } else { content.text };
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
