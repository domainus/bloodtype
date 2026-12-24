// The npm packages that can't live inside a bundle, because they look for files beside their own
// code: native modules, WebAssembly, templates. They go along as folders, for the Bun way only.
import { cpSync, existsSync, mkdirSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { filesUnder } from "./manifest";
import type { Report } from "./diagnostics";

const BESIDE = /\b__dirname\b|\b__filename\b|\bimport\.meta\.(url|dir|dirname|filename)\b|\.node["'`]|\bcreateRequire\b/;
/** These get the runtime's own React or Raycast, which only the bundle has. */
const OURS = /["'](react|@raycast\/(api|utils))(\/[\w-]+)?["']/;

const readJson = (file: string): any => { try { return JSON.parse(readFileSync(file, "utf8")); } catch { return {}; } };

/** Of the packages a bundle took in, with their files' text, those that must stay folders. */
export function standalone(packages: Map<string, string[]>): string[] {
  return [...packages].filter(([, files]) => files.some((f) => BESIDE.test(f)) && !files.some((f) => OURS.test(f))).map(([name]) => name).sort();
}

/** `name` as a file in `from` would find it. */
function locate(name: string, from: string, root: string): string | undefined {
  for (let at = from; ; at = dirname(at)) {
    const dir = join(at, "node_modules", name);
    if (existsSync(join(dir, "package.json"))) return dir;
    if (at === root || at === dirname(at)) return undefined;
  }
}

/** The folders `names` need, their dependencies' among them, by their path from `root`. */
export function folders(names: string[], root: string, report: Report): string[] {
  const found = new Set<string>();
  const visit = (name: string, from: string) => {
    const dir = locate(name, from, root);
    if (!dir) return; // Optional, or for another system.
    const at = relative(root, dir);
    if (found.has(at)) return;
    found.add(at);
    const pkg = readJson(join(dir, "package.json"));
    for (const dep of Object.keys({ ...pkg.dependencies, ...pkg.optionalDependencies, ...pkg.peerDependencies })) visit(dep, dir);
    // Nothing runs an install script, so a package that compiles or downloads its module has none.
    if ((pkg.gypfile || pkg.scripts?.install || existsSync(join(dir, "binding.gyp"))) && !filesUnder(dir).some((f) => f.endsWith(".node"))) {
      report.warn(`The package "${name}" makes native code by a script when it is installed, which Blood Type doesn't run: what needs it won't work`);
    }
  };
  for (const name of names) visit(name, root);
  // A folder inside another one comes with it.
  return [...found].filter((at) => ![...found].some((o) => o !== at && at.startsWith(o + "/"))).sort();
}

export function copyFolders(list: string[], from: string, to: string): void {
  for (const at of list) {
    mkdirSync(dirname(join(to, at)), { recursive: true });
    cpSync(realpathSync(join(from, at)), join(to, at), { recursive: true, dereference: true });
  }
}
