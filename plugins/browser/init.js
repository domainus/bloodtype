// Browser: search bookmarks, history and open tabs across the browsers on this computer, each
// opened in the browser it came from. Everything is read when a view opens or is typed in, from
// the browsers' own files; nothing is kept. History is off until the user turns it on.

const plugin = require("@bloodtype/plugin");
const b = require("./browsers");
const marks = require("./bookmarks");
const past = require("./history");
const tabs = require("./tabs");
const connect = require("./connect");

/** The most rows listed. */
const MOST = 200;
const FULL_DISK = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
const NO_SQLITE = "This needs the `sqlite3` program. Install SQLite, then try again.";

/** Where "Search the Web" looks, by the names Settings lists. @type {Record<string, string>} */
const ENGINES = {
    Google: "https://www.google.com/search?q=",
    DuckDuckGo: "https://duckduckgo.com/?q=",
    Bing: "https://www.bing.com/search?q=",
    Brave: "https://search.brave.com/search?q=",
    Ecosia: "https://www.ecosia.org/search?q=",
    Kagi: "https://kagi.com/search?q=",
};

/** @typedef {import("./browsers").Source} Source */
/** @typedef {import("./bookmarks").Bookmark & { from: Source }} Mark */
/** @typedef {import("./history").Visit & { from: Source }} Seen */
/** @typedef {{ window: string, index: number, title: string, url: string, browser: import("./browsers").Browser, tab?: string }} Tab `tab` is its id with Blood Type's extension. */

module.exports = plugin.defineLauncher((ctx) => {
    const Process = ctx.GetService("Process");
    const Open = ctx.GetService("Open");
    const Apps = ctx.GetService("Apps");
    const Toast = ctx.GetService("Toast");
    const Preferences = ctx.GetService("Preferences");
    const BloodType = ctx.GetService("BloodType");
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    ctx.AddPreference({ id: "history", title: "Search browsing history", type: "checkbox", description: "Lets Search History read your browsers' history. It is read as you search and never kept.", default: false });

    ctx.AddPreference({ id: "engine", title: "Search the web with", type: "dropdown", options: Object.keys(ENGINES), description: "For “Search the Web” under what you type.", default: "Google" });
    ctx.AddFallback({
        id: "web",
        title: "Search the Web for “{query}”",
        icon: { symbol: "globe" },
        run: (query) => Open.Url((ENGINES[String(Preferences.Get("engine"))] || ENGINES.Google) + encodeURIComponent(query)),
    });

    /** @type {Source[]} */
    let sources = [];
    let home = "";
    /** Why something isn't listed, by source. @type {Map<string, string>} */
    let problems = new Map();

    async function look() {
        home = (await Process.Run("/bin/sh", ["-c", 'printf %s "$HOME"'])).stdout;
        const found = b.sources((await Process.Run("find", b.lookFor(home, mac))).stdout, home, mac);
        /** @type {Record<string, Record<string, string>>} */
        const names = {};
        const many = [...new Set(found.filter((s) => s.browser.family === "chromium" && found.some((o) => o !== s && o.browser === s.browser)).map((s) => s.root))];
        await Promise.all(many.map(async (root) => { names[root] = b.profileNames((await Process.Run("cat", [`${root}/Local State`])).stdout); }));
        sources = b.titled(mac ? [...found, b.safari(home)] : found, names);
        problems = new Map();
    }

    /** Asks a database, noting why when it can't. @param {Source} s @param {string} path @param {string} sql @returns {Promise<any[]>} */
    async function query(s, path, sql) {
        const r = await Process.Run("/bin/sh", past.ask(path, sql), { timeout: 10 });
        if (r.status === 0) return marks.rows(r.stdout);
        problems.set(s.id, r.status === past.MISSING ? NO_SQLITE : s.browser.family === "safari" ? "disk" : `${s.title} couldn't be read`);
        return [];
    }

    /** @param {Source} s @returns {Promise<Mark[]>} */
    async function bookmarksOf(s) {
        try {
            if (s.browser.family === "firefox") return marks.fromFirefox(JSON.stringify(await query(s, s.history, marks.FIREFOX))).map((m) => ({ ...m, from: s }));
            if (s.browser.family === "safari") {
                const r = await Process.Run("/usr/bin/plutil", ["-convert", "xml1", "-o", "-", s.bookmarks[0]]);
                if (r.status !== 0) { problems.set(s.id, "disk"); return []; }
                return marks.fromSafari(r.stdout).map((m) => ({ ...m, from: s }));
            }
            const all = await Promise.all(s.bookmarks.map(async (p) => marks.fromChromium((await Process.Run("cat", [p])).stdout)));
            for (const p of s.browser.marks || []) all.push(marks.fromArdia((await Process.Run("cat", [`${home}/${p}`])).stdout, s.profile));
            return all.flat().map((m) => ({ ...m, from: s }));
        } catch {
            problems.set(s.id, `${s.title} couldn't be read`);
            return [];
        }
    }

    /** What an empty list says: why, when something is in the way. @param {string | null} filter @param {EmptyView} plain @returns {EmptyView} */
    function empty(filter, plain) {
        const why = filter ? problems.get(filter) : [...problems.values()].find((p) => p !== "disk");
        if (why === "disk") {
            return {
                icon: { symbol: "lock" },
                title: "Safari Needs Full Disk Access",
                description: "macOS keeps Safari's data from other apps. Add Blood Type under Full Disk Access, then open this again.",
                actions: [{ kind: "Open", target: FULL_DISK, title: "Open System Settings" }],
            };
        }
        return why ? { icon: { symbol: "circle-alert" }, title: "Couldn't Read Everything", description: why } : plain;
    }

    /** @param {string} url */
    const host = (url) => (/^https?:\/\/(?:www\.)?([^/?#]+)/i.exec(url) || ["", url])[1];

    /** @param {import("./browsers").Browser} browser @param {string} url @param {string} [title] @returns {(ActionSpec | ActionSection)[]} */
    function actions(browser, url, title) {
        return [
            { id: "open", title: `Open in ${browser.name}`, icon: b.icon(browser) },
            { kind: "OpenInBrowser", target: url, title: "Open in Default Browser", shortcut: "cmd+enter" },
            { kind: "Copy", title: "Copy Link", content: url, shortcut: "cmd+shift+c" },
            { kind: "Copy", title: "Copy as Markdown", content: `[${(title || url).replace(/[[\]\\]/g, "\\$&")}](${url.replace(/\)/g, "%29")})` },
            { kind: "CreateQuicklink", target: url, name: title },
        ];
    }

    /** Opens `url` in the browser and profile it came from. @param {Source} s @param {string} url @returns {Promise<Nav | undefined>} */
    async function open(s, url) {
        const several = sources.filter((o) => o.browser === s.browser).length > 1;
        if (mac && several && s.browser.family === "chromium") {
            // A new instance only hands the address to the one that runs, with the profile.
            const r = await Process.Run("/usr/bin/open", ["-n", "-a", s.browser.name, "--args", `--profile-directory=${s.profile}`, url]);
            if (r.status === 0) return { close: true };
        }
        for (const name of [s.browser.name, ...(s.browser.names || [])]) {
            try { await Open.With(url, name); return { close: true }; } catch { /* The next name. */ }
        }
        await Open.Url(url);
        return { close: true };
    }

    /** @type {Mark[]} */
    let bookmarks = [];
    /** What each row is: its place in the list. @type {(Mark | Seen)[]} */
    let shown = [];

    /** @param {string} query @param {string | null} filter @returns {ViewData} */
    function listMarks(query, filter) {
        shown = marks.search(filter ? bookmarks.filter((m) => m.from.id === filter) : bookmarks, query, MOST);
        return {
            kind: "list",
            placeholder: "Search bookmarks",
            searchable: true,
            dropdown: b.dropdown(sources),
            items: /** @type {Mark[]} */ (shown).map((m, i) => ({
                id: String(i),
                title: m.title,
                subtitle: host(m.url),
                tooltip: m.url,
                icon: b.icon(m.from.browser),
                accessories: m.folder ? [{ text: m.folder, icon: { symbol: "folder" } }] : [],
                actions: actions(m.from.browser, m.url, m.title),
            })),
            emptyView: empty(filter, sources.length
                ? { icon: { symbol: "bookmark" }, title: "No Bookmarks Found" }
                : { icon: { symbol: "globe" }, title: "No Browsers Found", description: "Ardia, Chrome, Brave, Edge, Vivaldi, Opera, Arc, Dia, Comet, Helium, Firefox, Zen, LibreWolf and more are looked for." }),
        };
    }

    /** @param {string} action @param {string | null} id */
    function act(action, id) {
        const row = shown[Number(id)];
        return action === "open" && row ? open(row.from, row.url) : undefined;
    }

    ctx.AddView({
        id: "bookmarks",
        title: "Search Bookmarks",
        icon: { symbol: "bookmark" },
        keywords: ["browser", "favorites", "chrome", "firefox", "safari", "brave", "ardia"],
        async render(_props, query, filter) {
            await look();
            bookmarks = (await Promise.all(sources.map(bookmarksOf))).flat();
            return listMarks(query || "", filter);
        },
        onSearch: (query, _props, filter) => listMarks(query, filter),
        onAction: act,
    });

    /** @param {string} typed @param {string | null} filter @returns {Promise<ViewData>} */
    async function listHistory(typed, filter) {
        if (Preferences.Get("history") !== true) {
            shown = [];
            return {
                kind: "list",
                placeholder: "Search history",
                items: [],
                emptyView: {
                    icon: { symbol: "history" },
                    title: "History Search Is Off",
                    description: "Turn on “Search browsing history” for Browser in Settings → Extensions.",
                    actions: [{ id: "settings", title: "Open Settings" }],
                },
            };
        }
        const from = sources.filter((s) => s.history && (!filter || s.id === filter));
        problems = new Map();
        const all = await Promise.all(from.map(async (s) => (await query(s, s.history, past.question(s.browser.family, typed, MOST))).map((v) => ({ title: String(v.title || ""), url: String(v.url), at: Number(v.at), from: s }))));
        shown = past.merged(all.flat(), MOST);
        return {
            kind: "list",
            placeholder: "Search history",
            searchable: true,
            throttle: true,
            dropdown: b.dropdown(sources),
            items: /** @type {Seen[]} */ (shown).map((v, i) => ({
                id: String(i),
                title: v.title || host(v.url),
                subtitle: host(v.url),
                tooltip: v.url,
                icon: b.icon(v.from.browser),
                accessories: [{ date: v.at }],
                actions: actions(v.from.browser, v.url, v.title),
            })),
            emptyView: empty(filter, { icon: { symbol: "history" }, title: "Nothing Found in History" }),
        };
    }

    ctx.AddView({
        id: "history",
        title: "Search Browser History",
        icon: { symbol: "history" },
        keywords: ["browser", "visited", "pages", "chrome", "firefox", "safari"],
        async render(_props, query, filter) {
            if (Preferences.Get("history") === true) await look();
            return listHistory(query || "", filter);
        },
        onSearch: (query, _props, filter) => listHistory(query, filter),
        async onAction(action, id) {
            if (action === "settings") { await BloodType.Run("settings.open", { tab: "extensions" }); return { close: true }; }
            return act(action, id);
        },
    });

    connect.add(ctx, mac);

    /** @type {Tab[]} */
    let openTabs = [];

    /** The tabs Blood Type's extension lists (docs/browser.md), for browsers that answer nobody else. The user is asked first. @returns {Promise<Tab[] | string>} */
    async function connectedTabs() {
        const r = /** @type {import("./connect").Report} */ (/** @type {any} */ (await BloodType.Run(/** @type {any} */ ("browser.status"))));
        const firefox = b.BROWSERS.find((x) => x.id === "firefox");
        // On macOS the others are asked without the extension.
        if (!r.on || !(mac ? r.live.includes(firefox.name) : r.live.length)) return [];
        try {
            const all = (await ctx.GetService("Browser").Tabs()).map((t) => {
                const browser = b.BROWSERS.find((x) => x.name === t.browser || (x.names || []).includes(t.browser)) || b.BROWSERS[0];
                return { window: "", index: 0, title: t.title, url: t.url, browser, tab: t.id };
            });
            return mac ? all.filter((t) => t.browser === firefox) : all;
        } catch (e) { return e instanceof Error ? e.message : String(e); }
    }

    /** @returns {Promise<ViewData>} */
    async function listTabs() {
        /** @type {EmptyView} */
        let none = { icon: { symbol: "app-window" }, title: "No Open Tabs", description: "Safari and Chromium browsers that are running are asked. Firefox shares its tabs once it is connected." };
        openTabs = [];
        if (!mac) none = { icon: { symbol: "app-window" }, title: "No Browser Is Connected", description: "Browsers here share their open tabs only through Blood Type's extension: run “Connect a Browser”." };
        else {
            const running = (await Apps.Running()).map((a) => a.name);
            const asked = b.BROWSERS.filter((x) => x.family !== "firefox" && running.includes(x.name));
            const all = await Promise.all(asked.map(async (browser) => {
                const r = await Process.Run("/usr/bin/osascript", tabs.command(tabs.LIST, [browser.family, browser.name])).catch((e) => ({ status: 1, stdout: "", stderr: String(e) }));
                if (r.status !== 0) { none = { icon: { symbol: "lock" }, title: "Couldn't Read the Tabs", description: tabs.refusal(r.stderr, browser.name) }; return []; }
                return JSON.parse(r.stdout).map((/** @type {Tab} */ t) => ({ ...t, browser }));
            }));
            openTabs = all.flat();
        }
        const more = await connectedTabs();
        if (typeof more === "string") none = { icon: { symbol: "lock" }, title: "Couldn't Read the Tabs", description: more };
        else openTabs.push(...more);
        return {
            kind: "list",
            placeholder: "Search open tabs",
            items: openTabs.map((t, i) => ({
                id: String(i),
                title: t.title || host(t.url),
                subtitle: host(t.url),
                keywords: [t.url],
                tooltip: t.url,
                icon: b.icon(t.browser),
                actions: [{ id: "focus", title: "Go to Tab" }, ...actions(t.browser, t.url, t.title).slice(2)],
            })),
            emptyView: none,
        };
    }

    ctx.AddView({
        id: "tabs",
        title: "Search Open Tabs",
        icon: { symbol: "app-window" },
        keywords: ["browser", "switch", "chrome", "safari", "arc"],
        render: listTabs,
        async onAction(action, id) {
            const t = openTabs[Number(id)];
            if (action !== "focus" || !t) return undefined;
            if (t.tab) {
                try { await ctx.GetService("Browser").Focus(t.tab); return { close: true }; } catch (e) {
                    Toast.Show({ style: "failure", title: e instanceof Error ? e.message : String(e) });
                    return { reload: true };
                }
            }
            const r = await Process.Run("/usr/bin/osascript", tabs.command(tabs.FOCUS, [t.browser.family, t.browser.name, t.window, String(t.index), t.url]));
            if (r.status === 0 && r.stdout.trim() === "ok") return { close: true };
            Toast.Show({ style: "failure", title: r.status === 0 ? "That tab is closed" : tabs.refusal(r.stderr, t.browser.name) });
            return { reload: true };
        },
    });
});
