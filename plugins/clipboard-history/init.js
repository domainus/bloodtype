// Clipboard History: keeps what you copy (text) and lets you search, preview, pin and paste it
// back. The host's clipboard watcher calls the background task with each new copy; password
// managers' copies (nspasteboard.org's ConcealedType) and the host's own momentary writes (text
// expansion) never arrive.
//
// Behaviour follows Raycast's Clipboard History (pins on top, newest first, a size limit,
// Enter pastes) and Tinycast's speed rule: the list is data the host filters, no JS per keystroke.

const plugin = require("@bloodtype/plugin");
const fmt = require("./format");

/** Longer copies are kept up to this many characters: the whole history is one Store value, rewritten on each copy. */
const MAX_CHARS = 20000;

/**
 * @typedef {{ id: string, text: string, at: number, pinned: boolean }} Entry
 */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Toast = ctx.GetService("Toast");
    const Preferences = ctx.GetService("Preferences");

    ctx.AddPreference({
        id: "keep",
        title: "Keep",
        type: "dropdown",
        description: "How many unpinned entries to keep. Pinned ones are always kept.",
        options: ["50", "100", "200", "500", "1000"],
        default: "200",
    });

    /** @returns {Entry[]} */
    function load() {
        const e = Store.Get("entries");
        return Array.isArray(e) ? e : [];
    }

    /** @param {Entry[]} entries */
    function save(entries) {
        const keep = Number(Preferences.Get("keep") || 200) || 200;
        let unpinned = 0;
        Store.Set(
            "entries",
            entries.filter((e) => e.pinned || unpinned++ < keep),
        );
    }

    /** Pinned first, then newest first. @param {Entry[]} entries */
    ctx.AddBackgroundTask({
        id: "capture",
        on: "clipboard",
        run({ text }) {
            if (typeof text !== "string" || !text.trim()) return;
            const clipped = text.length > MAX_CHARS ? text.slice(0, MAX_CHARS) : text;
            const entries = load();
            const old = entries.find((e) => e.text === clipped);
            const rest = entries.filter((e) => e !== old);
            // Copying something already in the history moves it to the top (pins stay pinned).
            const entry = { id: old ? old.id : fmt.newId(), text: clipped, at: Date.now(), pinned: old ? old.pinned : false };
            save([entry].concat(rest));
        },
    });

    /** @param {Entry} e @returns {(ActionSpec | ActionSection)[]} */
    function actions(e) {
        /** @type {ActionSpec[]} */
        const entry = [
            { id: "pin", title: e.pinned ? "Unpin" : "Pin", shortcut: "cmd+shift+p" },
            { kind: "CreateSnippet", content: e.text, shortcut: "cmd+s" },
        ];
        // A copied link can become a quicklink.
        if (/^https?:\/\/\S+$/.test(e.text.trim())) entry.push({ kind: "CreateQuicklink", target: e.text.trim() });
        return [
            { kind: "Paste", content: e.text },
            { kind: "Copy", content: e.text, shortcut: "cmd+c" },
            { section: "Entry", actions: entry },
            { section: "", actions: [{ id: "delete", title: "Delete Entry", shortcut: "ctrl+x", style: "destructive" }] },
        ];
    }

    ctx.AddView({
        id: "history",
        title: "Clipboard History",
        icon: { symbol: "clipboard-list" },
        keywords: ["clipboard", "paste", "copy", "history"],
        hotkey: "cmd+shift+v",
        render() {
            const now = Date.now();
            const row = (e) => ({
                id: e.id,
                title: fmt.title(e.text),
                icon: e.pinned ? "📌" : fmt.icon(e.text),
                keywords: fmt.words(e.text),
                accessories: [{ date: e.at }],
                detail: fmt.detail(e.text),
                metadata: fmt.facts(e.text, e.at, now, e.pinned),
                actions: actions(e),
            });
            const entries = load();
            const pinned = entries.filter((e) => e.pinned);
            const recent = entries.filter((e) => !e.pinned);
            return {
                kind: "list",
                placeholder: "Search your clipboard",
                sections: [
                    { title: "Pinned", subtitle: String(pinned.length), items: pinned.map(row) },
                    { title: "Recent", subtitle: String(recent.length), items: recent.map(row) },
                ].filter((s) => s.items.length > 0),
                emptyView: { icon: "📋", title: "Nothing Copied Yet", description: "Text you copy shows up here." },
                actions: [{ id: "clear", title: "Clear Unpinned Entries", shortcut: "cmd+shift+backspace", style: "destructive" }],
            };
        },
        onAction(action, id) {
            const entries = load();
            const e = entries.find((x) => x.id === id);
            if (action === "clear") {
                Store.Set("entries", entries.filter((x) => x.pinned));
                Toast.Show("Cleared clipboard history");
                return { reload: true };
            }
            if (!e) return undefined;
            if (action === "pin") {
                e.pinned = !e.pinned;
                Store.Set("entries", entries);
                Toast.Show(e.pinned ? "Pinned" : "Unpinned");
                return { reload: true };
            }
            if (action === "delete") {
                Store.Set("entries", entries.filter((x) => x !== e));
                return { reload: true };
            }
            return undefined;
        },
    });
});
