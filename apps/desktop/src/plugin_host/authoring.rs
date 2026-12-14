//! Writing, reading and deleting the user's own plugins from the control socket, so an agent
//! (Quick AI's `plugin_save` tool, or `rycast plugins save`) gets OpenCode's and pi's
//! write → reload → check loop in one call. Built-in plugins are read-only (Ryan, Dec 9): their
//! ids are refused here and when the user's folder is loaded, so a user plugin never replaces one.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use rycast_control::proto::{ErrorCode, PluginOrigin, PluginReport, Reply};

use crate::App;
use crate::shell::actions::ActionId;
use crate::shell::core::core;

/// The most a saved plugin may hold, so a runaway agent can't fill the disk.
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Writes `files` as the user plugin `id` (replacing its folder), reloads, and reports.
pub fn save(s: &mut App, id: &str, files: BTreeMap<String, String>) -> Reply {
    if let Err(why) = check(s, id, &files) {
        return Reply::error(ErrorCode::Invalid, why);
    }
    let root = core(s).paths.user_plugins();
    if let Err(e) = write(&root, id, &files) {
        return Reply::error(ErrorCode::Failed, format!("writing {id}: {e}"));
    }
    if let Some(shared) = &super::state(s).shared {
        shared.borrow_mut().journal.retain(|(p, _)| p != id);
    }
    super::reload(s);
    super::sync_now(s);
    Reply::Plugin(Box::new(report(s, id, files.into_keys().collect())))
}

/// What `id` logged, toasted and threw since it was last saved.
pub fn log(s: &App, id: &str) -> Reply {
    let entries = super::state(s).shared.as_ref().map(|sh| sh.borrow().journal.iter().filter(|(p, _)| p == id).map(|(_, e)| e.clone()).collect()).unwrap_or_default();
    Reply::PluginLog { id: id.to_owned(), entries }
}

/// A plugin's text files: a built-in one's as it loaded, a user one's from its folder (loaded
/// or not, so a plugin that fails can still be read and fixed).
pub fn files(s: &App, id: &str) -> Reply {
    if super::origin(s, id) == PluginOrigin::BuiltIn
        && let Some(source) = s.plugins.source(id)
    {
        return match source.text_files() {
            Ok(files) => Reply::PluginFiles { id: id.to_owned(), origin: PluginOrigin::BuiltIn, files },
            Err(e) => Reply::error(ErrorCode::Failed, e.to_string()),
        };
    }
    let dir = core(s).paths.user_plugins().join(id);
    if !valid_id(id) || !dir.is_dir() {
        return Reply::error(ErrorCode::NotFound, format!("no plugin `{id}` (rycast plugins lists them)"));
    }
    match rycast_plugin_runtime::read_tree(&dir) {
        Ok(files) => Reply::PluginFiles { id: id.to_owned(), origin: PluginOrigin::User, files },
        Err(e) => Reply::error(ErrorCode::Failed, e.to_string()),
    }
}

/// Deletes the user plugin `id` and reloads.
pub fn delete(s: &mut App, id: &str) -> Reply {
    if super::state(s).builtin.contains(id) {
        return Reply::error(ErrorCode::Invalid, format!("`{id}` is a built-in plugin: built-in plugins can't be changed or deleted"));
    }
    let dir = core(s).paths.user_plugins().join(id);
    if !valid_id(id) || !dir.is_dir() {
        return Reply::error(ErrorCode::NotFound, format!("no user plugin `{id}`"));
    }
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        return Reply::error(ErrorCode::Failed, format!("deleting {id}: {e}"));
    }
    super::reload(s);
    super::sync_now(s);
    Reply::done(format!("deleted plugin {id}"))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('-').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
        && id.starts_with(|c: char| c.is_ascii_lowercase())
}

/// The checks `scripts/guardrails/plugin-check.mjs` runs on built-in plugins, plus the ones a
/// folder written by an agent needs (safe paths, a size cap, no built-in id).
fn check(s: &App, id: &str, files: &BTreeMap<String, String>) -> Result<(), String> {
    if !valid_id(id) {
        return Err(format!("`{id}` isn't a plugin id: use lowercase kebab-case (`kitchen-units`)"));
    }
    if super::state(s).builtin.contains(id) {
        return Err(format!("`{id}` is a built-in plugin: built-in plugins can't be changed. Make a new plugin with its own id instead; it can use the built-in plugin's names."));
    }
    let size: usize = files.values().map(String::len).sum();
    if size > MAX_BYTES {
        return Err(format!("the plugin is {size} bytes; the limit is {MAX_BYTES}"));
    }
    for path in files.keys() {
        let p = Path::new(path);
        let safe = !path.is_empty() && !path.contains('\\') && p.components().all(|c| matches!(c, Component::Normal(_)));
        if !safe {
            return Err(format!("`{path}`: paths are relative to the plugin folder, with `/` and no `..`"));
        }
        if !matches!(p.extension().and_then(|e| e.to_str()), Some("js" | "toml" | "json" | "md")) {
            return Err(format!("`{path}`: a plugin holds only .js, .toml, .json and .md files"));
        }
    }
    let toml = files.get("plugin.toml").ok_or("every plugin needs a plugin.toml")?;
    let manifest = rycast_plugin_runtime::parse_manifest(toml).map_err(|e| format!("plugin.toml: {e}"))?;
    if manifest.id != id {
        return Err(format!("plugin.toml: id \"{}\" differs from the plugin id `{id}`", manifest.id));
    }
    if !files.contains_key(manifest.entry()) {
        return Err(format!("plugin.toml: entry {} isn't one of the files", manifest.entry()));
    }
    let mut problems = Vec::new();
    for (path, text) in files.iter().filter(|(p, _)| p.ends_with(".js")) {
        problems.extend(module_problems(text).into_iter().map(|p| format!("{path}: {p}")));
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

/// CommonJS only, and `require` only of what the runtime resolves.
fn module_problems(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in code.lines() {
        let t = line.trim_start();
        let esm = t.starts_with("export ") || t.starts_with("import {") || (t.starts_with("import ") && !t.starts_with("import("));
        if esm {
            out.push(format!("`{}`: modules are CommonJS (require / module.exports), never import/export", t.chars().take(60).collect::<String>()));
        }
    }
    let mut rest = code;
    while let Some(at) = rest.find("require(") {
        rest = &rest[at + "require(".len()..];
        let arg = rest.trim_start();
        let Some(quote) = arg.chars().next().filter(|c| matches!(c, '"' | '\'' | '`')) else { continue };
        let Some(end) = arg[1..].find(quote) else { continue };
        let name = &arg[1..1 + end];
        let ok = ["@rycast/", "@rune/", "@self/", "./", "../"].iter().any(|p| name.starts_with(p));
        if !ok {
            out.push(format!("require(\"{name}\"): only @rycast/<module>, @rune/<module>, @self/<path> and ./<path> resolve"));
        }
    }
    out
}

/// Writes the folder beside the old one, then swaps it in, so a failed write leaves the old
/// plugin whole.
fn write(root: &Path, id: &str, files: &BTreeMap<String, String>) -> std::io::Result<()> {
    std::fs::create_dir_all(root)?;
    let fresh = root.join(format!(".{id}.saving"));
    let old = root.join(format!(".{id}.old"));
    // Leftovers of a save that died halfway; absent ones are the usual case.
    std::fs::remove_dir_all(&fresh).ok();
    std::fs::remove_dir_all(&old).ok();
    for (path, text) in files {
        let file = fresh.join(path);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(file, text)?;
    }
    let dir = root.join(id);
    if dir.exists() {
        std::fs::rename(&dir, &old)?;
    }
    std::fs::rename(&fresh, &dir)?;
    std::fs::remove_dir_all(&old).ok();
    Ok(())
}

/// What `id` contributes now that it's (re)loaded.
fn report(s: &App, id: &str, files: Vec<String>) -> PluginReport {
    let snap = s.plugins.snapshots().into_iter().find(|p| p.plugin == id);
    let errors = s.plugins.errors().iter().filter(|e| e.plugin == id).map(|e| e.message.clone()).collect();
    PluginReport {
        id: id.to_owned(),
        loaded: snap.is_some(),
        errors,
        calc_errors: crate::surfaces::calculator::rejected(s, id),
        commands: snap.iter().flat_map(|p| p.commands.iter().map(|c| ActionId::plugin_command(&c.id).to_string())).collect(),
        calc_sets: snap.iter().flat_map(|p| p.calcs.iter().map(|c| c.id.clone())).collect(),
        fallbacks: snap.iter().flat_map(|p| p.fallbacks.iter().map(|f| format!("{}: {}", f.id, f.title))).collect(),
        tasks: snap.iter().flat_map(|p| p.tasks.iter().map(|t| match &t.trigger {
            rycast_plugin_runtime::TaskTrigger::Every(secs) => format!("{}: every {secs}s, first run right after load", t.id),
            rycast_plugin_runtime::TaskTrigger::On(rycast_plugin_runtime::HostEvent::Clipboard) => format!("{}: on clipboard change", t.id),
            rycast_plugin_runtime::TaskTrigger::On(rycast_plugin_runtime::HostEvent::Calendar) => format!("{}: on load and on calendar change", t.id),
        })).collect(),
        prefs: snap.iter().flat_map(|p| p.prefs.iter().map(|f| format!("{} ({}): {}", f.id, f.kind.name(), f.title))).collect(),
        triggers: snap.iter().flat_map(|p| p.triggers.iter().map(|t| t.keyword.clone())).collect(),
        permissions: snap.iter().flat_map(|p| p.permissions.iter().map(ToString::to_string)).collect(),
        files,
    }
}
