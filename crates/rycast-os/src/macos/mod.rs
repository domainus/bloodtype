//! The macOS backend: AppKit for the clipboard and running apps, Core Graphics events for the
//! key monitor and synthetic keys, and the Accessibility API for windows, menus and selection.

mod apps;
mod ax;
mod events;

use std::sync::Arc;

use objc2_app_kit::{NSApplicationActivationOptions, NSApplicationActivationPolicy, NSPasteboard, NSPasteboardTypeString, NSRunningApplication, NSWorkspace};
use objc2_foundation::NSString;

use crate::clipboard::{ClipContent, Clipboard};
use crate::input::Input;
use crate::{Env, Os, OsError, OsResult};

pub fn os(env: Arc<Env>) -> Os {
    Os {
        apps: Arc::new(apps::Bundles { env: env.clone() }),
        clipboard: Arc::new(Pasteboard),
        ax: Arc::new(ax::Ax),
        input: Arc::new(Synth),
        keys: Arc::new(events::Tap),
        env,
    }
}

/// The general pasteboard. `NSPasteboard` may be used from any thread.
struct Pasteboard;

/// nspasteboard.org markers: a password manager's copy, or one meant not to be kept.
const CONCEALED: [&str; 2] = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"];

impl Clipboard for Pasteboard {
    fn change_count(&self) -> Option<i64> {
        Some(NSPasteboard::generalPasteboard().changeCount() as i64)
    }

    fn read(&self) -> OsResult<ClipContent> {
        let board = NSPasteboard::generalPasteboard();
        let concealed = board
            .types()
            .is_some_and(|types| types.iter().any(|t| CONCEALED.iter().any(|c| t.to_string() == *c)));
        // SAFETY: a static AppKit constant, valid for the process's lifetime.
        let string_type = unsafe { NSPasteboardTypeString };
        let text = board.stringForType(string_type).map(|s| s.to_string());
        Ok(ClipContent { text, concealed })
    }

    fn write_text(&self, text: &str) -> OsResult<()> {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        // SAFETY: as above.
        let string_type = unsafe { NSPasteboardTypeString };
        if board.setString_forType(&NSString::from_str(text), string_type) {
            Ok(())
        } else {
            Err(OsError::Failed("the pasteboard refused the text".into()))
        }
    }
}

struct Synth;

fn app(pid: i32) -> OsResult<objc2::rc::Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).ok_or_else(|| OsError::Failed(format!("no running app with process id {pid}")))
}

impl Input for Synth {
    fn paste(&self) -> OsResult<()> {
        events::chord(events::KEY_V, events::COMMAND)
    }

    fn backspace(&self, count: usize) -> OsResult<()> {
        for _ in 0..count {
            events::chord(events::KEY_DELETE, 0)?;
        }
        Ok(())
    }

    fn frontmost(&self) -> Option<(i32, String)> {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        Some((app.processIdentifier(), app.localizedName().map(|n| n.to_string()).unwrap_or_default()))
    }

    fn activate(&self, pid: i32) -> OsResult<()> {
        if app(pid)?.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows) {
            Ok(())
        } else {
            Err(OsError::Failed(format!("process {pid} would not come forward")))
        }
    }

    fn quit(&self, pid: i32, force: bool) -> OsResult<()> {
        let app = app(pid)?;
        let done = if force { app.forceTerminate() } else { app.terminate() };
        if done { Ok(()) } else { Err(OsError::Failed(format!("process {pid} refused to quit"))) }
    }

    fn running(&self) -> Vec<(i32, String, Option<std::path::PathBuf>)> {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular)
            .map(|a| {
                let path = a.bundleURL().and_then(|u| u.path()).map(|p| std::path::PathBuf::from(p.to_string()));
                (a.processIdentifier(), a.localizedName().map(|n| n.to_string()).unwrap_or_default(), path)
            })
            .collect()
    }
}
