// Screenshots: a grid of them, newest first, found by name, date or the text in them (shots.js),
// after Raycast's Search Screenshots.
//
// The text is read on this computer (`Images.Text`), a few pictures at a time while the grid is
// open, and by an hourly task once the grid has been opened: never before, since the first look
// into the folder may have macOS ask the user about it.

/** @typedef {import("./shots").Shot} Shot */
/** @typedef {import("./shots").Index} Index */

const plugin = require("@bloodtype/plugin");
const s = require("./shots");

/** How many cells load at a time. */
const PAGE = 60;
/** Pictures read each time the grid opens, and by each run of the task. */
const READ_OPEN = 12;
const READ_TASK = 40;

module.exports = plugin.defineLauncher((ctx) => {
    const Process = ctx.GetService("Process");
    const Store = ctx.GetService("Store");
    const Preferences = ctx.GetService("Preferences");
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const mac = ctx.GetService("Environment").Get().platform === "macos";
    // Newer than some hosts: what isn't there isn't offered.
    const Clipboard = /** @type {any} */ (ctx.GetService("Clipboard"));
    const Paste = /** @type {any} */ (ctx.GetService("Paste"));
    const Images = service("Images");

    /** @param {string} name @returns {any} */
    function service(name) {
        try { return /** @type {any} */ (ctx).GetService(name); } catch { return undefined; }
    }

    ctx.AddPreference({ id: "folders", title: "Also look in", type: "text", description: "More folders with screenshots, separated by commas. The folder the system saves them to is always searched.", default: "" });
    ctx.AddPreference({ id: "text", title: "Find screenshots by the text in them", type: "checkbox", description: mac ? "Text is read on this Mac and kept in Blood Type's own data." : "Text is read on this computer with `tesseract`, and kept in Blood Type's own data.", default: true });
    ctx.AddPreference({ id: "columns", title: "Columns", type: "dropdown", options: ["3", "4", "5", "6"], default: "4" });

    /** What the last look found. @type {Shot[]} */
    let shots = [];
    /** How far the wall's clock is ahead of the sandbox's, which is in UTC. */
    let ahead = 0;
    /** Why no text can be read, once that is known. @type {string | undefined} */
    let blind = Images ? undefined : "This version of Blood Type can't read the text in pictures yet";

    async function look() {
        const ask = s.asksPlaces(mac);
        const places = s.readPlaces((await Process.Run(ask.program, ask.args)).stdout, mac);
        ahead = places.now - Date.now() || 0;
        const more = s.folders(Preferences.Get("folders"), places.home);
        const found = await Promise.all(s.lists(places.folders, more, mac).map((c) => Process.Run(c.program, c.args, { timeout: 6 }).catch(() => ({ stdout: "" }))));
        const paths = [...new Set(found.flatMap((r) => r.stdout.split("\n")).filter((l) => l.startsWith("/")))];
        /** @type {Shot[]} */
        let all = [];
        // A command line holds only so much.
        for (let i = 0; i < paths.length; i += 1000) {
            const c = s.times(paths.slice(i, i + 1000), mac);
            all = all.concat(s.readTimes((await Process.Run(c.program, c.args)).stdout));
        }
        shots = all.sort((a, b) => b.at - a.at).slice(0, s.MOST);
    }

    /** @returns {Index} */
    function index() {
        const kept = Store.Get("text");
        return kept && typeof kept === "object" ? kept : {};
    }

    let reading = false;
    /** Reads the text in up to `most` pictures, one at a time. @param {number} most */
    async function read(most) {
        if (reading || blind || Preferences.Get("text") === false) return;
        reading = true;
        try {
            const known = s.pruned(index(), shots);
            const until = Date.now() + 45000;
            let fresh = 0;
            for (const shot of s.unread(shots, known).slice(0, most)) {
                if (Date.now() > until) break;
                try {
                    known[shot.path] = [shot.at, s.compact(await Images.Text(shot.path))];
                } catch (e) {
                    if (/tesseract/i.test(String(e))) { blind = "Finding the text in screenshots needs `tesseract`"; break; }
                    // One picture that can't be read isn't tried again.
                    known[shot.path] = [shot.at, ""];
                }
                fresh += 1;
                if (fresh % 5 === 0) Store.Set("text", known);
            }
            if (fresh % 5 !== 0) Store.Set("text", known);
        } finally {
            reading = false;
        }
    }

    /** @param {Shot} shot @returns {(ActionSpec | ActionSection)[]} */
    function actions(shot) {
        /** @type {ActionSpec[]} */
        const use = [];
        if (Paste.Files) use.push({ id: "paste", title: "Paste Screenshot" });
        if (Clipboard.WriteImage) use.push({ id: "copy", title: "Copy Image", shortcut: "cmd+c" });
        if (Images) use.push({ id: "copy-text", title: "Copy Text from Image", shortcut: "cmd+shift+t" });
        return [
            ...use,
            {
                section: "File",
                actions: [
                    { kind: "Open", target: shot.path, title: "Open Screenshot", ...(use.length ? { shortcut: "cmd+o" } : {}) },
                    { kind: "OpenWith", target: shot.path },
                    { kind: "ShowInFinder", target: shot.path },
                    { kind: "ToggleQuickLook" },
                    ...(Clipboard.WriteFiles ? [/** @type {ActionSpec} */ ({ id: "copy-file", title: "Copy File" })] : []),
                    { kind: "Copy", title: "Copy Path", content: shot.path, shortcut: "cmd+shift+c" },
                ],
            },
            { section: "", actions: [{ kind: "Trash", target: shot.path }] },
        ];
    }

    let showing = PAGE;
    /** @param {string} query @returns {ViewData} */
    function grid(query) {
        const now = new Date(Date.now() + ahead);
        const found = query.trim() ? s.search(shots, query, index(), now) : shots;
        /** @type {Section[]} */
        const sections = [];
        for (const shot of found.slice(0, showing)) {
            const title = s.heading(shot.at, now);
            if (!sections.length || sections[sections.length - 1].title !== title) sections.push({ title, items: [] });
            sections[sections.length - 1].items.push({
                id: shot.path,
                title: s.when(shot.at),
                tooltip: shot.name,
                icon: { file: shot.path, fallback: { symbol: "image" } },
                quickLook: shot.path,
                actions: actions(shot),
            });
        }
        const byText = !blind && Preferences.Get("text") !== false;
        return {
            kind: "grid",
            placeholder: byText ? "Search by name, text or date (yesterday, text:invoice)" : "Search by name or date (yesterday, name:login)",
            columns: Number(Preferences.Get("columns")) || 4,
            aspectRatio: "4/3",
            fit: "contain",
            searchable: true,
            sections,
            pagination: { hasMore: found.length > showing, pageSize: PAGE },
            emptyView: shots.length
                ? { icon: { symbol: "image-off" }, title: "No Screenshots Found", description: byText ? "Text in new screenshots is read a few at a time." : blind }
                : { icon: { symbol: "image" }, title: "No Screenshots Yet", description: "Screenshots you take show up here. More folders can be added in Settings." },
        };
    }

    ctx.AddView({
        id: "search",
        title: "Search Screenshots",
        icon: { symbol: "images" },
        keywords: ["screenshots", "screen shots", "captures", "pictures", "ocr"],
        async render(_props, query) {
            showing = PAGE;
            await look();
            Store.Set("opened", true);
            void read(READ_OPEN);
            return grid(query || "");
        },
        onSearch(query) {
            showing = PAGE;
            return grid(query);
        },
        onLoadMore(_props, query) {
            showing += PAGE;
            return grid(query || "");
        },
        async onAction(action, path) {
            if (!path) return undefined;
            if (action === "paste") { await Paste.Files([path]); return undefined; }
            if (action === "copy") { await Clipboard.WriteImage(path); HUD.Show("Copied Screenshot"); return undefined; }
            if (action === "copy-file") { await Clipboard.WriteFiles([path]); HUD.Show("Copied File"); return undefined; }
            if (action === "copy-text") {
                Toast.Show({ id: "text", style: "animated", title: "Reading Text…" });
                try {
                    const text = (await Images.Text(path)).trim();
                    if (!text) { Toast.Show({ id: "text", style: "failure", title: "No text in this screenshot" }); return undefined; }
                    await Clipboard.WriteText(text);
                    Toast.Hide("text");
                    HUD.Show("Copied Text");
                } catch (e) {
                    Toast.Show({ id: "text", style: "failure", title: "Couldn't read the text", message: String(e.message || e) });
                }
            }
            return undefined;
        },
    });

    if (Paste.Files) {
        ctx.AddCommand({
            id: "paste-latest",
            title: "Paste Latest Screenshot",
            icon: { symbol: "image-down" },
            keywords: ["screenshot", "last", "recent"],
            async run() {
                await look();
                if (shots.length) await Paste.Files([shots[0].path]);
                else Toast.Show("No screenshots yet");
            },
        });
    }

    if (Images) {
        ctx.AddBackgroundTask({
            id: "read-text",
            on: { every: "1h" },
            async run() {
                if (!Store.Get("opened") || Preferences.Get("text") === false) return;
                await look();
                await read(READ_TASK);
            },
        });
    }
});
