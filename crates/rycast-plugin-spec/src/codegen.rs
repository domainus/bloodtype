//! Generates the TypeScript declarations, the manifest JSON schema and the API docs from
//! `contract.json`.

use serde::Deserialize;

#[derive(Deserialize)]
struct Contract {
    contract: String,
    versioning: Vec<String>,
    manifest: Vec<ManifestField>,
    types: Vec<TypeDef>,
    services: Vec<Service>,
    #[serde(default)]
    permissions: Vec<Permission>,
    contributions: Vec<Contribution>,
}

#[derive(Deserialize)]
struct Permission {
    name: String,
    doc: String,
    prompt: bool,
}

#[derive(Deserialize)]
struct ManifestField {
    name: String,
    #[serde(rename = "type")]
    ty: String,
    required: bool,
    #[serde(default)]
    pattern: Option<String>,
    /// An array's item type.
    #[serde(default)]
    items: Option<String>,
    doc: String,
}

#[derive(Deserialize)]
struct TypeDef {
    name: String,
    doc: String,
    /// An interface's fields.
    #[serde(default)]
    fields: Vec<Field>,
    /// Makes this a type alias (`type Image = string | ImageSpec`) instead of an interface.
    #[serde(default)]
    alias: Option<String>,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    optional: bool,
    doc: String,
}

#[derive(Deserialize)]
struct Service {
    name: String,
    doc: String,
    methods: Vec<Method>,
}

#[derive(Deserialize)]
struct Method {
    name: String,
    /// Type parameters, for a method typed per argument (`BloodType.Run`).
    #[serde(default)]
    generics: Option<String>,
    params: String,
    returns: String,
    doc: String,
    #[serde(default)]
    permission: Option<String>,
    #[serde(default)]
    sync: bool,
}

#[derive(Deserialize)]
struct Contribution {
    name: String,
    spec: String,
    doc: String,
}

/// Appends one formatted line to a `String`.
macro_rules! ln {
    ($s:expr, $($arg:tt)*) => {{
        $s.push_str(&format!($($arg)*));
        $s.push('\n');
    }};
}

const HEADER: &str = "Generated from crates/rycast-plugin-spec/contract.json by `cargo run -p rycast-plugin-spec -- --write`. Do not edit.";

/// Every generated file, as (path from the repository root, content).
pub fn generate(contract_json: &str) -> Result<Vec<(&'static str, String)>, serde_json::Error> {
    let c: Contract = serde_json::from_str(contract_json)?;
    Ok(vec![
        ("plugins/bloodtype.d.ts", ambient(&c)),
        ("plugins/types/plugin.d.ts", stub(&c)),
        ("plugins/plugin.schema.json", schema(&c)),
        ("crates/rycast-plugin-spec/docs/api.md", docs(&c)),
        ("crates/rycast-plugin-spec/src/generated.rs", rust(&c)),
    ])
}

/// `foo.bar-baz` → `FooBarBaz`.
fn camel(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut cs = w.chars();
            cs.next().map(|c| c.to_ascii_uppercase().to_string() + cs.as_str()).unwrap_or_default()
        })
        .collect()
}

/// A permission that carries a value, a host (`net:<host>`) or a folder (`files.watch:<path>`):
/// its prefix (`net`).
fn host_prefix(name: &str) -> Option<&str> {
    name.strip_suffix(":<host>").or_else(|| name.strip_suffix(":<path>"))
}

/// The Rust variant for a permission name.
fn perm_variant(name: &str) -> String {
    camel(host_prefix(name).unwrap_or(name))
}

/// `crates/rycast-plugin-spec/src/generated.rs`: the contract's service methods and permissions
/// as enums, so the runtime and host match on them instead of on strings.
fn rust(c: &Contract) -> String {
    let mut s = String::new();
    ln!(s, "//! {HEADER}\n");
    ln!(s, "use crate::Need;\n");
    let methods: Vec<(&Service, &Method, String)> =
        c.services.iter().flat_map(|svc| svc.methods.iter().map(move |m| (svc, m, format!("{}{}", svc.name, m.name)))).collect();
    ln!(s, "/// Every service method in the contract, named service then method (`Store.Get` is `StoreGet`).");
    ln!(s, "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum Method {{");
    for (svc, m, v) in &methods {
        ln!(s, "    /// `{}.{}`: {}", svc.name, m.name, m.doc);
        ln!(s, "    {v},");
    }
    ln!(s, "}}\n");
    ln!(s, "impl Method {{");
    ln!(s, "    /// Every method, in contract order.");
    ln!(s, "    pub const ALL: &'static [Method] = &[");
    for (_, _, v) in &methods {
        ln!(s, "        Method::{v},");
    }
    ln!(s, "    ];\n");
    ln!(s, "    /// The service it belongs to (`ctx.GetService(name)`).");
    ln!(s, "    pub fn service(self) -> &'static str {{\n        match self {{");
    for (svc, _, v) in &methods {
        ln!(s, "            Method::{v} => \"{}\",", svc.name);
    }
    ln!(s, "        }}\n    }}\n");
    ln!(s, "    /// Its name on the service object.");
    ln!(s, "    pub fn name(self) -> &'static str {{\n        match self {{");
    for (_, m, v) in &methods {
        ln!(s, "            Method::{v} => \"{}\",", m.name);
    }
    ln!(s, "        }}\n    }}\n");
    let sync: Vec<String> = methods.iter().filter(|(_, m, _)| m.sync).map(|(_, _, v)| format!("Method::{v}")).collect();
    ln!(s, "    /// Whether it answers at once (`Store.Get`) rather than with a promise.");
    ln!(s, "    pub fn sync(self) -> bool {{\n        matches!(self, {})\n    }}\n", sync.join(" | "));
    ln!(s, "    /// The permission it needs, if any.");
    ln!(s, "    pub fn need(self) -> Option<Need> {{\n        match self {{");
    for (_, m, v) in &methods {
        let need = match m.permission.as_deref() {
            None => "None".to_owned(),
            Some(p) => match c.permissions.iter().find(|x| x.name == p || host_prefix(&x.name) == Some(p)) {
                Some(x) if host_prefix(&x.name).is_some() => format!("Some(Need::AnyHost(HostPermission::{}))", perm_variant(&x.name)),
                Some(x) => format!("Some(Need::Permission(Permission::{}))", perm_variant(&x.name)),
                None => format!("compile_error!(\"unknown permission `{p}`\")"),
            },
        };
        ln!(s, "            Method::{v} => {need},");
    }
    ln!(s, "        }}\n    }}\n}}\n");
    ln!(s, "/// Every permission in the contract. One written `<name>:<host>` carries the host.");
    ln!(s, "#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\npub enum Permission {{");
    for p in &c.permissions {
        ln!(s, "    /// `{}`: {}", p.name, p.doc);
        match host_prefix(&p.name) {
            Some(_) => ln!(s, "    {}(String),", perm_variant(&p.name)),
            None => ln!(s, "    {},", perm_variant(&p.name)),
        }
    }
    ln!(s, "}}\n");
    let hosted: Vec<&Permission> = c.permissions.iter().filter(|p| host_prefix(&p.name).is_some()).collect();
    ln!(s, "/// The permissions that carry a host, without one: what a method like `Http.Fetch` needs.");
    ln!(s, "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum HostPermission {{");
    for p in &hosted {
        ln!(s, "    {},", perm_variant(&p.name));
    }
    ln!(s, "}}\n");
    ln!(s, "impl HostPermission {{");
    ln!(s, "    /// Its prefix (`net`).\n    pub fn prefix(self) -> &'static str {{\n        match self {{");
    for p in &hosted {
        ln!(s, "            HostPermission::{} => {:?},", perm_variant(&p.name), host_prefix(&p.name).unwrap_or_default());
    }
    ln!(s, "        }}\n    }}\n\n    /// The permission for `host`.\n    pub fn with(self, host: String) -> Permission {{\n        match self {{");
    for p in &hosted {
        let v = perm_variant(&p.name);
        ln!(s, "            HostPermission::{v} => Permission::{v}(host),");
    }
    ln!(s, "        }}\n    }}\n}}\n");
    ln!(s, "impl Permission {{");
    ln!(s, "    /// What it allows, for the question the user is asked.");
    ln!(s, "    pub fn doc(&self) -> &'static str {{\n        match self {{");
    for p in &c.permissions {
        let pat = if host_prefix(&p.name).is_some() { "(_)" } else { "" };
        ln!(s, "            Permission::{}{pat} => {:?},", perm_variant(&p.name), rycast_control::names::rycast(&p.doc));
    }
    ln!(s, "        }}\n    }}\n");
    ln!(s, "    /// Whether a user plugin must ask before using it.");
    ln!(s, "    pub fn prompt(&self) -> bool {{\n        match self {{");
    for p in &c.permissions {
        let pat = if host_prefix(&p.name).is_some() { "(_)" } else { "" };
        ln!(s, "            Permission::{}{pat} => {},", perm_variant(&p.name), p.prompt);
    }
    ln!(s, "        }}\n    }}\n");
    ln!(s, "    /// The host-carrying kind it is, if it carries a host.");
    ln!(s, "    pub fn host_kind(&self) -> Option<HostPermission> {{\n        match self {{");
    for p in &hosted {
        let v = perm_variant(&p.name);
        ln!(s, "            Permission::{v}(_) => Some(HostPermission::{v}),");
    }
    ln!(s, "            _ => None,\n        }}\n    }}\n");
    ln!(s, "    /// The one written `text` (`clipboard.read`, `net:api.github.com`).");
    ln!(s, "    pub fn parse(text: &str) -> Option<Self> {{\n        match text {{");
    for p in c.permissions.iter().filter(|p| host_prefix(&p.name).is_none()) {
        ln!(s, "            {:?} => Some(Permission::{}),", p.name, perm_variant(&p.name));
    }
    ln!(s, "            // Its name in plugins and grants from before the app became Blood Type.\n            \"rycast\" => Some(Permission::Bloodtype),");
    ln!(s, "            _ => {{");
    ln!(s, "                let (prefix, host) = text.split_once(':').filter(|(_, h)| !h.is_empty())?;\n                match prefix {{");
    for p in &hosted {
        ln!(s, "                    {:?} => Some(Permission::{}(host.to_owned())),", host_prefix(&p.name).unwrap_or_default(), perm_variant(&p.name));
    }
    ln!(s, "                    _ => None,\n                }}\n            }}\n        }}\n    }}\n");
    ln!(s, "    pub(crate) fn write(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        match self {{");
    for p in &c.permissions {
        match host_prefix(&p.name) {
            Some(prefix) => ln!(s, "            Permission::{}(host) => write!(f, \"{prefix}:{{host}}\"),", perm_variant(&p.name)),
            None => ln!(s, "            Permission::{} => f.write_str({:?}),", perm_variant(&p.name), p.name),
        }
    }
    ln!(s, "        }}\n    }}\n}}");
    s
}

/// `plugins/bloodtype.d.ts`: every contract type as an ambient declaration, plus the host modules.
fn ambient(c: &Contract) -> String {
    let mut s = String::new();
    ln!(s, "// Blood Type plugin contract {}: TypeScript ambient declarations for Psychoscript JS plugins.", c.contract);
    ln!(s, "// {HEADER}");
    ln!(s, "// Type-check plugins with `tsc --noEmit -p plugins/tsconfig.json`.\n");
    for t in &c.types {
        if let Some(alias) = &t.alias {
            ln!(s, "/** {} */\ntype {} = {};\n", t.doc, t.name, alias);
            continue;
        }
        ln!(s, "/** {} */\ninterface {} {{", t.doc, t.name);
        for f in &t.fields {
            let q = if f.optional { "?" } else { "" };
            ln!(s, "    /** {} */\n    {}{q}: {};", f.doc, f.name, f.ty);
        }
        s.push_str("}\n\n");
    }
    for svc in &c.services {
        ln!(s, "/** {} `ctx.GetService(\"{}\")`. */\ninterface {}Service {{", svc.doc, svc.name, svc.name);
        for m in &svc.methods {
            let perm = m.permission.as_ref().map(|p| format!(" Needs `{p}` in `permissions`.")).unwrap_or_default();
            let generics = m.generics.as_ref().map(|g| format!("<{g}>")).unwrap_or_default();
            ln!(s, "    /** {}{perm} */\n    {}{generics}({}): {};", m.doc, m.name, m.params, m.returns);
        }
        s.push_str("}\n\n");
    }
    s.push_str(&rycast_control::plugins::declarations());
    s.push('\n');
    s.push_str("/** Every service, by the name `ctx.GetService` takes. */\ninterface Services {\n");
    for svc in &c.services {
        ln!(s, "    {0}: {0}Service;", svc.name);
    }
    s.push_str("}\n\n/** What a plugin's setup function receives. */\ninterface LauncherContext {\n");
    s.push_str("    /** The plugin's id. */\n    readonly id: string;\n");
    s.push_str("    /** The contract version the host implements, such as `\"0.1\"`. */\n    readonly contract: string;\n");
    s.push_str("    /** Returns a host service by name. A typo in the name is a type error. */\n    GetService<K extends keyof Services>(name: K): Services[K];\n");
    for k in &c.contributions {
        ln!(s, "    /** {} */\n    {}(spec: {}): void;", k.doc, k.name, k.spec);
    }
    s.push_str("}\n\n");
    s.push_str("/** What `defineLauncher` returns. Export it from the entry module. */\ninterface PluginDefinition {\n    readonly __kind: \"launcher\";\n}\n\n");
    s.push_str("/** `require(\"@bloodtype/plugin\")`. */\ninterface PluginLibrary {\n");
    s.push_str("    /** The contract version the host implements, such as `\"0.1\"`. */\n    readonly contract: string;\n");
    s.push_str("    /** Defines the plugin: `setup` runs once when it loads. Export the result from `init.js` (`module.exports = plugin.defineLauncher(...)`). */\n");
    s.push_str("    defineLauncher(setup: (ctx: LauncherContext) => void): PluginDefinition;\n}\n\n");
    s.push_str("/** Loads a host module (`@bloodtype/*`) or a local plugin module (`@self/*`, `./...`). */\n");
    s.push_str("declare function require(id: \"@bloodtype/plugin\"): PluginLibrary;\ndeclare function require(id: string): any;\n\n");
    s.push_str("declare var module: { exports: any };\ndeclare var exports: any;\n\n");
    s.push_str("/** Timers on the frame clock (Psychoscript's globals). */\n");
    s.push_str("declare function setTimeout(fn: () => void, ms?: number): number;\ndeclare function clearTimeout(id: number): void;\n");
    s.push_str("declare function setInterval(fn: () => void, ms?: number): number;\ndeclare function clearInterval(id: number): void;\n\n");
    s.push_str("declare module \"@bloodtype/plugin\" {\n    const plugin: PluginLibrary;\n    export = plugin;\n}\n\n");
    s.push_str("declare module \"@self/*\" {\n    const mod: any;\n    export = mod;\n}\n");
    s
}

/// `plugins/types/plugin.d.ts`: the `@bloodtype/plugin` module on its own, for editors that resolve
/// it by path.
fn stub(_: &Contract) -> String {
    let mut s = String::new();
    ln!(s, "// {HEADER}");
    s.push_str("// The host provides `@bloodtype/plugin`; this file gives TypeScript and VS Code its types.\n");
    s.push_str("// Contract types are ambient globals (see ../bloodtype.d.ts).\n\n");
    s.push_str("declare const plugin: PluginLibrary;\nexport = plugin;\n");
    s
}

fn schema(c: &Contract) -> String {
    let mut props = serde_json::Map::new();
    let mut required = Vec::new();
    for f in &c.manifest {
        let mut p = serde_json::Map::new();
        p.insert("type".into(), f.ty.clone().into());
        p.insert("description".into(), f.doc.clone().into());
        if let Some(pat) = &f.pattern {
            p.insert("pattern".into(), pat.clone().into());
        }
        if let Some(items) = &f.items {
            p.insert("items".into(), serde_json::json!({ "type": items }));
        }
        props.insert(f.name.clone(), p.into());
        if f.required {
            required.push(serde_json::Value::from(f.name.clone()));
        }
    }
    let v = serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$comment": HEADER,
        "title": "Blood Type plugin manifest (plugin.toml)",
        "type": "object",
        "additionalProperties": false,
        "required": required,
        "properties": props,
    });
    let mut out = serde_json::to_string_pretty(&v).unwrap_or_default();
    out.push('\n');
    out
}

fn docs(c: &Contract) -> String {
    let mut s = String::new();
    ln!(s, "# Plugin API reference\n\n<!-- {HEADER} -->\n\nContract **{}**. For a walkthrough, read [writing-a-plugin.md](writing-a-plugin.md).\n", c.contract);
    s.push_str("## Versioning\n\n");
    for r in &c.versioning {
        ln!(s, "- {r}");
    }
    s.push_str("\n## `plugin.toml`\n\n| Key | Type | Required | Description |\n|---|---|---|---|\n");
    for f in &c.manifest {
        ln!(s, "| `{}` | `{}` | {} | {} |", f.name, f.ty, if f.required { "yes" } else { "no" }, f.doc);
    }
    s.push_str("\n## Contributions\n\n| Method | Spec | Description |\n|---|---|---|\n");
    for k in &c.contributions {
        ln!(s, "| `ctx.{}(spec)` | [`{}`](#{}) | {} |", k.name, k.spec, k.spec.to_lowercase(), k.doc);
    }
    s.push_str("\n## Permissions\n\nList them in `plugin.toml` as `permissions = [\"clipboard.read\", \"net:api.github.com\"]`. A call to a service method whose permission the plugin doesn't list fails with `<Method> needs `<permission>` in plugin.toml's permissions`. Built-in plugins are granted what they list; for a user plugin, the first call that needs a prompting permission asks the user, and Settings can revoke it.\n\n| Permission | Grants | Asks the user |\n|---|---|---|\n");
    for p in &c.permissions {
        ln!(s, "| `{}` | {} | {} |", p.name, p.doc, if p.prompt { "yes" } else { "no" });
    }
    s.push_str("\n## Services\n\nGet one with `ctx.GetService(\"Name\")`.\n");
    for svc in &c.services {
        ln!(s, "\n### {}\n\n{}\n\n| Method | Returns | Permission | Description |\n|---|---|---|---|", svc.name, svc.doc);
        for m in &svc.methods {
            let perm = m.permission.as_deref().map(|p| format!("`{p}`")).unwrap_or_else(|| "none".into());
            ln!(s, "| `{}.{}({})` | `{}` | {perm} | {} |", svc.name, m.name, m.params, m.returns.replace('|', "\\|"), m.doc);
        }
    }
    s.push_str("\n## Blood Type commands\n\nWhat `BloodType.Run(command, args)` may send: Blood Type's own commands, the same ones `bloodtype <command>` and Quick AI's tools send (generated from `crates/rycast-control/src/table.rs`). Arguments and replies are typed in `plugins/bloodtype.d.ts` (`BloodType.Commands`); `docs/cli.md` spells each on the command line. A refused or failed command rejects with the reason.\n\n");
    s.push_str(&rycast_control::plugins::markdown());
    s.push_str("\n## Types\n");
    for t in &c.types {
        if let Some(alias) = &t.alias {
            ln!(s, "\n### {}\n\n{}\n\n```ts\ntype {} = {};\n```", t.name, t.doc, t.name, alias);
            continue;
        }
        ln!(s, "\n### {}\n\n{}\n\n| Field | Type | Description |\n|---|---|---|", t.name, t.doc);
        for f in &t.fields {
            let q = if f.optional { "?" } else { "" };
            ln!(s, "| `{}{q}` | `{}` | {} |", f.name, f.ty.replace('|', "\\|"), f.doc);
        }
    }
    s
}
