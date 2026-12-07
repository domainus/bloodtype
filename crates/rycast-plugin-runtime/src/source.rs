//! Where a plugin's files come from: a folder on disk (debug builds and user plugins) or files
//! embedded in the binary with their precompiled `.psbc` bytecode (built-in plugins in release
//! builds, see `apps/desktop/build.rs`).

use std::path::{Path, PathBuf};

use rune_psychoscript::Sources;
use rycast_plugin_spec::Manifest;

/// One embedded module: its path in the plugin folder, its source, and its `.psbc` bytecode.
pub type EmbeddedFile = (&'static str, &'static str, &'static [u8]);

/// A plugin's manifest and its modules.
#[derive(Clone, Debug)]
pub struct PluginSource {
    pub manifest: Manifest,
    files: Files,
}

#[derive(Clone, Debug)]
enum Files {
    Dir(PathBuf),
    Embedded(&'static [EmbeddedFile]),
}

impl PluginSource {
    /// The plugin's modules, ready for a [`rune_psychoscript::Script`].
    pub fn sources(&self) -> std::io::Result<Sources> {
        let sources = match &self.files {
            Files::Dir(dir) => Sources::from_dir(dir)?,
            Files::Embedded(files) => files.iter().fold(Sources::new(), |s, (path, text, psbc)| {
                // Source first: `with` clears bytecode, and the source is the fallback when the
                // bytecode's version doesn't match.
                s.with(*path, *text).with_psbc(*path, *psbc)
            }),
        };
        Ok(sources.folder(self.manifest.id.clone()).entry(self.manifest.entry()))
    }

    /// The folder on disk, for plugins loaded from one.
    pub fn dir(&self) -> Option<&Path> {
        match &self.files {
            Files::Dir(dir) => Some(dir),
            Files::Embedded(_) => None,
        }
    }
}

/// Every `<dir>/<id>/plugin.toml` under `dir`, sorted by id. Folders that fail to parse are
/// returned as errors instead of being skipped silently.
pub fn discover(dir: &Path) -> (Vec<PluginSource>, Vec<crate::PluginError>) {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return (found, errors) };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.join("plugin.toml").is_file()).collect();
    dirs.sort();
    for d in dirs {
        let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let parsed = std::fs::read_to_string(d.join("plugin.toml"))
            .map_err(|e| e.to_string())
            .and_then(|s| toml::from_str::<Manifest>(&s).map_err(|e| e.to_string()));
        match parsed {
            Ok(m) if m.id != name => {
                errors.push(crate::PluginError { plugin: name, message: format!("id `{}` differs from its folder name", m.id) })
            }
            Ok(manifest) => found.push(PluginSource { manifest, files: Files::Dir(d) }),
            Err(message) => errors.push(crate::PluginError { plugin: name, message }),
        }
    }
    (found, errors)
}

/// A built-in plugin embedded in the binary: its `plugin.toml` and its modules.
pub fn embedded(manifest_toml: &str, files: &'static [EmbeddedFile]) -> Result<PluginSource, String> {
    let manifest: Manifest = toml::from_str(manifest_toml).map_err(|e| e.to_string())?;
    Ok(PluginSource { manifest, files: Files::Embedded(files) })
}
