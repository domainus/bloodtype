//! Rycast's desktop shell. Root files are entry and wiring only (`scripts/arch-check.sh` caps
//! them at 10); domains live in folders:
//! - `catalog/`: the launcher's item sources: installed apps (rescanned on every open), their
//!   icons, and the built-in commands.
//! - `launcher/`: the search panel: its state machine, rows, plugin views and action panel.
//! - `plugin_host/`: loads Psychoscript JS plugins, publishes their contributions, answers their
//!   service calls behind the permission gate, and runs their background tasks and text triggers.
//! - `settings/`: the Settings window (hotkeys, extensions, aliases).
//! - `shell/`: what every domain shares (`core`), actions by id, global hotkeys and the window.
//!
//! New feature state goes in `rycast_kernel::StateSlots` through a `Feature` registered in
//! `kernel.rs`, never in new fields on `App`.

#![forbid(unsafe_code)]

mod app;
mod catalog;
mod kernel;
mod launcher;
mod plugin_host;
mod settings;
mod shell;

pub use app::App;

/// Starts Rycast and runs until it quits.
pub fn run() {
    shell::window::run();
}
