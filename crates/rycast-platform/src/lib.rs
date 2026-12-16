//! The single boundary where Rycast reads the process environment and the wall clock.
//! Feature and UI code take [`Paths`] and [`wall_ms`] from here instead of calling
//! `std::env::var` or `SystemTime::now` (both are `disallowed-methods` in `clippy.toml`).

#![forbid(unsafe_code)]

use std::path::PathBuf;

/// Overrides every folder Rycast reads or writes, for throwaway runs: `RYCAST_HOME=/tmp/x`.
pub const HOME_ENV: &str = "RYCAST_HOME";

/// Set only on the headless run the live app starts to draw a preview (`rycast preview`): what
/// to draw, as JSON. A run with it reads the user's state and changes none of it.
pub const PREVIEW_ENV: &str = "RYCAST_PREVIEW";

/// [`PREVIEW_ENV`]'s value, when this run is a preview.
#[allow(clippy::disallowed_methods)] // The one startup boundary that reads the environment.
pub fn preview_spec() -> Option<String> {
    std::env::var(PREVIEW_ENV).ok().filter(|v| !v.is_empty())
}

/// A file that records every outside open (URL, file, app launch, Open With, reveal) instead of
/// performing it, one JSON line each: `RYCAST_OPENS=/tmp/opens.jsonl`. Headless runs record
/// anyway (to stderr); this also makes a live run record, and gives a script a file to read.
pub const OPENS_ENV: &str = "RYCAST_OPENS";

/// [`OPENS_ENV`]'s file, when set.
#[allow(clippy::disallowed_methods)] // The one startup boundary that reads the environment.
pub fn opens_log() -> Option<PathBuf> {
    std::env::var_os(OPENS_ENV).filter(|v| !v.is_empty()).map(PathBuf::from)
}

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
    /// The user's shell (`$SHELL`), asked for the `PATH` a terminal would have.
    pub shell: Option<PathBuf>,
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
        Self { home, data_dirs, desktops, display: if var("WAYLAND_DISPLAY").is_some() { DisplayServer::Wayland } else { DisplayServer::X11 }, pictures, shell: var("SHELL").map(PathBuf::from) }
    }
}

/// Where the local OpenCode service registers itself, read once at startup: what OpenCode's own
/// clients read (`opencode-rune/crates/opencode-kit/src/local_service.rs`).
#[derive(Clone, Debug, Default)]
pub struct OpenCodeEnv {
    /// `$XDG_STATE_HOME`, else `~/.local/state` (on macOS too): `<state>/opencode/service.json`.
    pub state_home: Option<PathBuf>,
    /// `$OPENCODE_CONFIG_DIR`: a `service.json` the CLI's own config may hold.
    pub config_dir: Option<PathBuf>,
    /// `$XDG_CONFIG_HOME`, else `~/.config`: `<config>/opencode/service.json`.
    pub config_home: Option<PathBuf>,
    /// `$OPENCODE_SERVER_URL`: a server to use instead of the registered one (OpenCode's own
    /// override; Rycast's fake server for headless runs sets it too).
    pub server_url: Option<String>,
    /// `$OPENCODE_SERVER_PASSWORD`: that server's password.
    pub password: Option<String>,
    /// The home folder, where OpenCode's installer puts `opencode` (`~/.opencode/bin`): an app
    /// started from the Dock doesn't get the shell's `PATH`.
    pub home: Option<PathBuf>,
    /// `$PATH`'s folders.
    pub path: Vec<PathBuf>,
}

impl OpenCodeEnv {
    #[allow(clippy::disallowed_methods)] // The one startup boundary that reads the environment.
    pub fn resolve() -> Self {
        let var = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        let home = dirs::home_dir();
        Self {
            state_home: var("XDG_STATE_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".local").join("state"))),
            config_dir: var("OPENCODE_CONFIG_DIR").map(PathBuf::from),
            config_home: var("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".config"))),
            server_url: var("OPENCODE_SERVER_URL"),
            password: var("OPENCODE_SERVER_PASSWORD"),
            path: std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default(),
            home,
        }
    }
}

/// Milliseconds since the Unix epoch.
#[allow(clippy::disallowed_methods)] // The one place that reads the wall clock.
pub fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
