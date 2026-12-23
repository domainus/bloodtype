//! The Rycast plugin contract. [`contract.json`](../contract.json) is the single source of
//! truth; `cargo run -p rycast-plugin-spec -- --write` regenerates from it:
//! - `plugins/bloodtype.d.ts`: every contract type, as TypeScript ambient declarations.
//! - `plugins/types/plugin.d.ts`: the `@bloodtype/plugin` module's types.
//! - `plugins/plugin.schema.json`: the `plugin.toml` schema (editor completion and checks).
//! - `crates/rycast-plugin-spec/docs/api.md`: the API reference.
//! - `crates/rycast-plugin-spec/src/generated.rs`: [`Method`] and [`Permission`], the contract's
//!   service methods and permissions as enums for the runtime and the host.
//!
//! `-- --check` (run by `scripts/guardrails.sh`) fails when any of them is stale.

#![forbid(unsafe_code)]

pub mod codegen;

use serde::Deserialize;

/// The contract version this host implements (`contract` in `contract.json`).
pub const CONTRACT: &str = "0.4";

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
    /// What the plugin may ask for (`clipboard.read`, `net:api.github.com`), parsed: an unknown
    /// permission fails the manifest.
    #[serde(default)]
    pub permissions: Vec<Permission>,
}

mod generated;

pub use generated::{HostPermission, Method, Permission};

/// What a service method needs before it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    Permission(Permission),
    /// A permission for whichever host the call names (`Http.Fetch` needs `net:` the URL's host).
    AnyHost(HostPermission),
}

impl std::fmt::Display for Need {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Need::Permission(p) => p.fmt(f),
            Need::AnyHost(h) => write!(f, "{}:<host>", h.prefix()),
        }
    }
}

impl Method {
    /// The methods of the service `name`, in contract order; none when there is no such service.
    pub fn of(service: &str) -> impl Iterator<Item = Method> + '_ {
        Method::ALL.iter().copied().filter(move |m| m.service() == service)
    }
}

impl std::fmt::Display for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.service(), self.name())
    }
}

impl std::fmt::Display for Permission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write(f)
    }
}

impl std::str::FromStr for Permission {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        Permission::parse(text).ok_or_else(|| format!("unknown permission `{text}`"))
    }
}

/// Written as its text (`clipboard.read`), in `plugin.toml` and `grants.json`.
impl serde::Serialize for Permission {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Permission {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

impl Manifest {
    /// Whether the manifest lists what `need` asks for (any host, for [`Need::AnyHost`]).
    pub fn declares(&self, need: &Need) -> bool {
        match need {
            Need::Permission(p) => self.permissions.contains(p),
            Need::AnyHost(h) => self.permissions.iter().any(|p| p.host_kind() == Some(*h)),
        }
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
