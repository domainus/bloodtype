// Workspace architecture guardrails (ARCHITECTURE.md §4). Rules:
//   1. Strict downward layers: crates/* never depend on features/* or apps/*; features/* never on apps/*.
//   2. Zero cross-feature dependencies under features/* (talk through rycast-kernel or a plugin).
//  2b. Core-crate isolation: headless crates stay headless (see CORE_ISOLATION).
//   3. Every workspace crate's lib.rs / main.rs declares #![forbid(unsafe_code)] (FFI allowlist below).
//   4. apps/desktop/src/ root holds <= 10 .rs files; domains live in folders.
//   5. `pub struct App` in apps/desktop/src/app.rs has <= APP_FIELD_CEILING fields (only goes down).
//   6. No automated tests (#[test], #[cfg(test)], tests.rs, *_tests.rs, tests/): see AGENTS.md.
//   7. Every .rs file in apps/, crates/, features/ is <= 800 lines.
//   8. Zero `use crate::*;` wildcards in apps/desktop/src/.
//   9. features/<id> is named rycast-feature-<id>; every {apps,crates,features}/*/Cargo.toml is a
//      workspace member; every anomalyco/rune dependency and patch pins the same rev.
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { ROOT, Report, files, read, stripRust } from "./lib.mjs";

const APP_FIELD_CEILING = 6;
const MAX_LINES = 800;
const ROOT_RS_MAX = 10;
// Crates allowed to use unsafe (OS FFI). Each entry needs a reason.
const UNSAFE_ALLOW = new Set([
  // Every OS engine (AppKit, Accessibility, CGEvent taps) lives here, so nothing else needs unsafe.
  "rycast-os",
]);
// Crate -> crates it must never reach, directly or transitively. "rune*" matches any rune crate.
const CORE_ISOLATION = {
  "rycast-search": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime"],
  "rycast-platform": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime"],
  "rycast-plugin-spec": ["rune*", "psychoscript"],
  // Headless data crates: no GUI, no JS, no app layers.
  "rycast-store": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime"],
  "rycast-catalog": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime"],
  // The control protocol and CLI: the `rycast` binary links it before any window exists.
  "rycast-control": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime", "rycast-catalog", "rycast-os", "rycast-store"],
  // Quick AI without the UI: talks to the OpenCode service; the desktop wires it to the launcher.
  "rycast-ai": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime", "rycast-catalog", "rycast-os", "rycast-control"],
  // The calculator: pure, no clock, disk or network; plugins hand it data, the desktop the clock.
  "rycast-calc": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime", "rycast-catalog", "rycast-os", "rycast-store", "rycast-control", "rycast-platform"],
  // OS engines: below the app, independent of Rune (the desktop adapts them).
  "rycast-os": ["rune*", "psychoscript", "rycast-ui", "rycast-kernel", "rycast-plugin-runtime"],
  // App-independent: Rune and Psychoscript yes, the app's own UI and kernel no.
  "rycast-plugin-runtime": ["rycast-ui", "rycast-kernel"],
  "rycast-ui": ["rycast-kernel", "rycast-plugin-runtime", "rune-psychoscript"],
  "rycast-kernel": ["rycast-ui", "rycast-plugin-runtime", "rune-psychoscript"],
};

const tier = (manifestPath) => {
  const rel = manifestPath.slice(ROOT.length + 1);
  return rel.split("/")[0]; // apps | crates | features
};

export function archCheck() {
  const r = new Report("arch-check");
  const all = files();
  const rs = all.filter((f) => f.endsWith(".rs") && /^(apps|crates|features)\//.test(f));

  // Rules 1, 2, 2b: from the resolved graph.
  const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--all-features", "--locked"], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 }));
  const byId = new Map(meta.packages.map((p) => [p.id, p]));
  const members = new Set(meta.workspace_members);
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const deps = (id) => (nodes.get(id)?.deps ?? []).filter((d) => d.dep_kinds.some((k) => k.kind !== "dev")).map((d) => d.pkg);
  const closure = (id) => {
    const seen = new Set();
    const stack = [...deps(id)];
    while (stack.length) {
      const d = stack.pop();
      if (seen.has(d)) continue;
      seen.add(d);
      stack.push(...deps(d));
    }
    return seen;
  };
  for (const id of members) {
    const pkg = byId.get(id);
    const t = tier(pkg.manifest_path);
    for (const d of closure(id)) {
      const dp = byId.get(d);
      if (!members.has(d)) {
        continue;
      }
      const dt = tier(dp.manifest_path);
      if (t === "crates" && (dt === "features" || dt === "apps")) r.error(`rule 1: ${pkg.name} (crates) reaches ${dp.name} (${dt})`);
      if (t === "features" && dt === "apps") r.error(`rule 1: ${pkg.name} (features) reaches ${dp.name} (apps)`);
      if (t === "features" && dt === "features") r.error(`rule 2: ${pkg.name} reaches sibling feature ${dp.name}`);
    }
    const banned = CORE_ISOLATION[pkg.name];
    if (banned) {
      for (const d of closure(id)) {
        const name = byId.get(d).name;
        if (banned.some((b) => (b.endsWith("*") ? name.startsWith(b.slice(0, -1)) : name === b))) r.error(`rule 2b: ${pkg.name} reaches ${name}`);
      }
    }
  }

  // Rule 3: forbid(unsafe_code) in every workspace crate root.
  for (const id of members) {
    const pkg = byId.get(id);
    const dir = pkg.manifest_path.replace(/\/Cargo\.toml$/, "").slice(ROOT.length + 1);
    if (UNSAFE_ALLOW.has(pkg.name)) continue;
    for (const root of ["src/lib.rs", "src/main.rs"]) {
      const rel = `${dir}/${root}`;
      if (!existsSync(`${ROOT}/${rel}`)) continue;
      if (root === "src/main.rs" && existsSync(`${ROOT}/${dir}/src/lib.rs`)) continue;
      if (!/#!\[forbid\(unsafe_code\)\]/.test(stripRust(read(rel)))) r.error(`rule 3: ${rel} lacks #![forbid(unsafe_code)]`);
    }
  }

  // Rule 4: apps/desktop/src root breadth.
  const rootRs = rs.filter((f) => /^apps\/desktop\/src\/[^/]+\.rs$/.test(f));
  if (rootRs.length > ROOT_RS_MAX) r.error(`rule 4: apps/desktop/src/ has ${rootRs.length} root .rs files (max ${ROOT_RS_MAX}): move domains into folders`);

  // Rule 5: App field ceiling.
  const appSrc = stripRust(read("apps/desktop/src/app.rs"));
  const m = appSrc.match(/pub struct App\s*\{([\s\S]*?)\n\}/);
  if (!m) r.error("rule 5: no `pub struct App { ... }` in apps/desktop/src/app.rs");
  else {
    const fields = m[1].split("\n").filter((l) => /^\s*(pub(\([^)]*\))?\s+)?[a-z_][a-z0-9_]*\s*:/.test(l)).length;
    if (fields > APP_FIELD_CEILING) r.error(`rule 5: App has ${fields} fields (ceiling ${APP_FIELD_CEILING}): put feature state in rycast_kernel::StateSlots`);
  }

  for (const f of rs) {
    const src = read(f);
    const code = stripRust(src);
    // Rule 6: no tests.
    if (/#\[test\]|#\[cfg\([^\]]*\btest\b/.test(code) || /(^|\/)(tests\.rs|[^/]*_tests?\.rs)$|(^|\/)tests\//.test(f)) r.error(`rule 6: ${f} holds tests (AGENTS.md: no tests)`);
    // Rule 7: line cap.
    const lines = src.split("\n").length - (src.endsWith("\n") ? 1 : 0);
    if (lines > MAX_LINES) r.error(`rule 7: ${f} has ${lines} lines (max ${MAX_LINES}): split it`);
    // Rule 8: no crate-root wildcards in the desktop app.
    if (f.startsWith("apps/desktop/src/") && /\buse\s+crate::\*\s*;/.test(code)) r.error(`rule 8: ${f} uses \`use crate::*;\``);
  }
  for (const f of all) if (/^(apps|crates|features)\/.*\/tests\//.test(f)) r.error(`rule 6: ${f} is under a tests/ folder`);

  // Rule 9: naming, membership, single rune rev.
  const memberDirs = new Set([...members].map((id) => byId.get(id).manifest_path.slice(ROOT.length + 1).replace(/\/Cargo\.toml$/, "")));
  for (const f of all.filter((f) => /^(apps|crates|features)\/[^/]+\/Cargo\.toml$/.test(f))) {
    const dir = f.replace(/\/Cargo\.toml$/, "");
    if (!memberDirs.has(dir)) r.error(`rule 9: ${dir} is not in the root Cargo.toml's workspace members`);
  }
  for (const id of members) {
    const pkg = byId.get(id);
    const dir = pkg.manifest_path.slice(ROOT.length + 1).replace(/\/Cargo\.toml$/, "");
    const fm = dir.match(/^features\/([^/]+)$/);
    if (fm && pkg.name !== `rycast-feature-${fm[1]}`) r.error(`rule 9: ${dir} must be named rycast-feature-${fm[1]} (is ${pkg.name})`);
  }
  const revs = new Set([...read("Cargo.toml").matchAll(/anomalyco\/rune"\s*,\s*rev\s*=\s*"([0-9a-f]+)"/g)].map((x) => x[1]));
  if (revs.size !== 1) r.error(`rule 9: anomalyco/rune is pinned at ${revs.size} revs in Cargo.toml (${[...revs].join(", ")}): keep one`);

  return r.finish();
}
