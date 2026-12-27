// Bundles an extension with the runtime: for the sandbox as one CommonJS module, or for Bun as the
// program that runs beside Blood Type (docs/raycast.md, "Two ways to run").
import { readFileSync } from "node:fs";
import { basename, dirname, join, relative, resolve } from "node:path";
import type { Report } from "./diagnostics";
import type { Extension } from "./manifest";
import { nativeModule, RUNNER, type Package } from "./swift";

const TOOL = resolve(import.meta.dir, "..");
const RUNTIME = join(TOOL, "runtime"), BUN = join(TOOL, "bun");
const SCRIPT = /\.[cm]?[jt]sx?$/;

/** Module → shim, whoever imports it. */
const OWN: Record<string, string> = { "@raycast/api": "api", "@vicinae/api": "api", "@raycast/utils": "utils", react: "react", "react/jsx-runtime": "jsx-runtime", "react/jsx-dev-runtime": "jsx-runtime" };
const SHIMS: Record<string, string> = { ...OWN, "node-fetch": "node-fetch", "cross-fetch": "node-fetch" };
const NODE = ["path", "fs", "fs/promises", "os", "crypto", "child_process", "util", "url", "buffer", "events", "process", "querystring", "string_decoder", "timers", "timers/promises"];
const NODE_OTHERS = [
  "assert", "async_hooks", "cluster", "dgram", "dns", "http", "http2", "https", "inspector", "module", "net", "perf_hooks", "readline",
  "repl", "sqlite", "stream", "stream/promises", "tls", "tty", "v8", "vm", "worker_threads", "zlib",
];

export interface Bundle {
  code: string;
  /** What else the bundler wrote, by name. */
  others: Map<string, Uint8Array>;
  /** The files that went into it, besides the runtime's. */
  files: string[];
  swift: Package[];
}

const q = JSON.stringify;
/** The names its commands, tools and widgets have in `entries`. */
const partsOf = ({ config: c }: Extension): string[] => c.commands.map((x) => x.name).concat((c.tools || []).map((x) => `tools/${x.name}`), (c.widgets || []).map((x) => `widgets/${x.name}`));

/** `require` keeps each command's module unrun until it is first opened. */
function sandboxEntry(e: Extension): string {
  const loaders = partsOf(e).map((name) => `  ${q(name)}: () => require(${q(e.entries[name])}),`);
  return [
    `require(${q(join(RUNTIME, "globals.ts"))});`, `const { launch } = require(${q(join(RUNTIME, "launcher.ts"))});`, `const plugin = require("@bloodtype/plugin");`,
    `const config = ${JSON.stringify(e.config, null, 2)};`, "const commands = {", ...loaders, "};", "module.exports = plugin.defineLauncher((ctx) => launch(ctx, config, commands));",
  ].join("\n");
}

function bunEntry(e: Extension): string {
  const loaders = partsOf(e).map((name) => `  ${q(name)}: () => import(${q(e.entries[name])}),`);
  return [`import ${q(join(BUN, "globals.ts"))};`, `import { serve } from ${q(join(BUN, "serve.ts"))};`, `serve(${JSON.stringify(e.config)}, {`, ...loaders, "});"].join("\n");
}

function proxyEntry(e: Extension): string {
  return [
    `const { proxy } = require(${q(join(BUN, "proxy.ts"))});`, `const plugin = require("@bloodtype/plugin");`,
    `const config = ${JSON.stringify(e.config, null, 2)};`, "module.exports = plugin.defineLauncher((ctx) => proxy(ctx, config));",
  ].join("\n");
}

/** Names the runtime's globals.ts fills in. They are variables of the module, not true globals. */
const BANNER = `var __rcTimers = { set: setTimeout, clear: clearTimeout };
var __rcGlobal = {}, __rcSetTimeout, __rcClearTimeout, fetch, Response, process, AbortController, queueMicrotask, performance, setImmediate;`;

/** Names of `@raycast/api` and `@raycast/utils` that an extension imports and the runtime hasn't, by shim. */
type Missing = Record<string, Set<string>>;
const NO_EXPORT = /No matching export in "[^"]*runtime\/(api|utils)\.ts" for import "([^"]+)"/;

/** A shim with a stand-in for each missing name, which fails when it is used (runtime/unsupported.ts). */
function withStandIns(shim: string, missing: Missing, sources: string[]): string {
  const code = readFileSync(join(RUNTIME, shim + ".ts"), "utf8"), names = [...missing[shim]].filter((n) => /^[A-Za-z_$][\w$]*$/.test(n) && n !== "default");
  if (!names.length) return code;
  const members = (name: string) => [...new Set(sources.flatMap((s) => [...s.matchAll(new RegExp(`\\b${name.replace(/\$/g, "\\$")}\\.([A-Za-z_]\\w*)`, "g"))].map((m) => m[1])))];
  return `${code}\nimport { unsupported } from "./unsupported";\n${names.map((n) => `export const ${n} = unsupported(${q(n)}, ${q(members(n))});`).join("\n")}\n`;
}

async function run(e: Extension, report: Report, source: string, options: any, resolver: (args: any) => any, missing?: Missing, sources: string[] = []): Promise<Bundle> {
  const files = new Set<string>(), swift = new Map<string, Package>();
  const entry = "raycast-plugin-entry";
  let result: any;
  try {
    result = await Bun.build({
      entrypoints: [entry], throw: false, jsx: { runtime: "automatic", importSource: "react", development: false }, ...options,
      plugins: [{
        name: "raycast",
        setup(b: any) {
          b.onResolve({ filter: /^raycast-plugin-entry$/ }, () => ({ path: entry, namespace: "raycast" }));
          b.onLoad({ filter: /^raycast-plugin-entry$/, namespace: "raycast" }, () => ({ contents: source, loader: "js", resolveDir: e.dir }));
          if (missing) b.onLoad({ filter: /\/runtime\/(api|utils)\.ts$/ }, (args: any) => (dirname(args.path) === RUNTIME ? { contents: withStandIns(basename(args.path, ".ts"), missing, sources), loader: "ts" } : undefined));
          // Only takes note of the file: Bun goes on to load it.
          b.onLoad({ filter: SCRIPT }, (args: any) => { if (!args.path.startsWith(RUNTIME + "/") && !args.path.startsWith(BUN + "/")) files.add(args.path); return undefined; });
          b.onResolve({ filter: /^(swift|rust):/ }, (args: any) => (options.target === "bun" ? { path: `${args.path}\n${args.importer}`, namespace: "native" } : undefined));
          b.onLoad({ filter: /.*/, namespace: "native" }, (args: any) => {
            const [path, importer] = args.path.split("\n");
            return { contents: nativeModule(path, importer, swift), loader: "js", resolveDir: dirname(RUNNER) };
          });
          b.onResolve({ filter: /^[@a-z.]/ }, resolver);
        },
      }],
    });
  } catch (error: any) { result = { success: false, logs: error.errors || [error] }; }
  if (!result.success) {
    // Bun names every missing import at once, so a second try has them all.
    const lacks = result.logs.map((log: any) => NO_EXPORT.exec(String(log.message || log))).filter(Boolean);
    if (lacks.length && !missing) {
      const names: Missing = { api: new Set(), utils: new Set() };
      for (const [, shim, name] of lacks) names[shim].add(name);
      const own = [...files].filter((f) => !f.includes("/node_modules/")).map((f) => readFileSync(f, "utf8"));
      const made = await run(e, report, source, options, resolver, names, own);
      for (const shim of ["api", "utils"]) for (const name of names[shim]) report.warn(`"${name}" from @raycast/${shim} isn't supported, so what uses it fails`);
      return made;
    }
    for (const log of result.logs) if (log.level === "error" || !log.level) report.error(describe(log, e.dir));
    if (!report.all.some((d) => d.level === "error")) report.error("Bun couldn't bundle it");
    report.check();
  }
  const [main, ...rest] = result.outputs;
  const others = new Map<string, Uint8Array>();
  for (const o of rest) others.set(o.path.replace(/^(\.?\/)+/, ""), new Uint8Array(await o.arrayBuffer()));
  return { code: await main.text(), others, files: [...files].sort(), swift: [...swift.values()] };
}

const HEAD = "// Generated by tools/raycast from a Raycast extension. Build it again instead of editing it.\n";
/** Bun names each module by its path from where it ran, which would change with the machine. */
const unnamed = (text: string) => HEAD + text.replace(/^\/\/ (?!Generated)\S+\.[cm]?[jt]sx?\n/gm, "").replace(/^\/\/ (raycast|native):\S*\n/gm, "");

const COMMONJS = { format: "cjs", target: "browser", external: ["@bloodtype/plugin"] };

export async function forSandbox(e: Extension, report: Report): Promise<Bundle> {
  const out = await run(e, report, sandboxEntry(e), {
    ...COMMONJS, banner: BANNER,
    define: { "process.env.NODE_ENV": '"production"', setTimeout: "__rcSetTimeout", clearTimeout: "__rcClearTimeout", globalThis: "__rcGlobal", global: "__rcGlobal" },
  }, (args) => {
    const name = args.path.replace(/^node:/, "");
    if (args.path.startsWith(".")) return undefined;
    if (SHIMS[args.path]) return { path: join(RUNTIME, SHIMS[args.path] + ".ts") };
    if (NODE.includes(name)) return { path: join(RUNTIME, "node", name.replace("/", "-") + ".ts") };
    if (NODE_OTHERS.includes(name) || args.path.startsWith("node:")) {
      report.error(`${relative(e.dir, args.importer)} imports "${args.path}", which Blood Type's sandbox has nothing like`);
      return { path: args.path, external: true };
    }
    return undefined;
  });
  return { ...out, code: unnamed(parseable(out.code)) };
}

/** `folders` are the packages that stay out of the bundle. */
export async function forBun(e: Extension, report: Report, folders: string[]): Promise<Bundle> {
  const out = await run(e, report, bunEntry(e), {
    format: "esm", target: "bun", external: folders.flatMap((f) => [f, `${f}/*`]),
    define: { "process.env.NODE_ENV": '"production"', __dirname: "__rcDir", __filename: "__rcFile" },
  }, (args) => {
    const name = args.path.replace(/^node:/, "");
    if (OWN[args.path]) return { path: join(RUNTIME, OWN[args.path] + ".ts") };
    if (e.config.signIns && SHIMS[args.path]) return { path: join(BUN, "node-fetch.ts") };
    if (name === "child_process" && !args.importer.startsWith(BUN + "/")) return { path: join(BUN, "child_process.ts") };
    // The runtime's stand-ins for `fetch` and `child_process` make way for the real ones.
    if (!args.importer.startsWith(RUNTIME + "/")) return undefined;
    const file = relative(RUNTIME, resolve(dirname(args.importer), args.path)).replace(/\.ts$/, "");
    if (file === "fetch" || file === "node/child_process") return { path: join(BUN, `${file.replace("node/", "")}.ts`) };
    return undefined;
  });
  return { ...out, code: unnamed(out.code) };
}

/** The plugin's own `init.js` when the extension runs in Bun. */
export async function forProxy(e: Extension, report: Report): Promise<string> {
  return unnamed(parseable((await run(e, report, proxyEntry(e), COMMONJS, () => undefined)).code));
}

/**
 * Psychoscript can't parse `for (i = 0, n = 9; …)`, which older packages are full of, but takes the same in parentheses.
 * Its patterns refuse half characters (`\u{D800}-\u{DFFF}`, in the `yaml` package), which its text can't hold anyway.
 */
export function parseable(code: string): string {
  return code
    .replace(/\[\\u\{D800\}-\\u\{DFFF\}\]/gi, "(?!)").replace(/\\u\{D800\}-\\u\{DFFF\}/gi, "")
    .replace(/\bfor \((?!var |let |const )((?:[^;()\n]|\([^()\n]*\))*,(?:[^;()\n]|\([^()\n]*\))*);/g, "for (($1);");
}

function describe(log: any, dir: string): string {
  const message = String(log.message || log);
  const at = log.position && log.position.file ? `${relative(dir, log.position.file)}:${log.position.line}: ` : "";
  const missing = /Could not resolve: "([^"]+)"/.exec(message);
  if (missing && /^(swift|rust):/.test(missing[1])) return `${at}"${missing[1]}" is native code, which Blood Type's sandbox can't hold`;
  if (missing && !/^[./]/.test(missing[1])) return `${at}can't find the package "${missing[1]}": run the extension's install first`;
  const name = NO_EXPORT.exec(message);
  if (name) return `${at}"${name[2]}" from @raycast/${name[1]} isn't supported (docs/raycast.md lists what is)`;
  const node = /No matching export in "[^"]*runtime\/node\/([\w-]+)\.ts" for import "([^"]+)"/.exec(message);
  if (node) return `${at}"${node[2]}" from Node's ${node[1].replace("-", "/")} isn't supported (docs/raycast.md lists what is)`;
  return at + message;
}
