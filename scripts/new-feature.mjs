// Scaffolds a plugin or feature crate. Run through scripts/new-feature.sh.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";

const ROOT = execFileSync("git", ["rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();
const [kind, id, ...titleWords] = process.argv.slice(2);
const fail = (msg) => { console.error(`new-feature: ${msg}`); process.exit(1); };

if (!["plugin", "feature"].includes(kind) || !id) fail("usage: scripts/new-feature.sh plugin|feature <id> [Title]");
if (!/^[a-z][a-z0-9]*(-[a-z0-9]+)*$/.test(id) || id.length > 64) fail(`"${id}" is not lowercase kebab-case (max 64)`);
const words = id.split("-");
const title = titleWords.join(" ") || words.map((w) => w[0].toUpperCase() + w.slice(1)).join(" ");
const snake = words.join("_");
const pascal = words.map((w) => w[0].toUpperCase() + w.slice(1)).join("");
const upper = snake.toUpperCase();
const write = (rel, text) => {
  const path = `${ROOT}/${rel}`;
  if (existsSync(path)) fail(`${rel} already exists`);
  mkdirSync(path.replace(/\/[^/]*$/, ""), { recursive: true });
  writeFileSync(path, text);
  console.log(`created ${rel}`);
};
const edit = (rel, fn) => {
  const path = `${ROOT}/${rel}`;
  const before = readFileSync(path, "utf8");
  const after = fn(before);
  if (after === before) fail(`could not wire ${rel}: its anchor moved`);
  writeFileSync(path, after);
  console.log(`edited  ${rel}`);
};

if (kind === "plugin") {
  write(`plugins/${id}/plugin.toml`, `#:schema ../plugin.schema.json
id = "${id}"
name = "${title}"
version = "0.1.0"
contract = "0.4"
description = "${title}"
entry = "init.js"
`);
  write(`plugins/${id}/init.js`, `// ${title}.

const plugin = require("@bloodtype/plugin");

module.exports = plugin.defineLauncher((ctx) => {
    const Log = ctx.GetService("Log");

    ctx.AddCommand({
        id: "open",
        title: "${title}",
        run() {
            Log.Info("${title} ran");
        },
    });
});
`);
  console.log(`\nRun it: scripts/dev-fast.sh (debug builds load plugins/ from disk; "Reload Plugins" picks up edits).`);
} else {
  write(`features/${id}/Cargo.toml`, `[package]
name = "rycast-feature-${id}"
version = "0.0.1"
description = "${title}"
edition.workspace = true
license.workspace = true
publish = false

[dependencies]
rune.workspace = true
rycast-kernel = { path = "../../crates/rycast-kernel" }
rycast-ui = { path = "../../crates/rycast-ui" }

[lints]
workspace = true
`);
  write(`features/${id}/src/lib.rs`, `//! ${title}.
//!
//! Domain logic and UI live here; \`apps/desktop/src/surfaces/${snake}.rs\` is the thin adapter
//! that implements [\`${pascal}Host\`] for the app and registers the feature with the kernel.

#![forbid(unsafe_code)]

/// The feature's state. Everything with modes or phases lives in [\`${pascal}Phase\`].
#[derive(Default)]
pub struct ${pascal}State {
    pub phase: ${pascal}Phase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ${pascal}Phase {
    #[default]
    Idle,
}

#[derive(Clone, Copy, Debug)]
pub enum ${pascal}Event {}

/// What the caller does after a transition. [\`step\`] performs no I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ${pascal}Effect {}

/// The feature's one transition function.
pub fn step(state: &mut ${pascal}State, event: ${pascal}Event) -> Vec<${pascal}Effect> {
    let _ = state;
    match event {}
}

/// What the feature needs from its host. Object-safe: take \`&mut dyn ${pascal}Host\`.
pub trait ${pascal}Host {
    fn ${snake}(&self) -> &${pascal}State;
    fn ${snake}_mut(&mut self) -> &mut ${pascal}State;
}
`);
  write(`apps/desktop/src/surfaces/${snake}.rs`, `//! Desktop adapter for \`rycast-feature-${id}\`: its kernel slot and host impl.

use rycast_feature_${snake}::{${pascal}Host, ${pascal}State};
use rycast_kernel::{Feature, KernelBuilder, Slot};

use crate::App;

static ${upper}: Slot<${pascal}State> = Slot::new();

pub struct ${pascal}Feature;

impl Feature<App> for ${pascal}Feature {
    fn id(&self) -> &'static str {
        "${id}"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&${upper});
    }
}

impl ${pascal}Host for App {
    fn ${snake}(&self) -> &${pascal}State {
        self.kernel.slots.get(&${upper})
    }

    fn ${snake}_mut(&mut self) -> &mut ${pascal}State {
        self.kernel.slots.get_mut(&${upper})
    }
}
`);
  const surfaces = "apps/desktop/src/surfaces/mod.rs";
  if (!existsSync(`${ROOT}/${surfaces}`)) {
    write(surfaces, "//! Desktop adapters for `features/*` crates, one file each.\n");
    edit("apps/desktop/src/lib.rs", (s) => s.replace("mod shell;\n", "mod shell;\nmod surfaces;\n"));
  }
  edit(surfaces, (s) => `${s}\npub mod ${snake};\n`.replace(/\n\n+pub mod/g, "\n\npub mod").replace(/(pub mod [^\n]+\n)\n(pub mod)/g, "$1$2"));
  edit("Cargo.toml", (s) => s.replace(/(members = \[\n(?:    "[^"]+",\n)*?)(    "crates\/)/, `$1    "features/${id}",\n$2`));
  edit("apps/desktop/Cargo.toml", (s) => s.replace("rycast-kernel = {", `rycast-feature-${id} = { path = "../../features/${id}" }\nrycast-kernel = {`));
  edit("apps/desktop/src/kernel.rs", (s) => s.replace("    b.build()", `    b.with_feature(&crate::surfaces::${snake}::${pascal}Feature);\n    b.build()`));
  console.log(`\nAdd features/${id} to ARCHITECTURE.md's Tier 2 table, then: cargo check -p rycast-desktop && scripts/guardrails.sh`);
}
