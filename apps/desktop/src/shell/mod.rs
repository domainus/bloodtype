//! App-wide wiring: what every domain shares (`core`), running actions by id (`actions`), the
//! global hotkeys (`hotkeys`), the shell's own commands, the window, and the hand-off from a
//! linked `rycast` to Rycast.app (`bundle`).

pub mod actions;
pub mod bundle;
pub mod commands;
pub mod core;
pub mod diag;
pub mod fonts;
pub mod fx;
pub mod hotkeys;
pub mod banner;
pub mod hud;
pub mod notify;
pub mod opens;
pub mod window;

pub use rycast_ui::keycaps;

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

/// Whether Rycast may type ⌘V into another app. macOS drops synthetic key events without a word
/// unless Rycast is trusted under Accessibility, and an ad-hoc signed upgrade loses that grant
/// while System Settings still shows the switch on. So when it is missing, `text` is copied
/// instead, the HUD says why, and Rycast is listed in Accessibility settings to switch on.
pub fn can_paste(s: &mut crate::App, text: &str) -> bool {
    let os = core::core(s).os.clone();
    if !cfg!(target_os = "macos") || os.ax.trusted(false) {
        return true;
    }
    copy(s, text.to_owned());
    hud::show(s, "Copied. To paste, allow Rycast in Accessibility".to_owned());
    if let Err(e) = os.ax.open_settings() {
        eprintln!("rycast: can't open Accessibility settings: {e}");
    }
    false
}

/// Closes the panel, hands focus back to the app in front and pastes `text` there.
pub fn paste(s: &mut crate::App, text: String, tx: &mut rune::Tx) {
    crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
    if !can_paste(s, &text) {
        return;
    }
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
