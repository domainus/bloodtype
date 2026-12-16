// Every outside open goes through apps/desktop/src/shell/opens.rs, so a run that only looks at the
// app (--snap, --script, --video, `rycast preview`, RYCAST_OPENS) records it instead of opening the
// person's browser, Finder or apps. The same rule is in clippy.toml (`disallowed-methods`); this
// check runs it without compiling. After anomalyco/opencode packages/desktop
// `scripts/guardrails/external-open.mjs`.
// Flags, outside the door: `.open_url(`, `.open_path(`, `.reveal_path(` method calls, Rune's free
// `open_path` / `reveal_path`, and `process::open` (Rycast's `open` / `xdg-open`). Comments and string
// literals are skipped. rycast-os may call its own `process::open` below the app (allowed sites
// carry `#[allow(clippy::disallowed_methods)]` with a reason).
import { Report, files, read, stripRust } from "./lib.mjs";

const DOOR = "apps/desktop/src/shell/opens.rs";
const PATTERNS = [
  { re: /\.\s*(open_url|open_path|reveal_path)\s*\(/g, what: (m) => `.${m[1]}(` },
  { re: /\brune::(open_path|reveal_path)\b/g, what: (m) => `rune::${m[1]}` },
  { re: /\bprocess::open\b/g, what: () => "process::open" },
];

export function externalOpenCheck() {
  const r = new Report("external-open");
  for (const f of files().filter((f) => f.endsWith(".rs") && /^(apps|features)\//.test(f))) {
    if (f === DOOR) continue;
    const lines = stripRust(read(f)).split("\n");
    lines.forEach((line, i) => {
      for (const p of PATTERNS) {
        for (const m of line.matchAll(p.re)) r.error(`${f}:${i + 1}: ${p.what(m)} opens something directly: go through crate::shell::opens (or the settings host's show_folder)`);
      }
    });
  }
  return r.finish();
}
