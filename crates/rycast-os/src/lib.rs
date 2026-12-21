//! Every OS engine Rycast needs, and the only crate allowed `unsafe` (OS FFI; listed in
//! `scripts/guardrails/arch-check.mjs`'s `UNSAFE_ALLOW`).
//!
//! Each engine is a small trait (or a plain function where one implementation fits every
//! platform), with one backend folder per platform: `macos/` (the first target) and `linux/`
//! (the fast follow). [`Os::native`] picks the backend for the platform this binary was built for.
//! An engine a backend can't offer yet returns [`OsError::Unsupported`] with a reason, never a
//! silent no-op, so a plugin service can tell the user.
//!
//! Engines:
//! - [`apps`]: installed-app discovery (a Tinycast-style folder walk) and launching.
//! - [`camera`]: the live feed behind Open Camera, and stills taken from it.
//! - [`calendar`]: the user's calendars and events, read-only, with a change watch.
//! - [`clipboard`]: read and write text (and write images), plus a watcher thread that reports each change and drops
//!   password-manager ("concealed") entries before anything sees them.
//! - [`events`]: the computer's own changes (wake, sleep, lock, apps, power, network) for
//!   background tasks, reported by the OS.
//! - [`keys`]: the key monitor behind text expansion. Plugins never see keystrokes; the
//!   [`keys::Expander`] matches keywords here and only says which one fired.
//! - [`hyper`]: the Hyper Key (one key held acts as ⌃⌥⇧⌘), an event tap plus Caps Lock's remap.
//! - [`ax`]: accessibility: windows (list, focus, move, resize), menus (list, press) and the
//!   selected text.
//! - [`nap`]: keeps macOS's App Nap off, so hotkeys answer while Rycast is hidden.
//! - [`input`]: synthetic keys: paste into the frontmost app, delete typed characters.
//! - [`pointer`]: where the mouse pointer is, for a window dragged by Rycast itself.
//! - [`watch`]: folder watches the OS reports (theme files, plugins' store files), never polled.
//! - [`files`], [`system`], [`process`], [`net`]: the OS file index, named system actions,
//!   running programs, HTTP and the OAuth loopback.
//!
//! Every call here may block (a process, an accessibility round trip): callers run them off the
//! UI thread.

#![allow(unsafe_code)] // OS FFI; this crate is in arch-check's UNSAFE_ALLOW.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod apps;
pub mod ax;
pub mod calendar;
pub mod camera;
pub mod clipboard;
pub mod events;
pub mod files;
pub mod hyper;
pub mod image;
pub mod input;
pub mod keys;
pub mod nap;
pub mod net;
pub mod pointer;
pub mod process;
pub mod system;
pub mod trash;
pub mod watch;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod unsupported;

use std::sync::Arc;

pub use rycast_platform::Env;

/// Why an engine call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OsError {
    /// This platform's backend doesn't offer it yet; the text says what's missing.
    Unsupported(String),
    /// The OS refused: Rycast lacks a permission (macOS Accessibility, say). The text says
    /// which and where the user grants it.
    Denied(String),
    /// Anything else, as the OS or tool reported it.
    Failed(String),
}

impl std::fmt::Display for OsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OsError::Unsupported(s) => write!(f, "not supported here yet: {s}"),
            OsError::Denied(s) => write!(f, "permission needed: {s}"),
            OsError::Failed(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for OsError {}

impl From<std::io::Error> for OsError {
    fn from(e: std::io::Error) -> Self {
        OsError::Failed(e.to_string())
    }
}

pub type OsResult<T> = Result<T, OsError>;

/// The platform's engines, behind the traits above. Cheap to clone; every engine is
/// `Send + Sync` so worker threads share it.
#[derive(Clone)]
pub struct Os {
    pub apps: Arc<dyn apps::AppSource>,
    pub clipboard: Arc<dyn clipboard::Clipboard>,
    pub ax: Arc<dyn ax::Accessibility>,
    pub camera: Arc<dyn camera::Camera>,
    pub calendar: Arc<dyn calendar::Calendars>,
    pub events: Arc<dyn events::Events>,
    pub input: Arc<dyn input::Input>,
    pub keys: Arc<dyn keys::KeyMonitor>,
    pub hyper: Arc<dyn hyper::HyperKeys>,
    pub env: Arc<Env>,
}

impl Os {
    /// The engines for the platform this binary was built for.
    pub fn native(env: Env) -> Self {
        let env = Arc::new(env);
        #[cfg(target_os = "macos")]
        return macos::os(env);
        #[cfg(target_os = "linux")]
        return linux::os(env);
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        return unsupported::os(env);
    }
}
