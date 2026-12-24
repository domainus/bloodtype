// An extension's native code: `import { pick } from "swift:../swift"`. The bundle gets a function
// for each `@raycast func` (bun/swift.ts runs them), and the package's source goes along, to be
// built when the user has agreed to the install: building runs the package's own plugins.
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { filesUnder } from "./manifest";

export const RUNNER = resolve(import.meta.dir, "../bun/swift.ts");
/** Where a built plugin keeps the source of its Swift packages until they are built, and the programs then. */
export const SOURCE = "raycast.bun/swift-source", PROGRAMS = "raycast.bun/swift";
/** Raycast's code generators bring a Swift parser, which takes a few minutes to compile. */
const BUILD_MS = 15 * 60 * 1000;

export interface Package { name: string; dir: string }

/** The `@raycast` functions in Swift source, with how many parameters each takes. */
export function functionsIn(source: string): { name: string; takes: number }[] {
  const text = source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");
  return [...text.matchAll(/@raycast\b(?:\s+(?:@\w+(?:\([^)]*\))?|public|internal|nonisolated))*\s+func\s+`?(\w+)`?\s*\(/g)].map((m) => {
    let depth = 1, commas = 0, any = false;
    for (let i = m.index! + m[0].length; depth && i < text.length; i++) {
      const c = text[i];
      if ("([{<".includes(c)) depth++;
      else if (")]}".includes(c) || (c === ">" && text[i - 1] !== "-")) depth--;
      else if (c === "," && depth === 1) commas++;
      if (depth && /\S/.test(c)) any = true;
    }
    return { name: m[1], takes: any ? commas + 1 : 0 };
  });
}

/** What a `swift:` or `rust:` import becomes. Adds the Swift package it is in to `found`. */
export function nativeModule(path: string, importer: string, found: Map<string, Package>): string {
  const [, kind, to] = /^(swift|rust):(.*)$/.exec(path)!;
  const dir = resolve(dirname(importer), to);
  const from = `from ${JSON.stringify(RUNNER)};`;
  if (!existsSync(dir)) throw new Error(`"${path}" isn't in the extension`);
  const read = (end: string) => filesUnder(dir).filter((f) => f.endsWith(end) && !/(^|\/)(\.build|target|Tests)\//.test(f)).map((f) => readFileSync(join(dir, f), "utf8")).join("\n");
  if (kind === "rust") {
    const names = [...read(".rs").matchAll(/#\[raycast\]\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)/g)].map((m) => m[1]);
    return [`import { rust } ${from}`, ...names.map((n) => `export const ${n} = rust(${JSON.stringify(n)});`)].join("\n");
  }
  const name = found.get(dir)?.name || `${found.size + 1}-${basename(dir).replace(/[^\w-]/g, "")}`;
  found.set(dir, { name, dir });
  return [`import { swift } ${from}`, ...functionsIn(read(".swift")).map((f) => `export const ${f.name} = swift(${JSON.stringify(name)}, ${JSON.stringify(f.name)}, ${f.takes});`)].join("\n");
}

/** Whether this computer can build Swift. `/usr/bin/swift` alone only offers to install it, in a window. */
export function hasSwift(): boolean {
  return process.platform === "darwin" && Bun.spawnSync(["xcode-select", "-p"], { stdout: "ignore", stderr: "ignore" }).success && Bun.spawnSync(["xcrun", "-f", "swift"], { stdout: "ignore", stderr: "ignore" }).success;
}

/** Builds the Swift packages in a built plugin's folder, and returns what went wrong. The rest of the extension works without them. */
export async function buildSwift(plugin: string): Promise<string[]> {
  const all = join(plugin, SOURCE), wrong: string[] = [];
  if (!existsSync(all)) return wrong;
  if (!hasSwift()) wrong.push(process.platform === "darwin" ? "Its Swift part wasn't built: that needs Xcode" : "Its Swift part is for macOS and was left out");
  else for (const name of readdirSync(all)) {
    const dir = join(all, name);
    const target = /\.executableTarget\s*\(\s*name:\s*"([^"]+)"/.exec(readFileSync(join(dir, "Package.swift"), "utf8"));
    const swift = async (...args: string[]) => {
      const run = Bun.spawn(["xcrun", "swift", "build", "-c", "release", ...args], { cwd: dir, stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: BUILD_MS });
      const [out, err, code] = await Promise.all([new Response(run.stdout).text(), new Response(run.stderr).text(), run.exited]);
      return { out, code, said: `${out}\n${err}` };
    };
    const built = target ? await swift("--product", target[1]) : { code: 1, said: "error: Package.swift names no executableTarget" };
    if (built.code) {
      wrong.push(`Its Swift part didn't build: ${/error: (.*)/.exec(built.said)?.[1] || "swift build stopped"}`);
      continue;
    }
    const bin = (await swift("--show-bin-path")).out.trim(), to = join(plugin, PROGRAMS);
    mkdirSync(to, { recursive: true });
    cpSync(join(bin, target![1]), join(to, name));
    // A package's resources are found beside its program.
    for (const f of readdirSync(bin)) if (f.endsWith(".bundle")) cpSync(join(bin, f), join(to, f), { recursive: true });
  }
  rmSync(all, { recursive: true, force: true });
  return wrong;
}
