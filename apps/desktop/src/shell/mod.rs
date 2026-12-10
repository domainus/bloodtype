//! App-wide wiring: what every domain shares (`core`), running actions by id (`actions`), the
//! global hotkeys (`hotkeys`), the shell's own commands, the window, and the hand-off from a
//! linked `rycast` to Rycast.app (`bundle`).

pub mod actions;
pub mod bundle;
pub mod commands;
pub mod core;
pub mod hotkeys;
pub mod hud;
pub mod notify;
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

/// Copies `text`, off the UI thread.
pub fn copy(s: &crate::App, text: String) {
    let clipboard = core::core(s).os.clipboard.clone();
    if let Err(e) = rune::task::spawn("rycast-copy", move || {
        if let Err(e) = clipboard.write_text(&text) {
            eprintln!("rycast: can't copy: {e}");
        }
    }) {
        eprintln!("rycast: {e}");
    }
}

/// Closes the panel, hands focus back to the app in front and pastes `text` there.
pub fn paste(s: &mut crate::App, text: String, tx: &mut rune::Tx) {
    crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
    let c = core::core(s);
    let (os, previous) = (c.os.clone(), c.previous_app.clone().map(|(pid, _)| pid));
    let spawned = rune::task::spawn("rycast-paste", move || {
        if let Some(pid) = previous {
            os.input.activate(pid).ok();
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        if let Err(e) = os.clipboard.write_text(&text).and_then(|()| os.input.paste()) {
            eprintln!("rycast: can't paste: {e}");
        }
    });
    if let Err(e) = spawned {
        eprintln!("rycast: {e}");
    }
}
