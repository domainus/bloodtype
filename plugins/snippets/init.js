// Snippets: saved text you paste by name from the launcher, or expand anywhere by typing its
// keyword. The host's key monitor matches keywords (`AddTextTrigger`); this plugin never sees
// a keystroke.
//
// Placeholders, as Raycast's snippets have them: {date}, {time}, {datetime}, {day} and
// {clipboard} are filled in when the snippet is pasted or expanded.

const plugin = require("@rycast/plugin");
const place = require("./placeholders");

/**
 * @typedef {{ id: string, name: string, keyword: string, text: string, at: number }} Snippet
 */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Paste = ctx.GetService("Paste");
    const Clipboard = ctx.GetService("Clipboard");
    const Toast = ctx.GetService("Toast");

    /** @returns {Snippet[]} */
    function load() {
        const s = Store.Get("snippets");
        return Array.isArray(s) ? s : [];
    }

    /** The keywords registered with the host now, so a removed one can be withdrawn. */
    /** @type {string[]} */
    let registered = [];

    /** @param {string} text */
    function fill(text) {
        return place.fill(text, new Date(), place.usesClipboard(text) ? Clipboard.ReadText() : undefined);
    }

    /** Hands the host every snippet: root-search rows and text triggers. */
    function publish() {
        const all = load();
        ctx.AddItems({
            id: "snippets",
            items: all.map((s) => ({
                id: s.id,
                title: s.name,
                subtitle: s.keyword ? `Snippet · ${s.keyword}` : "Snippet",
                icon: "✂️",
                keywords: [s.keyword].filter(Boolean),
            })),
            run(id) {
                const s = load().find((x) => x.id === id);
                return s ? fill(s.text).then((t) => Paste.Text(t)) : undefined;
            },
        });
        const now = all.filter((s) => s.keyword);
        for (const k of registered) {
            if (!now.some((s) => s.keyword === k)) ctx.RemoveTextTrigger({ keyword: k });
        }
        for (const s of now) {
            if (place.has(s.text)) ctx.AddTextTrigger({ keyword: s.keyword, expand: () => fill(s.text) });
            else ctx.AddTextTrigger({ keyword: s.keyword, text: s.text });
        }
        registered = now.map((s) => s.keyword);
    }

    /** @param {Snippet[]} all */
    function save(all) {
        Store.Set("snippets", all);
        publish();
    }

    publish();

    const ACTIONS = [
        { id: "paste", title: "Paste" },
        { id: "copy", title: "Copy to Clipboard", shortcut: "cmd+c" },
        { id: "edit", title: "Edit Snippet", shortcut: "cmd+e" },
        { id: "delete", title: "Delete Snippet", shortcut: "ctrl+x", style: /** @type {const} */ ("destructive") },
    ];

    ctx.AddView({
        id: "search",
        title: "Search Snippets",
        icon: "✂️",
        keywords: ["snippets", "text", "expand", "expansion"],
        render() {
            return {
                kind: "list",
                placeholder: "Search snippets",
                items: load().map((s) => ({
                    id: s.id,
                    title: s.name,
                    icon: "✂️",
                    keywords: [s.keyword].filter(Boolean).concat(s.text.slice(0, 500).split(/\s+/).slice(0, 30)),
                    accessory: s.keyword || undefined,
                    detail: place.preview(s),
                    actions: ACTIONS,
                })),
                actions: [{ id: "new", title: "Create Snippet", shortcut: "cmd+n" }],
            };
        },
        onAction(action, id) {
            if (action === "new") return { push: "edit", props: { from: "search" } };
            const all = load();
            const s = all.find((x) => x.id === id);
            if (!s) return undefined;
            if (action === "paste") return fill(s.text).then((t) => Paste.Text(t));
            if (action === "copy") {
                return fill(s.text)
                    .then((t) => Clipboard.WriteText(t))
                    .then(() => {
                        Toast.Show(`Copied “${s.name}”`);
                        return { close: true };
                    });
            }
            if (action === "edit") return { push: "edit", props: { id: s.id, from: "search" } };
            if (action === "delete") {
                save(all.filter((x) => x !== s));
                Toast.Show(`Deleted “${s.name}”`);
                return { reload: true };
            }
            return undefined;
        },
    });

    ctx.AddView({
        id: "edit",
        title: "Create Snippet",
        icon: "✂️",
        keywords: ["new snippet", "add snippet", "text expansion"],
        render(props) {
            const s = props && props.id ? load().find((x) => x.id === props.id) : undefined;
            return {
                kind: "form",
                title: s ? `Edit “${s.name}”` : "Create Snippet",
                fields: [
                    { id: "name", title: "Name", type: "text", placeholder: "Email sign-off", value: s ? s.name : "" },
                    { id: "keyword", title: "Keyword", type: "text", placeholder: "Optional, like ;sig", value: s ? s.keyword : "" },
                    { id: "text", title: "Snippet", type: "textarea", placeholder: "Text to paste. {date}, {time} and {clipboard} are filled in.", value: s ? s.text : "" },
                ],
                actions: [{ id: "save", title: s ? "Save Snippet" : "Create Snippet" }],
            };
        },
        onSubmit(values, props) {
            const name = String(values.name || "").trim();
            const keyword = String(values.keyword || "").trim();
            const text = String(values.text || "");
            if (!name || !text.trim()) {
                Toast.Show("A snippet needs a name and some text");
                return undefined;
            }
            if (/\s/.test(keyword) || keyword.length > 64) {
                Toast.Show("A keyword is one word of at most 64 characters");
                return undefined;
            }
            const all = load();
            const editing = props && props.id ? all.find((x) => x.id === props.id) : undefined;
            const clash = keyword && all.find((x) => x.keyword === keyword && x !== editing);
            if (clash) {
                Toast.Show(`“${clash.name}” already uses ${keyword}`);
                return undefined;
            }
            if (editing) {
                editing.name = name;
                editing.keyword = keyword;
                editing.text = text;
            } else {
                all.push({ id: `${Date.now().toString(36)}-${all.length}`, name, keyword, text, at: Date.now() });
            }
            save(all);
            Toast.Show(editing ? `Saved “${name}”` : `Created “${name}”${keyword ? ` · type ${keyword} anywhere` : ""}`);
            return props && props.from === "search" ? { pop: true } : { push: "search" };
        },
    });
});
