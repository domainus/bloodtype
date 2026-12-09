//! Drives a running Rycast from outside: the [`proto`]col (every launcher action as a
//! [`Command`], every answer a [`Reply`]), the owner-only Unix-socket [`transport`], and the
//! [`cli`] that `rycast <command>` runs. Headless: no Rune, no Psychoscript.

#![forbid(unsafe_code)]

pub mod cli;
pub mod proto;
pub mod tools;
pub mod transport;

pub use proto::{CONTROL_VERSION, Command, ErrorCode, Reply};

/// `rycast <args>`: returns `Some(exit code)` when the arguments are a CLI command, `None`
/// when the app should start (no arguments, or Rune's own flags such as `--snap`).
pub fn main(args: &[String]) -> Option<i32> {
    if !cli::is_command(args) {
        return None;
    }
    Some(cli::run(args, &rycast_platform::Paths::resolve().data))
}
