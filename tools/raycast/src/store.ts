// What the Raycast Store plugin (plugins/raycast-store) has done outside its sandbox: fetches an
// extension's source, builds it, and puts the result among the user's plugins.
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { build, MARK, write, type Way } from "./build";
import { meaning } from "./contract";
import { BuildError } from "./diagnostics";
import { filesUnder, kebab } from "./manifest";
import { buildSwift } from "./swift";

const SOURCE = "raycast/extensions";
const MOST_FILES = 1500, MOST_BYTES = 60_000_000, AT_ONCE = 8;
/** Folders and files a build has no use for, and settings files that could change how Bun runs. */
const SKIPPED = /^(metadata|media|\.github|\.vscode|node_modules)\/|\.(test|spec)\.[jt]sx?$|(^|\/)(bunfig\.toml|\.npmrc|\.env[^/]*|\.gitignore)$|\.md$/i;
/** Packages the translator has its own version of. */
const OURS = ["@raycast/api", "@raycast/utils", "react", "react-dom"];

/** The error of an extension that can't be translated: trying again won't help. */
export const UNFIT = "This extension needs something Blood Type doesn't have";

export interface Wanted { path: string; commit: string }
/** What `process` means for an extension that runs in Bun, for the question before the install. */
export const OUTSIDE = "Run outside Blood Type's sandbox, as a program on this computer that can read and change all your files, use the network and start other programs";

export interface Prepared { id: string; title: string; way: Way; commands: string[]; permissions: { name: string; about: string }[]; warnings: string[] }
export type Get = (url: string) => Promise<Response>;

/** Something the user can read, with the reasons under it. */
export class StoreError extends Error {
  constructor(message: string, readonly reasons: string[] = []) { super(message); }
}

/** The plugin id of the extension in `extensions/<folder>`, kept apart from built-in plugins' ids. */
export function idOf(path: string): string { return `raycast-${kebab(basename(path))}`; }

/** Asks again, twice, when GitHub says it is busy. */
const web: Get = async (url) => {
  for (let tries = 0; ; tries++) {
    const r = await fetch(url, { headers: { "User-Agent": "BloodType" }, signal: AbortSignal.timeout(60_000) });
    if (tries === 2 || (r.status !== 429 && r.status < 500)) return r;
    await Bun.sleep(1000 * Math.min(Number(r.headers.get("retry-after")) || 2 ** (tries + 1), 20));
  }
};

/** What stopped a build, told for someone who only wanted the extension: one line for each kind of thing. */
export function told(messages: string[]): string[] {
  const modules = new Set<string>(), names = new Set<string>(), native = new Set<string>(), rest: string[] = [];
  for (const m of messages) {
    const module = /imports "(?:node:)?([^"/]+)[^"]*", which/.exec(m), name = /"([^"]+)" from (?:@raycast\/\w+|Node's \S+) isn't supported/.exec(m) || /Import "([^"]+)" will always be undefined/.exec(m), code = /"(swift|rust):[^"]*" is native code/.exec(m);
    if (module) modules.add(module[1]);
    else if (name) names.add(name[1]);
    else if (code) native.add(code[1] === "swift" ? "Swift" : "Rust");
    else rest.push(m.length > 160 ? `${m.slice(0, 159)}…` : m);
  }
  const list = (all: Set<string>) => { const a = [...all].sort(); return a.length > 5 ? `${a.slice(0, 4).join(", ")} and ${a.length - 4} more` : a.join(", "); };
  if ([...names].some((n) => /^(OAuth|OAuthService|getAccessToken|withAccessToken)$/.test(n))) {
    rest.unshift("It signs in in a way Blood Type doesn't have");
    for (const n of ["OAuth", "OAuthService", "getAccessToken", "withAccessToken"]) names.delete(n);
  }
  if (native.size) rest.unshift(`Part of it is native code (${list(native)})`);
  if (modules.size) rest.push(`It uses parts of Node that Blood Type doesn't have: ${list(modules)}`);
  if (names.size) rest.push(`It uses functions that Blood Type doesn't have: ${list(names)}`);
  return rest;
}

/** Downloads the extension's folder, as it was at the commit the store published, into `to`. */
export async function download(wanted: Wanted, to: string, get: Get = web): Promise<void> {
  const path = wanted.path.replace(/\/+$/, "");
  if (!/^extensions\/[A-Za-z0-9][A-Za-z0-9._-]*$/.test(path)) throw new StoreError(`"${wanted.path}" isn't an extension's folder`);
  if (!/^[0-9a-f]{40}$/.test(wanted.commit)) throw new StoreError(`"${wanted.commit}" isn't a commit`);
  const listed = await get(`https://api.github.com/repos/${SOURCE}/git/trees/${wanted.commit}:${encodeURIComponent(path)}?recursive=1`);
  if (listed.status === 403 || listed.status === 429) throw new StoreError("GitHub is busy", ["It allows 60 requests an hour without signing in. Try again later."]);
  if (!listed.ok) throw new StoreError("The extension's source isn't on GitHub", [`github.com/${SOURCE} answered ${listed.status}`]);
  const { tree, truncated } = await listed.json() as { tree: { path: string; mode: string; type: string; size?: number }[]; truncated: boolean };
  // 120000 is a symbolic link, which could point out of the folder.
  const files = tree.filter((f) => f.type === "blob" && f.mode !== "120000" && !SKIPPED.test(f.path));
  if (files.some((f) => f.path.startsWith("/") || f.path.split("/").includes(".."))) throw new StoreError("The extension's source has a file outside its folder");
  if (truncated || files.length > MOST_FILES || files.reduce((n, f) => n + (f.size || 0), 0) > MOST_BYTES) throw new StoreError("The extension is too large to build here");
  const queue = files.slice();
  const worker = async () => {
    for (let f = queue.shift(); f; f = queue.shift()) {
      const url = `https://raw.githubusercontent.com/${SOURCE}/${wanted.commit}/${path}/${f.path.split("/").map(encodeURIComponent).join("/")}`;
      const got = await get(url);
      if (!got.ok) throw new StoreError(`Couldn't download ${f.path}`, [`GitHub answered ${got.status}`]);
      const file = join(to, f.path);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, Buffer.from(await got.arrayBuffer()));
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, worker));
}

/** Packages the source imports that came to the author with another one, or a tool, at the versions the lock file has. */
export function strays(dir: string): Record<string, string> {
  let lock: any;
  try { lock = JSON.parse(readFileSync(join(dir, "package-lock.json"), "utf8")).packages || {}; } catch { return {}; }
  const found: Record<string, string> = {};
  for (const file of filesUnder(join(dir, "src")).filter((f) => /\.[jt]sx?$/.test(f))) {
    let imports: { path: string }[] = [];
    try { imports = new Bun.Transpiler({ loader: "tsx" }).scanImports(readFileSync(join(dir, "src", file), "utf8")); } catch { /* The build says what is wrong with it. */ }
    for (const { path } of imports) {
      const name = /^(@[^/]+\/)?[^/.@][^/]*/.exec(path)?.[0], version = name && lock[`node_modules/${name}`]?.version;
      if (version) found[name] = version;
    }
  }
  return found;
}

/** Installs the npm packages the extension brings, without running any of their scripts. */
export async function packages(dir: string): Promise<void> {
  const file = join(dir, "package.json");
  if (!existsSync(file)) return;
  let pkg: any;
  try { pkg = JSON.parse(readFileSync(file, "utf8")); } catch { return; } // The build says what is wrong with it.
  for (const name of OURS) if (pkg.dependencies) delete pkg.dependencies[name];
  for (const [name, version] of Object.entries(strays(dir))) if (!OURS.includes(name)) (pkg.dependencies ||= {})[name] ??= version;
  delete pkg.devDependencies;
  delete pkg.scripts;
  writeFileSync(file, JSON.stringify(pkg, null, 2));
  if (!Object.keys(pkg.dependencies || {}).length) return;
  const run = Bun.spawn([process.execPath, "install", "--ignore-scripts", "--omit", "dev", "--no-progress", "--no-summary"], { cwd: dir, stdout: "ignore", stderr: "pipe" });
  const said = await new Response(run.stderr).text();
  if (await run.exited) throw new StoreError("Its npm packages couldn't be installed", said.trim().split("\n").filter((l) => /error/i.test(l)).slice(-3));
}

/** Fetches and builds an extension into `out`, ready for `install`. */
export async function prepare(wanted: Wanted, out: string, get: Get = web): Promise<Prepared> {
  const dir = mkdtempSync(join(tmpdir(), "bloodtype-raycast-"));
  try {
    await download(wanted, dir, get);
    await packages(dir);
    const built = await build(dir, { id: idOf(wanted.path) });
    rmSync(out, { recursive: true, force: true });
    write(built, out);
    const { config } = built.extension;
    return {
      id: config.id, title: config.title, way: built.way, commands: config.commands.map((c) => c.title),
      permissions: built.permissions.map((name) => ({ name, about: built.way === "bun" && name === "process" ? OUTSIDE : meaning(name) })).sort((a, b) => Number(b.about === OUTSIDE) - Number(a.about === OUTSIDE)),
      warnings: built.diagnostics.map((d) => d.message),
    };
  } catch (e) {
    if (e instanceof BuildError) throw new StoreError(UNFIT, told(e.diagnostics.filter((d) => d.level === "error").map((d) => d.message)));
    throw e;
  } finally { rmSync(dir, { recursive: true, force: true }); }
}

/**
 * Moves a prepared plugin into the user's plugins, replacing only one the translator built. Its
 * Swift is built first, which the user has agreed to by now; `warnings` say what didn't build.
 */
export async function install(from: string, plugins: string): Promise<{ id: string; warnings: string[] }> {
  const built = (dir: string) => { const toml = join(dir, "plugin.toml"); return existsSync(toml) && readFileSync(toml, "utf8").startsWith(MARK); };
  if (!built(from)) throw new StoreError("There is no built extension to install");
  const id = /^id = "([a-z0-9-]+)"$/m.exec(readFileSync(join(from, "plugin.toml"), "utf8"))![1];
  const to = join(plugins, id), old = `${from}.old`;
  if (existsSync(to) && !built(to)) throw new StoreError(`${to} holds a plugin that didn't come from the store`);
  const warnings = await buildSwift(from);
  mkdirSync(plugins, { recursive: true });
  rmSync(old, { recursive: true, force: true });
  if (existsSync(to)) move(to, old);
  try { move(from, to); } catch (e) { if (existsSync(old)) { rmSync(to, { recursive: true, force: true }); move(old, to); } throw e; }
  rmSync(old, { recursive: true, force: true });
  return { id, warnings };
}

function move(from: string, to: string): void {
  try { renameSync(from, to); } catch (e: any) {
    if (e.code !== "EXDEV") throw e; // Another disk.
    cpSync(from, to, { recursive: true });
    rmSync(from, { recursive: true, force: true });
  }
}
