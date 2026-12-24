// The background script with a fake browser: which pages it touches, and what it tells Blood Type.
import { expect, test } from "bun:test";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

/** @type {Record<string, Function>} */
const on = {};
const listen = (name) => ({ addListener: (f) => { on[name] = f; } });
/** @type {any[]} */
let sent = [];
/** @type {Map<number, any>} */
const tabs = new Map();
/** What the page answers next. */
let page = (o) => ({ value: "done" });
/** @type {any[]} */
let asked = [];

globalThis.chrome = {
    runtime: {
        connectNative: (name) => { expect(name).toBe("bloodtype.browser"); return { postMessage: (m) => sent.push(m), onMessage: listen("message"), onDisconnect: listen("disconnect") }; },
        getManifest: () => ({ version: "1" }),
        onMessage: listen("runtime"), onStartup: listen("startup"), onInstalled: listen("installed"),
    },
    tabs: {
        get: async (id) => { if (!tabs.has(id)) throw new Error("no tab"); return tabs.get(id); },
        query: async (q) => [...tabs.values()].filter((t) => !q.active || t.active),
        update: async (id, change) => { if (change.url) await go(id, change.url); },
        create: async ({ url }) => { tabs.set(99, { id: 99, url, title: "New", status: "complete" }); return tabs.get(99); },
        remove: async (id) => { tabs.delete(id); on.removed(id); },
        onUpdated: listen("updated"), onRemoved: listen("removed"), onActivated: listen("activated"),
    },
    windows: { update: async () => {}, onFocusChanged: listen("focus") },
    scripting: { executeScript: async ({ args }) => { if (!args) return []; asked.push(args[0]); return [{ result: page(args[0]) }]; } },
};
async function go(id, url) { const t = tabs.get(id); t.url = url; on.updated(id, { url }, t); }

const b = require("../background.js");
const hear = async (order) => { sent = []; asked = []; await b.heard({ type: "order", id: 1, ...order }); return sent.at(-1); };
const open = (url, more = {}) => tabs.set(1, { id: 1, url, title: "A page", status: "complete", active: true, windowId: 1, ...more });

test("it says hello when it starts", () => { expect(sent[0]).toMatchObject({ type: "hello", version: "1" }); });

test.each(["chrome://settings/", "file:///etc/passwd", "chrome-extension://abc/x.html", "about:blank", "devtools://x", "view-source:https://a.test/", "javascript:1", ""])("it stays out of %s", async (url) => {
    open(url);
    expect(await hear({ do: "find" })).toMatchObject({ ok: false });
    expect(await hear({ do: "read", tab: 1, site: "a.test" })).toMatchObject({ ok: false });
    expect((await hear({ do: "tabs" })).value).toEqual([]);
    expect(asked).toEqual([]);
});

test("it stays out of private windows", async () => {
    open("https://a.test/", { incognito: true });
    expect((await hear({ do: "find", tab: 1 })).why).toContain("private windows");
    expect((await hear({ do: "tabs" })).value).toEqual([]);
});

test("a read is only for the site agreed to", async () => {
    open("https://a.test/x");
    page = () => ({ value: { text: "hi" } });
    expect(await hear({ do: "read", tab: 1, site: "a.test" })).toEqual({ type: "result", id: 1, ok: true, tab: 1, site: "a.test", title: "A page", url: "https://a.test/x", value: { text: "hi" } });
    open("https://b.test/");
    expect(await hear({ do: "read", tab: 1, site: "a.test" })).toMatchObject({ ok: false, why: "The tab went to another site" });
    expect(asked).toEqual([]);
});

test("going to another site is told once, and what is there isn't", async () => {
    open("https://a.test/");
    await hear({ do: "find" });
    await go(1, "https://a.test/two");
    expect(sent.some((m) => m.type === "moved")).toBe(false);
    page = () => { void go(1, "https://evil.test/secret"); return { value: "done" }; };
    const said = await hear({ do: "act", action: "click", ref: "e1", tab: 1, site: "a.test" });
    expect(sent.filter((m) => m.type === "moved")).toEqual([{ type: "moved", tab: 1, site: "evil.test" }]);
    expect(said).toEqual({ type: "result", id: 1, ok: true, tab: 1, site: "evil.test" });
});

test("an address must be on the site agreed to", async () => {
    open("https://a.test/");
    page = () => ({ value: "shown" });
    expect(await hear({ do: "go", tab: 1, site: "a.test", url: "https://evil.test/", goes: "b.test" })).toMatchObject({ ok: false });
    expect(await hear({ do: "open", url: "javascript:alert(1)", goes: "b.test" })).toMatchObject({ ok: false });
    expect(await hear({ do: "go", tab: 1, site: "a.test", url: "https://b.test/x", goes: "b.test" })).toMatchObject({ ok: true, site: "b.test" });
});

test("what can't be taken back comes back as a question", async () => {
    open("https://a.test/");
    page = () => ({ risk: "Send" });
    expect(await hear({ do: "act", action: "click", ref: "e1", tab: 1, site: "a.test" })).toMatchObject({ ok: false, risk: "Send" });
});

test("a closed tab and Stop are told", async () => {
    open("https://a.test/");
    await hear({ do: "find" });
    sent = [];
    on.runtime({ stop: true }, { tab: { id: 1 } });
    tabs.delete(1);
    on.removed(1);
    expect(sent).toEqual([{ type: "stopped", tab: 1 }, { type: "closed", tab: 1 }]);
});

test("without Blood Type no bar stays", async () => {
    open("https://a.test/");
    page = () => ({ value: { text: "" } });
    await hear({ do: "read", tab: 1, site: "a.test", bar: true });
    asked = [];
    on.disconnect({});
    await Promise.resolve();
    await Promise.resolve();
    expect(asked).toEqual([{ do: "release", site: "a.test" }]);
    expect(b.known.size).toBe(0);
});
