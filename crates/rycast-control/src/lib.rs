//! Drives a running Rycast from outside: the [`proto`]col (every action as a [`Command`], every
//! answer a [`Reply`]), the one [`table`] of commands, the owner-only Unix-socket [`transport`],
//! the [`cli`] that `rycast <command>` runs, Quick AI's [`tools`], and the TypeScript that types
//! plugins' `Rycast.Run` ([`plugins`]). Headless: no Rune, no Psychoscript.

#![forbid(unsafe_code)]

pub mod cli;
pub mod names;
pub mod plugins;
pub mod proto;
mod reply;
pub mod table;
pub mod tools;
pub mod transport;

pub use proto::{CONTROL_VERSION, Command, ErrorCode, Reply};

/// `rycast <args>`: returns `Some(exit code)` when the arguments are a CLI command, `None`
/// when the app should start (no arguments, or Rune's own flags such as `--snap`). `version` is
/// the binary's own (`0.0.1-188`), for `rycast --version`.
pub fn main(args: &[String], version: &str) -> Option<i32> {
    if !cli::is_command(args) {
        return None;
    }
    Some(cli::run(args, version, &rycast_platform::Paths::resolve().data))
}
