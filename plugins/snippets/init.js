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

    // Paste and copy fill in {date}, {time} and {clipboard} first, so they stay this plugin's own.
    /** @type {(ActionSpec | ActionSection)[]} */
    const ACTIONS = [
        { id: "paste", title: "Paste" },
        { id: "copy", title: "Copy to Clipboard", shortcut: "cmd+c" },
        {
            section: "Snippet",
            actions: [
                { id: "edit", title: "Edit Snippet", shortcut: "cmd+e" },
                { id: "duplicate", title: "Duplicate Snippet", shortcut: "cmd+d" },
            ],
        },
        { section: "", actions: [{ id: "delete", title: "Delete Snippet", shortcut: "ctrl+x", style: "destructive" }] },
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
                    accessories: s.keyword ? [{ tag: s.keyword, color: "purple", tooltip: `Type “${s.keyword}” anywhere to expand` }] : [],
                    detail: place.preview(s),
                    actions: ACTIONS,
                })),
                actions: [{ id: "new", title: "Create Snippet", shortcut: "cmd+n" }],
                emptyView: {
                    icon: "✂️",
                    title: "No Snippets Yet",
                    description: "Save text you type often, and expand it with a keyword.",
                    actions: [{ id: "new", title: "Create Snippet", shortcut: "cmd+n" }],
                },
            };
        },
        onAction(action, id) {
            if (action === "new") return { push: "edit" };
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
            if (action === "edit") return { push: "edit", props: { id: s.id } };
            if (action === "duplicate") return { push: "edit", props: { name: `${s.name} copy`, text: s.text } };
            if (action === "delete") {
                save(all.filter((x) => x !== s));
                Toast.Show(`Deleted “${s.name}”`);
                return { reload: true };
            }
            return undefined;
        },
    });

    /** What's wrong with the form's last submit, by field id; shown under each field until it changes. */
    /** @type {Record<string, string>} */
    let errors = {};

    ctx.AddView({
        id: "edit",
        title: "Create Snippet",
        icon: "✂️",
        keywords: ["new snippet", "add snippet", "text expansion"],
        // `props.id` edits that snippet; otherwise `props.name`, `props.keyword` and `props.text`
        // fill in a new one (another plugin's CreateSnippet action).
        render(props) {
            const s = props && props.id ? load().find((x) => x.id === props.id) : undefined;
            const shown = errors;
            errors = {};
            const given = s || props || {};
            return {
                kind: "form",
                title: s ? `Edit “${s.name}”` : "Create Snippet",
                fields: [
                    { id: "name", title: "Name", type: "text", placeholder: "Email sign-off", value: given.name || "", error: shown.name },
                    { id: "keyword", title: "Keyword", type: "text", placeholder: "Optional, like ;sig", value: given.keyword || "", error: shown.keyword },
                    { id: "text", title: "Snippet", type: "textarea", placeholder: "Text to paste. {date}, {time} and {clipboard} are filled in.", value: given.text || "", error: shown.text },
                ],
                actions: [{ id: "save", title: s ? "Save Snippet" : "Create Snippet" }],
            };
        },
        onSubmit(values, props) {
            const name = String(values.name || "").trim();
            const keyword = String(values.keyword || "").trim();
            const text = String(values.text || "");
            const all = load();
            const editing = props && props.id ? all.find((x) => x.id === props.id) : undefined;
            const clash = keyword && all.find((x) => x.keyword === keyword && x !== editing);
            if (!name) errors.name = "A snippet needs a name";
            if (!text.trim()) errors.text = "A snippet needs some text";
            if (/\s/.test(keyword) || keyword.length > 64) errors.keyword = "One word of at most 64 characters";
            else if (clash) errors.keyword = `“${clash.name}” already uses ${keyword}`;
            if (Object.keys(errors).length) return { reload: true };
            if (editing) {
                editing.name = name;
                editing.keyword = keyword;
                editing.text = text;
            } else {
                all.push({ id: `${Date.now().toString(36)}-${all.length}`, name, keyword, text, at: Date.now() });
            }
            save(all);
            Toast.Show(editing ? `Saved “${name}”` : `Created “${name}”${keyword ? ` · type ${keyword} anywhere` : ""}`);
            // Back to where the form was opened from (the snippet list re-renders with it).
            return { pop: true };
        },
    });
});
