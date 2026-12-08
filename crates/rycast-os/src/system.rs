//! Named system actions: the `System` service runs these by name and nothing else, so a plugin
//! can't run an arbitrary script through it.

use crate::process;
use crate::{OsError, OsResult};

/// Every action the `System` service knows.
pub const ACTIONS: &[&str] = &[
    "lock", "sleep", "sleep-displays", "restart", "shut-down", "log-out", "empty-trash", "eject-all",
    "toggle-dark-mode", "volume-up", "volume-down", "mute", "unmute",
];

/// Runs the action named `name`.
pub fn run(name: &str) -> OsResult<()> {
    if !ACTIONS.contains(&name) {
        return Err(OsError::Failed(format!("no system action `{name}`")));
    }
    #[cfg(target_os = "macos")]
    return macos(name);
    #[cfg(not(target_os = "macos"))]
    return linux(name);
}

#[cfg(target_os = "macos")]
fn macos(name: &str) -> OsResult<()> {
    let script = |s: &str| process::run_ok("osascript", &["-e", s]).map(drop);
    match name {
        "lock" => script(r#"tell application "System Events" to keystroke "q" using {control down, command down}"#),
        "sleep" => process::run_ok("pmset", &["sleepnow"]).map(drop),
        "sleep-displays" => process::run_ok("pmset", &["displaysleepnow"]).map(drop),
        "restart" => script(r#"tell application "System Events" to restart"#),
        "shut-down" => script(r#"tell application "System Events" to shut down"#),
        "log-out" => script(r#"tell application "System Events" to log out"#),
        "empty-trash" => script(r#"tell application "Finder" to empty trash"#),
        "eject-all" => script(r#"tell application "Finder" to eject (every disk whose ejectable is true)"#),
        "toggle-dark-mode" => {
            script(r#"tell application "System Events" to tell appearance preferences to set dark mode to not dark mode"#)
        }
        "volume-up" => script("set volume output volume ((output volume of (get volume settings)) + 6)"),
        "volume-down" => script("set volume output volume ((output volume of (get volume settings)) - 6)"),
        "mute" => script("set volume with output muted"),
        "unmute" => script("set volume without output muted"),
        _ => Err(OsError::Failed(format!("no system action `{name}`"))),
    }
}

#[cfg(not(target_os = "macos"))]
fn linux(name: &str) -> OsResult<()> {
    let run = |p: &str, a: &[&str]| process::run_ok(p, a).map(drop);
    match name {
        "lock" => run("loginctl", &["lock-session"]),
        "sleep" => run("systemctl", &["suspend"]),
        "sleep-displays" => run("xset", &["dpms", "force", "off"]),
        "restart" => run("systemctl", &["reboot"]),
        "shut-down" => run("systemctl", &["poweroff"]),
        "log-out" => run("loginctl", &["terminate-session", "self"]),
        "empty-trash" => run("gio", &["trash", "--empty"]),
        "eject-all" => Err(OsError::Unsupported("eject-all on Linux".into())),
        "toggle-dark-mode" => {
            let now = process::run_ok("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"])?.text();
            let next = if now.contains("dark") { "default" } else { "prefer-dark" };
            run("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", next])
        }
        "volume-up" => run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "6%+"]),
        "volume-down" => run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", "6%-"]),
        "mute" => run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "1"]),
        "unmute" => run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"]),
        _ => Err(OsError::Failed(format!("no system action `{name}`"))),
    }
}
