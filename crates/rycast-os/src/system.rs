//! Named system actions: the `System` service runs these by name and nothing else, so a plugin
//! can't run an arbitrary script through it.
//!
//! The macOS set and how each runs follow Tinycast
//! (`Tinycast/Features/SystemActions/Service/SystemActionRunner.swift`): the screen locks through
//! `SACLockScreenImmediate` rather than a synthetic ⌃⌘Q (which needs Accessibility), the Trash
//! is counted before it is emptied (Finder errors on an empty one), and a toggle reads its new
//! state back so the caller can say where it landed.

use crate::process;
use crate::{OsError, OsResult};

/// Declares [`SystemAction`], its [`ALL`](SystemAction::ALL) list and its names from one table,
/// so a variant can't be added without a name or left out of the list.
macro_rules! actions {
    ($($variant:ident => $name:literal,)*) => {
        /// Every action the `System` service knows. A plugin names one by its
        /// [`name`](Self::name); [`parse`](Self::parse) turns that name into the action once, at
        /// the service boundary, and each platform's `match` must then cover every action.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum SystemAction {
            $($variant,)*
        }

        impl SystemAction {
            /// Every action, in the order the service documents them.
            pub const ALL: &[SystemAction] = &[$(SystemAction::$variant,)*];

            /// The name plugins pass to `System.Run`.
            pub fn name(self) -> &'static str {
                match self {
                    $(SystemAction::$variant => $name,)*
                }
            }
        }
    };
}

actions! {
    Lock => "lock",
    Sleep => "sleep",
    SleepDisplays => "sleep-displays",
    ScreenSaver => "screen-saver",
    Restart => "restart",
    ShutDown => "shut-down",
    LogOut => "log-out",
    OpenTrash => "open-trash",
    EmptyTrash => "empty-trash",
    EjectAll => "eject-all",
    ToggleDarkMode => "toggle-dark-mode",
    ToggleHiddenFiles => "toggle-hidden-files",
    ShowDesktop => "show-desktop",
    VolumeUp => "volume-up",
    VolumeDown => "volume-down",
    Mute => "mute",
    Unmute => "unmute",
    ToggleMute => "toggle-mute",
}

impl SystemAction {
    /// The action a plugin named, or an error naming the unknown name.
    pub fn parse(name: &str) -> OsResult<Self> {
        Self::ALL.iter().copied().find(|a| a.name() == name).ok_or_else(|| OsError::Failed(format!("no system action `{name}`")))
    }
}

/// Runs `action`. Resolves with a short note on where it landed ("Dark appearance", "Trash is
/// already empty"), or an empty string when there is nothing to say.
pub fn run(action: SystemAction) -> OsResult<String> {
    #[cfg(target_os = "macos")]
    return macos(action);
    #[cfg(not(target_os = "macos"))]
    return linux(action);
}

fn quiet(r: OsResult<()>) -> OsResult<String> {
    r.map(|()| String::new())
}

#[cfg(target_os = "macos")]
fn macos(action: SystemAction) -> OsResult<String> {
    use SystemAction::*;
    let script = |s: &str| process::run_ok("osascript", &["-e", s]).map(|o| o.text().trim().to_owned());
    let run = |p: &str, a: &[&str]| quiet(process::run_ok(p, a).map(drop));
    match action {
        Lock => quiet(lock_screen().or_else(|_| {
            script(r#"tell application "System Events" to keystroke "q" using {control down, command down}"#).map(drop)
        })),
        Sleep => run("pmset", &["sleepnow"]),
        SleepDisplays => run("pmset", &["displaysleepnow"]),
        ScreenSaver => run("open", &["/System/Library/CoreServices/ScreenSaverEngine.app"]),
        Restart => script(r#"tell application "System Events" to restart with state saving preference"#).map(|_| String::new()),
        ShutDown => script(r#"tell application "System Events" to shut down with state saving preference"#).map(|_| String::new()),
        LogOut => script(r#"tell application "System Events" to log out"#).map(|_| String::new()),
        OpenTrash => {
            let home = rycast_platform::Env::resolve().home.ok_or_else(|| OsError::Failed("no home folder".into()))?;
            run("open", &[&home.join(".Trash").display().to_string()])
        }
        EmptyTrash => {
            // Counted through Finder: `~/.Trash` itself is privacy-protected.
            let count = script(r#"tell application "Finder" to count items of trash"#)?;
            if count == "0" {
                return Ok("Trash is already empty".into());
            }
            script(r#"tell application "Finder" to empty trash"#)?;
            Ok("Trash emptied".into())
        }
        EjectAll => {
            let n = script(
                r#"tell application "Finder"
                    set n to count (every disk whose ejectable is true)
                    eject (every disk whose ejectable is true)
                    return n
                end tell"#,
            )?;
            Ok(if n == "0" { "No disks to eject".into() } else { format!("Ejected {n} disk{}", if n == "1" { "" } else { "s" }) })
        }
        ToggleDarkMode => {
            let dark = script(
                r#"tell application "System Events" to tell appearance preferences
                    set dark mode to not dark mode
                    return dark mode
                end tell"#,
            )?;
            Ok(if dark == "true" { "Dark appearance" } else { "Light appearance" }.into())
        }
        ToggleHiddenFiles => {
            let now = process::run_ok("defaults", &["read", "com.apple.finder", "AppleShowAllFiles"])
                .map(|o| matches!(o.text().trim(), "1" | "true" | "YES"))
                .unwrap_or(false);
            let next = if now { "false" } else { "true" };
            process::run_ok("defaults", &["write", "com.apple.finder", "AppleShowAllFiles", "-bool", next])?;
            // Exit 1 means Finder wasn't running: nothing to restart.
            process::run_ok("killall", &["Finder"]).ok();
            Ok(if now { "Hidden files hidden" } else { "Hidden files shown" }.into())
        }
        // Mission Control's binary is killed when run directly; only a LaunchServices launch is
        // allowed (Tinycast's note), which `open -a` is.
        ShowDesktop => run("open", &["-a", "Mission Control", "--args", "1"]),
        VolumeUp => quiet(script("set volume output volume ((output volume of (get volume settings)) + 6)").map(drop)),
        VolumeDown => quiet(script("set volume output volume ((output volume of (get volume settings)) - 6)").map(drop)),
        Mute => script("set volume with output muted").map(|_| "Muted".into()),
        Unmute => script("set volume without output muted").map(|_| "Unmuted".into()),
        ToggleMute => {
            let muted = script(
                "set m to not (output muted of (get volume settings))
                set volume output muted m
                return m",
            )?;
            Ok(if muted == "true" { "Muted" } else { "Unmuted" }.into())
        }
    }
}

/// Locks the screen at once, as the menu bar's Lock Screen does, through the private
/// `login.framework` symbol Tinycast uses. Needs no permission.
#[cfg(target_os = "macos")]
fn lock_screen() -> OsResult<()> {
    const PATH: &std::ffi::CStr = c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login";
    // SAFETY: dlopen and dlsym are given valid C strings; the symbol, when present, has the
    // C signature `int SACLockScreenImmediate(void)`; the handle is closed after the call.
    unsafe {
        let handle = libc::dlopen(PATH.as_ptr(), libc::RTLD_NOW);
        if handle.is_null() {
            return Err(OsError::Unsupported("screen locking on this Mac".into()));
        }
        let symbol = libc::dlsym(handle, c"SACLockScreenImmediate".as_ptr());
        let result = if symbol.is_null() {
            Err(OsError::Unsupported("screen locking on this macOS version".into()))
        } else {
            let lock: extern "C" fn() -> i32 = std::mem::transmute(symbol);
            lock();
            Ok(())
        };
        libc::dlclose(handle);
        result
    }
}

#[cfg(not(target_os = "macos"))]
fn linux(action: SystemAction) -> OsResult<String> {
    use SystemAction::*;
    let run = |p: &str, a: &[&str]| quiet(process::run_ok(p, a).map(drop));
    match action {
        Lock => run("loginctl", &["lock-session"]),
        Sleep => run("systemctl", &["suspend"]),
        SleepDisplays => run("xset", &["dpms", "force", "off"]),
        ScreenSaver => run("xdg-screensaver", &["activate"]),
        Restart => run("systemctl", &["reboot"]),
        ShutDown => run("systemctl", &["poweroff"]),
        LogOut => run("loginctl", &["terminate-session", "self"]),
        OpenTrash => run("gio", &["open", "trash:///"]),
        EmptyTrash => {
            let listed = process::run_ok("gio", &["list", "trash:///"])?.text();
            if listed.trim().is_empty() {
                return Ok("Trash is already empty".into());
            }
            process::run_ok("gio", &["trash", "--empty"])?;
            Ok("Trash emptied".into())
        }
        EjectAll | ToggleHiddenFiles | ShowDesktop => Err(OsError::Unsupported(format!("{} on Linux", action.name()))),
        ToggleDarkMode => {
            let now = process::run_ok("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"])?.text();
            let dark = !now.contains("dark");
            let next = if dark { "prefer-dark" } else { "default" };
            process::run_ok("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", next])?;
            Ok(if dark { "Dark appearance" } else { "Light appearance" }.into())
        }
        VolumeUp => run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "6%+"]),
        VolumeDown => run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "6%-"]),
        Mute => run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "1"]).map(|_| "Muted".into()),
        Unmute => run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"]).map(|_| "Unmuted".into()),
        ToggleMute => {
            process::run_ok("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])?;
            let state = process::run_ok("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).map(|o| o.text()).unwrap_or_default();
            Ok(if state.contains("MUTED") { "Muted" } else { "Unmuted" }.into())
        }
    }
}
