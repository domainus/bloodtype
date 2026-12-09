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

/// What the OS tells a process about where things live, read once at startup. App discovery
/// (`rycast-os`) takes this instead of reading the environment itself.
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// The user's home folder.
    pub home: Option<PathBuf>,
    /// `$XDG_DATA_HOME` (or `~/.local/share`) then each `$XDG_DATA_DIRS` entry (or
    /// `/usr/local/share:/usr/share`): where Linux `.desktop` files live under `applications/`.
    pub data_dirs: Vec<PathBuf>,
    /// `$XDG_CURRENT_DESKTOP`, split on `:`, for `.desktop` `OnlyShowIn` / `NotShowIn`.
    pub desktops: Vec<String>,
    /// The Linux display server (Wayland when `$WAYLAND_DISPLAY` is set).
    pub display: DisplayServer,
    /// Where photos go: `~/Pictures` on macOS, `$XDG_PICTURES_DIR` on Linux.
    pub pictures: Option<PathBuf>,
}

/// Which display server a Linux session runs on: it decides the tools that type and focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayServer {
    #[default]
    X11,
    Wayland,
}

impl Env {
    #[allow(clippy::disallowed_methods)] // The one startup boundary that reads the environment.
    pub fn resolve() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let home = dirs::home_dir();
        let mut data_dirs = Vec::new();
        match var("XDG_DATA_HOME") {
            Some(d) => data_dirs.push(PathBuf::from(d)),
            None => data_dirs.extend(home.as_ref().map(|h| h.join(".local/share"))),
        }
        let system = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
        data_dirs.extend(system.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
        let desktops = var("XDG_CURRENT_DESKTOP").map(|d| d.split(':').map(str::to_owned).collect()).unwrap_or_default();
        let pictures = dirs::picture_dir().or_else(|| home.as_ref().map(|h| h.join("Pictures")));
        Self { home, data_dirs, desktops, display: if var("WAYLAND_DISPLAY").is_some() { DisplayServer::Wayland } else { DisplayServer::X11 }, pictures }
    }
}

/// Milliseconds since the Unix epoch.
#[allow(clippy::disallowed_methods)] // The one place that reads the wall clock.
pub fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
