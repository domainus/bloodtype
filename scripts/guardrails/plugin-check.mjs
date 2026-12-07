// Built-in Luau plugins (plugins/<id>/) follow the contract's conventions:
//   - plugin.toml's `id` equals the folder name and `contract` is MAJOR.MINOR;
//   - every .luau file starts with `--!strict`;
//   - `require` only names `@rycast/<module>` or `@self/<path>` (what the runtime resolves);
//   - files in plugins/types/ are generated (tables-check verifies their content).
import { ROOT, Report, files, read } from "./lib.mjs";

export function pluginCheck() {
  const r = new Report("plugin-check (Luau plugins)");
  const all = files();
  const manifests = all.filter((f) => /^plugins\/[^/]+\/plugin\.toml$/.test(f));
  for (const m of manifests) {
    const folder = m.split("/")[1];
    const toml = read(m);
    const id = toml.match(/^id\s*=\s*"([^"]*)"/m)?.[1];
    if (id !== folder) r.error(`${m}: id "${id}" differs from folder "${folder}"`);
    if (!/^contract\s*=\s*"\d+\.\d+"/m.test(toml)) r.error(`${m}: needs contract = "MAJOR.MINOR"`);
  }
  for (const f of all.filter((f) => f.startsWith("plugins/") && f.endsWith(".luau"))) {
    const src = read(f);
    if (!src.startsWith("--!strict")) r.error(`${f}: first line must be --!strict`);
    if (f.startsWith("plugins/types/")) continue;
    for (const req of src.matchAll(/require\(\s*["'`]([^"'`]*)["'`]\s*\)/g)) {
      if (!/^@(rycast|self)\//.test(req[1])) r.error(`${f}: require("${req[1]}") — use @rycast/<module> or @self/<path>`);
    }
  }
  return r.finish();
}
