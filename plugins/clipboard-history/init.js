// Clipboard History: keeps what you copy (text, links, colours, pictures, files) and lets you search,
// preview, pin and paste it back as what it was. The host's clipboard watcher calls the background
// task with each new copy; password managers' copies (nspasteboard.org's ConcealedType) and the
// host's own momentary writes (text expansion) never arrive.
//
// Behaviour follows Raycast's Clipboard History (pins on top, newest first, a size limit,
// Enter pastes) and Tinycast's speed rule: the list is data the host filters, no JS per keystroke.

const plugin = require("@bloodtype/plugin");
const fmt = require("./format");
const { copied, add, trim, pictures, isDisabled, bytesOf } = require("./history");

/** @typedef {import("./history").Entry} Entry */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Toast = ctx.GetService("Toast");
    const Preferences = ctx.GetService("Preferences");
    const Clipboard = ctx.GetService("Clipboard");
    const Paste = ctx.GetService("Paste");
    const Images = ctx.GetService("Images");

    ctx.AddPreference({
        id: "keep",
        title: "Keep",
        type: "dropdown",
        description: "How many unpinned entries to keep. Pinned ones are always kept.",
        options: ["50", "100", "200", "500", "1000"],
        default: "200",
    });
    ctx.AddPreference({
        id: "pictures",
        title: "Space for Pictures",
        type: "dropdown",
        description: "The oldest unpinned pictures go when the rest take more. Off keeps no pictures.",
        options: ["Off", "50 MB", "100 MB", "250 MB", "500 MB", "1 GB"],
        default: "250 MB",
    });
    ctx.AddPreference({
        id: "read",
        title: "Find pictures by the text in them",
        type: "checkbox",
        description: "Read on this computer. On Linux it needs tesseract.",
        default: true,
    });
    ctx.AddPreference({
        id: "disabled",
        title: "Disabled Applications",
        type: "text",
        description: "Apps whose copies aren't kept, separated by commas: Terminal, Notes",
        default: "",
    });

    /** @returns {Entry[]} */
    function load() {
        const e = Store.Get("entries");
        return Array.isArray(e) ? e : [];
    }

    /** Saves the entries that stay, and deletes the pictures of those that don't.
     * @param {Entry[]} entries @param {string[]} [unused] pictures no entry took */
    async function save(entries, unused = []) {
        const had = pictures(load());
        const kept = trim(entries, Number(Preferences.Get("keep")) || 200, bytesOf(Preferences.Get("pictures")));
        Store.Set("entries", kept);
        const used = new Set(pictures(kept));
        const drop = [...had, ...pictures(entries), ...unused].filter((p) => !used.has(p));
        if (drop.length) await Clipboard.KeepImages([...used], drop);
    }

    ctx.AddBackgroundTask({
        id: "capture",
        on: ["start", { clipboard: "all" }],
        async run(event) {
            // What was saved while Blood Type stopped halfway belongs to no entry.
            if (event.on === "start") return Clipboard.KeepImages(pictures(load()));
            const what = copied(event);
            if (!what) return undefined;
            if (isDisabled(String(Preferences.Get("disabled") || ""), event.name)) return save(load(), pictures([/** @type {Entry} */ (what)]));
            return save(add(load(), what, event.name, Date.now()));
        },
    });

    // On its own, because reading can take a while and copies must not wait for it: copies made
    // meanwhile run it once more.
    ctx.AddBackgroundTask({
        id: "read-pictures",
        on: ["start", { clipboard: "all" }],
        async run() {
            const until = Date.now() + 25000;
            while (Preferences.Get("read") !== false && Date.now() < until) {
                const next = load().find((e) => e.image && !e.read);
                if (!next) return undefined;
                let text = "";
                try {
                    text = await Images.Text(next.image.path);
                } catch (e) {
                    // Once it is installed, the pictures are read after all.
                    if (String(e).includes("tesseract")) return undefined;
                }
                // The history may have changed while it was read.
                const entries = load();
                const entry = entries.find((e) => e.id === next.id);
                if (entry) Object.assign(entry, { text: text.trim().slice(0, 20000), read: true });
                Store.Set("entries", entries);
            }
            return undefined;
        },
    });

    /** @param {Entry} e @param {string} kind @returns {(ActionSpec | ActionSection)[]} */
    function actions(e, kind) {
        /** @type {ActionSpec[]} */
        const entry = [{ id: "pin", title: e.pinned ? "Unpin" : "Pin", shortcut: "cmd+shift+p" }];
        /** @type {ActionSpec[]} */
        const first = [];
        if (kind === "image" || kind === "file") {
            const path = e.image ? e.image.path : e.files[0];
            const one = e.image || e.files.length === 1;
            first.push({ id: "paste", title: "Paste" }, { id: "copy", title: "Copy to Clipboard", shortcut: "cmd+c" });
            if (e.text) first.push({ kind: "Paste", title: e.image ? "Paste Text in Picture" : "Paste as Plain Text", content: e.text, shortcut: "cmd+shift+enter" });
            if (one) entry.push({ kind: "Open", target: path, shortcut: "cmd+o" }, { kind: "ToggleQuickLook" });
            entry.push({ kind: "ShowInFinder", target: path });
        } else {
            first.push({ kind: "Paste", content: e.text }, { kind: "Copy", content: e.text, shortcut: "cmd+c" });
            if (kind === "link") entry.push({ kind: "OpenInBrowser", title: "Open Link", target: e.text.trim(), shortcut: "cmd+o" });
            entry.push({ kind: "CreateSnippet", content: e.text, shortcut: "cmd+s" });
            // A copied link can become a quicklink.
            if (kind === "link") entry.push({ kind: "CreateQuicklink", target: e.text.trim() });
        }
        return [
            ...first,
            { section: "Entry", actions: entry },
            { section: "", actions: [{ id: "delete", title: "Delete Entry", shortcut: "ctrl+x", style: "destructive" }] },
        ];
    }

    /** What the list shows for each kind. @param {Entry} e @param {string} kind @returns {Partial<ViewItem>} */
    function looks(e, kind) {
        if (kind === "image") {
            const { path, width, height } = e.image;
            return {
                title: e.text ? fmt.title(e.text) : `Image (${width} × ${height})`,
                icon: "🖼️",
                keywords: ["image", "picture", ...fmt.words(e.text, 200)],
                detail: e.text ? `${fmt.picture(path, e.image)}\n\n${fmt.detail(e.text)}` : fmt.picture(path, e.image),
                quickLook: path,
            };
        }
        if (kind === "file") {
            const one = e.files.length === 1 ? e.files[0] : undefined;
            const shows = one && /\.(png|jpe?g|gif|webp)$/i.test(one);
            return {
                title: fmt.filesTitle(e.files),
                icon: { fileIcon: e.files[0], fallback: "📁" },
                keywords: ["file", ...fmt.words(e.text)],
                detail: shows ? `${fmt.picture(one)}\n\n${fmt.detail(e.text)}` : fmt.detail(e.text),
                quickLook: one,
            };
        }
        return { title: fmt.title(e.text), icon: fmt.icon(e.text), keywords: fmt.words(e.text), detail: fmt.detail(e.text) };
    }

    ctx.AddView({
        id: "history",
        title: "Clipboard History",
        icon: { symbol: "clipboard-list" },
        keywords: ["clipboard", "paste", "copy", "history"],
        hotkey: "cmd+shift+v",
        render(_props, _query, filter) {
            const now = Date.now();
            /** @type {ViewItem[]} */
            const pinned = [];
            /** @type {ViewItem[]} */
            const recent = [];
            const entries = load();
            for (const e of entries) {
                const kind = fmt.kind(e);
                if (filter && filter !== "all" && filter !== kind) continue;
                const look = looks(e, kind);
                (e.pinned ? pinned : recent).push({
                    id: e.id,
                    title: "",
                    ...look,
                    icon: e.pinned ? "📌" : look.icon,
                    accessories: [{ date: e.at }],
                    metadata: fmt.facts(e, now),
                    actions: actions(e, kind),
                });
            }
            return {
                kind: "list",
                placeholder: "Search your clipboard",
                dropdown: {
                    tooltip: "Kind",
                    items: [
                        { title: "All Kinds", value: "all" },
                        { title: "Text", value: "text" },
                        { title: "Links", value: "link" },
                        { title: "Colors", value: "color" },
                        { title: "Images", value: "image" },
                        { title: "Files", value: "file" },
                    ],
                },
                sections: [
                    { title: "Pinned", subtitle: String(pinned.length), items: pinned },
                    { title: "Recent", subtitle: String(recent.length), items: recent },
                ].filter((s) => s.items.length > 0),
                emptyView: entries.length
                    ? { icon: { symbol: "clipboard-list" }, title: "Nothing of This Kind" }
                    : { icon: { symbol: "clipboard-list" }, title: "Nothing Copied Yet", description: "What you copy shows up here." },
                actions: [{ id: "clear", title: "Clear Unpinned Entries", shortcut: "cmd+shift+backspace", style: "destructive" }],
            };
        },
        async onAction(action, id) {
            const entries = load();
            const e = entries.find((x) => x.id === id);
            if (action === "clear") {
                await save(entries.filter((x) => x.pinned));
                Toast.Show("Cleared clipboard history");
                return { reload: true };
            }
            if (!e) return undefined;
            if (action === "pin") {
                e.pinned = !e.pinned;
                await save(entries);
                Toast.Show(e.pinned ? "Pinned" : "Unpinned");
                return { reload: true };
            }
            if (action === "delete") {
                await save(entries.filter((x) => x !== e));
                return { reload: true };
            }
            try {
                if (action === "paste") await (e.image ? Paste.Image(e.image.path) : Paste.Files(e.files));
                if (action === "copy") {
                    await (e.image ? Clipboard.WriteImage(e.image.path) : Clipboard.WriteFiles(e.files));
                    Toast.Show("Copied to clipboard");
                    return { close: true };
                }
            } catch (why) {
                Toast.Show({ title: action === "paste" ? "Couldn't paste it" : "Couldn't copy it", message: String(why), style: "failure" });
            }
            return undefined;
        },
    });
});
