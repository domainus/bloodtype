// Files: the Search Files command, and file search's settings. Root search's own file rows come
// from the host (`app/files.blood`), which reads these preferences, so typing there never runs JS. Both
// ask the host's own index of file names (`app/recall.blood`).

const plugin = require("@bloodtype/plugin");
const q = require("./query");
const verbs = require("./verbs");

/** How many rows the Search Files screen lists. */
const LIMIT = 50;

module.exports = plugin.defineLauncher((ctx) => {
    const Files = ctx.GetService("Files");
    const Process = ctx.GetService("Process");
    const Toast = ctx.GetService("Toast");
    const Alert = ctx.GetService("Alert");
    // `WriteFiles` is newer than some hosts.
    const Clipboard = /** @type {any} */ (ctx.GetService("Clipboard"));
    const Preferences = ctx.GetService("Preferences");
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    ctx.AddPreference({
        id: "rootSearch",
        title: "Show files in root search",
        type: "checkbox",
        description: "Lists up to five matching files under the other results as you type. Blood Type keeps a list of your files' names for it, on this computer only.",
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
        description: "Folder names or paths to leave out, separated by commas. ~/Library, hidden folders, node_modules, caches and build output are always skipped.",
        default: "",
    });

    // The host reads this one (`app/recall.blood`).
    ctx.AddPreference({
        id: "meaning",
        title: "Find files by what they're about",
        type: "checkbox",
        description: "Ask in plain words: “the pdf about my lease from last spring”. " + q.PROMISE,
        default: false,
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
            placeholder: plain.inside ? "Search the text inside files" : Preferences.Get("meaning") === true ? "Search by name, or say what the file is about" : "Search files and folders by name, or type a path",
            searchable: true,
            // The text inside is read again for each question.
            throttle: plain.inside,
            dropdown: q.dropdown(),
            ...(more && more.title && items.length ? { sections: [{ title: more.title, items }] } : { items }),
            emptyView: (more && more.empty) || { icon: { symbol: "file-search" }, title: "No Files Found" },
        };
    }

    /** The row that turns asking in plain words on. @returns {ViewItem} */
    function offer() {
        return {
            id: "learn",
            title: "Find Files by What They're About",
            subtitle: "“the pdf about my lease from last spring”",
            icon: { symbol: "sparkles" },
            accessories: [{ tag: "Off" }],
            actions: [{ id: "learn", title: "Turn On", icon: { symbol: "sparkles" } }],
        };
    }

    /** The files whose names have every word typed, then what the words are about, then the looser names.
     * @param {string} query @param {string | null} filter @returns {Promise<ViewData>} */
    async function everything(query, filter) {
        const [named, about] = await Promise.all([Files.Search(query, LIMIT), Files.Ask(query, 20)]);
        const view = list([], filter);
        const sections = q.sections(query, named, about).map((s) => ({ title: s.title, items: s.hits.map(row) }));
        if (!about.on && !sections.length) return { ...view, items: [offer()] };
        return sections.length ? { ...view, items: undefined, sections } : view;
    }

    /** @param {string} query @param {string | null} filter @returns {Promise<ViewData>} */
    async function search(query, filter) {
        const f = q.readFilter(filter);
        const text = query.trim();
        try {
            if (!text) {
                const used = f.inside ? [] : await Files.Recent(LIMIT, f.kind);
                const empty = f.inside
                    ? { icon: { symbol: "text-search" }, title: "Search Inside Files", description: "Type words to find the files that hold all of them." }
                    : { icon: { symbol: "file-search" }, title: "No Recent Files", description: "Type a name to search, or a path to look in a folder." };
                const view = list(used, filter, { title: "Recent", empty });
                if (f.inside || f.kind || !used.length || Preferences.Get("meaning") === true) return view;
                return { ...view, sections: [...view.sections, { title: "Try", items: [offer()] }] };
            }
            if (/^[/~]/.test(text) && !f.inside) return list(await Files.Search(text, LIMIT), filter);
            if (!f.inside && !f.kind) return await everything(query, filter);
            const inside = f.kind === "documents" || f.kind === "code" ? f.kind : undefined;
            return list(f.inside ? await Files.Inside(text, LIMIT, inside) : await Files.Search(text, LIMIT, f.kind), filter);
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
        learn: async () => {
            const sure = await Alert.Confirm({ title: "Read Your Files?", message: `${q.PROMISE}`, primaryAction: { title: "Turn On" } });
            if (!sure) return undefined;
            await Files.Learn(true);
            Toast.Show({ style: "success", title: "Reading Your Files", message: "Ask now: the answers get better as it reads" });
            return { reload: true };
        },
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
        keywords: ["find", "files", "folders", "documents", "recent", "contents"],
        render: (_props, query, filter) => search(query || "", filter),
        onSearch: (query, _props, filter) => search(query, filter),
        // Root search's file rows ask here too, by the same ids (`run_file_verb` in `app/plugins.blood`).
        onAction: (action, path) => (path && Object.hasOwn(does, action) ? does[action](path) : undefined),
    });
});
