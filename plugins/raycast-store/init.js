// Raycast Store: browse and search Raycast's extensions, and install one as a Blood Type plugin.
//
// source.js fetches the lists: the public API raycast.com's own store reads, which Raycast documents
// nowhere and may change, and GitHub when that fails. Installing leaves the sandbox: `raycast/store.ts` (tools/raycast), run with Bun, fetches
// the source from github.com/raycast/extensions at the commit the store lists, translates it, and
// moves it in once the user has seen what it may do. docs/raycast.md says what translates.

const plugin = require("@bloodtype/plugin");
const { outdated, plain, short, SIGN_INS, version } = require("./listing");
const { makeSource } = require("./source");

const TOAST = "install";
/** How many of a build's warnings the install question shows. */
const WARNINGS = 3;

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Toast = ctx.GetService("Toast");
    const Alert = ctx.GetService("Alert");
    const Process = ctx.GetService("Process");
    const Open = ctx.GetService("Open");
    const Blood = ctx.GetService("BloodType");
    const source = makeSource({ Http: ctx.GetService("Http"), Store });
    const env = ctx.GetService("Environment").Get();

    /** The translator, beside the folder Blood Type's own plugins are in. */
    const tool = `${(env.pluginPath || "").replace(/\/plugins\/[^/]+$/, "")}/raycast/store.ts`;

    /** Every extension seen, by id. @type {Record<string, any>} */
    const seen = {};
    /** The id being installed. */
    let busy = "";

    /** Whether this version was tried and couldn't be translated. @param {any} x */
    function unfit(x) { return (Store.Get("unfit") || {})[x.id] === version(x); }

    /** The service an extension signs in to, when that is known. @param {any} x @returns {string} */
    function signsIn(x) { return (Store.Get("signIns") || {})[x.id] || SIGN_INS[x.id] || ""; }

    /** What the store installed that is still there, by id. @returns {Promise<Record<string, any>>} */
    async function installed() {
        const kept = Store.Get("installed") || {};
        const { plugins } = await Blood.Run("plugins.list");
        const here = {};
        for (const p of plugins) if (p.origin === "user" && kept[p.id]) here[p.id] = kept[p.id];
        return here;
    }

    /** @param {any} x @returns {Image} */
    function icon(x) {
        const fallback = { symbol: "puzzle" };
        if (!x.icon) return fallback;
        return { url: x.icon, mask: "roundedRectangle", fallback, ...(x.darkIcon ? { dark: { url: x.darkIcon, mask: "roundedRectangle", fallback } } : {}) };
    }

    /** Whether the extension says it runs on this system. @param {any} x */
    function suits(x) { return env.platform === "macos" ? x.platforms.includes("macOS") : x.platforms.length > 1 || !x.platforms.includes("macOS"); }

    /** @param {any} x @param {Record<string, any>} have @returns {(ActionSpec | ActionSection)[]} */
    function actions(x, have) {
        const mine = have[x.id];
        const old = mine && outdated(mine, x);
        /** @type {ActionSpec} */
        const install = { id: "install", title: !mine ? "Install Extension" : old ? "Update Extension" : "Reinstall Extension", icon: { symbol: "download" }, shortcut: "cmd+enter" };
        return [
            { kind: "Push", view: "extension", props: { id: x.id }, title: "Show Details", icon: { symbol: "panel-right" } },
            install,
            {
                section: "Raycast",
                actions: [
                    { kind: "OpenInBrowser", target: x.url, title: "Open in Raycast's Store", shortcut: "cmd+o" },
                    { kind: "OpenInBrowser", target: x.source, title: "View Source Code", icon: { symbol: "code" }, shortcut: "cmd+shift+o" },
                    { kind: "Copy", title: "Copy Link", content: x.url, shortcut: "cmd+shift+c" },
                ],
            },
            ...(mine ? [{ section: "", actions: [/** @type {ActionSpec} */ ({ id: "uninstall", title: "Uninstall Extension…", icon: { symbol: "trash-2" }, shortcut: "ctrl+x", style: "destructive" })] }] : []),
        ];
    }

    /** @param {any} x @param {Record<string, any>} have @returns {ViewItem} */
    function row(x, have) {
        const mine = have[x.id];
        /** @type {Accessory[]} */
        const accessories = [];
        if (mine) accessories.push(outdated(mine, x) ? { tag: "Update", color: "orange" } : { tag: "Installed", color: "green" });
        else if (unfit(x)) accessories.push({ tag: "Can't install", color: "secondaryText", tooltip: "It needs something Blood Type doesn't have. An update may change that." });
        else if (!suits(x)) accessories.push({ tag: `${x.platforms.join(", ")} Only`, tooltip: `Made for ${x.platforms.join(" and ")}` });
        const account = signsIn(x);
        if (account) accessories.push({ icon: { symbol: "key-round" }, tooltip: `Signs in to ${account}, with a token or client ID of your own` });
        if (x.downloads) accessories.push({ icon: { symbol: "download" }, text: short(x.downloads), tooltip: `${x.downloads} downloads` });
        return { id: x.id, title: x.title, subtitle: x.description, icon: icon(x), accessories, actions: actions(x, have) };
    }

    /** @returns {Dropdown} */
    const filters = { tooltip: "Show", items: [{ title: "All Extensions", value: "all", icon: { symbol: "store" } }, { title: "Installed", value: "installed", icon: { symbol: "circle-check" } }] };

    /** @param {string} query @param {string | null} filter @param {boolean} [next] @returns {Promise<ViewData>} */
    async function list(query, filter, next) {
        const q = query.trim();
        const have = await installed();
        /** @type {ViewData} */
        const base = { kind: "list", placeholder: "Search Raycast's store", searchable: true, throttle: true, dropdown: filters };
        if (filter === "installed") {
            const ids = Object.keys(have);
            // Their listings say whether there is an update. One that can't be fetched shows as it was installed.
            await Promise.all(ids.filter((id) => !seen[id]).map(async (id) => { seen[id] = await source.one(have[id].listing); }));
            const rows = ids.map((id) => seen[id]).filter((x) => `${x.title} ${x.description}`.toLowerCase().includes(q.toLowerCase()));
            return { ...base, items: rows.map((x) => row(x, have)), emptyView: { title: q ? "No Results" : "Nothing Installed Yet", description: q ? undefined : "Extensions you install from the store are listed here.", icon: { symbol: "store" } } };
        }
        let now;
        try { now = await (next ? source.more(q) : source.first(q)); } catch (e) {
            return { ...base, emptyView: { title: "Can't Reach Raycast's Store", description: String((e && e.message) || e), icon: { symbol: "wifi-off" }, actions: [{ id: "retry", title: "Try Again" }] } };
        }
        for (const x of now.items) seen[x.id] = x;
        // The rows of the fallback stand apart: they have no downloads, and only their folder's name is searched.
        const listed = now.items.filter((x) => !x.tree), folders = now.items.filter((x) => x.tree);
        const saved = now.saved ? `Saved ${new Date(now.saved).toISOString().slice(0, 10)}. ${now.why}` : undefined;
        return {
            ...base,
            sections: [
                { title: q ? "Results" : "Popular", subtitle: saved, items: listed.map((x) => row(x, have)) },
                { title: "From GitHub, by Name", subtitle: saved && listed.length ? undefined : now.why || undefined, items: folders.map((x) => row(x, have)) },
            ].filter((s) => s.items.length),
            pagination: { hasMore: now.more, pageSize: source.PAGE },
            emptyView: { title: "No Extensions Found", icon: { symbol: "store" } },
        };
    }

    /** @param {string} id @returns {Promise<ViewData>} */
    async function detail(id) {
        const have = await installed();
        const x = seen[id] || (have[id] && have[id].listing);
        if (!x) return { kind: "detail", title: "Extension", markdown: "This extension isn't in the list any more. Go back and search for it again." };
        if (!x.shots) x.shots = await source.shots(x);
        const lines = [`![](${x.icon || ""}?w=56&h=56)`, `# ${plain(x.title)}`, plain(x.description)];
        if (!x.icon) lines.shift();
        if (x.shots[0]) lines.push(`![](${x.shots[0]}?w=440&h=275)`);
        lines.push("## Commands", x.commands.map((c) => `- **${plain(c.title)}**${c.description ? `: ${plain(c.description)}` : ""}${c.mode === "menu-bar" ? " *(menu bar: opens as a list)*" : ""}`).join("\n"));
        for (const shot of x.shots.slice(1)) lines.push(`![](${shot}?w=440&h=275)`);
        lines.push("---", "Blood Type translates the extension when you install it. Some need parts of Raycast that Blood Type doesn't have: the install then stops and says which.");
        const mine = have[x.id], account = signsIn(x), old = mine && outdated(mine, x);
        const all = actions(x, have).filter((a) => !("kind" in a && a.kind === "Push"));
        return {
            kind: "detail",
            title: x.title,
            markdown: lines.join("\n\n"),
            metadata: [
                { title: "Author", type: "link", text: x.author, url: `https://www.raycast.com/${encodeURIComponent(x.handle)}` },
                ...(x.downloads ? [{ title: "Downloads", text: short(x.downloads) }] : []),
                { title: "Status", text: !mine ? (unfit(x) ? "Can't install this version" : "Not installed") : old ? "Update available" : "Installed", color: !mine ? undefined : old ? "orange" : "green" },
                ...(account ? [{ title: "Signs in to", text: `${account}, with your own token or client ID` }] : []),
                { type: "separator" },
                { title: "Made for", type: "tags", tags: x.platforms.map((text) => ({ text })) },
                { title: "Categories", type: "tags", tags: x.categories.map((text) => ({ text, color: "red" })) },
                ...(x.updated ? [{ title: "Updated", text: new Date(x.updated).toISOString().slice(0, 10) }] : []),
                { title: "Source", type: "link", text: "GitHub", url: x.source },
            ],
            actions: all,
        };
    }

    /** Runs the helper, and returns its one line of JSON. @param {string[]} args */
    async function helper(args) {
        const r = await Process.Run("bun", [tool, ...args], { timeout: args[0] === "install" ? 600 : 300 });
        const line = r.stdout.trim().split("\n").pop() || "";
        let said;
        try { said = JSON.parse(line); } catch (e) { throw new Error(r.stderr.trim().split("\n").pop() || `The install stopped (${r.status})`); }
        return said;
    }

    /** Says why an install stopped. @param {any} x @param {string[]} reasons */
    async function sorry(x, reasons) {
        Toast.Hide(TOAST);
        const shown = reasons.slice(0, 3).map((r) => `• ${r}`);
        if (reasons.length > 3) shown.push(`• and ${reasons.length - 3} more`);
        if (await Alert.Confirm({ title: `${x.title} can't be installed`, message: shown.join("\n"), primaryAction: { title: "Open Store Page" }, dismissAction: { title: "Close" } })) await Open.Url(x.url);
    }

    /** Waits for a plugin that was just put in place to start. Returns why it didn't. @param {string} id */
    async function started(id) {
        for (let i = 0; i < 20; i++) {
            await new Promise((done) => setTimeout(() => done(undefined), 500));
            const { plugins } = await Blood.Run("plugins.list");
            if (plugins.some((p) => p.id === id)) return "";
            const log = await Blood.Run("plugins.log", { id }).catch(() => ({ entries: [] }));
            const wrong = log.entries.filter((l) => l.kind === "error").pop();
            if (wrong) return wrong.text.split("\n")[0];
        }
        return "It didn't start within ten seconds";
    }

    /** @param {string} id @returns {Promise<Nav | void>} */
    async function install(id) {
        const x = seen[id];
        if (!x) return;
        if (busy) { Toast.Show({ title: "Another extension is being installed", style: "failure" }); return; }
        busy = id;
        try {
            Toast.Show({ id: TOAST, title: `Building ${x.title}…`, style: "animated" });
            const staged = `${env.supportPath}/${id}`;
            let ready;
            try { ready = await helper(["prepare", x.path, x.commit, staged]); } catch (e) {
                if (!/not installed/.test(String(e.message))) throw e;
                Toast.Hide(TOAST);
                const go = await Alert.Confirm({
                    title: "Bun is needed to install extensions",
                    message: "Blood Type translates an extension on this computer with Bun, a free JavaScript toolkit. Install it from bun.sh, then try again.",
                    primaryAction: { title: "Open bun.sh" },
                });
                if (go) await Open.Url("https://bun.sh");
                return;
            }
            if (!ready.ok) {
                if (ready.unfit) Store.Set("unfit", { ...(Store.Get("unfit") || {}), [id]: version(x) });
                await sorry(x, ready.reasons.length ? ready.reasons : [ready.error]);
                return { reload: true };
            }
            Toast.Hide(TOAST);
            const asks = ready.permissions.map((p) => `• ${p.about}`);
            // The sign-in is what the user has to do something about, so it comes first.
            const signing = ready.warnings.filter((w) => /^It signs in to /.test(w));
            const warnings = signing.concat(ready.warnings.filter((w) => !signing.includes(w)));
            const account = /^It signs in to ([^,]+)/.exec(signing[0] || "");
            if (account && !SIGN_INS[id]) Store.Set("signIns", { ...(Store.Get("signIns") || {}), [id]: account[1] });
            const notes = warnings.length ? ["\nGood to know:", ...warnings.slice(0, WARNINGS).map((w) => `• ${w}`)] : [];
            if (warnings.length > WARNINGS) notes.push(`• and ${warnings.length - WARNINGS} more`);
            const yes = await Alert.Confirm({
                title: `Install ${x.title} by ${x.author}?`,
                message: [asks.length ? "It asks to:" : "It asks for no permissions.", ...asks, ...notes].join("\n"),
                primaryAction: { title: "Install" },
            });
            if (!yes) return;
            const before = (await installed())[id];
            const done = await helper(["install", staged, env.pluginsPath]);
            if (!done.ok) { await sorry(x, [done.error, ...done.reasons]); return; }
            // An update restarts a plugin that was there already, so only a new one can be waited for.
            const wrong = before ? "" : await started(id);
            if (wrong) {
                await remove(id).catch(() => undefined);
                await sorry(x, [`It was built, but Blood Type couldn't start it: ${wrong}`]);
                return { reload: true };
            }
            const { shots, ...kept } = x;
            Store.Set("installed", { ...(Store.Get("installed") || {}), [id]: { commit: x.commit, at: Date.now(), listing: kept } });
            if (done.warnings.length) await Alert.Confirm({ title: `Part of ${x.title} won't work`, message: done.warnings.join("\n"), primaryAction: { title: "OK" } });
            Toast.Show({ id: TOAST, title: `Installed ${x.title}`, message: `${ready.commands.length} ${ready.commands.length === 1 ? "command" : "commands"}`, style: "success" });
            return { reload: true };
        } catch (e) {
            await sorry(x, [String((e && e.message) || e)]);
        } finally { busy = ""; }
    }

    /** Only Blood Type's own plugins may send this one, so the commands' types leave it out. @param {string} id */
    function remove(id) { return Blood.Run(/** @type {any} */ ("plugins.uninstall"), /** @type {any} */ ({ id })); }

    /** @param {string} id @returns {Promise<Nav | void>} */
    async function uninstall(id) {
        const kept = Store.Get("installed") || {};
        const title = (seen[id] || (kept[id] && kept[id].listing) || { title: id }).title;
        const yes = await Alert.Confirm({
            title: `Uninstall ${title}?`, message: "Its commands go, along with its saved data, preferences and permissions.",
            primaryAction: { title: "Uninstall", style: "destructive" },
        });
        if (!yes) return;
        delete kept[id];
        Store.Set("installed", kept);
        await remove(id);
        Toast.Show({ title: `Uninstalled ${title}`, style: "success" });
        return { reload: true };
    }

    /** @param {string} action @param {string | null} id @returns {any} */
    function act(action, id) {
        if (action === "retry") { source.retry(); return { reload: true }; }
        if (!id) return;
        return action === "install" ? install(id) : action === "uninstall" ? uninstall(id) : undefined;
    }

    ctx.AddView({
        id: "store",
        title: "Raycast Store",
        subtitle: "Extensions",
        icon: { symbol: "store" },
        keywords: ["extensions", "plugins", "install", "browse", "store"],
        render: (_props, query, filter) => list(query || "", filter),
        onSearch: (query, _props, filter) => list(query, filter),
        onLoadMore: (_props, query, filter) => list(query || "", filter, true),
        onAction: (action, id) => act(action, id),
    });

    ctx.AddView({
        id: "extension",
        title: "Extension",
        hidden: true,
        render: (props) => detail(props.id),
        onAction: (action, _item, props) => act(action, props.id),
    });
});
