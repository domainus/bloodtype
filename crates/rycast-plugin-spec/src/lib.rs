//! The Rycast plugin contract. [`contract.json`](../contract.json) is the single source of
//! truth; `cargo run -p rycast-plugin-spec -- --write` regenerates from it:
//! - `plugins/types/plugin.luau`: the `@rycast/plugin` module and every type a plugin sees.
//! - `plugins/plugin.schema.json`: the `plugin.toml` schema (editor completion and checks).
//! - `crates/rycast-plugin-spec/docs/api.md`: the API reference.
//!
//! `-- --check` (run by `scripts/guardrails.sh`) fails when any of them is stale.

#![forbid(unsafe_code)]

pub mod codegen;

use serde::Deserialize;

/// The contract version this host implements (`contract` in `contract.json`).
pub const CONTRACT: &str = "0.1";

/// The contract source, embedded.
pub const CONTRACT_JSON: &str = include_str!("../contract.json");

/// The generated `@rycast/plugin` module, embedded so the runtime serves the very file
/// plugins are type-checked against.
pub const PLUGIN_MODULE: &str = include_str!("../../../plugins/types/plugin.luau");

/// A plugin's `plugin.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub contract: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub entry: Option<String>,
}

impl Manifest {
    /// The entry module's path, relative to the plugin folder.
    pub fn entry(&self) -> &str {
        self.entry.as_deref().unwrap_or("init.luau")
    }

    /// Whether this host runs a plugin targeting [`Self::contract`]: same major version, and
    /// for 0.x the same minor version too.
    pub fn compatible(&self) -> bool {
        let parse = |v: &str| -> Option<(u32, u32)> {
            let (a, b) = v.split_once('.')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        };
        match (parse(&self.contract), parse(CONTRACT)) {
            (Some((0, pm)), Some((0, hm))) => pm == hm,
            (Some((pa, _)), Some((ha, _))) => pa == ha,
            _ => false,
        }
    }
}
