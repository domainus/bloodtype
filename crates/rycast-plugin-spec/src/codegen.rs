//! Generates the Luau module, the manifest JSON schema and the API docs from `contract.json`.

use serde::Deserialize;

#[derive(Deserialize)]
struct Contract {
    contract: String,
    versioning: Vec<String>,
    manifest: Vec<ManifestField>,
    types: Vec<TypeDef>,
    services: Vec<Service>,
    contributions: Vec<Contribution>,
}

#[derive(Deserialize)]
struct ManifestField {
    name: String,
    #[serde(rename = "type")]
    ty: String,
    required: bool,
    #[serde(default)]
    pattern: Option<String>,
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
        ("plugins/types/plugin.luau", luau(&c)),
        ("plugins/plugin.schema.json", schema(&c)),
        ("crates/rycast-plugin-spec/docs/api.md", docs(&c)),
    ])
}

fn luau(c: &Contract) -> String {
    let mut s = String::new();
    ln!(s, "--!strict\n-- {HEADER}\n-- Contract {}. Plugins load it as `require(\"@rycast/plugin\")`.\n", c.contract);
    for t in &c.types {
        ln!(s, "-- {}\nexport type {} = {{", t.doc, t.name);
        for f in &t.fields {
            ln!(s, "    -- {}\n    {}: {},", f.doc, f.name, f.ty);
        }
        s.push_str("}\n\n");
    }
    for svc in &c.services {
        ln!(s, "-- {}\nexport type {} = {{", svc.doc, svc.name);
        for m in &svc.methods {
            let params = if m.params.is_empty() { String::new() } else { format!(", {}", m.params) };
            ln!(s, "    -- {}\n    {}: (self: {}{params}) -> {},", m.doc, m.name, svc.name, m.returns);
        }
        s.push_str("}\n\n");
    }
    s.push_str("-- What a plugin's setup function receives.\nexport type Context = {\n");
    let overloads: Vec<String> =
        c.services.iter().map(|svc| format!("((self: Context, name: \"{0}\") -> {0})", svc.name)).collect();
    if !overloads.is_empty() {
        ln!(s, "    -- Returns a host service by name. A typo in the name is a type error.\n    GetService: {},", overloads.join(" & "));
    }
    for k in &c.contributions {
        ln!(s, "    -- {}\n    {}: (self: Context, spec: {}) -> (),", k.doc, k.name, k.spec);
    }
    s.push_str("}\n\n");
    s.push_str("-- A plugin definition, as `defineLauncher` returns it. Return it from the entry module.\n");
    s.push_str("export type Definition = {\n    kind: \"launcher\",\n    setup: (ctx: Context) -> (),\n}\n\n");
    ln!(s, "local plugin = {{}}\n\nplugin.contract = \"{}\"\n", c.contract);
    s.push_str("-- Defines a plugin. `setup` runs once when the plugin loads; everything it adds through `ctx`\n-- is withdrawn when the plugin unloads or reloads.\n");
    s.push_str("function plugin.defineLauncher(setup: (ctx: Context) -> ()): Definition\n    return { kind = \"launcher\", setup = setup }\nend\n\nreturn plugin\n");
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
        ln!(s, "| `ctx:{}(spec)` | [`{}`](#{}) | {} |", k.name, k.spec, k.spec.to_lowercase(), k.doc);
    }
    s.push_str("\n## Services\n\nGet one with `ctx:GetService(\"Name\")`.\n");
    for svc in &c.services {
        ln!(s, "\n### {}\n\n{}\n\n| Method | Returns | Description |\n|---|---|---|", svc.name, svc.doc);
        for m in &svc.methods {
            ln!(s, "| `{}:{}({})` | `{}` | {} |", svc.name, m.name, m.params, m.returns, m.doc);
        }
    }
    s.push_str("\n## Types\n");
    for t in &c.types {
        ln!(s, "\n### {}\n\n{}\n\n| Field | Type | Description |\n|---|---|---|", t.name, t.doc);
        for f in &t.fields {
            ln!(s, "| `{}` | `{}` | {} |", f.name, f.ty.replace('|', "\\|"), f.doc);
        }
    }
    s
}
