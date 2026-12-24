// The Raycast Store plugin: its helper (src/store.ts) against a pretend GitHub, and the plugin
// itself under runtime.js.
import { expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { REPO } from "../src/contract";
import { download, idOf, install, OUTSIDE, prepare, StoreError, strays, told, UNFIT } from "../src/store";
import { startFolder } from "./harness";

const COMMIT = "a".repeat(40);
const temp = () => mkdtempSync(join(tmpdir(), "raycast-store-"));
const FILES: Record<string, string> = {
  "package.json": JSON.stringify({ name: "coin", title: "Flip Coin", commands: [{ name: "flip", title: "Flip", mode: "no-view" }], dependencies: { "@raycast/api": "^1.0.0" }, devDependencies: { typescript: "^5.0.0" } }),
  "src/flip.ts": `import { Clipboard } from "@raycast/api"; export default () => Clipboard.copy("heads");`,
};

/** GitHub, holding `files` of extensions/coin. */
function github(files: Record<string, string>, extra: any[] = []) {
  const asked: string[] = [];
  const get = async (url: string) => {
    asked.push(url);
    if (url.startsWith("https://api.github.com/")) return Response.json({ truncated: false, tree: Object.keys(files).map((path) => ({ path, mode: "100644", type: "blob", size: files[path].length })).concat(extra) });
    const path = decodeURIComponent(url.split(`${COMMIT}/extensions/coin/`)[1]);
    return path in files ? new Response(files[path]) : new Response("", { status: 404 });
  };
  return { get, asked };
}
async function failure(work: Promise<any>): Promise<StoreError> { try { await work; } catch (e) { return e as StoreError; } throw new Error("it didn't fail"); }

test("an extension's id can't be a built-in plugin's", () => {
  expect(idOf("extensions/timers/")).toBe("raycast-timers");
  expect(idOf("extensions/System_Tools")).toBe("raycast-system-tools");
});

test("a download takes the source at its commit, without settings, screenshots, tests or links", async () => {
  const hub = github({ ...FILES, "metadata/1.png": "x", "bunfig.toml": "preload = 1", ".npmrc": "registry=x", "src/flip.test.ts": "x" }, [{ path: "src/out", mode: "120000", type: "blob", size: 9 }]);
  const to = temp();
  await download({ path: "extensions/coin", commit: COMMIT }, to, hub.get);
  expect(hub.asked.length).toBe(3);
  expect(readFileSync(join(to, "src/flip.ts"), "utf8")).toBe(FILES["src/flip.ts"]);
  for (const f of ["metadata", "bunfig.toml", ".npmrc", "src/out", "src/flip.test.ts"]) expect(existsSync(join(to, f))).toBe(false);
});

test("a download refuses paths outside the extension", async () => {
  const hub = github(FILES);
  for (const path of ["extensions/../x", "scripts/x", "extensions/a/b", "/etc"]) expect((await failure(download({ path, commit: COMMIT }, temp(), hub.get))).message).toContain("isn't an extension's folder");
  expect((await failure(download({ path: "extensions/coin", commit: "main" }, temp(), hub.get))).message).toContain("isn't a commit");
  expect(hub.asked).toEqual([]);
  const sly = github(FILES, [{ path: "../../evil", mode: "100644", type: "blob", size: 1 }]);
  expect((await failure(download({ path: "extensions/coin", commit: COMMIT }, temp(), sly.get))).message).toContain("outside its folder");
});

test("a prepared extension installs, and updates only what the store installed", async () => {
  const staged = join(temp(), "raycast-coin"), plugins = join(temp(), "plugins");
  const ready = await prepare({ path: "extensions/coin", commit: COMMIT }, staged, github(FILES).get);
  expect(ready).toEqual({ id: "raycast-coin", title: "Flip Coin", way: "sandbox", commands: ["Flip"], permissions: [{ name: "clipboard.write", about: "Copy text and paste it into the previous app" }], warnings: [] });
  expect(await install(staged, plugins)).toEqual({ id: "raycast-coin", warnings: [] });
  expect(existsSync(staged)).toBe(false);
  expect(readFileSync(join(plugins, "raycast-coin/plugin.toml"), "utf8")).toContain('id = "raycast-coin"');

  await prepare({ path: "extensions/coin", commit: COMMIT }, staged, github({ ...FILES, "src/flip.ts": FILES["src/flip.ts"].replace("heads", "tails") }).get);
  await install(staged, plugins);
  expect(readFileSync(join(plugins, "raycast-coin/init.js"), "utf8")).toContain("tails");

  await prepare({ path: "extensions/coin", commit: COMMIT }, staged, github(FILES).get);
  writeFileSync(join(plugins, "raycast-coin/plugin.toml"), 'id = "raycast-coin"');
  await expect(install(staged, plugins)).rejects.toThrow("didn't come from the store");
});

test("an extension that can't be translated says why in plain words", async () => {
  const why = await failure(prepare({ path: "extensions/coin", commit: COMMIT }, join(temp(), "x"), github({ ...FILES, "src/flip.ts": `import gone from "./gone"; export default () => gone;` }).get));
  expect(why.message).toBe(UNFIT);
  expect(why.reasons.join("\n")).toBe('src/flip.ts:1: Could not resolve: "./gone"');
  expect(told(['a.ts:1: "OAuth" from @raycast/api isn\'t supported (docs)', 'b.ts:2: "swift:../swift" is native code, which', 'c.ts:3: "useSQL" from @raycast/utils isn\'t supported (docs)'])).toEqual([
    "Part of it is native code (Swift)", "It signs in in a way Blood Type doesn't have", "It uses functions that Blood Type doesn't have: useSQL",
  ]);
});

test("an extension that needs Node says that it leaves the sandbox", async () => {
  const staged = join(temp(), "raycast-coin");
  const ready = await prepare({ path: "extensions/coin", commit: COMMIT }, staged, github({ ...FILES, "src/flip.ts": `import { readFileSync } from "fs"; import { Clipboard } from "@raycast/api"; export default () => Clipboard.copy(readFileSync("/x", "utf8"));` }).get);
  expect([ready.way, ready.permissions[0]]).toEqual(["bun", { name: "process", about: OUTSIDE }]);
  expect(ready.permissions.map((p) => p.name)).toEqual(["process", "clipboard.write"]);
  expect(existsSync(join(staged, "raycast.bun/main.mjs"))).toBe(true);
});

test("a package that came with a tool is installed at the version the author had", async () => {
  const dir = temp();
  mkdirSync(join(dir, "src"));
  writeFileSync(join(dir, "package.json"), JSON.stringify({ dependencies: { "@raycast/api": "1" }, devDependencies: { tool: "1" } }));
  writeFileSync(join(dir, "package-lock.json"), JSON.stringify({ packages: { "node_modules/is-odd": { version: "3.0.1" }, "node_modules/unused": { version: "1.0.0" }, "node_modules/react": { version: "19.0.0" } } }));
  writeFileSync(join(dir, "src/a.tsx"), `import odd from "is-odd"; import React from "react"; import type { X } from "unused"; import "./b"; export default odd(React);`);
  expect(strays(dir)).toEqual({ "is-odd": "3.0.1", react: "19.0.0" });
});

const raw = (name: string, commit = COMMIT) => ({
  name, title: name.toUpperCase(), description: `About *${name}*`, author: { name: "Ann", handle: "ann" }, store_url: `https://www.raycast.com/ann/${name}`, source_url: "https://github.com/x",
  relative_path: `extensions/${name}/`, commit_sha: commit, download_count: 136366, platforms: ["macOS"], categories: ["Fun"], updated_at: 1798111147, icons: { light: "https://files.raycast.com/abc", dark: null },
  commands: [{ title: "Go", description: "Goes", mode: "view" }],
});
const VIEW = "store";

/** The store, over a pretend network and computer. `says` answers the helper. */
async function store(says: Record<string, any> = {}, kept: any = {}, plugins: any[] = [], web?: (url: string) => any) {
  const alerts: any[] = [], urls: string[] = [], runs: any[] = [];
  const running = await startFolder(join(REPO, "plugins/raycast-store"), {
    store: kept, environment: { pluginPath: "/App/plugins/raycast-store", pluginsPath: "/me/plugins", supportPath: "/data/raycast-store/support" },
    answer: (method, args) => {
      if (method === "Http.Fetch") {
        urls.push(args[0]);
        if (web) {
          const got = web(args[0]);
          return got instanceof Error ? got : { status: got === null ? 500 : 200, headers: {}, body: typeof got === "string" ? got : JSON.stringify(got) };
        }
        const page = /page=(\d+)/.exec(args[0]);
        const data = args[0].includes("/extensions/") ? { ...raw("one"), metadata: ["https://files.raycast.com/shot", "javascript:x"] } : { data: page![1] === "1" ? Array.from({ length: 20 }, (_, i) => raw(["one", "two"][i] || `n${i}`)) : [raw("last")] };
        return { status: 200, headers: {}, body: JSON.stringify(data) };
      }
      if (method === "BloodType.Run") return args[0] === "plugins.list" ? { reply: "plugins", plugins: runs.some((r) => r[1][1] === "install") && says.starts !== false ? plugins.concat({ id: "raycast-one", origin: "user" }) : plugins }
        : args[0] === "plugins.log" ? { reply: "plugin-log", entries: says.starts === false ? [{ kind: "error", text: "SyntaxError: no\nat 1" }] : [] } : { reply: "done" };
      if (method === "Alert.Confirm") { alerts.push(args[0]); return true; }
      if (method === "Process.Run") { runs.push(args); const a = says[args[1][1]]; return a instanceof Error ? a : { status: a.ok ? 0 : 1, stdout: JSON.stringify(a) + "\n", stderr: "" }; }
      return null;
    },
  });
  return { running, alerts, urls, runs };
}

test("the store lists, searches and loads more", async () => {
  const { running, urls } = await store();
  const first = await running.render(VIEW, null, "", "all");
  expect(first.sections[0].items.length).toBe(20);
  expect(first.sections[0].items[0]).toMatchObject({ id: "raycast-one", title: "ONE", accessories: [{ text: "136k" }] });
  const next = await running.hook(VIEW, "onLoadMore", null, "", "all");
  expect([next.sections[0].items.length, next.pagination.hasMore]).toEqual([21, false]);
  await running.hook(VIEW, "onSearch", "a&b", null, "all");
  expect(urls[2]).toContain("/store_listings/search?q=a%26b&page=1");
  const page = await running.render("extension", { id: "raycast-one" });
  expect(page.markdown).toContain("About \\*one\\*");
  expect(page.markdown).toContain("https://files.raycast.com/shot");
  expect(page.markdown).not.toContain("javascript:");
});

test("an install shows the permissions, then moves the plugin in", async () => {
  const { running, alerts, runs } = await store({ prepare: { ok: true, commands: ["Go"], permissions: [{ name: "process", about: "Run programs on this computer" }], warnings: [] }, install: { ok: true, id: "raycast-one", warnings: [] } });
  await running.render(VIEW, null, "", "all");
  expect(await running.hook(VIEW, "onAction", "install", "raycast-one", null)).toEqual({ reload: true });
  expect(alerts).toHaveLength(1);
  expect(alerts[0].message).toContain("Run programs on this computer");
  expect(runs.map((r) => r[1])).toEqual([
    ["/App/raycast/store.ts", "prepare", "extensions/one", COMMIT, "/data/raycast-store/support/raycast-one"],
    ["/App/raycast/store.ts", "install", "/data/raycast-store/support/raycast-one", "/me/plugins"],
  ]);
  expect(running.store.installed["raycast-one"].commit).toBe(COMMIT);
});

test("an extension that doesn't start is taken out again", async () => {
  const { running, alerts } = await store({ prepare: { ok: true, commands: ["Go"], permissions: [], warnings: [] }, install: { ok: true, id: "raycast-one", warnings: [] }, starts: false });
  await running.render(VIEW, null, "", "all");
  await running.hook(VIEW, "onAction", "install", "raycast-one", null);
  expect(alerts[1].message).toContain("couldn't start it: SyntaxError: no");
  expect(running.called("BloodType.Run")).toContainEqual(["plugins.uninstall", { id: "raycast-one" }]);
  expect(running.store && running.store.installed).toBeUndefined();
});

test("an extension that can't be translated is told and remembered", async () => {
  const { running, alerts, runs } = await store({ prepare: { ok: false, unfit: true, error: UNFIT, reasons: ["Part of it is native code (Swift)"] } });
  await running.render(VIEW, null, "", "all");
  await running.hook(VIEW, "onAction", "install", "raycast-one", null);
  expect([alerts[0].message, runs.length]).toEqual(["• Part of it is native code (Swift)", 1]);
  const again = await running.render(VIEW, null, "", "all");
  expect(again.sections[0].items[0].accessories[0].tag).toBe("Can't install");
});

test("without Bun the store says where to get it", async () => {
  const { running, alerts } = await store({ prepare: new Error("`bun` is not installed") });
  await running.render(VIEW, null, "", "all");
  await running.hook(VIEW, "onAction", "install", "raycast-one", null);
  expect(alerts[0].title).toContain("Bun is needed");
  expect(running.called("Open.Url")).toEqual([["https://bun.sh"]]);
});

test("installed extensions show updates and uninstall", async () => {
  const listing = { id: "raycast-one", name: "one", handle: "ann", title: "ONE" };
  const kept = { installed: { "raycast-one": { commit: "old", listing }, "raycast-gone": { commit: "old", listing } } };
  const { running } = await store({}, kept, [{ id: "raycast-one", origin: "user" }]);
  const mine = await running.render(VIEW, null, "", "installed");
  expect(mine.items.map((i: any) => [i.id, i.accessories[0].tag])).toEqual([["raycast-one", "Update"]]);
  await running.hook(VIEW, "onAction", "uninstall", "raycast-one", null);
  expect(running.called("BloodType.Run")).toContainEqual(["plugins.uninstall", { id: "raycast-one" }]);
  expect(running.store.installed["raycast-one"]).toBeUndefined();
});

/** Raycast's API gone, and the repository in its place. `api` answers instead of failing. */
function hub(names: string[], options: { api?: any; github?: boolean; tree?: string } = {}) {
  return (url: string) => {
    if (url.startsWith("https://backend.raycast.com/")) return options.api === undefined ? null : options.api;
    if (options.github === false) return new Error("The internet connection is off");
    if (url.endsWith("/commits/main")) return COMMIT;
    if (url.includes("/git/trees/")) return { tree: names.map((path) => ({ path, type: "tree", sha: (options.tree || "1").repeat(40) })).concat({ path: "README.md", type: "blob", sha: "3".repeat(40) }) };
    const name = /extensions\/([^/]+)\/package\.json$/.exec(url)![1];
    return name === "broken" ? "{" : { name, title: name.toUpperCase(), description: "From Git", icon: "icon.png", author: "ann", owner: "acme", commands: [{ name: "go", title: "Go", mode: "view" }] };
  };
}
const API_FAILS = "Raycast's store answered 500";

test("when Raycast's API fails, the list comes from GitHub and says so", async () => {
  const names = ["zed", "broken", "coin", ...Array.from({ length: 25 }, (_, i) => `x${i}`)];
  const { running, urls } = await store({}, {}, [], hub(names));
  const first = await running.render(VIEW, null, "", "all");
  expect(first.sections.map((s: any) => [s.title, s.subtitle, s.items.length])).toEqual([["From GitHub, by Name", API_FAILS, 19]]);
  expect(first.sections[0].items[0]).toMatchObject({ id: "raycast-coin", title: "COIN", icon: { url: `https://raw.githubusercontent.com/raycast/extensions/${COMMIT}/extensions/coin/assets/icon.png` } });
  const next = await running.hook(VIEW, "onLoadMore", null, "", "all");
  expect(next.sections[0].items.at(-1).id).toBe("raycast-zed");
  const found = await running.hook(VIEW, "onSearch", "ze", null, "all");
  expect(found.sections[0].items.map((i: any) => i.id)).toEqual(["raycast-zed"]);
  // The API is left alone for a while, and the names are asked for once.
  expect(urls.filter((u) => u.includes("backend.raycast.com")).length).toBe(1);
  expect(urls.filter((u) => u.includes("api.github.com")).length).toBe(2);
  const page = await running.render("extension", { id: "raycast-coin" });
  expect(page.metadata.map((m: any) => m.title).filter(Boolean)).toEqual(["Author", "Status", "Made for", "Categories", "Source"]);
});

test("an answer of another shape counts as a failure", async () => {
  for (const api of ["<html>", { data: {} }, { data: [] }, { items: [] }, { data: [{ ...raw("one"), commit_sha: "main" }] }, { data: [{ ...raw("one"), relative_path: "../../etc" }] }, []]) {
    const { running } = await store({}, {}, [], hub(["coin"], { api }));
    expect((await running.render(VIEW, null, "", "all")).sections[0]).toMatchObject({ title: "From GitHub, by Name", subtitle: "Raycast's store changed how it answers" });
  }
  // A search may well find nothing, and one odd row is only left out.
  const { running } = await store({}, {}, [], hub(["coin"], { api: { data: [] } }));
  expect((await running.hook(VIEW, "onSearch", "zz", null, "all")).sections).toEqual([]);
  const odd = await store({}, {}, [], hub(["coin"], { api: { data: [raw("one"), raw("two"), { title: 4 }] } }));
  expect((await odd.running.render(VIEW, null, "", "all")).sections[0].items.length).toBe(2);
});

test("offline, the last good front page shows and can be searched", async () => {
  const online = await store();
  await online.running.render(VIEW, null, "", "all");
  const kept = online.running.store;
  expect(kept.front.items.length).toBe(20);
  const { running } = await store({}, kept, [], hub([], { github: false }));
  const first = await running.render(VIEW, null, "", "all");
  expect([first.sections[0].items.length, first.pagination.hasMore]).toEqual([20, true]);
  expect(first.sections[0].subtitle).toMatch(/^Saved \d{4}-\d\d-\d\d\. Raycast's store answered 500$/);
  const next = await running.hook(VIEW, "onLoadMore", null, "", "all");
  expect([next.sections[0].items.length, next.pagination.hasMore]).toEqual([20, false]);
  expect((await running.hook(VIEW, "onSearch", "two", null, "all")).sections[0].items.map((i: any) => i.id)).toEqual(["raycast-two"]);
  const none = await running.hook(VIEW, "onSearch", "nothing like it", null, "all");
  expect(none.emptyView).toMatchObject({ title: "Can't Reach Raycast's Store", description: `${API_FAILS}. The internet connection is off.` });
});

test("an extension from GitHub installs, and updates when its own folder changes", async () => {
  const says = { prepare: { ok: true, commands: ["Go"], permissions: [], warnings: [] }, install: { ok: true, id: "raycast-one" } };
  const { running, runs } = await store(says, {}, [], hub(["one"]));
  await running.render(VIEW, null, "", "all");
  await running.hook(VIEW, "onAction", "install", "raycast-one", null);
  expect(runs[0][1].slice(1, 4)).toEqual(["prepare", "extensions/one", COMMIT]);
  const kept = running.store, here = [{ id: "raycast-one", origin: "user" }];
  const tag = async (web: any, more: any = {}) => (await (await store({}, { ...kept, github: undefined, ...more }, here, web)).running.render(VIEW, null, "", "installed")).items[0].accessories[0].tag;
  kept.installed["raycast-one"].commit = "b".repeat(40); // Another extension moved the repository on.
  expect(await tag(hub(["one"]))).toBe("Installed");
  expect(await tag(hub(["one"], { tree: "2" }))).toBe("Update");
  // Raycast's API is back: its commit is another one, and only its date can tell.
  expect(await tag(hub(["one"], { api: { ...raw("one"), updated_at: 1 } }))).toBe("Installed");
  expect(await tag(hub(["one"], { api: { ...raw("one"), updated_at: Date.now() / 1000 + 60 } }))).toBe("Update");
});

test("the install question shows every permission and the first warnings, and sign-ins are remembered", async () => {
  const permissions = Array.from({ length: 9 }, (_, i) => ({ name: `p${i}`, about: `Permission ${i}` }));
  const warnings = ["It runs outside the sandbox", "It signs in to Acme, which needs setting up: x", "Third", "Fourth", "Fifth"];
  const { running, alerts } = await store({ prepare: { ok: true, commands: ["Go"], permissions, warnings }, install: { ok: true, id: "raycast-one" } });
  await running.render(VIEW, null, "", "all");
  await running.hook(VIEW, "onAction", "install", "raycast-one", null);
  expect(alerts[0].message.split("\n")).toEqual(["It asks to:", ...permissions.map((p) => `• ${p.about}`), "", "Good to know:", ...[warnings[1], warnings[0], warnings[2]].map((w) => `• ${w}`), "• and 2 more"]);
  const row = (await running.render(VIEW, null, "", "all")).sections[0].items[0];
  expect(row.accessories.find((a: any) => a.icon?.symbol === "key-round").tooltip).toContain("Signs in to Acme");
  expect((await running.render("extension", { id: "raycast-one" })).metadata).toContainEqual({ title: "Signs in to", text: "Acme, with your own token or client ID" });
});
