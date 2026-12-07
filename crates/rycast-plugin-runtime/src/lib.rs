//! The Luau plugin runtime. App-independent: no Rune, no desktop types. The desktop's
//! `plugin_host/` adapts what this crate collects (commands, for now) into the launcher.
//!
//! Each plugin runs in its own Luau VM, sandboxed (`Lua::sandbox`: read-only globals and
//! built-in libraries), with a host `require` that resolves:
//! - `@rycast/<name>`: the host's modules, generated from the contract (`plugins/types/`).
//! - `@self/<path>`: a module in the plugin's own folder (`<path>.luau`).

#![forbid(unsafe_code)]

mod host;
mod source;

pub use host::{PluginCommand, PluginHost};
pub use source::{PluginSource, discover, embedded};

/// Something that went wrong loading or running a plugin, with the plugin's id.
#[derive(Clone, Debug)]
pub struct PluginError {
    pub plugin: String,
    pub message: String,
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "plugin `{}`: {}", self.plugin, self.message)
    }
}
