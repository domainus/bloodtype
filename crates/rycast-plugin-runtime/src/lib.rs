//! The plugin runtime, after `opencode-plugin-runtime` in anomalyco/opencode-rune. App-independent:
//! no desktop types. The desktop's `plugin_host/` implements [`Services`] (the engines behind
//! every service) and adapts what this crate collects (commands, items, views, fallbacks,
//! background tasks, text triggers, preferences) into the launcher.
//!
//! Each plugin is one [`rune_psychoscript::Script`]: a sandboxed Psychoscript (JavaScript) VM
//! with no file, network, process or timer access beyond what the host hands it. Plugins are
//! CommonJS (`require` / `module.exports`); `require` resolves:
//! - `@bloodtype/plugin`: the host module (`module.rs`), typed by `plugins/bloodtype.d.ts`.
//! - `@rune/ui`, `@rune/signal`: Rune's own modules.
//! - `@self/<path>` or `./<path>`: a module in the plugin's own folder.
//!
//! Services are built from the contract (`services.rs`): a service none of whose permissions the
//! manifest lists is never handed out; a method whose permission isn't listed rejects at once;
//! the rest go to the host, which decides (and may ask the user) whether it is granted.

#![forbid(unsafe_code)]

mod assets;
mod context;
mod contribs;
mod host;
mod module;
mod services;
mod source;
pub mod triggers;

pub use assets::qualify as qualify_assets;
pub use contribs::{
    ArgumentInfo, ArgumentKind, MAX_ARGUMENTS, CalcInfo, CommandInfo, FallbackInfo, GroupInfo, ItemInfo, PrefKind, PreferenceInfo, Snapshot, Target, TaskInfo, TriggerInfo, ViewHook, ViewInfo,
};
pub use host::{CallId, PluginHost};
pub use rune_psychoscript::{Completer, Data};
pub use services::{Call, Services};
pub use triggers::{AppChange, Days, MIN_TASK_INTERVAL, SystemChange, Trigger};
pub use source::{Asset, EmbeddedAsset, EmbeddedFile, PluginSource, discover, embedded, parse_manifest, read_tree};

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
