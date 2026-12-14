//! The Linux backend. App discovery, launching, the clipboard and file search work on any
//! desktop; synthetic input uses `xdotool` (X11) or `wtype` (Wayland) when installed. Global key
//! monitoring, accessibility (windows, menus) and the camera aren't built yet: they answer
//! [`OsError::Unsupported`].

mod apps;

use std::sync::{Arc, Mutex, PoisonError};

use rycast_platform::DisplayServer;

use crate::ax::{Accessibility, MenuItem, Placement, Rect, Screen, WindowInfo, WindowRef};
use crate::camera::NoCamera;
use crate::clipboard::{ClipContent, ClipOrigin, Clipboard};
use crate::image::Rgba;
use crate::input::{Input, Quit};
use crate::keys::{KeyMonitor, MonitorHandle, Stroke};
use crate::{Env, Os, OsError, OsResult, process};

pub fn os(env: Arc<Env>) -> Os {
    let display = env.display;
    Os {
        apps: Arc::new(apps::DesktopApps { env: env.clone() }),
        clipboard: Arc::new(Board { board: Mutex::new(None), transient: Mutex::new(None) }),
        ax: Arc::new(NoAx),
        // V4L2 comes later, behind the same trait.
        camera: Arc::new(NoCamera("the camera on Linux")),
        calendar: Arc::new(crate::calendar::NoCalendar("calendars on Linux")),
        events: Arc::new(crate::events::NoEvents("Linux")),
        input: Arc::new(Synth { display }),
        keys: Arc::new(NoKeys),
        hyper: Arc::new(crate::hyper::NoHyper("Linux")),
        env,
    }
}

/// The clipboard through arboard (X11 and Wayland's data-control protocol). Linux has no change
/// counter, so the watcher compares contents, and no transient marker other apps honour, so
/// the board remembers its own last transient write and reports that text as transient until
/// something else is copied.
struct Board {
    board: Mutex<Option<arboard::Clipboard>>,
    transient: Mutex<Option<String>>,
}

impl Board {
    fn with<T>(&self, f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>) -> OsResult<T> {
        let mut slot = self.board.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(arboard::Clipboard::new().map_err(|e| OsError::Unsupported(format!("clipboard: {e}")))?);
        }
        let board = slot.as_mut().ok_or_else(|| OsError::Failed("clipboard unavailable".into()))?;
        f(board).map_err(|e| OsError::Failed(e.to_string()))
    }
}

impl Clipboard for Board {
    fn change_count(&self) -> Option<i64> {
        None
    }

    fn read(&self) -> OsResult<ClipContent> {
        let text = match self.with(|b| b.get_text()) {
            Ok(text) => Some(text),
            Err(OsError::Failed(_)) => None,
            Err(e) => return Err(e),
        };
        let mut mine = self.transient.lock().unwrap_or_else(PoisonError::into_inner);
        let transient = mine.is_some() && *mine == text;
        if !transient {
            *mine = None;
        }
        Ok(ClipContent { text, origin: if transient { ClipOrigin::Transient } else { ClipOrigin::Normal } })
    }

    fn write_text(&self, text: &str) -> OsResult<()> {
        *self.transient.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.with(|b| b.set_text(text.to_owned()))
    }

    fn write_transient(&self, text: &str) -> OsResult<()> {
        *self.transient.lock().unwrap_or_else(PoisonError::into_inner) = Some(text.to_owned());
        self.with(|b| b.set_text(text.to_owned()))
    }

    fn write_image(&self, image: &Rgba) -> OsResult<()> {
        *self.transient.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let data = arboard::ImageData { width: image.width as usize, height: image.height as usize, bytes: std::borrow::Cow::Borrowed(&image.pixels) };
        self.with(|b| b.set_image(data))
    }
}

struct Synth {
    display: DisplayServer,
}

impl Synth {
    fn keys(&self, xdotool: &[&str], wtype: &[&str]) -> OsResult<()> {
        let (tool, args) = match self.display {
            DisplayServer::X11 => ("xdotool", xdotool),
            DisplayServer::Wayland => ("wtype", wtype),
        };
        process::run_ok(tool, args).map(drop).map_err(|e| match e {
            OsError::Unsupported(_) => OsError::Unsupported(format!("synthetic keys need `{tool}`")),
            e => e,
        })
    }
}

impl Input for Synth {
    fn paste(&self) -> OsResult<()> {
        self.keys(&["key", "--clearmodifiers", "ctrl+v"], &["-M", "ctrl", "v", "-m", "ctrl"])
    }

    fn backspace(&self, count: usize) -> OsResult<()> {
        let n = count.to_string();
        let mut wtype: Vec<&str> = Vec::new();
        for _ in 0..count {
            wtype.extend(["-k", "BackSpace"]);
        }
        self.keys(&["key", "--repeat", &n, "BackSpace"], &wtype)
    }

    fn left(&self, count: usize) -> OsResult<()> {
        let n = count.to_string();
        let mut wtype: Vec<&str> = Vec::new();
        for _ in 0..count {
            wtype.extend(["-k", "Left"]);
        }
        self.keys(&["key", "--repeat", &n, "Left"], &wtype)
    }

    fn frontmost(&self) -> Option<(i32, String)> {
        if self.display == DisplayServer::Wayland {
            return None;
        }
        let pid = process::run_ok("xdotool", &["getactivewindow", "getwindowpid"]).ok()?.text().trim().parse().ok()?;
        let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().to_owned();
        Some((pid, name))
    }

    fn activate(&self, pid: i32) -> OsResult<()> {
        if self.display == DisplayServer::Wayland {
            return Err(OsError::Unsupported("activating another app on Wayland".into()));
        }
        let ids = process::run_ok("xdotool", &["search", "--pid", &pid.to_string()])?.text();
        let id = ids.lines().last().ok_or_else(|| OsError::Failed(format!("no window for process {pid}")))?.to_owned();
        process::run_ok("xdotool", &["windowactivate", &id]).map(drop)
    }

    fn quit(&self, pid: i32, how: Quit) -> OsResult<()> {
        let signal = match how {
            Quit::Ask => "-TERM",
            Quit::Force => "-KILL",
        };
        process::run_ok("kill", &[signal, &pid.to_string()]).map(drop)
    }

    fn running(&self) -> Vec<(i32, String, Option<std::path::PathBuf>)> {
        Vec::new()
    }
}

struct NoAx;

impl Accessibility for NoAx {
    fn trusted(&self, _prompt: bool) -> bool {
        false
    }

    fn open_settings(&self) -> OsResult<()> {
        Err(OsError::Unsupported("accessibility settings on Linux".into()))
    }

    fn windows(&self, _pid: Option<i32>) -> OsResult<Vec<WindowInfo>> {
        Err(OsError::Unsupported("window management on Linux".into()))
    }

    fn focused_window(&self, _pid: i32) -> OsResult<Option<WindowInfo>> {
        Err(OsError::Unsupported("window management on Linux".into()))
    }

    fn focus(&self, _window: WindowRef) -> OsResult<()> {
        Err(OsError::Unsupported("window management on Linux".into()))
    }

    fn place(&self, _window: WindowRef, _placement: Placement) -> OsResult<Rect> {
        Err(OsError::Unsupported("window management on Linux".into()))
    }

    fn set_fullscreen(&self, _window: WindowRef, _on: bool) -> OsResult<()> {
        Err(OsError::Unsupported("window management on Linux".into()))
    }

    fn screens(&self) -> OsResult<Vec<Screen>> {
        Err(OsError::Unsupported("screen list on Linux".into()))
    }

    fn menus(&self, _pid: i32) -> OsResult<Vec<MenuItem>> {
        Err(OsError::Unsupported("menu search on Linux".into()))
    }

    fn press_menu(&self, _pid: i32, _path: &[String]) -> OsResult<()> {
        Err(OsError::Unsupported("menu search on Linux".into()))
    }

    /// The primary selection: on Linux, selecting text is what puts it there.
    fn selected_text(&self) -> OsResult<String> {
        use arboard::{GetExtLinux, LinuxClipboardKind};
        let mut board = arboard::Clipboard::new().map_err(|e| OsError::Unsupported(format!("clipboard: {e}")))?;
        board.get().clipboard(LinuxClipboardKind::Primary).text().map_err(|e| OsError::Failed(e.to_string()))
    }
}

struct NoKeys;

impl KeyMonitor for NoKeys {
    fn start(&self, _sink: Box<dyn FnMut(Stroke) + Send>) -> OsResult<Box<dyn MonitorHandle>> {
        Err(OsError::Unsupported("text expansion's key monitor on Linux".into()))
    }
}
