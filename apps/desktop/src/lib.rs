//! Rycast's desktop shell. Root files are entry and wiring only (`scripts/arch-check.sh` caps
//! them at 10); domains live in folders:
//! - `ai/`: Quick AI: questions to the local OpenCode service, answers streamed into the panel,
//!   Rycast's commands offered to it as tools, and the chats kept on disk.
//! - `files/`: file search over the OS index: root search's file rows and the `Files` service.
//! - `control/`: answers `rycast <command>` (the control socket, `crates/rycast-control`) with
//!   the same functions keys and hotkeys call.
//! - `camera/`: Open Camera, a live preview in the launcher panel (photos to Pictures or the
//!   clipboard).
//! - `catalog/`: the launcher's item sources: installed apps (rescanned on every open), their
//!   icons, and the built-in commands.
//! - `launcher/`: the search panel: its state machine, rows, plugin views and action panel.
//! - `plugin_host/`: loads Psychoscript JS plugins, publishes their contributions, answers their
//!   service calls behind the permission gate, and runs their background tasks and text triggers.
//! - `settings/`: the Settings window (launch at login, hotkeys, extensions, aliases).
//! - `shell/`: what every domain shares (`core`), actions by id, global hotkeys and the window.
//! - `theme/`: the appearance (system, light or dark), the theme each uses, and the user's theme
//!   files, watched for changes; every view draws with `theme::palette`.
//!
//! New feature state goes in `rycast_kernel::StateSlots` through a `Feature` registered in
//! `kernel.rs`, never in new fields on `App`.

#![forbid(unsafe_code)]

mod ai;
mod app;
mod calc;
mod camera;
mod catalog;
mod control;
mod files;
mod images;
mod kernel;
mod launcher;
mod plugin_host;
mod settings;
mod shell;
mod theme;

pub use app::App;

/// Starts Rycast and runs until it quits. With no arguments it also serves the command line
/// (`control`), unless another Rycast already does: then that one summons its launcher and this
/// one exits. Runs with Rune's own flags (`--snap`, `--script`) are headless tools: no socket.
pub fn run() {
    let tooling = std::env::args().skip(1).any(|a| a.starts_with("--"));
    if !tooling && shell::bundle::hand_off() {
        return;
    }
    if !tooling && !control::start() {
        return;
    }
    shell::window::run();
}
