// The Bun way: an extension's code in a process of its own, behind a plugin that passes calls on.
import { expect, test } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { build, write } from "../src/build";
import { BuildError } from "../src/diagnostics";
import { functionsIn } from "../src/swift";
import { extension, Programs, sample, startBun } from "./harness";

const bun = { way: "bun" } as const;
const VIEW = `import { Detail } from "@raycast/api"; export default () => <Detail markdown="x" />;`;
const two = { commands: [{ name: "main", title: "Main", mode: "view" }, { name: "other", title: "Other", mode: "view" }] };
const until = async (true_: () => boolean) => { for (let i = 0; i < 500 && !true_(); i++) await Bun.sleep(10); expect(true_()).toBe(true); };

test("the sandbox is kept for what fits it", async () => {
  const way = async (source: string) => (await build(extension(two, { "src/main.tsx": source, "src/other.tsx": VIEW }))).way;
  expect(await way(VIEW)).toBe("sandbox");
  expect(await way(`import net from "net"; export default () => net && null;`)).toBe("bun");
  expect(await way(`import { exec } from "child_process"; export default () => exec && null;`)).toBe("bun");
  // A host that is computed can't be listed as a permission.
  expect(await way("export default () => { fetch(`https://${process.env.X}.example.com`); return null; };")).toBe("bun");
  expect(await way(`export default () => { fetch("https://example.com"); return null; };`)).toBe("sandbox");
  expect(await way(`class A { #a = 1; get() { return this.#a; } } export default () => new A().get() && null;`)).toBe("bun");
});

test("a view has all of Node, and the assets as real files", async () => {
  const p = await sample(`import { environment, List } from "@raycast/api"; import { usePromise } from "@raycast/utils";
    import { readFileSync } from "fs"; import { exec, execSync } from "child_process"; import { promisify } from "node:util"; import { gzipSync, gunzipSync } from "zlib"; import path from "path"; import { Database } from "bun:sqlite";
    export default () => { const { data, isLoading } = usePromise(async () => (await promisify(exec)("echo later")).stdout.trim());
      return <List isLoading={isLoading}>
        <List.Item title={readFileSync(path.join(environment.assetsPath, "a.txt"), "utf8")} subtitle={readFileSync(__dirname + "/assets/a.txt", "utf8")} icon={path.join(environment.assetsPath, "i.png")} />
        <List.Item title={String(gunzipSync(gzipSync("zip")))} subtitle={execSync("echo now").toString().trim()} />
        <List.Item title={data || ""} subtitle={String((new Database(":memory:").query("select 7 as n").get() as any).n)} />
      </List>; };`, {}, { ...bun, files: { "assets/a.txt": "asset", "assets/i.png": "png" } });
  const list = await p.render("main");
  expect(list.items.map((i: any) => [i.title, i.subtitle])).toEqual([["asset", "asset"], ["zip", "now"], ["later", "7"]]);
  expect(list.items[0].icon).toEqual({ asset: "sample/assets/i.png" });
  expect([list.isLoading, list.pagination]).toEqual([undefined, undefined]);
});

test("services, storage, preferences and secrets go through the plugin", async () => {
  const p = await sample(`import { Clipboard, confirmAlert, getPreferenceValues, LocalStorage, showHUD } from "@raycast/api";
    export default async (props: any) => { console.log(getPreferenceValues(), await LocalStorage.getItem("old"));
      if (await confirmAlert({ title: "Sure?" })) await Clipboard.copy(props.arguments.word); await LocalStorage.setItem("new", { deep: [1] }); await showHUD("Done"); };`,
    { store: { "local:old": 4 }, prefs: { "extension.size": "Small" }, answer: (m) => (m === "Preferences.GetSecret" ? "hush" : m === "Alert.Confirm" ? true : null) },
    { ...bun, mode: "no-view", command: { arguments: [{ name: "word", type: "text", placeholder: "Word" }] }, manifest: { preferences: [
      { name: "token", type: "password", title: "Token", required: true }, { name: "size", type: "dropdown", title: "Size", data: [{ title: "Large", value: "l" }, { title: "Small", value: "s" }] }] } });
  await p.command("sample.main", { arguments: { word: "hey" } });
  expect(p.logs).toEqual(["{ token: 'hush', size: 's' } 4"]);
  expect(p.called("Clipboard.WriteText")).toEqual([["hey"]]);
  expect(p.called("HUD.Show")).toEqual([["Done"]]);
  expect(p.store).toEqual({ "local:old": 4, "local:new": { deep: [1] } });
});

test("an extension can't flood Blood Type with calls", async () => {
  let now = 0, most = 0;
  const answer = (m: string) => { if (m !== "Clipboard.ReadText") return null; most = Math.max(most, ++now); return Bun.sleep(1).then(() => { now--; return "x"; }); };
  const p = await sample(`import { Clipboard } from "@raycast/api"; export default async () => { const all = await Promise.all(Array.from({ length: 1000 }, () => Clipboard.readText())); console.log(all.length); };`, { answer }, { ...bun, mode: "no-view" });
  await p.command("sample.main");
  expect(p.logs).toEqual(["1000"]);
  expect(most).toBeLessThan(100);
});

test("rows that ask for the apps at once share one answer", async () => {
  let asked = 0;
  const answer = (m: string) => { if (m !== "BloodType.Run") return null; asked++; return { items: [{ title: "Mail", action: "app:com.apple.mail" }] }; };
  const p = await sample(`import { getApplications } from "@raycast/api"; export default async () => { const all = await Promise.all(Array.from({ length: 300 }, () => getApplications())); console.log(all.length, all[299][0].name); };`, { answer }, { ...bun, mode: "no-view" });
  await p.command("sample.main");
  expect(p.logs).toEqual(["300 Mail"]);
  expect(asked).toBe(1);
});

test("a failure is told, and one outside a hook only logged", async () => {
  const p = await sample(`export default async () => { process.stdout.write("printed\\n"); setTimeout(() => { throw new Error("stray"); }, 1); Promise.reject(new Error("lost")); await new Promise((r) => setTimeout(r, 30)); throw new Error("told"); };`, {}, { ...bun, mode: "no-view" });
  await expect(p.command("sample.main")).rejects.toThrow("told");
  const logs = p.logs.join("\n");
  for (const said of ["printed", "Error: stray", "Error: lost"]) expect(logs).toContain(said);
});

const COUNTS = `import { Action, ActionPanel, List } from "@raycast/api"; import { useState } from "react";
  export default () => { const [n, set] = useState(0); return <List><List.Item id="a" title={"n" + n} subtitle={String(process.pid)} actions={<ActionPanel>
    <Action title="Add" onAction={() => set(n + 1)} /><Action title="Quit" onAction={() => process.exit(3)} /></ActionPanel>} /></List>; };`;

test("a process that ended is started anew, and an open view goes on", async () => {
  const programs = new Programs();
  const p = await startBun(await build(extension({ commands: [two.commands[0]] }, { "src/main.tsx": COUNTS }), bun), {}, programs);
  // A change of theme, which says nothing of the plugin's own paths.
  p.host.update({ environment: { appearance: "light" } });
  const first = await p.render("main");
  expect(await p.hook("main", "onAction", "add", "a", null)).toEqual({ reload: true });
  expect((await p.render("main")).items[0].title).toBe("n1");
  await expect(p.hook("main", "onAction", "quit", "a", null)).rejects.toThrow("stopped before it answered");
  expect(await p.hook("main", "onAction", "add", "a", null)).toEqual({ reload: true });
  const again = await p.render("main");
  expect(again.items[0].title).toBe("n0");
  expect(again.items[0].subtitle).not.toBe(first.items[0].subtitle);
  expect(programs.open.size).toBe(2);
});

test("the process ends when Blood Type closes its input", async () => {
  const programs = new Programs();
  const p = await startBun(await build(extension({ commands: [two.commands[0]] }, { "src/main.tsx": COUNTS + "\nsetInterval(() => {}, 1000);" }), bun), {}, programs);
  await p.render("main");
  const [program] = programs.open.values();
  programs.close();
  await until(() => program.ended);
});

test("without Bun the plugin says what is missing", async () => {
  const built = await build(extension({ commands: [two.commands[0]] }, { "src/main.tsx": VIEW }), bun);
  const programs = new Programs();
  programs.answer = () => new Error("`bun` is not installed");
  const p = await startBun(built, {}, programs);
  await expect(p.render("main")).rejects.toThrow("Get it from bun.sh");
});

test("rows that take long arrive by onLoadMore", async () => {
  const p = await sample(`import { List } from "@raycast/api"; import { useEffect, useState } from "react"; import { readFile } from "node:fs/promises";
    export default () => { const [rows, set] = useState<string[]>(); useEffect(() => { const wait = async () => { for (;;) try { set([await readFile("/nowhere/none", "utf8")]); return; } catch { await new Promise((r) => setTimeout(r, 3000)); set(["slow"]); return; } }; wait(); }, []);
      return <List isLoading={!rows}>{(rows || []).map((r) => <List.Item key={r} title={r} />)}</List>; };`, {}, bun);
  expect(await p.render("main")).toMatchObject({ isLoading: true, pagination: { hasMore: true } });
  expect((await p.hook("main", "onLoadMore", null, "", null)).items.map((i: any) => i.title)).toEqual(["slow"]);
}, 15000);

test("a command that can't be built is left out while others can", async () => {
  const bad = `import gone from "./gone"; export default () => gone;`;
  const built = await build(extension(two, { "src/main.tsx": VIEW, "src/other.tsx": bad }));
  expect(built.extension.config.commands.map((c) => c.name)).toEqual(["main"]);
  // One that only lacks a name of Raycast's stays, and fails where it uses it.
  const p = await sample(`import { NoSuchThing } from "@raycast/api"; export default async () => { console.log("on"); NoSuchThing.go(); };`, {}, { ...bun, mode: "no-view" });
  await expect(p.command("sample.main")).rejects.toThrow('"NoSuchThing" of Raycast isn\'t in Blood Type');
  expect(p.logs[0]).toBe("on");
  expect(built.diagnostics.map((d) => d.message).join()).toContain('The command "Other" is left out: src/other.tsx:1: Could not resolve: "./gone"');
  expect((await (await startBun(built)).render("main")).markdown).toBe("x");
  await expect(build(extension(two, { "src/main.tsx": bad, "src/other.tsx": bad }))).rejects.toBeInstanceOf(BuildError);
});

test("a package that reads files beside its code comes along as a folder", async () => {
  const built = await build(extension({ commands: [two.commands[0]] }, {
    "src/main.tsx": `import { Detail } from "@raycast/api"; import { word } from "reader"; export default () => <Detail markdown={word()} />;`,
    "node_modules/reader/package.json": `{"name":"reader","main":"i.js","dependencies":{"helper":"1"}}`,
    "node_modules/reader/i.js": `const h = require("helper"); exports.word = () => h(require("fs").readFileSync(__dirname + "/word.txt", "utf8"));`, "node_modules/reader/word.txt": "beside",
    "node_modules/helper/package.json": `{"name":"helper","scripts":{"install":"node-gyp rebuild"}}`, "node_modules/helper/index.js": "module.exports = (s) => s.toUpperCase();",
  }));
  expect(built.program!.folders).toEqual(["node_modules/helper", "node_modules/reader"]);
  expect(built.diagnostics.map((d) => d.message).join()).toContain('The package "helper" makes native code by a script');
  expect((await (await startBun(built)).render("main")).markdown).toBe("BESIDE");
});

test("Blood Type reads none of the program as the plugin's own modules", async () => {
  const out = join(mkdtempSync(join(tmpdir(), "raycast-out-")), "p");
  const built = await build(extension({ commands: [two.commands[0]] }, { "src/main.tsx": VIEW, "assets/run.js": "not a module {", "assets/i.png": "png" }), bun);
  write(built, out);
  expect(existsSync(join(out, "assets/run.js"))).toBe(false);
  expect(existsSync(join(out, "raycast.bun/assets/run.js"))).toBe(true);
  expect(readFileSync(join(out, "plugin.toml"), "utf8")).toContain('permissions = ["process"]');
  expect(readFileSync(join(out, "raycast.bun/main.mjs"), "utf8")).not.toMatch(/^\/\/ .*\/(Users|home)\//m);
  // It stands alone: a path left in it leads nowhere once the build is moved.
  expect(readFileSync(join(out, "raycast.bun/main.mjs"), "utf8")).not.toMatch(/^import .* from "\.\.?\//m);
  // What an earlier build left goes.
  writeFileSync(join(out, "raycast.bun/old.txt"), "x");
  write(built, out);
  expect(existsSync(join(out, "raycast.bun/old.txt"))).toBe(false);
});

test("Swift and Rust imports become functions that say what is missing", async () => {
  expect(functionsIn(`// @raycast func no() {}\n@raycast func a() -> Int {}\n@raycast public func b(x: [String: Int], _ y: (Int, Int) -> Void) async throws {}\n@raycast\nfunc c(\n  one: String\n) {}\nfunc d() {}`)).toEqual([{ name: "a", takes: 0 }, { name: "b", takes: 2 }, { name: "c", takes: 1 }]);
  const p = await sample(`import { Detail } from "@raycast/api"; import { usePromise } from "@raycast/utils"; import { pick } from "swift:../swift"; import { win } from "rust:../rust";
    export default () => { const { data } = usePromise(async () => (await Promise.all([pick("x"), win()].map((w) => w.catch((e: any) => e.message)))).join("; ")); return <Detail markdown={data} />; };`, {},
    { ...bun, files: { "swift/Package.swift": "", "swift/Sources/A.swift": "@raycast func pick(name: String) -> String { name }", "rust/src/main.rs": "#[raycast]\npub fn win() {}" } });
  const { markdown } = await p.render("main");
  expect(markdown).toContain(process.platform === "darwin" ? "written in Swift, which wasn't built" : "written in Swift for macOS");
  expect(markdown).toContain('"win" is written in Rust for Windows');
});
