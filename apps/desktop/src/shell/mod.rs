//! App-wide wiring: what every domain shares (`core`), running actions by id (`actions`), the
//! global hotkeys (`hotkeys`), the shell's own commands and the window.

pub mod actions;
pub mod commands;
pub mod core;
pub mod hotkeys;
pub mod window;

/// A chord as keycaps for display: `alt+space` → `⌥ Space` on macOS, `Alt+Space` elsewhere.
pub fn keycaps(chord: &str) -> String {
    let mac = cfg!(target_os = "macos");
    let parts: Vec<String> = chord
        .split('+')
        .map(|p| {
            let p = p.trim();
            match (p, mac) {
                ("cmd" | "super" | "command", true) => "⌘".into(),
                ("cmd" | "super" | "command", false) => "Super".into(),
                ("alt" | "option", true) => "⌥".into(),
                ("ctrl" | "control", true) => "⌃".into(),
                ("shift", true) => "⇧".into(),
                ("space", _) => "Space".into(),
                (k, _) if k.chars().count() == 1 => k.to_uppercase(),
                (k, _) => {
                    let mut c = k.chars();
                    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
                }
            }
        })
        .collect();
    if mac { parts.join(" ") } else { parts.join("+") }
}
