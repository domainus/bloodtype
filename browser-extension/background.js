// The extension's half of the bridge. The browser starts `bloodtype browser-host` (native messaging), which
// passes lines between this script and the Blood Type that runs. Blood Type orders one thing at a time; this
// script checks each order against the tab as it is now, has `page.js` do it, and tells what became of it.
//
// It never acts by itself. It knows which tabs are in use only to show the bar in them and to say when one
// goes to another site or closes, which ends the permission.
"use strict";

const api = globalThis.browser ?? globalThis.chrome;
const HOST = "bloodtype.browser";
/** How soon a lost host is looked for again. */
const RETRY_MS = 30_000;
/** How long a page may take to load before it is used as it is. */
const LOAD_MS = 15_000;

/** @type {any} */
let port = null;
let tried = 0;
/** What the popup says: whether the app answers, and whether it may use pages. */
let state = { host: false, app: false, on: false, why: "" };
/** Tabs Blood Type asked about: the site each was on, and whether the bar shows there. @type {Map<number, { site: string, bar: boolean }>} */
const known = new Map();

/** The site of a page Blood Type may see, or null: only http and https, never the browser's own or an extension's. */
function siteOf(url) {
    try { const u = new URL(url || ""); return u.protocol === "https:" || u.protocol === "http:" ? u.host : null; } catch { return null; }
}

function say(message) {
    try { if (port) port.postMessage(message); } catch { /* It closed; `lost` hears of it. */ }
}

function connect(now = Date.now(), soon = false) {
    if (port || (!soon && now - tried < RETRY_MS)) return;
    tried = now;
    try { port = api.runtime.connectNative(HOST); } catch (e) { state = { host: false, app: false, on: false, why: String(e.message || e) }; return; }
    state = { host: true, app: false, on: false, why: "" };
    port.onMessage.addListener(heard);
    port.onDisconnect.addListener((p) => {
        const error = (p && p.error) || api.runtime.lastError;
        lost(error ? error.message || String(error) : "");
    });
    say({ type: "hello", name: browserName(), version: api.runtime.getManifest().version });
}

/** Nobody can use a tab without Blood Type. */
function lost(why) {
    port = null;
    state = { host: false, app: false, on: false, why };
    for (const id of known.keys()) hideBar(id);
    known.clear();
}

function browserName() {
    const brands = (navigator.userAgentData && navigator.userAgentData.brands) || [];
    const brand = brands.map((b) => b.brand).find((b) => !/^Chromium$|Not.*Brand/i.test(b));
    if (brand) return brand;
    return /Firefox\//.test(navigator.userAgent) ? "Firefox" : "Chromium";
}

async function heard(message) {
    if (message.type === "state") {
        state = { ...state, app: message.app === true, on: message.on === true };
        if (!state.app) { for (const id of known.keys()) hideBar(id); known.clear(); }
        return;
    }
    if (message.type === "release") {
        const k = known.get(message.tab);
        if (k && k.site === message.site) { k.bar = false; hideBar(message.tab); }
        return;
    }
    if (message.type !== "order") return;
    let result;
    try { result = await order(message); } catch (e) { result = { ok: false, why: String((e && e.message) || e) }; }
    say({ type: "result", id: message.id, ...result });
}

/** The tab `id`, or the one the user looks at; only a page Blood Type may see. */
async function tabOf(id) {
    let tab;
    if (id) { try { tab = await api.tabs.get(id); } catch { throw new Error("That tab is closed"); } }
    else {
        const front = await api.tabs.query({ active: true, lastFocusedWindow: true });
        tab = front[0] || (await api.tabs.query({ active: true })).find((t) => siteOf(t.url));
    }
    if (!tab) throw new Error("No tab is open");
    if (tab.incognito) throw new Error("Blood Type stays out of private windows");
    if (!siteOf(tab.url)) throw new Error("Blood Type can only see web pages (http and https), not the browser's own pages, files or other extensions");
    return tab;
}

const spot = (tab) => ({ tab: tab.id, site: siteOf(tab.url) || "", title: tab.title || "", url: siteOf(tab.url) ? tab.url : "" });

function note(tab, bar) {
    const k = known.get(tab.id);
    known.set(tab.id, { site: siteOf(tab.url) || "", bar: bar || (k ? k.bar : false) });
}

async function inPage(id, order) {
    try {
        await api.scripting.executeScript({ target: { tabId: id }, files: ["page.js"] });
        const [said] = await api.scripting.executeScript({ target: { tabId: id }, func: (o) => globalThis.bloodtypePage.run(o), args: [order] });
        return (said && said.result) || { error: "The page didn't answer" };
    } catch (e) {
        const why = String((e && e.message) || e);
        if (/permission|cannot access|host access/i.test(why)) return { error: "The browser keeps extensions out of this page. If it does so everywhere, allow access to websites in the Blood Type extension's menu" };
        // A click that goes to another page takes the script along.
        if (/removed|frame|closed|context|navigat/i.test(why)) return { gone: true };
        return { error: why };
    }
}

function hideBar(id) { void inPage(id, { do: "release", site: (known.get(id) || {}).site }); }

/** Waits until the tab has loaded. */
async function settled(id, grace = 300) {
    const until = Date.now() + LOAD_MS;
    await new Promise((done) => setTimeout(done, grace));
    for (;;) {
        const tab = await api.tabs.get(id);
        if (tab.status !== "loading" || Date.now() > until) return tab;
        await new Promise((done) => setTimeout(done, 100));
    }
}

/** Does one order, or says why not. */
async function order(o) {
    switch (o.do) {
        case "tabs": {
            const tabs = (await api.tabs.query({})).filter((t) => !t.incognito && siteOf(t.url));
            return { ok: true, value: tabs.map((t) => ({ id: t.id, title: t.title || "", url: t.url, active: t.active === true, ...(/^https?:/.test(t.favIconUrl || "") ? { icon: t.favIconUrl } : {}) })) };
        }
        case "find": {
            const tab = await tabOf(o.tab);
            note(tab, false);
            if (!o.act) return { ok: true, ...spot(tab) };
            const judged = await inPage(tab.id, { ...o.act, do: "judge", site: siteOf(tab.url) });
            if (judged.error || judged.moved || judged.gone) return { ok: false, why: judged.error || "The page is changing. Try again" };
            return { ok: true, ...spot(tab), label: judged.label, role: judged.kind, risk: judged.risk || undefined };
        }
        case "focus": {
            const tab = await tabOf(o.tab);
            await api.tabs.update(tab.id, { active: true });
            await api.windows.update(tab.windowId, { focused: true });
            return { ok: true, ...spot(tab) };
        }
        case "open": {
            if (siteOf(o.url) !== o.goes) throw new Error("That address isn't the one agreed to");
            const made = await api.tabs.create({ url: o.url });
            return arrived(made.id, o.goes);
        }
        case "go": {
            await sameSite(o);
            if (siteOf(o.url) !== o.goes) throw new Error("That address isn't the one agreed to");
            await api.tabs.update(o.tab, { url: o.url });
            return arrived(o.tab, o.goes);
        }
        case "back": {
            await sameSite(o);
            await api.tabs.goBack(o.tab);
            return arrived(o.tab, o.site);
        }
        case "close": {
            const tab = await sameSite(o);
            await api.tabs.remove(tab.id);
            return { ok: true, tab: tab.id, site: o.site };
        }
        case "read": case "outline": case "act": {
            const tab = await sameSite(o);
            note(tab, o.bar === true);
            const did = await inPage(tab.id, o);
            if (did.moved) throw new Error("The tab went to another site");
            if (did.risk) return { ok: false, risk: did.risk, ...spot(tab) };
            if (did.error) throw new Error(did.error);
            if (o.do !== "act") return did.gone ? { ok: false, why: "The page changed while it was read. Try again" } : { ok: true, ...spot(tab), value: did.value };
            return arrived(tab.id, o.site);
        }
        default: throw new Error("Blood Type asked for something this extension doesn't know. Update the extension");
    }
}

/** The order's tab, if it still is where the user agreed to. */
async function sameSite(o) {
    const tab = await tabOf(o.tab);
    if (siteOf(tab.url) !== o.site) throw new Error("The tab went to another site");
    return tab;
}

/** Where a tab ended up. Its title and address are told only on the site that was agreed to. */
async function arrived(id, site) {
    let tab;
    try { tab = await settled(id); } catch { return { ok: true, tab: id, site: "" }; }
    const at = siteOf(tab.url) || "";
    known.set(id, { site: at, bar: at === site });
    if (at !== site) return { ok: true, tab: id, site: at };
    await inPage(id, { do: "bar", bar: true, site });
    return { ok: true, ...spot(tab) };
}

api.tabs.onUpdated.addListener((id, change, tab) => {
    const k = known.get(id);
    if (!k) return;
    const site = siteOf(tab.url) || "";
    if (site !== k.site) {
        known.delete(id);
        say({ type: "moved", tab: id, site });
    } else if (change.status === "complete" && k.bar) void inPage(id, { do: "bar", bar: true, site });
});

api.tabs.onRemoved.addListener((id) => { if (known.delete(id)) say({ type: "closed", tab: id }); });

api.runtime.onMessage.addListener((message, sender, answer) => {
    if (message.stop && sender.tab) { say({ type: "stopped", tab: sender.tab.id }); return; }
    // The popup.
    if (message.ask === "state" && !sender.tab) { connect(Date.now(), true); setTimeout(() => answer(state), 400); return true; }
});

// The browser wakes this script for these; each is a chance to find Blood Type.
api.tabs.onActivated.addListener(() => connect());
api.windows.onFocusChanged.addListener((id) => { connect(); if (id !== -1) say({ type: "front" }); });
api.runtime.onStartup.addListener(() => connect());
api.runtime.onInstalled.addListener(() => connect(Date.now(), true));
connect();

if (typeof module !== "undefined") module.exports = { siteOf, heard, known, connect, state: () => state };
