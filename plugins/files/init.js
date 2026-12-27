// Files: the Search Files command, and file search's settings. Root search's own file rows come
// from the host (`app/files.blood`), which reads these preferences, so typing there never runs JS.
// A plain name asks `Files.Search`, as root search does; one kind of file, the text inside files
// and what was used last ask the same index themselves (query.js).

const plugin = require("@bloodtype/plugin");
const q = require("./query");
const verbs = require("./verbs");

/** How many rows the Search Files screen lists. */
const LIMIT = 50;

module.exports = plugin.defineLauncher((ctx) => {
    const Files = ctx.GetService("Files");
    const Process = ctx.GetService("Process");
    const Toast = ctx.GetService("Toast");
    // `WriteFiles` is newer than some hosts.
    const Clipboard = /** @type {any} */ (ctx.GetService("Clipboard"));
    const Preferences = ctx.GetService("Preferences");
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    ctx.AddPreference({
        id: "rootSearch",
        title: "Show files in root search",
        type: "checkbox",
        description: "Lists up to five matching files under the other results as you type.",
        default: true,
    });
    ctx.AddPreference({
        id: "folders",
        title: "Search in",
        type: "text",
        description: "Folders to search, separated by commas. `~` is your home folder.",
        default: "~",
    });
    ctx.AddPreference({
        id: "skip",
        title: "Skip",
        type: "text",
        description: "Folder names or paths to leave out, separated by commas. ~/Library, node_modules, .git, caches and build output are always skipped.",
        default: "",
    });

    ctx.AddPreference({
        id: "terminal",
        title: "Terminal",
        type: "text",
        description: "The app Open in Terminal uses: iTerm, Ghostty, konsole. Empty for the system's own.",
        default: "",
    });

    // The host opens, shows, copies and trashes, with this plugin's permissions.
    /** @param {FileHit} h @returns {(ActionSpec | ActionSection)[]} */
    function actions(h) {
        /** @type {ActionSpec[]} */
        const copy = [
            { kind: "Copy", title: "Copy Path", content: h.path, shortcut: "cmd+shift+c" },
            { kind: "Copy", title: "Copy Name", content: h.name, shortcut: "cmd+alt+c" },
        ];
        if (Clipboard.WriteFiles) copy.unshift({ id: "copy-file", title: h.folder ? "Copy Folder" : "Copy File", shortcut: "cmd+c" });
        return [
            { kind: "Open", target: h.path, title: h.folder ? "Open Folder" : "Open File" },
            { kind: "ShowInFinder", target: h.path, shortcut: "cmd+enter" },
            { kind: "OpenWith", target: h.path },
            { kind: "ToggleQuickLook" },
            { id: "terminal", title: "Open in Terminal", icon: { symbol: "terminal" }, shortcut: "cmd+shift+t" },
            { id: "duplicate", title: "Duplicate", icon: { symbol: "files" }, shortcut: "cmd+d" },
            ...(mac ? [{ id: "share", title: "Share…", icon: { symbol: "share" }, shortcut: "cmd+shift+s" }] : []),
            { section: "Copy", actions: copy },
            { section: "", actions: [{ kind: "Trash", target: h.path }] },
        ];
    }

    /** A picture shows itself, small and rounded (Finder's and Raycast's file rows); anything
     * else has the file's own icon (what Finder shows), the glyph until it loads.
     * @param {FileHit} h @returns {ImageSpec} */
    function icon(h) {
        const plain = { fileIcon: h.path, fallback: h.folder ? "📁" : "📄" };
        if (!h.folder && /\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(h.name)) {
            return { file: h.path, mask: "roundedRectangle", fallback: plain };
        }
        return plain;
    }

    /** @param {FileHit & { used?: number }} h @returns {ViewItem} */
    function row(h) {
        return {
            id: h.path,
            title: h.name,
            subtitle: h.where,
            icon: icon(h),
            accessories: h.used ? [{ date: h.used, tooltip: "Last used" }] : [],
            quickLook: h.path,
            actions: actions(h),
        };
    }

    /** @param {(FileHit & { used?: number })[]} hits @param {string | null} filter @param {{ title?: string, empty?: EmptyView }} [more] @returns {ViewData} */
    function list(hits, filter, more) {
        const plain = q.readFilter(filter);
        const items = hits.map(row);
        return {
            kind: "list",
            placeholder: plain.inside ? "Search the text inside files" : "Search files and folders by name, or type a path",
            searchable: true,
            // The text inside is a heavier question than a name.
            throttle: plain.inside || plain.kind !== undefined,
            dropdown: q.dropdown(),
            ...(more && more.title && items.length ? { sections: [{ title: more.title, items }] } : { items }),
            emptyView: (more && more.empty) || { icon: { symbol: "file-search" }, title: "No Files Found" },
        };
    }

    /** The home folder, asked once. @type {Promise<string> | undefined} */
    let home;
    async function scope() {
        home = home || Process.Run("/bin/sh", ["-c", 'printf %s "$HOME"']).then((r) => r.stdout);
        return q.scope(Preferences.Get("folders"), Preferences.Get("skip"), await home);
    }

    /** What is at each path now, in order. @param {string[]} paths @param {string} homeFolder */
    async function hits(paths, homeFolder) {
        if (!paths.length) return [];
        const c = q.facts(paths, mac);
        const found = q.readFacts((await Process.Run(c.program, c.args)).stdout);
        return paths.filter((p) => found.has(p)).map((p) => ({ path: p, name: q.nameOf(p), folder: found.get(p).folder, where: q.folderOf(p, homeFolder) }));
    }

    /** @param {string | undefined} kind */
    async function recent(kind) {
        const s = await scope();
        /** @type {{ path: string, used: number }[]} */
        let used = [];
        if (mac) {
            for (const days of [7, 90]) {
                const c = q.recentSpotlight(days, s);
                used = q.readRecentSpotlight((await Process.Run(c.program, c.args, { timeout: 5 })).stdout, s);
                if (used.length >= LIMIT) break;
            }
        } else {
            const r = await Process.Run("/bin/sh", ["-c", 'cat "${XDG_DATA_HOME:-$HOME/.local/share}/recently-used.xbel" 2>/dev/null']);
            used = q.readRecentXbel(r.stdout, s);
        }
        const when = new Map(used.map((u) => [u.path, u.used]));
        const now = (await hits(used.slice(0, kind ? 400 : LIMIT * 2).map((u) => u.path), s.home)).map((h) => ({ ...h, used: when.get(h.path) }));
        return ofKind(now, kind).slice(0, LIMIT);
    }

    /** @template {FileHit} T @param {T[]} all @param {string | undefined} kind @returns {T[]} */
    function ofKind(all, kind) {
        if (!kind) return all;
        if (kind === "folders") return all.filter((h) => h.folder);
        return all.filter((h) => !h.folder && q.KINDS[kind].endings.includes(h.name.slice(h.name.lastIndexOf(".") + 1).toLowerCase()));
    }

    /** @param {string} text @param {{ inside: boolean, kind: string | undefined }} f */
    async function deep(text, f) {
        const s = await scope();
        if (mac) {
            const c = q.macSearch(text, f, s);
            const out = c ? (await Process.Run(c.program, c.args, { timeout: 6 })).stdout : "";
            const found = q.paths(out, s, undefined);
            return hits((f.inside ? found : q.ranked(text, found)).slice(0, LIMIT), s.home);
        }
        let installed = false;
        /** @type {string[]} */
        let found = [];
        for (const way of q.linuxSearch(text, f, s)) {
            for (const c of way) {
                const r = await Process.Run(c.program, c.args, { timeout: 8 });
                if (r.status !== q.MISSING) installed = true;
                for (const p of q.paths(r.stdout, s, f.kind)) if (!found.includes(p)) found.push(p);
            }
            if (found.length) break;
        }
        if (!installed) throw new Error(f.inside ? "Searching inside files needs Baloo, `rg` or `grep`" : "File search needs `plocate`: run Set Up Linux Tools");
        // Names don't say what a folder is, so more are looked at than are shown.
        const best = f.inside ? found : q.ranked(text, found);
        const seen = await hits(best.slice(0, f.kind === "folders" ? 500 : LIMIT), s.home);
        return ofKind(seen, f.kind).slice(0, LIMIT);
    }

    /** @param {string} query @param {string | null} filter @returns {Promise<ViewData>} */
    async function search(query, filter) {
        const f = q.readFilter(filter);
        const text = query.trim();
        try {
            if (!text) {
                const used = f.inside ? [] : await recent(f.kind);
                const empty = f.inside
                    ? { icon: { symbol: "text-search" }, title: "Search Inside Files", description: "Type words to find the files that hold all of them." }
                    : { icon: { symbol: "file-search" }, title: "No Recent Files", description: "Type a name to search, or a path to look in a folder." };
                return list(used, filter, { title: "Recent", empty });
            }
            if (/^[/~]/.test(text) && !f.inside) return list(ofKind(await Files.Search(text, 500), f.kind).slice(0, LIMIT), filter);
            if (!f.inside && !f.kind) return list(await Files.Search(query, LIMIT), filter);
            return list(await deep(text, f), filter);
        } catch (e) {
            return list([], filter, { empty: { icon: { symbol: "circle-alert" }, title: "Search Failed", description: String(e.message || e) } });
        }
    }

    /** @param {string} path */
    const isFolder = async (path) => {
        const c = q.facts([path], mac);
        const f = q.readFacts((await Process.Run(c.program, c.args)).stdout).get(path);
        if (!f) throw new Error(`“${q.nameOf(path)}” isn't there any more`);
        return f.folder;
    };

    /** @param {string} title @param {() => Promise<void | Nav>} work @returns {Promise<void | Nav>} */
    const tried = (title, work) => work().catch((e) => void Toast.Show({ style: "failure", title, message: String((e && e.message) || e) }));

    /** @type {Record<string, (path: string) => Promise<void | Nav>>} */
    const does = {
        "copy-file": async (path) => {
            await Clipboard.WriteFiles([path]);
            Toast.Show(`Copied “${q.nameOf(path)}”`);
            return { close: true };
        },
        terminal: (path) =>
            tried("Couldn't Open a Terminal", async () => {
                const app = String(Preferences.Get("terminal") || "").trim();
                const c = verbs.terminal(verbs.folderAt(path, await isFolder(path)), app, mac);
                const r = await Process.Run(c.program, c.args);
                if (r.status !== 0) throw new Error(app && mac ? `No app is called ${app}` : r.stderr.trim() || "No terminal was found");
                return { close: true };
            }),
        duplicate: (path) =>
            tried("Couldn't Duplicate", async () => {
                const c = verbs.duplicate(path, await isFolder(path), mac);
                const r = await Process.Run(c.program, c.args, { timeout: 300 });
                if (r.status !== 0) throw new Error(r.stderr.trim());
                Toast.Show({ style: "success", title: `Made “${q.nameOf(r.stdout)}”` });
                return { reload: true };
            }),
        share: async (path) => ({ push: "share", props: { path } }),
    };

    if (mac) {
        ctx.AddView({
            id: "share",
            title: "Share",
            hidden: true,
            async render(props) {
                const c = verbs.services(props.path);
                const r = await Process.Run(c.program, c.args);
                return {
                    kind: "list",
                    title: `Share ${q.nameOf(props.path)}`,
                    placeholder: "Search ways to share",
                    items: r.stdout.split("\n").filter(Boolean).map((title) => ({ id: title, title, icon: { symbol: "share" }, actions: [{ id: "share", title: "Share" }] })),
                    emptyView: { icon: { symbol: "share" }, title: "Nothing to Share With" },
                };
            },
            async onAction(_action, title, props) {
                if (!title) return undefined;
                const c = verbs.share(props.path, title);
                await Process.Run(c.program, c.args);
                return { close: true };
            },
        });
    }

    ctx.AddView({
        id: "search",
        title: "Search Files",
        icon: { symbol: "file-search" },
        keywords: ["find", "files", "folders", "documents", "spotlight", "recent", "contents"],
        render: (_props, query, filter) => search(query || "", filter),
        onSearch: (query, _props, filter) => search(query, filter),
        // Root search's file rows ask here too, by the same ids (`run_file_verb` in `app/plugins.blood`).
        onAction: (action, path) => (path && Object.hasOwn(does, action) ? does[action](path) : undefined),
    });
});
