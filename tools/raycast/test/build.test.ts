// The build: manifest in, plugin.toml and init.js out, and what it says about a bad extension.
import { expect, test } from "bun:test";
import { existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { build, parseable, write, type Options } from "../src/build";
import { REPO } from "../src/contract";
import { BuildError, Report } from "../src/diagnostics";
import { permissionsOf } from "../src/permissions";
import { checkOutput } from "../src/validate";
import { filesUnder, kebab } from "../src/manifest";
import { extension, FIXTURE, start } from "./harness";

const VIEW = `import { Detail } from "@raycast/api"; export default () => <Detail markdown="x" />;`;
const one = { commands: [{ name: "main", title: "Main", mode: "view" }] };
const temp = () => mkdtempSync(join(tmpdir(), "raycast-out-"));

/** The errors a build stops with. */
async function errors(manifest: any, files: Record<string, string> = { "src/main.tsx": VIEW }, options: Options = { way: "sandbox" }): Promise<string> {
  try { await build(extension(manifest, files), options); } catch (e) {
    if (e instanceof BuildError) return e.message;
    throw e;
  }
  return "";
}
async function warnings(manifest: any, files: Record<string, string> = { "src/main.tsx": VIEW }): Promise<string> {
  return (await build(extension(manifest, files), { way: "sandbox" })).diagnostics.map((d) => d.message).join("\n");
}

test("the committed fixture build is current", async () => {
  const out = temp();
  write(await build(FIXTURE), out);
  const dist = join(FIXTURE, "dist");
  expect(filesUnder(out)).toEqual(filesUnder(dist));
  for (const file of filesUnder(out)) expect(readFileSync(join(out, file)).equals(readFileSync(join(dist, file)))).toBe(true);
});

test("a manifest becomes plugin.toml", async () => {
  const built = await build(extension({ ...one, name: "myCoolThing", title: 'A "quoted" title', description: "Two\nlines", version: "2.1.0" }, { "src/main.tsx": VIEW }));
  const toml = Bun.TOML.parse(built.toml) as any;
  expect(toml).toEqual({ id: "my-cool-thing", name: 'A "quoted" title', version: "2.1.0", contract: "0.4", description: "Two lines", permissions: [] });
  expect(kebab("@scope/Some_Name 2")).toBe("some-name-2");
});

test("the bundle is CommonJS that requires only Blood Type's module", async () => {
  const { code } = await build(FIXTURE);
  const parser = new Bun.Transpiler({ loader: "js" });
  expect(parser.scan(code).exports).toEqual([]);
  expect(parser.scanImports(code)).toEqual([{ kind: "require-call", path: "@bloodtype/plugin" }]);
  expect(code).not.toContain(REPO);
  expect(code).not.toMatch(/\/Users\/|\/home\//);
});

test("a bundle the sandbox would refuse is refused here", () => {
  const said = (code: string) => { const r = new Report(); checkOutput(code, r); return r.all.map((d) => d.message).join(); };
  expect(said(`// require("fs")\nvar s = 'import x from "y"', p = require("@bloodtype/plugin"); module.exports = p;`)).toBe("");
  expect(said(`var fs = require("fs");`)).toContain('requires "fs"');
  expect(said(`import x from "y"; x();`)).toContain('ESM import of "y"');
  expect(said(`export const a = 1;`)).toContain("ESM exports (a)");
  expect(said(`var a = "${"x".repeat(16_000_000)}";`)).toContain("larger than the 16 MB");
});

test("commands become views, commands and a background task", async () => {
  const dir = extension({
    icon: "icon.png",
    commands: [
      { name: "main", title: "Main", mode: "view", subtitle: "Sub", keywords: ["k"] },
      { name: "ask", title: "Ask", mode: "view", icon: "🔎", arguments: [{ name: "q", type: "text", placeholder: "Query", required: true }] },
      { name: "sync", title: "Sync", mode: "no-view", interval: "10m" },
    ],
    preferences: [{ name: "token", type: "password", title: "Token", required: true }, { name: "folder", type: "directory", title: "Folder", default: { macOS: "~/x", Windows: "C:\\x" } }],
  }, { "src/main.tsx": VIEW, "src/ask.tsx": VIEW, "src/sync/index.ts": "export default async () => {};", "assets/icon.png": "png", "assets/icon@dark.png": "png" });
  const built = await build(dir);
  const { commands, views, prefs, tasks } = (await start(built)).contributions;
  expect(commands.map((c: any) => [c.id, c.title, c.subtitle, c.opens_view ?? null])).toEqual([
    ["sample.main", "Main", "Sub", "main"], ["sample.ask", "Ask", "Sample", null], ["sample.sync", "Sync", "Sample", null],
  ]);
  expect(commands[0].icon).toEqual({ asset: "sample/assets/icon.png", dark: { asset: "sample/assets/icon@dark.png" } });
  expect(commands[1].icon).toBe("🔎");
  expect(commands[1].arguments).toMatchObject([{ name: "q", kind: "text", placeholder: "Query", required: true }]);
  expect(views.map((v: any) => v.id)).toEqual(["main", "ask-view", "raycast-pushed"]);
  expect(prefs.map((p: any) => [p.id, p.kind, p.fallback ?? null])).toEqual([["extension.token", "secret", null], ["extension.folder", "text", "~/x"]]);
  expect(tasks).toMatchObject([{ id: "sync", triggers: [{ kind: "every", seconds: 600 }] }]);
});

test("a bad manifest stops the build and says why", async () => {
  expect(await errors("{ nope")).toContain("package.json isn't valid JSON");
  expect(await errors("[]")).toContain("must hold an object");
  expect(await errors({ title: "", commands: [] })).toMatch(/`title` must be a non-empty string\n.*`commands` must list/);
  const bad = await errors({ commands: [
    { name: "gone", title: "Gone", mode: "view" }, { name: "main", title: "Main", mode: "sideways" }, { name: "a b", title: "x", mode: "view" },
    { name: "main", title: "Main", mode: "view", arguments: [{ name: "d", type: "dropdown" }], preferences: [{ name: "p", type: "slider" }] },
  ] });
  for (const said of ["no src/gone.tsx", "`mode` must be", '`name` must be letters, digits, "-" and "_"', 'dropdown argument "d" needs `data`', "a preference needs a `name` and a `type`"]) expect(bad).toContain(said);
  expect(await errors(one, undefined, { id: "Not Kebab" })).toContain("can't be a plugin id");
  expect(await errors(one, undefined, { id: "demo-issues" })).toContain("built-in plugin");
  expect(await errors(one, undefined, { permissions: ["everything"] })).toContain(`"everything" isn't a Blood Type permission`);
  await expect(build(temp())).rejects.toThrow("has no package.json");
});

test("a menu-bar command becomes a list, and a tool that lacks something is left out", async () => {
  const bar = { name: "bar", title: "Bar", mode: "menu-bar" };
  const built = await build(extension({ commands: [...one.commands, bar], tools: [{ name: "t" }] }, { "src/main.tsx": VIEW, "src/bar.tsx": VIEW }));
  expect(built.extension.config.commands.map((c) => c.mode)).toEqual(["view", "menu-bar"]);
  const said = built.diagnostics.map((d) => d.message).join("\n");
  expect(said).toContain('Command "bar" is for the menu bar: it becomes a list that root search opens');
  expect(said).toContain('Tool "t" is left out');
});

test("a name Raycast has and Blood Type hasn't fails only where it is used", async () => {
  const dir = extension({ commands: [...one.commands, { name: "odd", title: "Odd", mode: "no-view" }] }, {
    "src/main.tsx": VIEW, "src/odd.ts": `import { FocusFilter } from "@raycast/api"; import { useTelepathy } from "@raycast/utils"; export default async () => { console.log(typeof useTelepathy); FocusFilter.start("x"); };`,
  });
  const built = await build(dir);
  expect(built.diagnostics.map((d) => d.message)).toContain('"FocusFilter" from @raycast/api isn\'t supported, so what uses it fails');
  const p = await start(built);
  expect((await p.render("main")).kind).toBe("detail");
  await expect(p.command("sample.odd")).rejects.toThrow('"FocusFilter" of Raycast isn\'t in Blood Type');
});

test("an import that can't work stops the build and names itself", async () => {
  const using = (line: string, use: string) => errors(one, { "src/main.tsx": `${line}\nexport default () => { ${use}; return null; };` });
  expect(await using('import http from "node:http";', "http")).toContain('src/main.tsx imports "node:http"');
  expect(await using('import left from "left-pad-nowhere";', "left")).toContain('can\'t find the package "left-pad-nowhere"');
  expect(await using('import x from "./missing";', "x")).toMatch(/^src\/main.tsx:1: .*\.\/missing/);
  expect(await using('import { pick } from "swift:../swift";', "pick")).toContain('src/main.tsx:1: "swift:../swift" is native code');
  expect(await using("class A { #secret = 1; get() { return this.#secret; } }", "new A().get()")).toContain("Private class members");
});

test("packages in plain JavaScript are bundled", async () => {
  const dir = extension(one, {
    "src/main.tsx": `import { Detail } from "@raycast/api"; import { shout } from "tiny"; export default () => <Detail markdown={shout("hi")} />;`,
    "node_modules/tiny/package.json": `{"name":"tiny","main":"index.js"}`, "node_modules/tiny/index.js": "exports.shout = (s) => s.toUpperCase();",
  });
  expect((await (await start(await build(dir))).render("main")).markdown).toBe("HI");
});

test("a loop Psychoscript can't parse is put in a form it can", () => {
  expect(parseable("for (i = 0, n = f(a);i < n; i++) x();")).toBe("for ((i = 0, n = f(a));i < n; i++) x();");
  for (const same of ["for (let i = 0, n = 1;i < n; i++) x();", "for (i = 0;i < n; i++, j--) x();", "for (k of f(a, b)) x();", "for (;; ) x(a, b);"]) expect(parseable(same)).toBe(same);
});

test("permissions follow what the source uses", async () => {
  const of = async (source: string, manifest = {}, permissions: string[] = []) =>
    (await build(extension({ ...one, ...manifest }, { "src/main.tsx": source + "\nexport default () => null;" }), { permissions, way: "sandbox" })).permissions;
  expect(await of(`import { Clipboard, getSelectedText, trash } from "@raycast/api"; export const f = async () => { await Clipboard.readText(); await Clipboard.copy(await getSelectedText()); await trash("/x"); };`))
    .toEqual(["clipboard.read", "clipboard.write", "files.trash", "selection"]);
  expect(await of(`// see https://docs.example.org\nexport const f = () => fetch("https://api.example.com/v1");`)).toEqual(["net:api.example.com"]);
  expect(await of(`export const link = "https://example.com";`)).toEqual([]);
  expect(await of(`import { exec } from "child_process"; export { exec };`, { bloodtype: { permissions: ["selection"] } }, ["net:a.example"])).toEqual(["net:a.example", "process", "selection"]);
  expect(await warnings(one, { "src/main.tsx": "export const f = (h: string) => fetch(`https://${h}.example.com`); export default () => null;" })).toContain("--permission net:<host>");
  expect(await warnings(one, { "src/main.tsx": `import { readFileSync } from "fs"; export default () => readFileSync("/x");` })).toContain("synchronous fs or child_process");
});

test("a package's permissions are warned about, not given", async () => {
  const using = async (dep: string, main = "", permissions: string[] = []) => {
    const built = await build(extension(one, {
      "src/main.tsx": `import { go } from "@scope/dep";\n${main}\nexport default () => go();`,
      "node_modules/@scope/dep/package.json": `{"name":"@scope/dep","main":"i.js"}`, "node_modules/@scope/dep/i.js": dep,
    }), { permissions, way: "sandbox" });
    return { permissions: built.permissions, said: built.diagnostics.map((d) => d.message).join("\n") };
  };
  const calls = `exports.go = () => fetch("https://api.dep.example/x");`;
  const missing = await using(calls);
  expect(missing.permissions).toEqual([]);
  expect(missing.said).toContain('package "@scope/dep"');
  expect(missing.said).toContain("--permission net:api.dep.example");
  expect(await using(calls, "", ["net:api.dep.example"])).toEqual({ permissions: ["net:api.dep.example"], said: "" });
  // A client such as `ky` is handed the address.
  expect((await using(`exports.go = (u) => fetch(u);`, `export const API = "https://api.own.example";`)).said).toContain("--permission net:api.own.example");
  expect((await using(`exports.go = (u) => fetch(u);`)).said).toContain("--permission net:<host>");
  expect((await using(`exports.go = require("child_process").exec;`)).said).toContain("--permission process");
  expect((await using(`exports.go = () => "https://example.com";`)).said).toBe("");
});

test("the extension's own files outside src count as its source", async () => {
  const dir = extension(one, { "src/main.tsx": `import { go } from "../lib/go"; export default () => go();`, "lib/go.ts": `export const go = () => fetch("https://api.example.com");` });
  expect((await build(dir)).permissions).toEqual(["net:api.example.com"]);
});

test("a build replaces only what an earlier build wrote", async () => {
  const built = await build(FIXTURE), out = temp();
  write(built, out);
  writeFileSync(join(out, "assets/stale.png"), "x");
  write(built, out);
  expect(existsSync(join(out, "assets/stale.png"))).toBe(false);
  const other = temp();
  writeFileSync(join(other, "mine.txt"), "keep");
  expect(() => write(built, other)).toThrow("holds files this tool didn't write");
  expect(readdirSync(other)).toEqual(["mine.txt"]);
  write(built, other, true);
  expect(readFileSync(join(other, "mine.txt"), "utf8")).toBe("keep");
  expect(() => write(built, FIXTURE, true)).toThrow("would replace the extension itself");
});

test("the command line reports with its exit code", async () => {
  const run = async (...args: string[]) => {
    const p = Bun.spawn([process.execPath, join(REPO, "tools/raycast/cli.ts"), ...args], { stdout: "pipe", stderr: "pipe" });
    const [out, err, code] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text(), p.exited]);
    return { out, err, code };
  };
  const out = join(temp(), "plugin");
  const [good, checked, bad, noOut, unknown] = await Promise.all([
    run("build", FIXTURE, "--out", out, "--id", "other-id", "--permission", "net:example.com"), run("check", FIXTURE),
    run("build", extension({ commands: [] }, {}), "--out", out + "-bad"), run("build", FIXTURE), run("fly"),
  ]);
  expect(good.code).toBe(0);
  expect(good.out).toContain("hello, greet, new-note, lookup, gallery");
  expect(readdirSync(out).sort()).toEqual(["assets", "init.js", "plugin.toml"]);
  expect(readFileSync(join(out, "plugin.toml"), "utf8")).toContain('id = "other-id"');
  expect(readFileSync(join(out, "plugin.toml"), "utf8")).toContain('"net:example.com"');
  expect([checked.code, checked.out.split("\n")[0]]).toEqual([0, "hello-raycast builds: hello, greet, new-note, lookup, gallery"]);
  expect([bad.code, bad.err]).toEqual([1, "error: package.json: `commands` must list at least one command\n"]);
  expect(existsSync(out + "-bad")).toBe(false);
  expect([noOut.code, unknown.code]).toEqual([2, 2]);
});

test("half characters leave patterns, which Psychoscript refuses", () => {
  expect(parseable(String.raw`/[\x00-\x08\u{D800}-\u{DFFF}]/u.test(a) || /[\u{D800}-\u{DFFF}]/u.test(b)`)).toBe(String.raw`/[\x00-\x08]/u.test(a) || /(?!)/u.test(b)`);
});

test("a package that Psychoscript can't run goes to Bun", () => {
  const misfit = (code: string) => { const r = new Report(); permissionsOf([""], new Map([["pkg", [code]]]), [], r); return r.misfit; };
  for (const code of ["function A() {} A.prototype.f = 1;", "Symbol.for('x')", "new Proxy({}, {})", "new Intl.NumberFormat()"]) expect(misfit(code)).toBe(true);
  for (const code of ["Object.prototype.hasOwnProperty.call(a, b)", "Array.prototype.slice.call(a)", "class A { f() {} }", "// A.prototype is old"]) expect(misfit(code)).toBe(false);
});
