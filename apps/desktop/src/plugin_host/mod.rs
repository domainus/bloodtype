//! Loads Psychoscript JS plugins: the built-in ones (from the repository's `plugins/` in debug builds,
//! embedded by `build.rs` in release builds), then the user's own from
//! `<config>/plugins/<id>/`.

use rycast_platform::Paths;
use rycast_plugin_runtime::PluginHost;

#[cfg_attr(debug_assertions, allow(dead_code))] // Debug builds read plugins/ from disk.
mod builtin {
    include!(concat!(env!("OUT_DIR"), "/builtin_plugins.rs"));
}

pub fn load(paths: &Paths) -> PluginHost {
    let mut host = PluginHost::new();
    load_builtin(&mut host);
    let (user, errors) = rycast_plugin_runtime::discover(&paths.user_plugins());
    host.record_errors(errors);
    for source in user {
        host.load(source);
    }
    for e in host.errors() {
        eprintln!("rycast: {e}");
    }
    host
}

/// Debug builds read the repository's `plugins/` so a plugin edit needs no Rust build.
#[cfg(debug_assertions)]
fn load_builtin(host: &mut PluginHost) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    let (found, errors) = rycast_plugin_runtime::discover(&dir);
    host.record_errors(errors);
    for source in found {
        host.load(source);
    }
}

#[cfg(not(debug_assertions))]
fn load_builtin(host: &mut PluginHost) {
    for (manifest, files) in builtin::BUILTIN {
        match rycast_plugin_runtime::embedded(manifest, files) {
            Ok(source) => host.load(source),
            Err(message) => host.record_errors([rycast_plugin_runtime::PluginError { plugin: "<embedded>".into(), message }]),
        }
    }
}
