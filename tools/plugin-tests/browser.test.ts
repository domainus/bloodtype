import { expect, test } from "bun:test";
import { chmodSync, mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import past from "../../plugins/browser/history.js";
import marks from "../../plugins/browser/bookmarks.js";
import tabs from "../../plugins/browser/tabs.js";
import b from "../../plugins/browser/browsers.js";
import { browserHome } from "./browser-fixture";
import { calls, load } from "./harness";

function home(mac: boolean) {
    const dir = mkdtempSync(`${tmpdir()}/it's home `);
    browserHome(dir, mac);
    return dir;
}
const titles = (v: any) => v.items.map((i: any) => i.title);

test("an SQL question holds what is typed as text alone", () => {
    expect(past.literal("a'; DROP TABLE urls; --\n\0")).toBe("'a''; DROP TABLE urls; --  '");
    expect(past.question("chromium", "50%_\\ it's", 5)).toContain("(title LIKE '%50\\%\\_\\\\%' ESCAPE '\\' OR url LIKE '%50\\%\\_\\\\%' ESCAPE '\\') AND (title LIKE '%it''s%'");
});

test("bookmarks of every browser and profile, on Linux with Flatpak", async () => {
    const h = load("browser", { platform: "linux", env: { HOME: home(false) } });
    const all = await h.views.bookmarks.render({}, "", null);
    expect(all.dropdown.items.map((i: any) => i.title)).toEqual(["All Browsers", "Ardia", "Google Chrome · Work", "Google Chrome · Home", "Brave Browser", "Firefox"]);
    expect(titles(all)).toEqual(["Ardia page", "Blood Language", "MDN Web Docs", 'It\'s 100% "fine"', "Recipes", "Flatpak page", "News", "Mozilla"]);
    expect(all.items.map((i: any) => i.accessories[0]?.text)).toEqual(["Kept", undefined, "Docs / Web", undefined, undefined, undefined, "Reading", undefined]);
    expect(titles(h.views.bookmarks.onSearch("web docs", {}, null))).toEqual(["MDN Web Docs"]);
    expect(titles(h.views.bookmarks.onSearch("", {}, all.dropdown.items[3].value))).toEqual(["Recipes"]);
    h.views.bookmarks.onSearch("recipes", {}, null);
    expect(await h.views.bookmarks.onAction("open", "0")).toEqual({ close: true });
    expect(calls(h, "Open.With")).toEqual([["https://cooking.example/", "Google Chrome"]]);
});

test.if(process.platform === "darwin")("Safari's bookmarks and history on macOS, or why not", async () => {
    const dir = home(true);
    const h = load("browser", { platform: "macos", env: { HOME: dir }, prefs: { history: true } });
    const all = await h.views.bookmarks.render({}, "", null);
    const safari = all.dropdown.items.at(-1);
    expect(safari.title).toBe("Safari");
    const own = h.views.bookmarks.onSearch("", {}, safari.value);
    expect(own.items.map((i: any) => [i.title, i.tooltip, i.accessories[0]?.text])).toEqual([["Tom & Jerry", "https://tj.example/?a=1&b=2", undefined], ["Later", "https://later.example/", "Reading List"]]);
    const seen = await h.views.history.render({}, "", null);
    expect(seen.items.map((i: any) => [i.title, new Date(i.accessories[0].date).toISOString()])).toEqual([["Mozilla", "2026-12-24T09:00:00.000Z"], ["Apple", "2026-12-24T08:00:00.000Z"], ["Release notes", "2026-12-23T10:00:00.000Z"], ["100% done; it's", "2026-12-20T10:00:00.000Z"]]);
    chmodSync(`${dir}/Library/Safari`, 0);
    const denied = await h.views.bookmarks.render({}, "", safari.value);
    chmodSync(`${dir}/Library/Safari`, 0o700);
    expect(denied.emptyView.title).toBe("Safari Needs Full Disk Access");
    expect(titles(await h.views.bookmarks.render({}, "tom", null))).toEqual(["Tom & Jerry"]);
});

test("history is off until it is turned on, and then never written to or kept", async () => {
    const dir = home(false);
    const h = load("browser", { platform: "linux", env: { HOME: dir, TMPDIR: mkdtempSync(`${tmpdir()}/copies `) } });
    const off = await h.views.history.render({}, "x", null);
    expect(off.emptyView.title).toBe("History Search Is Off");
    expect(calls(h, "Process.Run")).toEqual([]);
    h.prefs.history = true;
    await h.views.history.render({}, "", null);
    expect(titles(await h.views.history.onSearch("100% it's", {}, null))).toEqual(["100% done; it's"]);
    expect(titles(await h.views.history.onSearch("' OR 1=1 --", {}, null))).toEqual([]);
    expect(titles(await h.views.history.onSearch("release", {}, null))).toEqual(["Release notes"]);
    expect(readdirSync(h.env.TMPDIR)).toEqual([]);
    expect(readdirSync(`${dir}/.config/google-chrome/Default`).sort()).toEqual(["Bookmarks", "History"]);
});

test("many bookmarks search quickly", () => {
    const all = Array.from({ length: 20000 }, (_, i) => ({ title: `Page number ${i}`, url: `https://example.com/${i}`, folder: "" }));
    expect(marks.search(all, "page 19999", 10).map((m: any) => m.title)).toEqual(["Page number 19999"]);
});

// The scripts run against stand-ins for the apps: the user's own browsers are never asked here.
function fakeApp(titleKey: string) {
    const window = (id: number, pages: [string, string][]) => {
        const all = pages.map(([title, url]) => ({ title, url }));
        const w: any = { id: () => id, tabs: Object.assign(all, { url: () => all.map((t) => t.url), [titleKey]: () => all.map((t) => t.title) }) };
        return w;
    };
    const windows = [window(7, [["A", "https://a/"], ["B", "https://b/"]]), { id: () => 8, get tabs(): any { throw new Error("no tabs"); } }, window(9, [["C", "https://c/"]])];
    return { windows: () => windows, running: () => true, activated: false, activate() { this.activated = true; } } as any;
}
const run = (script: string, app: any, argv: string[]) => new Function("Application", `${script}; return run`)(() => app)(argv);

test("Opera's one profile may be its whole folder", () => {
    const found = b.sources("/h/.config/opera/Bookmarks\n/h/.config/opera/History\n/h/.config/vivaldi/Default/History", "/h", false);
    expect(found.map((s: any) => [s.browser.id, s.profile, s.dir, s.bookmarks.length])).toEqual([["vivaldi", "Default", "/h/.config/vivaldi/Default", 0], ["opera", "", "/h/.config/opera", 1]]);
    expect(new Set(b.BROWSERS.map((x: any) => x.id)).size).toBe(b.BROWSERS.length);
});

test("Ardia is asked for the tab itself: its windows can't be put in order", () => {
    const app = fakeApp("title") as any;
    app.focus = (tab: any) => { app.focused = tab.title; };
    expect(run(tabs.FOCUS, app, ["chromium", "Ardia", "7", "1", "https://b/"])).toBe("ok");
    expect([app.focused, app.activated, app.windows()[0].index]).toEqual(["B", true, fakeApp("title").windows()[0].index]);
});

test("a browser that goes by another's name still shows as connected", async () => {
    const { h } = bridged({ ...REPORT, live: ["Google Chrome"], browsers: [{ id: "chrome", name: "Google Chrome", installed: true, added: false }, { id: "ardia", name: "Ardia", installed: true, added: true }] });
    const list = await h.views.connect.render({}, "", null);
    expect(list.sections[1].items.map((i: any) => i.accessories[0]?.text)).toEqual([undefined, "Connected"]);
});

test("tabs are listed and brought forward", () => {
    const app = fakeApp("title");
    expect(JSON.parse(run(tabs.LIST, app, ["chromium", "Google Chrome"])).map((t: any) => [t.window, t.index, t.title])).toEqual([["7", 0, "A"], ["7", 1, "B"], ["9", 0, "C"]]);
    // It moved since: found by its address.
    expect(run(tabs.FOCUS, app, ["chromium", "Google Chrome", "7", "0", "https://b/"])).toBe("ok");
    expect([app.windows()[0].activeTabIndex, app.windows()[0].index, app.activated]).toEqual([2, 1, true]);
    expect(run(tabs.FOCUS, app, ["chromium", "Google Chrome", "9", "0", "https://gone/"])).toBe("gone");
    const safari = fakeApp("name");
    expect(JSON.parse(run(tabs.LIST, safari, ["safari", "Safari"])).length).toBe(3);
    expect(run(tabs.FOCUS, safari, ["safari", "Safari", "9", "0", "https://c/"])).toBe("ok");
    expect(safari.windows()[2].currentTab.title).toBe("C");
});

const REPORT = {
    on: true, live: ["Brave"], in_use: [], extension: "/data/browser-extension",
    browsers: [{ id: "chrome", name: "Google Chrome", installed: true, added: false }, { id: "brave", name: "Brave Browser", installed: true, added: true }, { id: "edge", name: "Microsoft Edge", installed: false, added: false }, { id: "firefox-flatpak", name: "Firefox (Flatpak)", installed: true, added: true, allow: "flatpak override --user X" }],
};
const bridged = (report: any, Browser: any = {}) => {
    const ran: any[] = [];
    const h = load("browser", { platform: "linux", services: { BloodType: { Run: async (...a: any[]) => { ran.push(a); if (a[0] === "browser.disconnect") throw new Error("no such browser"); return report; } }, Browser } });
    return { h, ran };
};

test("a browser is connected by a pick, and then its steps show", async () => {
    const { h, ran } = bridged(REPORT);
    const v = await h.views.connect.render();
    expect(v.sections[1].items.map((i: any) => [i.id, i.accessories[0]?.text, i.actions[0].title])).toEqual([["chrome", undefined, "Connect"], ["brave", "Connected", "Show the Steps"], ["firefox-flatpak", "Load the extension", "Show the Steps"]]);
    expect(ran).toEqual([["browser.status", {}]]);
    expect(await h.views.connect.onAction("connect", "chrome")).toEqual({ push: "connect-steps", props: { id: "chrome" } });
    expect(ran.at(-1)).toEqual(["browser.connect", { browser: "chrome" }]);
    expect(await h.views.connect.onAction("disconnect", "brave")).toEqual({ reload: true });
    expect(calls(h, "Toast.Show")[0][0].title).toBe("no such browser");
    const flatpak = await h.views["connect-steps"].render({ id: "firefox-flatpak" });
    expect(flatpak.markdown).toContain("This opens the sandbox");
    expect(flatpak.actions.map((a: any) => a.content || a.target)).toEqual(["about:debugging#/runtime/this-firefox", "/data/browser-extension", "/data/browser-extension", "flatpak override --user X"]);
});

test("tabs on Linux come through the extension, once it is connected", async () => {
    const focused: string[] = [];
    let yes = true;
    const Browser = { Tabs: async () => { if (!yes) throw new Error("You said no"); return [{ id: "42.7", title: "A", url: "https://a.example/x", browser: "Brave", active: true }]; }, Focus: async (t: string) => { focused.push(t); } };
    const { h } = bridged(REPORT, Browser);
    expect(titles(await h.views.tabs.render())).toEqual(["A"]);
    expect(await h.views.tabs.onAction("focus", "0")).toEqual({ close: true });
    expect(focused).toEqual(["42.7"]);
    yes = false;
    expect((await h.views.tabs.render()).emptyView.description).toBe("You said no");
    expect((await bridged({ ...REPORT, on: false }, Browser).h.views.tabs.render()).emptyView.title).toBe("No Browser Is Connected");
});

test("what is typed can be searched for on the web, with the engine picked", async () => {
    const h = load("browser", { platform: "linux", env: { HOME: home(false) } });
    const web = h.fallbacks.web;
    await web.run("blood & bone");
    h.prefs.engine = "DuckDuckGo";
    await web.run("a b");
    expect(calls(h, "Open.Url")).toEqual([["https://www.google.com/search?q=blood%20%26%20bone"], ["https://duckduckgo.com/?q=a%20b"]]);
});
