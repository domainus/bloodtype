//! App-wide wiring: what every domain shares (`core`), running actions by id (`actions`), the
//! global hotkeys (`hotkeys`), the shell's own commands, the window, and the hand-off from a
//! linked `rycast` to Rycast.app (`bundle`).

pub mod actions;
pub mod bundle;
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
                // Physical key names (Rune's accelerator syntax) as the US keycap they print.
                ("minus", _) => "-".into(),
                ("equal" | "plus", _) => "=".into(),
                ("comma", _) => ",".into(),
                ("period", _) => ".".into(),
                ("slash", _) => "/".into(),
                ("backslash", _) => "\\".into(),
                ("semicolon", _) => ";".into(),
                ("quote", _) => "'".into(),
                ("backquote", _) => "`".into(),
                ("bracketleft", _) => "[".into(),
                ("bracketright", _) => "]".into(),
                ("up", true) => "↑".into(),
                ("down", true) => "↓".into(),
                ("left", true) => "←".into(),
                ("right", true) => "→".into(),
                ("enter", true) => "↩".into(),
                ("escape", _) => "Esc".into(),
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
