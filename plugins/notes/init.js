// Notes: the commands, the search and the widget. The host keeps the files and the floating window
// (`bloodtype notes …`); this asks it for them.
const plugin = require("@bloodtype/plugin");

const ICON = { symbol: "notebook-pen" };

module.exports = plugin.defineLauncher((ctx) => {
    const BloodType = ctx.GetService("BloodType");
    const Alert = ctx.GetService("Alert");
    const Toast = ctx.GetService("Toast");

    /** The reply, or what went wrong as an error. @param {BloodType.Reply} reply */
    function sound(reply) {
        if (reply.reply === "error") throw new Error(reply.message);
        return reply;
    }

    /** The notes, the pinned ones and then the one opened or changed last first; `detail` is a note's name. @param {string} [query] */
    async function list(query) {
        const reply = sound(await BloodType.Run("notes.list", query ? { query } : {}));
        return reply.reply === "items" ? reply.items : [];
    }

    /** @param {string} name @returns {Promise<Nav>} */
    async function open(name) {
        sound(await BloodType.Run("notes.open", { name }));
        return { close: true };
    }

    /** @returns {Promise<Nav>} */
    async function create() {
        sound(await BloodType.Run("notes.new"));
        return { close: true };
    }

    ctx.AddPreference({
        id: "folder",
        title: "Folder",
        type: "text",
        description: "Where the notes are, as Markdown files. Empty is Blood Type's own folder; a folder of an Obsidian vault or a synced one works too.",
        default: "",
    });

    ctx.AddCommand({ id: "new", title: "New Note", subtitle: "Notes", icon: { symbol: "file-plus" }, keywords: ["note", "write", "markdown"], run: create });
    ctx.AddCommand({
        id: "daily",
        title: "Create Daily Note",
        subtitle: "Notes",
        icon: { symbol: "calendar-days" },
        keywords: ["note", "today", "journal", "diary", "date", "open"],
        async run() {
            sound(await BloodType.Run("notes.daily"));
            return { close: true };
        },
    });
    ctx.AddCommand({
        id: "toggle",
        title: "Toggle Floating Note",
        subtitle: "Notes",
        icon: ICON,
        keywords: ["notes", "window", "sticky", "scratchpad", "show", "hide"],
        async run() {
            sound(await BloodType.Run("notes.toggle"));
            return { close: true };
        },
    });

    const NEW = { id: "new", title: "New Note", icon: { symbol: "plus" }, shortcut: "cmd+n" };

    /** @param {BloodType.ItemInfo} n */
    function row(n) {
        const path = n.path ?? "";
        /** @type {(ActionSpec | ActionSection)[]} */
        const actions = [
            { id: "open", title: "Open Note" },
            { id: n.pinned ? "unpin" : "pin", title: n.pinned ? "Unpin Note" : "Pin Note", shortcut: "cmd+shift+p" },
            {
                section: "",
                actions: [
                    { id: "copy", title: "Copy Note", shortcut: "cmd+c" },
                    { id: "copy html", title: "Copy as HTML" },
                    { id: "copy plain", title: "Copy as Plain Text" },
                ],
            },
            {
                section: "",
                actions: [
                    { kind: "Open", title: "Open in Default App", target: path, shortcut: "cmd+o" },
                    { kind: "ShowInFinder", target: path },
                ],
            },
            { section: "", actions: [{ id: "delete", title: "Move to Trash", shortcut: "ctrl+x", style: "destructive" }] },
        ];
        return { id: n.detail, title: n.title, icon: { symbol: n.pinned ? "pin" : "file-text" }, accessories: [{ date: n.changed_ms }], detail: n.text, actions };
    }

    /** @param {string} [query] @returns {Promise<ViewData>} */
    async function view(query) {
        const notes = await list(query);
        const pinned = notes.filter((n) => n.pinned);
        const rest = notes.filter((n) => !n.pinned);
        return {
            kind: "list",
            placeholder: "Search notes",
            searchable: true,
            throttle: true,
            sections: [
                { title: "Pinned", items: pinned.map(row) },
                { title: pinned.length ? "Notes" : "", items: rest.map(row) },
            ].filter((s) => s.items.length),
            actions: [NEW],
            emptyView: query
                ? { icon: ICON, title: "No Notes Found", description: "Every word has to be in the note." }
                : { icon: ICON, title: "No Notes Yet", description: "Write one in a window that floats over your other apps.", actions: [NEW] },
        };
    }

    ctx.AddView({
        id: "search",
        title: "Search Notes",
        subtitle: "Notes",
        icon: ICON,
        keywords: ["notes", "find", "browse", "markdown"],
        render: (_props, query) => view(query),
        onSearch: (query) => view(query),
        async onAction(action, id) {
            if (action === "new") return create();
            if (!id) return undefined;
            if (action === "open") return open(id);
            if (action === "pin" || action === "unpin") {
                sound(await BloodType.Run("notes.pin", { name: id, on: action === "pin" }));
                return { reload: true };
            }
            if (action.startsWith("copy")) {
                const form = action === "copy html" ? "html" : action === "copy plain" ? "plain" : "markdown";
                const reply = sound(await BloodType.Run("notes.show", { name: id, form }));
                if (reply.reply === "answer") await ctx.GetService("Clipboard").WriteText(reply.text);
                Toast.Show("Copied note");
                return { close: true };
            }
            if (action !== "delete") return undefined;
            if (!(await Alert.Confirm({ title: `Move “${id}” to the Trash?`, primaryAction: { title: "Move to Trash", style: "destructive" } }))) return undefined;
            sound(await BloodType.Run("notes.delete", { name: id }));
            return { reload: true };
        },
    });

    if (!ctx.AddWidget) return;
    ctx.AddWidget({
        id: "recent",
        title: "Notes",
        description: "Your pinned and latest notes, three of them, and a button for a new one.",
        icon: ICON,
        every: 0,
        async render() {
            const notes = await list();
            const add = { id: "new", title: "New Note", icon: { symbol: "plus" } };
            if (!notes.length) return { subtitle: "No notes yet", actions: [add] };
            return { lines: notes.slice(0, 3).map((n) => n.title), actions: [{ id: `open ${notes[0].detail}`, title: "Open First Note" }, add] };
        },
        onAction: (action) => (action === "new" ? create() : open(action.slice(5))),
    });
});
