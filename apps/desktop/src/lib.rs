//! Rycast's desktop shell. Root files are entry and wiring only (`scripts/arch-check.sh` caps
//! them at 10); domains live in folders:
//! - `control/`: answers `rycast <command>` (the control socket, `crates/rycast-control`) with
//!   the same functions keys and hotkeys call.
//! - `catalog/`: the launcher's item sources: installed apps (rescanned on every open), their
//!   icons, and the built-in commands.
//! - `launcher/`: the search panel: its state machine, rows, plugin views and action panel.
//! - `plugin_host/`: loads Psychoscript JS plugins, publishes their contributions, answers their
//!   service calls behind the permission gate, and runs their background tasks and text triggers.
//! - `surfaces/`: thin adapters for the `features/*` crates (Open Camera, Quick AI, the
//!   calculator, file search, Settings): each one's
//!   kernel slot, `*Host` impl, and the parts that belong to the launcher.
//! - `shell/`: what every domain shares (`core`), actions by id, global hotkeys and the window.
//! - `theme/`: the appearance (system, light or dark), the theme each uses, and the user's theme
//!   files, watched for changes; every view draws with `theme::palette`.
//!
//! New feature state goes in `rycast_kernel::StateSlots` through a `Feature` registered in
//! `kernel.rs`, never in new fields on `App`.

#![forbid(unsafe_code)]

mod app;
mod catalog;
mod control;
mod images;
mod kernel;
mod launcher;
mod plugin_host;
mod shell;
mod surfaces;
mod theme;

pub use app::App;

/// This build's version: the Cargo version and the build number (the commit count it was built
/// from, as the Homebrew cask and the release tag spell it), `0.0.1-188`. Set by `build.rs`.
pub const VERSION: &str = env!("RYCAST_VERSION");

/// Starts Rycast and runs until it quits. With no arguments it also serves the command line
/// (`control`), unless another Rycast already does: then that one summons its launcher and this
/// one exits. Runs with Rune's own flags (`--snap`, `--script`) are headless tools: no socket.
pub fn run() {
    shell::window::started();
    let tooling = std::env::args().skip(1).any(|a| a.starts_with("--"));
    if !tooling && shell::bundle::hand_off() {
        return;
    }
    if !tooling && !control::start() {
        return;
    }
    shell::window::run();
}
