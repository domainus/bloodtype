// Menu-bar lists, windows, AI, SQL, links and the smaller parts of `@raycast/api` and `@raycast/utils`.
import { expect, test } from "bun:test";
import { build } from "../src/build";
import { extension, sample, type World } from "./harness";

async function run(imports: string, body: string, world: World = {}, options: any = {}) {
  const p = await sample(`${imports}\nexport default async function main() { const say = (v: any) => console.log(JSON.stringify(v)); ${body} }`, world, { mode: "no-view", ...options });
  await p.command("sample.main");
  return { p, said: p.logs.map((l) => { try { return JSON.parse(l); } catch { return l; } }) };
}

test("a menu-bar command is a list whose rows act on Enter", async () => {
  const p = await sample(`import { environment, MenuBarExtra, open } from "@raycast/api"; import { useState } from "react";
    export default function Bar() { const [n, set] = useState(0);
      return <MenuBarExtra icon="x.png" title={"N " + n} isLoading={false}>
        <MenuBarExtra.Item title={environment.commandMode} />
        <MenuBarExtra.Section title="Do">
          <MenuBarExtra.Item title="Add" subtitle="one" shortcut={{ modifiers: ["cmd"], key: "a" }} onAction={(e) => set(n + e.type.length)} alternate={<MenuBarExtra.Item title="Reset" onAction={() => set(0)} />} />
          <MenuBarExtra.Separator />
          <MenuBarExtra.Submenu title="More"><MenuBarExtra.Section><MenuBarExtra.Item title="Deep" onAction={() => open("https://a.b")} /></MenuBarExtra.Section></MenuBarExtra.Submenu>
        </MenuBarExtra.Section>
        <MenuBarExtra.Submenu title="Top"><MenuBarExtra.Item title="Low" /></MenuBarExtra.Submenu>
      </MenuBarExtra>; }`, {}, { mode: "menu-bar" });
  const list = await p.render("main");
  expect(list).toMatchObject({ kind: "list", title: "N 0", items: [{ title: "menu-bar" }] });
  expect(list.items[0].actions).toBeUndefined();
  expect(list.sections.map((s: any) => [s.title, s.items.map((i: any) => i.title)])).toEqual([["Do", ["Add", "Deep"]], ["Top", ["Low"]]]);
  const [add, deep] = list.sections[0].items;
  expect(add.actions.map((a: any) => [a.title, a.shortcut])).toEqual([["Run", "cmd+a"], ["Reset", undefined]]);
  expect(deep.accessories).toEqual([{ text: "More" }]);
  expect(await p.hook("main", "onAction", add.actions[0].id, add.id, null)).toEqual({ reload: true });
  expect((await p.render("main")).title).toBe("N 10");
  await p.hook("main", "onAction", deep.actions[0].id, deep.id, null);
  expect(p.called("Open.Url")).toEqual([["https://a.b"]]);
});

const SCREENS = [{ id: 1, frame: { x: 0, y: 0, w: 1000, h: 800 } }, { id: 2, frame: { x: 1000, y: 0, w: 2000, h: 1000 } }];
const near = { pid: 7, index: 0, id: 70, app: "Notes", title: "n", frame: { x: 10, y: 20, w: 300, h: 200 }, minimized: false, fullscreen: false };
const far = { pid: 8, index: 1, id: 80, app: "Mail", title: "m", frame: { x: 1100, y: 50, w: 400, h: 300 }, minimized: false, fullscreen: false };

test("WindowManagement reads and moves windows", async () => {
  const answers: any = { "Windows.Screens": SCREENS, "Windows.List": [near, far], "Windows.Focused": far, "Apps.Running": [{ pid: 8, name: "Mail", path: "/M.app", bundleId: "com.mail" }] };
  const { p, said } = await run(`import { WindowManagement as W, environment } from "@raycast/api";`, `
    const w = await W.getActiveWindow(); say(w); say((await W.getWindowsOnActiveDesktop()).length); say((await W.getDesktops()).map((d) => [d.id, d.active])); say(environment.canAccess(W));
    await W.setWindowBounds({ id: w.id, bounds: { position: { x: 5 }, size: { width: 600 } } });
    await W.setWindowBounds({ id: w.id, bounds: { position: { x: 0, y: 0 } }, desktopId: "1" });
    await W.setWindowBounds({ id: w.id, bounds: "fullscreen" });`, { answer: (m) => answers[m] ?? null });
  expect(said[0]).toMatchObject({ active: true, desktopId: "2", application: { name: "Mail", bundleId: "com.mail" }, bounds: { position: { x: 100, y: 50 }, size: { width: 400, height: 300 } } });
  expect(said.slice(1)).toEqual([1, [["1", false], ["2", true]], true]);
  expect(p.called("Windows.Move").map((a) => a.slice(0, 2))).toEqual([
    [{ pid: 8, index: 1, id: 80 }, { x: 1005, y: 50, w: 600, h: 300 }], [{ pid: 8, index: 1, id: 80 }, { x: 0, y: 0, w: 400, h: 300 }],
  ]);
  expect(p.called("Windows.SetFullscreen")).toEqual([[{ pid: 8, index: 1, id: 80 }, true]]);
});

test("BrowserExtension lists tabs by number and reads one", async () => {
  const answer = (m: string) => (m === "Browser.Tabs" ? [{ id: "7.31", url: "https://a.example/", title: "A", active: true, browser: "Firefox" }] : m === "Browser.Content" ? { title: "A", url: "https://a.example/", text: "Hello" } : null);
  const { p, said } = await run(`import { BrowserExtension } from "@raycast/api";`, `
    const [tab] = await BrowserExtension.getTabs(); say([tab.id, tab.url, tab.active]);
    say(await BrowserExtension.getContent({ tabId: tab.id, cssSelector: "main", format: "text" })); say(await BrowserExtension.getContent());
    await BrowserExtension.getContent({ tabId: 9 }).catch((e) => say(e.message));`, { answer });
  expect(said).toEqual([[1, "https://a.example/", true], "Hello", "Hello", "That tab isn't in the last list: call getTabs first"]);
  expect(p.called("Browser.Content")).toEqual([[{ tab: "7.31", selector: "main", format: "text" }], [{}]]);
});

test("AI.ask answers whole and as an event, and useAI holds it", async () => {
  const answer = (m: string, a: any[]) => (m === "BloodType.Run" && a[0] === "ai.ask" ? { text: "Hi " + a[1].prompt } : null);
  const { said } = await run(`import { AI, BrowserExtension, environment } from "@raycast/api";`, `
    const asked = AI.ask("Ann", { model: AI.Model["OpenAI_GPT-4o"], creativity: AI.Creativity.Low }); asked.on("data", (t) => say(["data", t])); say(await asked);
    say([environment.canAccess(AI), environment.canAccess(BrowserExtension)]);`, { answer });
  expect(said).toEqual([["data", "Hi Ann"], "Hi Ann", [true, true]]);
  const p = await sample(`import { Detail } from "@raycast/api"; import { useAI } from "@raycast/utils"; export default () => { const { data, isLoading } = useAI("Bo", { stream: true }); return <Detail markdown={isLoading ? "…" : data} />; };`, { answer });
  expect((await p.render("main")).markdown).toBe("Hi Bo");
});

test("SQL goes to sqlite3, and to a copy while the database is locked", async () => {
  let locked = false;
  const answer = (m: string, a: any[]) => {
    if (m !== "Process.Run") return null;
    if (a[0] === "mktemp") return { status: 0, stdout: "/tmp/d\n", stderr: "" };
    if (a[0] === "sqlite3" && a[1].includes("/db") && locked) return { status: 1, stdout: "", stderr: "Error: in prepare, database is locked (5)" };
    return { status: 0, stdout: a[0] === "sqlite3" ? '[{"n":1}]\n' : "", stderr: "" };
  };
  const p = await sample(`import { List } from "@raycast/api"; import { useSQL } from "@raycast/utils";
    export default () => { const { data, permissionView } = useSQL<{ n: number }>("/db", "select 1; -- $(x)"); return permissionView || <List>{(data || []).map((r) => <List.Item key={r.n} title={"row " + r.n} />)}</List>; };`, { answer });
  expect((await p.render("main")).items[0].title).toBe("row 1");
  expect(p.called("Process.Run").map((a) => a.slice(0, 2))).toEqual([["sqlite3", ["-readonly", "-json", "/db", "select 1; -- $(x)"]]]);
  locked = true;
  const { p: q, said } = await run(`import { executeSQL } from "@raycast/utils";`, `say(await executeSQL("/db", "select 1"));`, { answer });
  expect(said).toEqual([[{ n: 1 }]]);
  expect(q.called("Process.Run").map((a) => a[0])).toEqual(["sqlite3", "mktemp", "cp", "cp", "sqlite3", "rm"]);
});

test("a database macOS keeps from Blood Type says how to open it", async () => {
  const p = await sample(`import { List } from "@raycast/api"; import { useSQL } from "@raycast/utils";
    export default () => { const { permissionView } = useSQL("/db", "select 1", { permissionPriming: "To read notes.", onError: () => {} }); return permissionView || <List />; };`,
    { answer: (m) => (m === "Process.Run" ? { status: 1, stdout: "", stderr: "Error: authorization denied" } : null) });
  const view = await p.render("main");
  expect(view.markdown).toContain("Full Disk Access\n\nTo read notes.");
  expect(view.actions[0]).toMatchObject({ kind: "Open", title: "Open System Settings" });
});

test("useStreamJSON reads once and pages", async () => {
  const p = await sample(`import { List } from "@raycast/api"; import { useStreamJSON } from "@raycast/utils";
    export default () => { const { data, pagination } = useStreamJSON<any>("https://a.b/all.json", { dataPath: /^deep\\.rows$/, filter: (r) => r.n > 0, transform: (r) => ({ n: r.n * 10 }), pageSize: 2, initialData: [] });
      return <List pagination={pagination}>{data.map((r: any) => <List.Item key={r.n} title={String(r.n)} />)}</List>; };`,
    { answer: (m) => (m === "Http.Fetch" ? { status: 200, headers: {}, body: '{"other":[9],"deep":{"rows":[{"n":0},{"n":1},{"n":2},{"n":3}]}}' } : null) });
  const first = await p.render("main");
  expect([first.items.map((i: any) => i.title), first.pagination.hasMore]).toEqual([["10", "20"], true]);
  const next = await p.hook("main", "onLoadMore", null, "", null);
  expect([next.items.map((i: any) => i.title), next.pagination.hasMore]).toEqual([["10", "20", "30"], false]);
  expect(p.called("Http.Fetch").length).toBe(1);
});

test("deeplinks run the extension's own commands, and Raycast's own do nothing", async () => {
  const { p, said } = await run(`import { open } from "@raycast/api"; import { createDeeplink } from "@raycast/utils";`, `
    const link = createDeeplink({ command: "main", arguments: { q: "a b&c" }, context: { n: 1 } }); say(link);
    await open(link); await open("raycast://confetti"); await open("raycast://extensions/x/other/go").catch((e) => say(e.message));`, {}, { manifest: { author: "ann" } });
  expect(said.filter((s) => typeof s === "string" && s.startsWith("raycast://e"))).toEqual(["raycast://extensions/ann/sample/main?arguments=%7B%22q%22%3A%22a%20b%26c%22%7D&context=%7B%22n%22%3A1%7D"]);
  expect(p.called("BloodType.Run")).toEqual([["run", { action: "plugin:sample.main", arguments: { q: "a b&c" }, context: { n: 1 } }]]);
  expect(said.at(-1)).toContain("another Raycast extension");
  expect(p.called("Open.Url")).toEqual([]);
});

test("frecency: what is used now comes first, and withCache keeps answers", async () => {
  const day = 86_400_000, at = (days: number, score: number) => ({ score, at: Date.now() - days * day });
  const p = await sample(`import { List, ActionPanel, Action } from "@raycast/api"; import { useFrecencySorting } from "@raycast/utils";
    export default () => { const { data, visitItem } = useFrecencySorting(["c", "a", "b", "z"].map((id) => ({ id })), { sortUnvisited: (x, y) => x.id.localeCompare(y.id) });
      return <List>{data.map((d) => <List.Item key={d.id} id={d.id} title={d.id} actions={<ActionPanel><Action title="Visit" onAction={() => visitItem(d)} /></ActionPanel>} />)}</List>; };`,
    { store: { "state:frecency::visits": { a: at(60, 20), b: at(0, 2) } } });
  const order = async () => (await p.render("main")).items.map((i: any) => i.id).join("");
  expect(await order()).toBe("bacz");
  for (let i = 0; i < 3; i++) { await p.hook("main", "onAction", "visit", "z", null); }
  expect(await order()).toBe("zbac");

  const { said } = await run(`import { withCache } from "@raycast/utils";`, `
    let n = 0; const get = withCache(async (k: string) => k + ++n); say([await get("a"), await get("a"), await get("b")]); get.clearCache(); say(await get("a"));`);
  expect(said).toEqual([["a1", "a1", "b2"], "a3"]);
});

test("files copy as files where the launcher can, and older names still work", async () => {
  const { p, said } = await run(`import { Clipboard, copyTextToClipboard, getLocalStorageItem, setLocalStorageItem, ToastStyle } from "@raycast/api";`, `
    await Clipboard.copy({ file: "/a/b.png" }).catch((e) => say(e.message));
    await copyTextToClipboard("t"); await setLocalStorageItem("k", 1); say([await getLocalStorageItem("k"), ToastStyle.Success]);`);
  const files = p.called("Clipboard.WriteFiles");
  if (files.length) expect(files).toEqual([[["/a/b.png"]]]);
  else expect(said[0]).toContain("can only copy and paste text");
  expect(p.called("Clipboard.WriteText")).toEqual([["t"]]);
  expect(said.at(-1)).toEqual([1, "SUCCESS"]);
});

test("an extension gets the permissions its API calls need", async () => {
  const of = async (source: string) => (await build(extension({ commands: [{ name: "main", title: "Main", mode: "no-view" }] }, { "src/main.ts": `${source}\nexport default () => {};` }))).permissions;
  expect(await of(`import { useSQL } from "@raycast/utils"; export const a = useSQL;`)).toEqual(["process"]);
  expect(await of(`import { WindowManagement } from "@raycast/api"; export const a = WindowManagement;`)).toEqual(["accessibility"]);
  expect(await of(`import { useAI } from "@raycast/utils"; export const a = useAI;`)).toEqual(["bloodtype"]);
});
