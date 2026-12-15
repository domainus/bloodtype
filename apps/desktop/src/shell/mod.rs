//! App-wide wiring: what every domain shares (`core`), running actions by id (`actions`), the
//! global hotkeys (`hotkeys`), the shell's own commands, the window, and the hand-off from a
//! linked `rycast` to Rycast.app (`bundle`).

pub mod actions;
pub mod bundle;
pub mod commands;
pub mod core;
pub mod fonts;
pub mod fx;
pub mod hotkeys;
pub mod banner;
pub mod hud;
pub mod notify;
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
