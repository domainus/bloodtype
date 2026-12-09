//! System notifications for the `Notify` plugin service, through Rune's `rune-notify` (here
//! rather than in `rycast-os`, which stays independent of Rune): Notification Center on macOS (only from the
//! bundled `Rycast.app`), `org.freedesktop.Notifications` on Linux. Every call may block (the
//! first Linux call waits up to about 2.5 s for the notification server), so run it off the UI
//! thread.

use std::sync::Once;
use std::sync::mpsc;
use std::time::Duration;

use rune_notify::{Identity, Notification, Permission};

use rycast_os::{OsError, OsResult};

static REGISTER: Once = Once::new();

/// Posts a notification. `id` replaces an earlier one with the same id. Fails when the system
/// can't show it: notifications turned off for Rycast, not running as `Rycast.app` on macOS, or
/// no notification server on Linux.
pub fn post(id: &str, title: &str, body: &str) -> OsResult<()> {
    REGISTER.call_once(|| {
        // Linux names the app on each notification from this; macOS reads the bundle.
        rune_notify::register(&Identity::new("rycast", "Rycast")).ok();
    });
    if !rune_notify::available() {
        return Err(OsError::Unsupported(if cfg!(target_os = "macos") {
            "notifications need Rycast to run as Rycast.app".to_owned()
        } else {
            "no notification service answered on the session bus".to_owned()
        }));
    }
    let (tx, rx) = mpsc::channel();
    rune_notify::permission(move |p| {
        tx.send(p).ok();
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Permission::Denied) => {
            return Err(OsError::Denied("notifications are off for Rycast (System Settings → Notifications → Rycast)".to_owned()));
        }
        Ok(Permission::Unavailable) => return Err(OsError::Unsupported("the system can't show notifications".to_owned())),
        // Allowed, Provisional, or not asked yet (the post asks on macOS).
        Ok(_) | Err(_) => {}
    }
    if rune_notify::post(&Notification::new(id, title).body(body)) {
        Ok(())
    } else {
        Err(OsError::Failed("the system refused the notification".to_owned()))
    }
}
