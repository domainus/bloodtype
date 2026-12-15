//! The macOS backend: AppKit for the clipboard and running apps, AVFoundation for the camera, EventKit for calendars, Core Graphics events for the
//! key monitor and synthetic keys, and the Accessibility API for windows, menus and selection.

mod apps;
mod ax;
mod calendar;
mod camera;
mod changes;
mod events;
mod hyper;

use std::sync::Arc;

use objc2_app_kit::{NSApplicationActivationOptions, NSApplicationActivationPolicy, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSData, NSString};

use crate::clipboard::{ClipContent, ClipOrigin, Clipboard};
use crate::image::Rgba;
use crate::input::{Input, Quit};
use crate::{Env, Os, OsError, OsResult};

pub fn os(env: Arc<Env>) -> Os {
    Os {
        apps: Arc::new(apps::Bundles { env: env.clone() }),
        clipboard: Arc::new(Pasteboard),
        ax: Arc::new(ax::Ax),
        camera: Arc::new(camera::AvCamera),
        calendar: Arc::new(calendar::EventKit::new()),
        events: Arc::new(changes::MacEvents),
        input: Arc::new(Synth),
        keys: Arc::new(events::Tap),
        hyper: Arc::new(hyper::Hyper),
        env,
    }
}

/// The general pasteboard. `NSPasteboard` may be used from any thread.
struct Pasteboard;

/// nspasteboard.org markers: a password manager's copy, and one meant only for a moment (an
/// expander's paste, which other clipboard managers skip too).
const CONCEALED: &str = "org.nspasteboard.ConcealedType";
const TRANSIENT: &str = "org.nspasteboard.TransientType";

impl Clipboard for Pasteboard {
    fn change_count(&self) -> Option<i64> {
        Some(NSPasteboard::generalPasteboard().changeCount() as i64)
    }

    fn read(&self) -> OsResult<ClipContent> {
        let board = NSPasteboard::generalPasteboard();
        let types: Vec<String> = board.types().map(|types| types.iter().map(|t| t.to_string()).collect()).unwrap_or_default();
        let origin = if types.iter().any(|t| t == CONCEALED) {
            ClipOrigin::Concealed
        } else if types.iter().any(|t| t == TRANSIENT) {
            ClipOrigin::Transient
        } else {
            ClipOrigin::Normal
        };
        // SAFETY: a static AppKit constant, valid for the process's lifetime.
        let string_type = unsafe { NSPasteboardTypeString };
        let text = board.stringForType(string_type).map(|s| s.to_string());
        Ok(ClipContent { text, origin })
    }

    fn write_text(&self, text: &str) -> OsResult<()> {
        write(text, false)
    }

    fn write_transient(&self, text: &str) -> OsResult<()> {
        write(text, true)
    }

    fn write_image(&self, image: &Rgba) -> OsResult<()> {
        let png = image.png()?;
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        // SAFETY: a static AppKit constant, valid for the process's lifetime.
        let png_type = unsafe { NSPasteboardTypePNG };
        if board.setData_forType(Some(&NSData::with_bytes(&png)), png_type) { Ok(()) } else { Err(OsError::Failed("the pasteboard refused the image".into())) }
    }
}

/// Replaces the pasteboard's contents with `text`, marked `TransientType` when `transient`.
fn write(text: &str, transient: bool) -> OsResult<()> {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: a static AppKit constant, valid for the process's lifetime.
    let string_type = unsafe { NSPasteboardTypeString };
    if !board.setString_forType(&NSString::from_str(text), string_type) {
        return Err(OsError::Failed("the pasteboard refused the text".into()));
    }
    if transient {
        board.setString_forType(&NSString::from_str(""), &NSString::from_str(TRANSIENT));
    }
    Ok(())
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

    fn left(&self, count: usize) -> OsResult<()> {
        for _ in 0..count {
            events::chord(events::KEY_LEFT, 0)?;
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

    fn quit(&self, pid: i32, how: Quit) -> OsResult<()> {
        let app = app(pid)?;
        let done = match how {
            Quit::Ask => app.terminate(),
            Quit::Force => app.forceTerminate(),
        };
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

/// Moves `path` to the Trash through `NSFileManager`, so Finder's Put Back knows where it was.
/// The pointer in global points from the main display's top-left: a null event's location
/// (`CGEventCreate(NULL)` + `CGEventGetLocation`).
pub fn pointer_location() -> Option<(f64, f64)> {
    let event = objc2_core_graphics::CGEvent::new(None)?;
    let at = objc2_core_graphics::CGEvent::location(Some(&event));
    Some((at.x, at.y))
}

pub fn trash(path: &std::path::Path) -> OsResult<()> {
    let url = objc2_foundation::NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let fm = objc2_foundation::NSFileManager::defaultManager();
    fm.trashItemAtURL_resultingItemURL_error(&url, None).map_err(|e| OsError::Failed(format!("can't move {} to the Trash: {}", path.display(), e.localizedDescription())))
}
