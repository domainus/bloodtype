// `@raycast/api`, `@raycast/utils` and Node shims against Blood Type's services.
import { expect, test } from "bun:test";
import { createHash, createHmac } from "node:crypto";
import { parse as parseQuery } from "node:querystring";
import { sample, type World } from "./harness";

/** Runs the body of a no-view command, and gives what it logged as JSON. */
async function run(imports: string, body: string, world: World = {}, options: any = {}) {
  const p = await sample(`${imports}\nexport default async function main(props: any) { const say = (v: any) => console.log(JSON.stringify(v)); ${body} }`, world, { mode: "no-view", ...options });
  const nav = await p.command("sample.main", { arguments: options.arguments || {} });
  return { p, nav, said: p.logs.map((l) => { try { return JSON.parse(l); } catch { return l; } }) };
}

test("preferences: secrets, defaults and dropdown values, read as a module loads", async () => {
  const manifest = { preferences: [
    { name: "token", type: "password", title: "Token", required: true }, { name: "size", type: "dropdown", title: "Size", default: "l", data: [{ title: "Large", value: "l" }, { title: "Small", value: "s" }] },
    { name: "on", type: "checkbox", label: "On", title: "On" }, { name: "name", type: "textfield", title: "Name", default: "x" },
  ] };
  const source = [`import { getPreferenceValues } from "@raycast/api"; const all = getPreferenceValues();`, "say(all);"] as const;
  const answer = (m: string) => (m === "Preferences.GetSecret" ? "hush" : null);
  expect((await run(...source, { answer }, { manifest })).said).toEqual([{ token: "hush", size: "l", on: false, name: "x" }]);
  expect((await run(...source, { answer, prefs: { "extension.size": "Small", "extension.on": true } }, { manifest })).said[0]).toMatchObject({ size: "s", on: true });
  await expect(run(...source, {}, { manifest })).rejects.toThrow("Set Token in Settings");
});

test("a no-view command: toasts, HUD, storage, navigation and alerts", async () => {
  const { p, said, nav } = await run(`import { Cache, Clipboard, confirmAlert, LocalStorage, popToRoot, showHUD, showToast, Toast } from "@raycast/api";`, `
    const toast = await showToast({ style: Toast.Style.Animated, title: "Working" });
    const cache = new Cache({ namespace: "n" }); cache.subscribe((k) => say(["cache", k])); cache.set("a", "1");
    await LocalStorage.setItem("k", { deep: [1] });
    say([cache.get("a"), cache.has("b"), await LocalStorage.getItem("k"), await LocalStorage.getItem("none") === undefined, await LocalStorage.allItems()]);
    say([await Clipboard.readText(), await confirmAlert({ title: "Sure?" }), props.arguments.who]);
    toast.style = Toast.Style.Success; toast.title = "Done"; await Promise.resolve();
    await showHUD("Bye"); await popToRoot();`,
    { answer: (m) => (m === "Clipboard.ReadText" ? "clip" : m === "Alert.Confirm" ? true : null) }, { arguments: { who: "Ada" } });
  expect(said).toEqual([["cache", "a"], ["1", false, { deep: [1] }, true, { k: { deep: [1] } }], ["clip", true, "Ada"]]);
  const toasts = p.called("Toast.Show").map(([t]) => [t.style, t.title]);
  expect(toasts[0]).toEqual(["animated", "Working"]);
  expect(toasts.at(-1)).toEqual(["success", "Done"]);
  expect(p.called("HUD.Show")).toEqual([["Bye"]]);
  expect(nav).toMatchObject({ popToRoot: true });
});

test("a toast's buttons run", async () => {
  const { said } = await run(`import { showToast } from "@raycast/api";`, `
    await new Promise<void>((done) => showToast({ title: "Undo?", primaryAction: { title: "Undo", onAction: () => { say("undone"); done(); } } }));`,
    { answer: (m) => (m === "Toast.Show" ? "primary" : null) });
  expect(said).toEqual(["undone"]);
});

test("fetch and useFetch go through Http", async () => {
  const p = await sample(`import { List } from "@raycast/api"; import { useFetch } from "@raycast/utils";
    export default () => { const { data, isLoading, error } = useFetch<any>("https://api.example.com/items", { headers: { a: "b" }, onError: () => {} });
      return <List isLoading={isLoading}>{(data || []).map((d: any) => <List.Item key={d} title={d} />)}{error && <List.Item title={error.message} />}</List>; };`,
    { answer: (m) => (m === "Http.Fetch" ? { status: 200, headers: { "content-type": "application/json" }, body: '["one","two"]' } : null) });
  const list = await p.render("main");
  expect(list.isLoading).toBeUndefined();
  expect(list.items.map((i: any) => i.title)).toEqual(["one", "two"]);
  expect(p.called("Http.Fetch")[0]).toEqual(["https://api.example.com/items", { method: "GET", headers: { a: "b" } }]);
  p.answer = (m) => (m === "Http.Fetch" ? { status: 500, headers: {}, body: "" } : null);
  // The kept answer shows beside the failure.
  expect((await p.render("main")).items.map((i: any) => i.title)).toEqual(["one", "two", "HTTP 500"]);

  const post = await run(`import fetch from "node-fetch";`, `
    const r = await fetch("https://api.example.com/x", { method: "post", body: new URLSearchParams({ q: "a b" }) }); say([r.ok, r.status, await r.text()]);`,
    { answer: () => ({ status: 201, headers: {}, body: "made" }) });
  expect(post.said).toEqual([[true, 201, "made"]]);
  expect(post.p.called("Http.Fetch")[0][1]).toMatchObject({ method: "POST", body: "q=a+b" });
});

test("rows that take too long arrive by onLoadMore", async () => {
  const p = await sample(`import { List } from "@raycast/api"; import { usePromise } from "@raycast/utils";
    export default () => { const { data, isLoading } = usePromise(async () => (await fetch("https://api.example.com")).text());
      return <List isLoading={isLoading}>{data && <List.Item title={data} />}</List>; };`, { answer: (m) => (m === "Http.Fetch" ? undefined : null) });
  const first = await p.render("main");
  expect(first).toMatchObject({ isLoading: true, items: [], pagination: { hasMore: true } });
  const more = p.hook("main", "onLoadMore", null);
  await Bun.sleep(20);
  // The first call the plugin made has the first id.
  p.host.settle(1, true, { status: 200, headers: {}, body: "late" });
  expect((await more).items.map((i: any) => i.title)).toEqual(["late"]);
}, 10000);

test("pages load as the list asks for them", async () => {
  const p = await sample(`import { List } from "@raycast/api"; import { usePromise } from "@raycast/utils";
    export default () => { const { data, pagination } = usePromise(() => async ({ page }: any) => ({ data: ["p" + page], hasMore: page < 1 }));
      return <List pagination={pagination}>{(data || []).map((d: string) => <List.Item key={d} title={d} />)}</List>; };`);
  expect(await p.render("main")).toMatchObject({ items: [{ title: "p0" }], pagination: { hasMore: true } });
  expect(await p.hook("main", "onLoadMore", null)).toMatchObject({ items: [{ title: "p0" }, { title: "p1" }], pagination: { hasMore: false } });
});

test("cached state, mutate and frecency survive in the store", async () => {
  const p = await sample(`import { Action, ActionPanel, List } from "@raycast/api"; import { useCachedState, useFrecencySorting, usePromise } from "@raycast/utils";
    let saved = 1;
    export default () => { const [n, setN] = useCachedState("n", 5); const { data, visitItem } = useFrecencySorting([{ id: "a" }, { id: "b" }]);
      const { data: value, mutate } = usePromise(async () => saved);
      return <List navigationTitle={n + "/" + value}>{data.map((d: any) => <List.Item key={d.id} id={d.id} title={d.id} actions={<ActionPanel>
        <Action title="Visit" onAction={async () => { setN((x: number) => x + 1); await visitItem(d); await mutate((async () => { saved = 2; })()); }} /></ActionPanel>} />)}</List>; };`);
  expect(await p.render("main")).toMatchObject({ title: "5/1", items: [{ id: "a" }, { id: "b" }] });
  await p.hook("main", "onAction", "visit", "b", null);
  expect(await p.render("main")).toMatchObject({ title: "6/2", items: [{ id: "b" }, { id: "a" }] });
});

test("child_process and fs run programs, without the shell reading a path", async () => {
  const answer = (m: string, args: any[]) => {
    if (m !== "Process.Run") return null;
    if (args[1].join(" ").includes("missing")) return { status: 1, stdout: "", stderr: "cat: missing: No such file or directory" };
    return { status: 0, stdout: args[1].join(" ").includes("ls -1Ap") ? "a.txt\nsub/\n" : "out\n", stderr: "" };
  };
  const { p, said } = await run(`import { execFile, execSync } from "child_process"; import { promisify } from "util"; import fs, { existsSync } from "fs"; import { readFile } from "node:fs/promises"; import { homedir } from "os";`, `
    say((await promisify(execFile)("git", ["status"])).stdout);
    say(await readFile("~/$(x) y", "utf8"));
    say(await fs.promises.readdir("/d"));
    say(await readFile("missing", "utf8").catch((e) => e.code));
    for (const f of [() => execSync("ls"), () => existsSync("/x")]) try { f(); } catch (e: any) { say(e.message); }
    say(homedir());`, { answer });
  expect(said.slice(0, 4)).toEqual(["out\n", "out\n", ["a.txt", "sub"], "ENOENT"]);
  expect(said[4]).toContain("not available synchronously in the Blood Type sandbox");
  expect(said[5]).toContain("use fs.promises");
  expect(said[6]).toBe("/Users/demo");
  const runs = p.called("Process.Run");
  expect(runs[0].slice(0, 2)).toEqual(["git", ["status"]]);
  expect(runs[1][1]).toEqual(["-c", 'cat -- "$1"', "sh", "/Users/demo/$(x) y"]);
});

test("path, crypto and the globals Psychoscript lacks", async () => {
  const { said } = await run(`import path from "path"; import { createHash, createHmac, randomUUID } from "crypto"; import { basename } from "node:path"; import { URL as U } from "url"; import { format } from "util"; import { EventEmitter } from "events";`, `
    say([path.join("/a", "../b", "c.txt"), path.extname("x.tar.gz"), basename("/q/w.e", ".e"), path.resolve("/a", "b", "..", "c"), path.relative("/a/b", "/a/c/d"), path.dirname("/a/b")]);
    say(["md5", "sha1", "sha256"].map((h) => createHash(h).update("héllo ").update("w".repeat(100)).digest("hex")));
    say([createHmac("sha256", "key").update("body").digest("base64"), randomUUID().length]);
    say([new U("https://a.example/b?c=1").searchParams.get("c"), format("%s is %d", "x", 3)]);
    const e = new EventEmitter(); e.once("hi", (v: any) => say(["hi", v])); e.emit("hi", 1); e.emit("hi", 2);
    const c = new AbortController(); c.abort(); say([c.signal.aborted, typeof globalThis, typeof process.env, process.platform]);`);
  expect(said[0]).toEqual(["/b/c.txt", ".gz", "w", "/a/c", "../c/d", "/a"]);
  expect(said[1]).toEqual(["md5", "sha1", "sha256"].map((h) => createHash(h).update("héllo " + "w".repeat(100)).digest("hex")));
  expect(said[2]).toEqual([createHmac("sha256", "key").update("body").digest("base64"), 36]);
  expect(said[3]).toEqual(["1", "x is 3"]);
  expect(said[4]).toEqual(["hi", 1]);
  expect(said[5]).toEqual([true, "object", "object", "darwin"]);
});

test("Vicinae's extensions import the same API by its own name", async () => {
  const { p } = await run(`import { runInTerminal } from "@vicinae/api";`, `await runInTerminal(["htop", "-d", "5"], { workingDirectory: "/tmp" }); await runInTerminal(["ls"], { hold: true });`, { answer: (m) => (m === "Process.Run" ? { status: 0, stdout: "", stderr: "" } : null) });
  const [plain, held] = p.called("Process.Run");
  expect([plain[1].slice(2), plain[2]]).toEqual([["sh", "htop", "-d", "5"], { cwd: "/tmp" }]);
  expect([held[1][3], held[1].at(-1)]).toEqual(["sh", "ls"]);
});

test("the rest of the API", async () => {
  const { p, said, nav } = await run(`import { AI, environment, getApplications, getFrontmostApplication, getSelectedText, launchCommand, LaunchType, open, trash } from "@raycast/api";`, `
    say([await getSelectedText(), (await getFrontmostApplication()).name, await getApplications(), await AI.ask("hm")]);
    await open("https://example.com"); await open("/tmp/x", "TextEdit"); await trash(["/tmp/x"]);
    await launchCommand({ name: "main", type: LaunchType.UserInitiated, arguments: { a: "1" } });
    await launchCommand({ name: "x", extensionName: "other", type: LaunchType.UserInitiated }).catch((e) => say(e.message));
    say([environment.commandName, environment.extensionName, environment.launchType, props.launchType]);`, {
    answer: (m, a) => {
      if (m === "Selection.Get") return "sel";
      if (m === "Apps.Frontmost") return { name: "Safari", path: "/Applications/Safari.app", bundleId: "com.apple.Safari" };
      if (m === "BloodType.Run") return a[0] === "actions" ? { items: [{ action: "app:com.apple.Safari", title: "Safari" }] } : a[0] === "ai.ask" ? { text: "yes" } : {};
      return null;
    },
  });
  expect(said[0]).toEqual(["sel", "Safari", [{ name: "Safari", path: "", bundleId: "com.apple.Safari" }], "yes"]);
  expect(said[1]).toContain("only this extension's own commands");
  expect(said[2]).toEqual(["main", "sample", "userInitiated", "userInitiated"]);
  expect([p.called("Open.Url"), p.called("Open.With"), p.called("Files.Trash")]).toEqual([[["https://example.com"]], [["/tmp/x", "TextEdit"]], [[["/tmp/x"]]]]);
  expect(p.called("BloodType.Run").at(-1)).toEqual(["run", { action: "plugin:sample.main", arguments: { a: "1" } }]);
  expect(nav).toBeNull();
});

test("querystring, string_decoder and timers", async () => {
  const text = "a=1&a=2&b=x%20y+z&c&bad=%zz&=e";
  const { said } = await run(`import qs from "querystring"; import { StringDecoder } from "node:string_decoder"; import { setTimeout as later, clearTimeout as stop, setInterval as every, clearInterval as cease } from "timers";`, `
    say(qs.parse(${JSON.stringify(text)})); say(qs.stringify({ a: [1, 2], b: "x y&z", c: true, d: null })); say(qs.parse("a:1;b:2", ";", ":"));
    const pieces = (name: string, bytes: number[]) => { const d = new StringDecoder(name); return bytes.map((b) => d.write(Buffer.from([b]))).concat(d.end()); };
    say(pieces("utf8", [0x61, 0xc3, 0xa9, 0xe2, 0x82, 0xac, 0xf0, 0x9f, 0x98, 0x80])); say(pieces("base64", [1, 2, 3, 4])); say(pieces("hex", [255, 1]));
    stop(later(() => say("never"), 1));
    await new Promise<void>((done) => later((v: any) => { say(v); done(); }, 1, "late"));
    let n = 0; await new Promise<void>((done) => { const id = every(() => { if (++n === 2) { cease(id); done(); } }, 1); }); say(n);`);
  expect(said[0]).toEqual({ ...parseQuery(text) });
  expect(said.slice(1)).toEqual([
    "a=1&a=2&b=x%20y%26z&c=true&d=", { a: "1", b: "2" },
    ["a", "", "é", "", "", "€", "", "", "", "😀", ""], ["", "", "AQID", "", "BA=="], ["ff", "01", ""], "late", 2,
  ]);
});

test("process.kill sends its signal with kill", async () => {
  const ran = (status: number) => ({ answer: (m: string) => (m === "Process.Run" ? { status, stdout: "", stderr: "No such process\n" } : null) });
  const { p, said } = await run(`import { kill } from "process";`, `say(process.kill(42)); say(kill(43, "SIGKILL")); try { process.kill(42, 0); } catch (e: any) { say(e.message); } await new Promise((r) => setTimeout(r, 5));`, ran(1));
  expect(p.called("Process.Run").map(([program, args]) => [program, args])).toEqual([["/bin/kill", ["-TERM", "--", "42"]], ["/bin/kill", ["-KILL", "--", "43"]]]);
  expect(said.slice(0, 2)).toEqual([true, true]);
  expect(said[2]).toContain("process.kill(pid, 0) isn't available");
  expect(said[3]).toBe("process.kill 42: No such process");
});
