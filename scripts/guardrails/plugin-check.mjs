// Built-in Psychoscript JS plugins (plugins/<id>/) follow the contract's conventions, as
// opencode-rune's do:
//   - plugin.toml's `id` equals the folder name, `contract` is MAJOR.MINOR, and its entry exists;
//   - every .js module is CommonJS (`require` / `module.exports`), never ESM `import` / `export`;
//   - `require` names only `@bloodtype/<module>`, `@rune/<module>`, `@self/<path>` or `./<path>`
//     (what the runtime resolves).
// The generated declarations (plugins/bloodtype.d.ts, plugins/types/) are checked by tables-check.
import { existsSync } from "node:fs";
import { ROOT, Report, files, read } from "./lib.mjs";

const stripJs = (src) =>
  src
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:\\])\/\/.*$/gm, "$1");

export function pluginCheck() {
  const r = new Report("plugin-check (Psychoscript JS plugins)");
  const all = files();
  for (const m of all.filter((f) => /^plugins\/[^/]+\/plugin\.toml$/.test(f))) {
    const folder = m.split("/")[1];
    const toml = read(m);
    const id = toml.match(/^id\s*=\s*"([^"]*)"/m)?.[1];
    if (id !== folder) r.error(`${m}: id "${id}" differs from folder "${folder}"`);
    if (!/^contract\s*=\s*"\d+\.\d+"/m.test(toml)) r.error(`${m}: needs contract = "MAJOR.MINOR"`);
    const entry = toml.match(/^entry\s*=\s*"([^"]*)"/m)?.[1] ?? "init.js";
    if (!existsSync(`${ROOT}/plugins/${folder}/${entry}`)) r.error(`${m}: entry ${entry} does not exist`);
  }
  for (const f of all.filter((f) => /^plugins\/[^/]+\/.+\.(js|jsx|ts|tsx)$/.test(f) && !f.endsWith(".d.ts"))) {
    const code = stripJs(read(f));
    if (/^\s*(import\s[^(]|import\s*\{|export\s)/m.test(code)) r.error(`${f}: ESM import/export — built-in plugins are CommonJS (require / module.exports)`);
    for (const req of code.matchAll(/require\(\s*["'`]([^"'`]*)["'`]\s*\)/g)) {
      if (!/^(@(bloodtype|rune|self)\/|\.\.?\/)/.test(req[1])) r.error(`${f}: require("${req[1]}") — use @bloodtype/<module>, @rune/<module>, @self/<path> or ./<path>`);
    }
  }
  return r.finish();
}
