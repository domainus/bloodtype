//! The single boundary where Rycast reads the process environment and the wall clock.
//! Feature and UI code take [`Paths`] and [`wall_ms`] from here instead of calling
//! `std::env::var` or `SystemTime::now` (both are `disallowed-methods` in `clippy.toml`).

#![forbid(unsafe_code)]

use std::path::PathBuf;

/// Overrides every folder Rycast reads or writes, for throwaway runs: `RYCAST_HOME=/tmp/x`.
pub const HOME_ENV: &str = "RYCAST_HOME";

/// Where Rycast keeps its files.
#[derive(Clone, Debug)]
pub struct Paths {
    /// Settings (`settings.toml`) and the user's own plugins (`plugins/<id>/`).
    pub config: PathBuf,
    /// Plugin stores and indexes that can be rebuilt.
    pub data: PathBuf,
    /// Throwaway caches (icon thumbnails, app index snapshots).
    pub cache: PathBuf,
}

impl Paths {
    /// Resolves the folders once at startup, honouring [`HOME_ENV`].
    #[allow(clippy::disallowed_methods)] // The one startup boundary that reads the environment.
    pub fn resolve() -> Self {
        if let Some(root) = std::env::var_os(HOME_ENV).filter(|v| !v.is_empty()) {
            let root = PathBuf::from(root);
            return Self { config: root.join("config"), data: root.join("data"), cache: root.join("cache") };
        }
        let fallback = || std::env::temp_dir().join("rycast");
        Self {
            config: dirs::config_dir().map_or_else(fallback, |d| d.join("rycast")),
            data: dirs::data_dir().map_or_else(fallback, |d| d.join("rycast")),
            cache: dirs::cache_dir().map_or_else(fallback, |d| d.join("rycast")),
        }
    }

    /// The user's own plugins, loaded after the built-in ones.
    pub fn user_plugins(&self) -> PathBuf {
        self.config.join("plugins")
    }
}

/// Milliseconds since the Unix epoch.
#[allow(clippy::disallowed_methods)] // The one place that reads the wall clock.
pub fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
