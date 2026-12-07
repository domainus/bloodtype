//! The plugin runtime, after `opencode-plugin-runtime` in anomalyco/opencode-rune. App-independent:
//! no desktop types. The desktop's `plugin_host/` adapts what this crate collects (commands, for
//! now) into the launcher.
//!
//! Each plugin is one [`rune_psychoscript::Script`]: a sandboxed Psychoscript (JavaScript) VM
//! with no file, network, process or timer access beyond what the host hands it. Plugins are
//! CommonJS (`require` / `module.exports`); `require` resolves:
//! - `@rycast/plugin`: the host module (`module.rs`), typed by `plugins/rycast.d.ts`.
//! - `@rune/ui`, `@rune/signal`: Rune's own modules.
//! - `@self/<path>` or `./<path>`: a module in the plugin's own folder.

#![forbid(unsafe_code)]

mod host;
mod module;
mod source;

pub use host::{PluginCommand, PluginHost};
pub use source::{EmbeddedFile, PluginSource, discover, embedded};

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
