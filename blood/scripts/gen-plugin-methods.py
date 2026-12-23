#!/usr/bin/env python3
"""Writes libs/plugins/method.blood from the plugin contract, the one the Rust app also reads:
every service method as an enum, with its service, name, whether it answers at once and the
permission it needs."""
import json
import pathlib

root = pathlib.Path(__file__).resolve().parent.parent
contract = json.loads((root / "../crates/rycast-plugin-spec/contract.json").read_text())
rows = [
    (s["name"], m["name"], bool(m.get("sync")), m.get("permission"))
    for s in contract["services"] for m in s["methods"]
]
hosts = {p["name"].split(":")[0] for p in contract["permissions"] if ":" in p["name"]}
need = lambda p: ".None" if p is None else f'.Some("{p}:<host>")' if p in hosts else f'.Some("{p}")'
arms = lambda f: "\n".join(f"        .{s}{n} => {f(s, n, y, p)}" for s, n, y, p in rows)
names = "\n".join(f"    {s}{n}" for s, n, *_ in rows)
every = "\n".join(f"    .{s}{n}" for s, n, *_ in rows)
docs = "\n".join(
    f"        \"{p['name'].split('<')[0]}\" => .Some(Permission {{ doc: {json.dumps(p['doc'], ensure_ascii=False)}, asks: {str(p['prompt']).lower()} }})"
    for p in contract["permissions"]
)
(root / "libs/plugins/method.blood").write_text(f'''/// Every service method of the plugin contract. Written by scripts/gen-plugin-methods.py from
/// contract.json: don't edit it by hand.
namespace bloodtype.plugins

pub const CONTRACT: str = "{contract['contract']}"

@derive(Copy, Eq, Hash, Show)
pub enum Method {{
{names}
}}

pub const METHODS: [Method; {len(rows)}] = [
{every}
]

pub fn Method.service(m: Method) -> str {{
    match m {{
{arms(lambda s, n, y, p: f'"{s}"')}
    }}
}}

pub fn Method.name(m: Method) -> str {{
    match m {{
{arms(lambda s, n, y, p: f'"{n}"')}
    }}
}}

/// The permission it needs, as `plugin.toml` writes it (`net:<host>` for whichever host is called).
pub fn Method.need(m: Method) -> Option<str> {{
    match m {{
{arms(lambda s, n, y, p: need(p))}
    }}
}}

/// What a permission allows, and whether a plugin of the user's own must ask first.
pub struct Permission {{ pub doc: str, pub asks: bool }}

/// By its name, a host's or folder's without it (`net:`).
pub fn permission(name: str) -> Option<Permission> {{
    let kind: str = try {{ "${{name.split_once(":")?.before}}:" }} catch {{ std.NotFound {{ .. }} => name.clone() }}
    match kind {{
{docs}
        _ => .None
    }}
}}
''')
