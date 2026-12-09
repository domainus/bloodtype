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

/// Every action the `System` service knows.
pub const ACTIONS: &[&str] = &[
    "lock",
    "sleep",
    "sleep-displays",
    "screen-saver",
    "restart",
    "shut-down",
    "log-out",
    "open-trash",
    "empty-trash",
    "eject-all",
    "toggle-dark-mode",
    "toggle-hidden-files",
    "show-desktop",
    "volume-up",
    "volume-down",
    "mute",
    "unmute",
    "toggle-mute",
];

/// Runs the action named `name`. Resolves with a short note on where it landed ("Dark
/// appearance", "Trash is already empty"), or an empty string when there is nothing to say.
pub fn run(name: &str) -> OsResult<String> {
    if !ACTIONS.contains(&name) {
        return Err(OsError::Failed(format!("no system action `{name}`")));
    }
    #[cfg(target_os = "macos")]
    return macos(name);
    #[cfg(not(target_os = "macos"))]
    return linux(name);
}

fn quiet(r: OsResult<()>) -> OsResult<String> {
    r.map(|()| String::new())
}

#[cfg(target_os = "macos")]
fn macos(name: &str) -> OsResult<String> {
    let script = |s: &str| process::run_ok("osascript", &["-e", s]).map(|o| o.text().trim().to_owned());
    let run = |p: &str, a: &[&str]| quiet(process::run_ok(p, a).map(drop));
    match name {
        "lock" => quiet(lock_screen().or_else(|_| {
            script(r#"tell application "System Events" to keystroke "q" using {control down, command down}"#).map(drop)
        })),
        "sleep" => run("pmset", &["sleepnow"]),
        "sleep-displays" => run("pmset", &["displaysleepnow"]),
        "screen-saver" => run("open", &["/System/Library/CoreServices/ScreenSaverEngine.app"]),
        "restart" => script(r#"tell application "System Events" to restart with state saving preference"#).map(|_| String::new()),
        "shut-down" => script(r#"tell application "System Events" to shut down with state saving preference"#).map(|_| String::new()),
        "log-out" => script(r#"tell application "System Events" to log out"#).map(|_| String::new()),
        "open-trash" => {
            let home = rycast_platform::Env::resolve().home.ok_or_else(|| OsError::Failed("no home folder".into()))?;
            run("open", &[&home.join(".Trash").display().to_string()])
        }
        "empty-trash" => {
            // Counted through Finder: `~/.Trash` itself is privacy-protected.
            let count = script(r#"tell application "Finder" to count items of trash"#)?;
            if count == "0" {
                return Ok("Trash is already empty".into());
            }
            script(r#"tell application "Finder" to empty trash"#)?;
            Ok("Trash emptied".into())
        }
        "eject-all" => {
            let n = script(
                r#"tell application "Finder"
                    set n to count (every disk whose ejectable is true)
                    eject (every disk whose ejectable is true)
                    return n
                end tell"#,
            )?;
            Ok(if n == "0" { "No disks to eject".into() } else { format!("Ejected {n} disk{}", if n == "1" { "" } else { "s" }) })
        }
        "toggle-dark-mode" => {
            let dark = script(
                r#"tell application "System Events" to tell appearance preferences
                    set dark mode to not dark mode
                    return dark mode
                end tell"#,
            )?;
            Ok(if dark == "true" { "Dark appearance" } else { "Light appearance" }.into())
        }
        "toggle-hidden-files" => {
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
        "show-desktop" => run("open", &["-a", "Mission Control", "--args", "1"]),
        "volume-up" => quiet(script("set volume output volume ((output volume of (get volume settings)) + 6)").map(drop)),
        "volume-down" => quiet(script("set volume output volume ((output volume of (get volume settings)) - 6)").map(drop)),
        "mute" => script("set volume with output muted").map(|_| "Muted".into()),
        "unmute" => script("set volume without output muted").map(|_| "Unmuted".into()),
        "toggle-mute" => {
            let muted = script(
                "set m to not (output muted of (get volume settings))
                set volume output muted m
                return m",
            )?;
            Ok(if muted == "true" { "Muted" } else { "Unmuted" }.into())
        }
        _ => Err(OsError::Failed(format!("no system action `{name}`"))),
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
fn linux(name: &str) -> OsResult<String> {
    let run = |p: &str, a: &[&str]| quiet(process::run_ok(p, a).map(drop));
    match name {
        "lock" => run("loginctl", &["lock-session"]),
        "sleep" => run("systemctl", &["suspend"]),
        "sleep-displays" => run("xset", &["dpms", "force", "off"]),
        "screen-saver" => run("xdg-screensaver", &["activate"]),
        "restart" => run("systemctl", &["reboot"]),
        "shut-down" => run("systemctl", &["poweroff"]),
        "log-out" => run("loginctl", &["terminate-session", "self"]),
        "open-trash" => run("gio", &["open", "trash:///"]),
        "empty-trash" => {
            let listed = process::run_ok("gio", &["list", "trash:///"])?.text();
            if listed.trim().is_empty() {
                return Ok("Trash is already empty".into());
            }
            process::run_ok("gio", &["trash", "--empty"])?;
            Ok("Trash emptied".into())
        }
        "eject-all" | "toggle-hidden-files" | "show-desktop" => Err(OsError::Unsupported(format!("{name} on Linux"))),
        "toggle-dark-mode" => {
            let now = process::run_ok("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"])?.text();
            let dark = !now.contains("dark");
            let next = if dark { "prefer-dark" } else { "default" };
            process::run_ok("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", next])?;
            Ok(if dark { "Dark appearance" } else { "Light appearance" }.into())
        }
        "volume-up" => run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "6%+"]),
        "volume-down" => run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "6%-"]),
        "mute" => run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "1"]).map(|_| "Muted".into()),
        "unmute" => run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"]).map(|_| "Unmuted".into()),
        "toggle-mute" => {
            process::run_ok("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])?;
            let state = process::run_ok("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).map(|o| o.text()).unwrap_or_default();
            Ok(if state.contains("MUTED") { "Muted" } else { "Unmuted" }.into())
        }
        _ => Err(OsError::Failed(format!("no system action `{name}`"))),
    }
}
