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
    fields: Vec<Field>,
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
    params: String,
    returns: String,
    doc: String,
    #[serde(default)]
    permission: Option<String>,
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
        ("plugins/rycast.d.ts", ambient(&c)),
        ("plugins/types/plugin.d.ts", stub(&c)),
        ("plugins/plugin.schema.json", schema(&c)),
        ("crates/rycast-plugin-spec/docs/api.md", docs(&c)),
    ])
}

/// `plugins/rycast.d.ts`: every contract type as an ambient declaration, plus the host modules.
fn ambient(c: &Contract) -> String {
    let mut s = String::new();
    ln!(s, "// Rycast plugin contract {}: TypeScript ambient declarations for Psychoscript JS plugins.", c.contract);
    ln!(s, "// {HEADER}");
    ln!(s, "// Type-check plugins with `tsc --noEmit -p plugins/tsconfig.json`.\n");
    for t in &c.types {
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
            ln!(s, "    /** {}{perm} */\n    {}({}): {};", m.doc, m.name, m.params, m.returns);
        }
        s.push_str("}\n\n");
    }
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
    s.push_str("/** `require(\"@rycast/plugin\")`. */\ninterface PluginLibrary {\n");
    s.push_str("    /** The contract version the host implements, such as `\"0.1\"`. */\n    readonly contract: string;\n");
    s.push_str("    /** Defines the plugin: `setup` runs once when it loads. Export the result from `init.js` (`module.exports = plugin.defineLauncher(...)`). */\n");
    s.push_str("    defineLauncher(setup: (ctx: LauncherContext) => void): PluginDefinition;\n}\n\n");
    s.push_str("/** Loads a host module (`@rycast/*`) or a local plugin module (`@self/*`, `./...`). */\n");
    s.push_str("declare function require(id: \"@rycast/plugin\"): PluginLibrary;\ndeclare function require(id: string): any;\n\n");
    s.push_str("declare var module: { exports: any };\ndeclare var exports: any;\n\n");
    s.push_str("declare module \"@rycast/plugin\" {\n    const plugin: PluginLibrary;\n    export = plugin;\n}\n\n");
    s.push_str("declare module \"@self/*\" {\n    const mod: any;\n    export = mod;\n}\n");
    s
}

/// `plugins/types/plugin.d.ts`: the `@rycast/plugin` module on its own, for editors that resolve
/// it by path.
fn stub(_: &Contract) -> String {
    let mut s = String::new();
    ln!(s, "// {HEADER}");
    s.push_str("// The host provides `@rycast/plugin`; this file gives TypeScript and VS Code its types.\n");
    s.push_str("// Contract types are ambient globals (see ../rycast.d.ts).\n\n");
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
        "title": "Rycast plugin manifest (plugin.toml)",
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
    s.push_str("\n## Permissions\n\nList them in `plugin.toml` as `permissions = [\"clipboard.read\", \"net:api.github.com\"]`. A service whose permissions the plugin doesn't list is never handed to it (`GetService` returns `undefined`). Built-in plugins are granted what they list; for a user plugin, the first call that needs a prompting permission asks the user, and Settings can revoke it.\n\n| Permission | Grants | Asks the user |\n|---|---|---|\n");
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
    s.push_str("\n## Types\n");
    for t in &c.types {
        ln!(s, "\n### {}\n\n{}\n\n| Field | Type | Description |\n|---|---|---|", t.name, t.doc);
        for f in &t.fields {
            let q = if f.optional { "?" } else { "" };
            ln!(s, "| `{}{q}` | `{}` | {} |", f.name, f.ty.replace('|', "\\|"), f.doc);
        }
    }
    s
}
