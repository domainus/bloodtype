//! The Rycast plugin contract. [`contract.json`](../contract.json) is the single source of
//! truth; `cargo run -p rycast-plugin-spec -- --write` regenerates from it:
//! - `plugins/rycast.d.ts`: every contract type, as TypeScript ambient declarations.
//! - `plugins/types/plugin.d.ts`: the `@rycast/plugin` module's types.
//! - `plugins/plugin.schema.json`: the `plugin.toml` schema (editor completion and checks).
//! - `crates/rycast-plugin-spec/docs/api.md`: the API reference.
//!
//! `-- --check` (run by `scripts/guardrails.sh`) fails when any of them is stale.

#![forbid(unsafe_code)]

pub mod codegen;

use serde::Deserialize;

/// The contract version this host implements (`contract` in `contract.json`).
pub const CONTRACT: &str = "0.2";

/// The contract source, embedded.
pub const CONTRACT_JSON: &str = include_str!("../contract.json");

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
    /// What the plugin may ask for (`clipboard.read`, `net:api.github.com`).
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// One service method as the runtime needs it: whether it answers synchronously and which
/// permission it needs. Parsed from the embedded contract.
#[derive(Clone, Debug, Deserialize)]
pub struct MethodSpec {
    pub name: String,
    #[serde(default)]
    pub permission: Option<String>,
    #[serde(default)]
    pub sync: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ServiceSpec {
    pub name: String,
    pub methods: Vec<MethodSpec>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PermissionSpec {
    pub name: String,
    pub doc: String,
    pub prompt: bool,
}

#[derive(Deserialize)]
struct Runtime {
    services: Vec<ServiceSpec>,
    permissions: Vec<PermissionSpec>,
}

fn runtime() -> &'static Runtime {
    static PARSED: std::sync::OnceLock<Runtime> = std::sync::OnceLock::new();
    PARSED.get_or_init(|| {
        serde_json::from_str(CONTRACT_JSON).unwrap_or(Runtime { services: Vec::new(), permissions: Vec::new() })
    })
}

/// Every service in the contract, in order.
pub fn services() -> &'static [ServiceSpec] {
    &runtime().services
}

/// Every permission in the contract (`net:<host>` stands for any host).
pub fn permissions() -> &'static [PermissionSpec] {
    &runtime().permissions
}

/// The contract's entry for a permission a manifest lists (`net:api.github.com` → `net:<host>`).
pub fn permission(name: &str) -> Option<&'static PermissionSpec> {
    let key = if name.starts_with("net:") { "net:<host>" } else { name };
    permissions().iter().find(|p| p.name == key)
}

impl Manifest {
    /// Whether the manifest lists `permission` (`net` matches any `net:<host>`).
    pub fn declares(&self, permission: &str) -> bool {
        if permission == "net" {
            return self.permissions.iter().any(|p| p.starts_with("net:"));
        }
        self.permissions.iter().any(|p| p == permission)
    }

    /// The entry module's path, relative to the plugin folder.
    pub fn entry(&self) -> &str {
        self.entry.as_deref().unwrap_or("init.js")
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
