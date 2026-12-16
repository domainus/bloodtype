//! What Rycast says when a Quick AI chat running in the background needs the user or ends
//! (`rycast_feature_quick_ai::background`): a toast while the launcher shows (naming ⌘J while
//! Quick AI shows, where that key goes to it), a system notification while it's hidden, so a
//! long job's permission request isn't left waiting unseen. Chat History's badges follow.

use rycast_ai::chat::End;
use rycast_feature_quick_ai::background::{Notice, short};

use crate::App;

pub fn show(s: &mut App, notice: Notice) {
    let (id, line) = match &notice {
        Notice::Waiting { chat, title } => (chat, format!("“{}” needs you", short(title))),
        Notice::Ended { chat, title, end } => (
            chat,
            match end {
                End::Failed(_) => format!("“{}” failed", short(title)),
                End::Stopped => format!("“{}” stopped", short(title)),
                End::Done | End::Open => format!("“{}” is done", short(title)),
            },
        ),
    };
    super::history::refresh(s);
    if super::showing(s) {
        return crate::plugin_host::toast(s, format!("{line} · ⌘J"));
    }
    if !matches!(s.launcher.phase, crate::launcher::Phase::Hidden) {
        return crate::plugin_host::toast(s, format!("Quick AI: {line}"));
    }
    // Notifications can block (Linux waits on the notification server): off the UI thread.
    let tag = format!("quick-ai-{id}");
    let job = move || {
        if let Err(e) = crate::shell::notify::post(&tag, "Quick AI", &line) {
            eprintln!("rycast: Quick AI: {line} (no notification: {e})");
        }
    };
    if let Err(e) = rune::task::spawn("rycast-ai-notice", job) {
        eprintln!("rycast: couldn't post a Quick AI notification: {e}");
    }
}
