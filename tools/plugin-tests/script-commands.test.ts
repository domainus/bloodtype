import { expect, test } from "bun:test";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startFolder, type Running } from "../raycast/test/harness";

const FOLDER = join(import.meta.dir, "../../plugins/script-commands");
const script = require(join(FOLDER, "script.js"));
const output = require(join(FOLDER, "output.js"));
const create = require(join(FOLDER, "create.js"));

const head = (mode: string, more: string[] = [], c = "#") => ["@raycast.schemaVersion 1", "@raycast.title Hi", `@raycast.mode ${mode}`, ...more].map((l) => `${c} ${l}`);
const read = (lines: string[], path = "/s/tools/hi.sh") => script.read(path, lines);

test("reads metadata in every comment style and both spellings", () => {
  for (const c of ["#", "//", "--", "'"]) expect(read(["#!/bin/bash", ...head("compact", [], c)])).toMatchObject({ title: "Hi", mode: "compact", pack: "tools", cwd: "/s/tools" });
  expect(read(["#!/bin/sh", "#@bloodtype.schemaVersion 1", "# @bloodtype.title It's # ok  ", "# @bloodtype.mode FULLOUTPUT"])).toMatchObject({ title: "It's # ok", mode: "fullOutput" });
  expect(read(["#!/bin/sh", ...head("inline", ["@raycast.refreshTime 1s", "@raycast.needsConfirmation true", "@raycast.packageName P", "@raycast.currentDirectoryPath ../x"])]))
    .toMatchObject({ mode: "inline", refresh: 10, confirm: true, pack: "P", cwd: "/s/tools/../x" });
  expect(read(["#!/bin/sh", ...head("silent", ["@raycast.currentDirectoryPath ~/x"])]).cwd).toBe("~/x");
});

test("inline without a refresh time is compact, as in Raycast", () => {
  expect(read(["#!/bin/sh", ...head("inline")]).mode).toBe("compact");
  expect([script.seconds("12h"), script.seconds("1d"), script.seconds("soon")]).toEqual([43200, 86400, 0]);
});

test("says why a script isn't loaded", () => {
  expect(read(["#!/bin/sh", "echo hi"])).toBeUndefined();
  expect(read(["#!/bin/sh", "# @raycast.schemaVersion 1", "# @raycast.mode silent"]).problem).toBe("Needs a title");
  expect(read(["#!/bin/sh", ...head("loud")]).problem).toContain("loud");
  expect(read(["#!/bin/sh", ...head("silent", ["@raycast.argument1 {type: text}"])]).problem).toContain("argument1");
  expect(read(["echo", ...head("silent")], "/s/hi.xyz").problem).toContain("#!");
  expect(read(["#!/bin/sh", ...head("silent")], "/s/hi.template.sh").problem).toContain("template");
});

test("the first line says what runs it, else the extension", () => {
  expect(script.interpreter("#!/bin/bash -l", "/a.sh")).toEqual(["/bin/bash", "-l"]);
  expect(script.interpreter("#! /usr/bin/env -S node --no-warnings", "/a")).toEqual(["/usr/bin/env", "node", "--no-warnings"]);
  for (const [name, program] of [["a.py", "python3"], ["a.RB", "ruby"], ["a.applescript", "osascript"], ["a.swift", "swift"], ["a.php", "php"], ["a.zsh", "zsh"], ["a.mjs", "node"]]) expect(script.interpreter("x", `/d.py/${name}`)).toEqual([program]);
  expect(script.interpreter("x", "/d.py/plain")).toBeUndefined();
});

test("arguments", () => {
  const args = (json: string) => read(["#!/bin/sh", ...head("silent", [`@raycast.argument1 ${json}`])]).args[0];
  expect(args('{ "type": "text", "placeholder": "Q", "optional": true, "percentEncoded": true }')).toEqual({ type: "text", placeholder: "Q", optional: true, encode: true, data: [] });
  expect(args('{ "type": "text", "secure": true }').type).toBe("password");
  expect(args('{ "type": "dropdown", "placeholder": "P", "data": [{"title": "A", "value": 1}] }').data).toEqual([{ title: "A", value: "1" }]);
});

test("output loses terminal codes and keeps the last state of a line", () => {
  expect(output.plain("\x1b[31;42mred\x1b[0m \x1b]8;;http://x\x07link\x1b]8;;\x07\x1b(B")).toBe("red link");
  expect(output.plain("10%\r50%\r100%\nend\r\n")).toBe("100%\nend\n");
  expect(output.lastLine("a\nb\n\n  \n")).toBe("b");
  expect(output.firstLine("\n a\nb")).toBe("a");
  expect(output.failure({ status: 3, stdout: "", stderr: "boom\n" })).toBe("boom");
  expect(output.failure({ status: 3, stdout: "", stderr: "" })).toBe("Exited with status 3");
  expect(output.markdown({ status: 0, stdout: "```\nx", stderr: "" })).toBe("````\n```\nx\n````");
});

test("a scan keeps to its folders", () => {
  const record = (path: string) => `\x1e${path}\n#!/bin/sh\n${head("silent").join("\n")}\n`;
  const r = script.parseScan(`\x1d/gone\n${record("/s//a.sh")}${record("/etc/b.sh")}${record("/s/../etc/c.sh")}${record("/ss/d.sh")}`, ["/s/", "/gone"]);
  expect(r.scripts.map((s: any) => s.path)).toEqual(["/s/a.sh"]);
  expect(r.missing).toEqual(["/gone"]);
});

test("a created script reads back as what was asked for", () => {
  for (const language of create.languages("macos")) {
    const text = create.source({ title: "Say\nHello", language, mode: "Inline", pack: "", description: "d", argument: 'My "name"', confirm: true });
    const s = script.read(`/s/${create.fileName("Say Héllo!", language)}`, text.split("\n"));
    expect(s).toMatchObject({ title: "Say Hello", mode: "inline", refresh: 3600, description: "d", confirm: true });
    expect(s.args[0].placeholder).toBe('My "name"');
  }
  expect(create.fileName("Say Héllo!", "Python")).toBe("say-hello.py");
  expect(create.languages("linux")).not.toContain("AppleScript");
});

// From here on the plugin runs real scripts in a folder of their own.

/** Process.Run as the host does it. */
function run([program, args, options]: any[]): any {
  const r = Bun.spawnSync([program, ...(args || [])], { cwd: options?.cwd, stdin: options?.stdin ? Buffer.from(options.stdin) : null, env: { ...process.env, ...options?.env } });
  return { status: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}
async function world(scripts: Record<string, string>, answer: (m: string, a: any[]) => any = () => null) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "scripts-")));
  const mine = join(root, "mine dir"), support = join(root, "support");
  mkdirSync(mine);
  for (const [name, text] of Object.entries(scripts)) { mkdirSync(join(mine, name, ".."), { recursive: true }); writeFileSync(join(mine, name), text); }
  const plugin = await startFolder(FOLDER, {
    environment: { supportPath: support }, store: { folders: [mine] },
    answer: (m, a) => (m === "Process.Run" ? (a[0] === "open" ? { status: 0, stdout: "", stderr: "" } : run(a)) : answer(m, a)),
  });
  await plugin.invoke({ kind: "task", id: "rescan" }, { on: "start" });
  return { plugin, mine, support, root };
}
const pick = (p: Running, path: string, ...typed: string[]) => p.invoke({ kind: "group", id: "scripts" }, path, ...typed);
const items = (p: Running) => p.contributions.groups.find((g: any) => g.id === "scripts").items;
const huds = (p: Running) => p.called("HUD.Show").map((a) => a[0]);
const sh = (mode: string, body: string, more: string[] = []) => ["#!/bin/sh", ...head(mode, more), body, ""].join("\n");

test("runs scripts in every mode", async () => {
  const { plugin, mine } = await world({
    "full.sh": sh("fullOutput", "pwd; printf '\\033[31mred\\033[0m\\n'"),
    "deep/compact.sh": sh("compact", "echo one; echo two"),
    "bad.sh": sh("compact", "echo why; exit 3"),
    "silent.sh": sh("silent", "exit 1"),
    "arg.sh": sh("compact", 'echo "[$1]"', ['@raycast.argument1 { "type": "text", "placeholder": "Q", "percentEncoded": true }']),
    "line.sh": sh("inline", "echo first; echo second", ["@raycast.refreshTime 1h"]),
    "none.sh": "#!/bin/sh\necho none\n",
  });
  expect(items(plugin).map((i: any) => i.id.slice(mine.length + 1)).sort()).toEqual(["arg.sh", "bad.sh", "deep/compact.sh", "full.sh", "line.sh", "silent.sh"]);
  const nav = await pick(plugin, `${mine}/full.sh`);
  expect(nav.push).toBe("output");
  expect((await plugin.render("output", nav.props)).markdown).toBe(`\`\`\`\n${mine}\nred\n\`\`\``);
  await pick(plugin, `${mine}/deep/compact.sh`);
  await pick(plugin, `${mine}/bad.sh`);
  await pick(plugin, `${mine}/silent.sh`);
  await plugin.take();
  await pick(plugin, `${mine}/arg.sh`, "a b; $(id)");
  expect(huds(plugin)).toEqual(["two", "why", "Hi failed to run", "[a%20b%3B%20%24(id)]"]);
  expect(await pick(plugin, `${mine}/arg.sh`)).toEqual({ push: "arguments", props: { path: `${mine}/arg.sh` } });
  // The background task fills in an inline script's line.
  const { next } = await plugin.invoke({ kind: "task", id: "inline" }, { on: "start" });
  expect(next).toBeGreaterThan(Date.now() + 3500e3);
  expect(items(plugin).find((i: any) => i.id.endsWith("line.sh")).subtitle).toBe("first");
});

test("typed text reaches a script as one argument, never as shell", async () => {
  const { plugin, mine } = await world({ "arg.sh": sh("compact", 'echo "$# [$1]"', ['@raycast.argument1 { "type": "text", "placeholder": "Q" }']) });
  await pick(plugin, `${mine}/arg.sh`, '"; touch x; $(id) `id`');
  expect(huds(plugin)).toEqual(['1 ["; touch x; $(id) `id`]']);
});

test("confirms first, and a refused script doesn't run", async () => {
  const { plugin, mine } = await world({ "a.sh": sh("compact", "touch ran", ["@raycast.needsConfirmation true"]) }, (m) => (m === "Alert.Confirm" ? false : null));
  await pick(plugin, `${mine}/a.sh`);
  expect(plugin.called("Alert.Confirm").length).toBe(1);
  expect(existsSync(join(mine, "ran"))).toBe(false);
});

test("nothing outside the folders runs: links, removed folders, replaced files", async () => {
  const { plugin, mine, root } = await world({ "a.sh": sh("compact", "echo ran") });
  const outside = join(root, "outside.sh");
  writeFileSync(outside, sh("compact", "echo outside"));
  symlinkSync(outside, join(mine, "link.sh"));
  await plugin.render("search");
  expect(items(plugin).length).toBe(1);
  await pick(plugin, outside);
  expect(huds(plugin)).toEqual([]);
  await plugin.hook("folders", "onAction", "remove", mine);
  await pick(plugin, `${mine}/a.sh`);
  expect(huds(plugin)).toEqual(["That script isn't in your script folders any more"]);
});

test("creates an executable script, and never over another", async () => {
  const { plugin, support } = await world({});
  const values = { title: "Say Hello", language: "Bash", mode: "Compact", argument: "Name", description: "", pack: "", confirm: false, edit: false };
  expect(await plugin.hook("create", "onSubmit", values, null)).toEqual({ pop: true });
  const path = join(support, "scripts/say-hello.sh");
  expect(statSync(path).mode & 0o777).toBe(0o755);
  await pick(plugin, path, "Ann");
  expect(huds(plugin)).toEqual(["Hello, Ann!"]);
  const before = readFileSync(path, "utf8");
  expect(await plugin.hook("create", "onSubmit", { ...values, argument: "" }, null)).toEqual({ reload: true });
  expect(readFileSync(path, "utf8")).toBe(before);
  expect((await plugin.render("create")).fields[0].error).toContain("already");
});

test("a home folder is refused", async () => {
  const { plugin } = await world({});
  for (const f of ["/", "/Users/me", "/home/you/"]) expect(await plugin.hook("add-folder", "onSubmit", { folders: [f] }, null)).toEqual({ reload: true });
});
