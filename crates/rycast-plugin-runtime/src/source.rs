//! Where a plugin's files come from: a folder on disk (debug builds and user plugins) or files
//! embedded in the binary with their precompiled `.psbc` bytecode (built-in plugins in release
//! builds, see `apps/desktop/build.rs`).

use std::path::{Path, PathBuf};

use rune_psychoscript::Sources;
use rycast_plugin_spec::Manifest;

/// One embedded module: its path in the plugin folder, its source, and its `.psbc` bytecode.
pub type EmbeddedFile = (&'static str, &'static str, &'static [u8]);

/// One embedded picture (an image `asset`): its path in the plugin folder and its bytes.
pub type EmbeddedAsset = (&'static str, &'static [u8]);

/// Where an image `asset` is.
#[derive(Clone, Debug)]
pub enum Asset {
    Path(PathBuf),
    Bytes(&'static [u8]),
}

/// A plugin's manifest and its modules.
#[derive(Clone, Debug)]
pub struct PluginSource {
    pub manifest: Manifest,
    files: Files,
}

#[derive(Clone, Debug)]
enum Files {
    Dir(PathBuf),
    Embedded { manifest: &'static str, files: &'static [EmbeddedFile], assets: &'static [EmbeddedAsset] },
}

impl PluginSource {
    /// The plugin's modules, ready for a [`rune_psychoscript::Script`].
    pub fn sources(&self) -> std::io::Result<Sources> {
        let sources = match &self.files {
            Files::Dir(dir) => Sources::from_dir(dir)?,
            Files::Embedded { files, .. } => files.iter().fold(Sources::new(), |s, (path, text, psbc)| {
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
            Files::Embedded { .. } => None,
        }
    }

    /// The plugin's file at `path` (relative to its folder), for an image `asset`. A path that
    /// leaves the folder finds nothing.
    pub fn asset(&self, path: &str) -> Option<Asset> {
        if path.split('/').any(|part| part == ".." || part.is_empty()) {
            return None;
        }
        match &self.files {
            Files::Dir(dir) => Some(Asset::Path(dir.join(path))),
            Files::Embedded { assets, .. } => assets.iter().find(|(p, _)| *p == path).map(|(_, bytes)| Asset::Bytes(bytes)),
        }
    }

    /// Every text file of the plugin by its path in the folder (`plugin.toml`, `init.js`,
    /// `lib/units.js`), for showing a plugin's source (`rycast plugins files`).
    pub fn text_files(&self) -> std::io::Result<std::collections::BTreeMap<String, String>> {
        match &self.files {
            Files::Dir(dir) => read_tree(dir),
            Files::Embedded { manifest, files, .. } => {
                let mut out: std::collections::BTreeMap<String, String> = files.iter().map(|(path, text, _)| ((*path).to_owned(), (*text).to_owned())).collect();
                out.insert("plugin.toml".into(), (*manifest).to_owned());
                Ok(out)
            }
        }
    }
}

/// The text files under `dir` (`.js`, `.toml`, `.json`, `.md`), by `/`-separated path.
pub fn read_tree(dir: &Path) -> std::io::Result<std::collections::BTreeMap<String, String>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, String>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(root, &path, out)?;
            } else if matches!(path.extension().and_then(|e| e.to_str()), Some("js" | "toml" | "json" | "md")) {
                let rel = path.strip_prefix(root).unwrap_or(&path).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                out.insert(rel, std::fs::read_to_string(&path)?);
            }
        }
        Ok(())
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out)?;
    Ok(out)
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

/// A built-in plugin embedded in the binary: its `plugin.toml`, its modules and its pictures.
pub fn embedded(manifest_toml: &'static str, files: &'static [EmbeddedFile], assets: &'static [EmbeddedAsset]) -> Result<PluginSource, String> {
    let manifest: Manifest = toml::from_str(manifest_toml).map_err(|e| e.to_string())?;
    Ok(PluginSource { manifest, files: Files::Embedded { manifest: manifest_toml, files, assets } })
}

/// Parses a `plugin.toml`.
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}
