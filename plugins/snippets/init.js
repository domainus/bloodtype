// Snippets: saved text you paste by name from the launcher, or expand anywhere by typing its
// keyword. The host's key monitor matches keywords (`AddTextTrigger`); this plugin never sees
// a keystroke.
//
// Placeholders are Tinycast's (and Raycast's) set, filled in when the snippet is pasted, copied
// or expanded: see shared/placeholders.js. A formatted snippet is written in Markdown (formatted.js). A snippet with an `{argument}` asks for its values first, in
// the launcher, then pastes into the app it was asked from (Tinycast's argument dialog,
// `Tinycast/Features/Snippets/UI/SnippetArgumentFields.swift`).

const plugin = require("@bloodtype/plugin");
const place = require("../shared/placeholders");
const formatted = require("./formatted");
const exchange = require("./exchange");
const transfer = require("./transfer");

/**
 * @typedef {{ id: string, name: string, keyword: string, text: string, tags: string[], at: number, formatted?: boolean }} Snippet
 * @typedef {{ text: string, html?: string, cursor?: number, missing: { name: string, options: string[] }[] }} Ready
 */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Paste = ctx.GetService("Paste");
    const Clipboard = ctx.GetService("Clipboard");
    const Toast = ctx.GetService("Toast");
    const outside = { Clipboard, Selection: ctx.GetService("Selection"), BloodType: ctx.GetService("BloodType") };

    /**
     * Every snippet. The store is a file anyone can edit (Quick AI copying snippets in, say), so
     * a missing id, keyword or name is filled in rather than trusted.
     * @returns {Snippet[]}
     */
    function load() {
        const s = Store.Get("snippets");
        if (!Array.isArray(s)) return [];
        return s
            .filter((x) => x && typeof x === "object" && typeof x.text === "string")
            .map((x, i) => ({
                id: x.id ? String(x.id) : `snippet-${i}`,
                name: x.name ? String(x.name) : x.text.slice(0, 40),
                keyword: x.keyword ? String(x.keyword) : "",
                text: x.text,
                tags: exchange.tags(Array.isArray(x.tags) ? x.tags : []),
                at: typeof x.at === "number" ? x.at : 0,
                ...(x.formatted === true ? { formatted: true } : {}),
            }));
    }

    /** The keywords registered with the host now, so a removed one can be withdrawn. */
    /** @type {string[]} */
    let registered = [];

    /**
     * The snippet expanded with `args`: the clipboard, the selection and the calculator are asked
     * only when it uses them, and one clock serves the whole expansion.
     * @param {Snippet} s
     * @param {Record<string, string>} args
     * @returns {Promise<Ready>}
     */
    async function prepare(s, args) {
        const all = load();
        const now = new Date();
        const encode = s.formatted ? formatted.escaped : undefined;
        let e = place.expand(s, all, { now, values: {}, encode }, args);
        if (e.missing.length) return e;
        if (e.needs.length) e = place.expand(s, all, { now, values: await place.gather(e.needs, outside), encode }, args);
        return s.formatted ? { ...formatted.render(e.text, e.at), missing: [] } : { text: e.text, cursor: e.cursor, missing: [] };
    }

    /** What a snippet still asks for. @param {Snippet} s */
    const owed = (s) => place.expand(s, load(), { now: new Date(), values: {} }, {}).missing;

    /**
     * The prompt for a snippet's arguments.
     * @param {Snippet} s
     * @param {"paste" | "copy"} how
     * @returns {Nav}
     */
    function ask(s, how) {
        return { push: "fill", props: { id: s.id, how } };
    }

    /**
     * Pastes the snippet into the app the user came from, the caret where `{cursor}` was; asks
     * for its arguments first when it has any.
     * @param {Snippet} s
     * @param {Record<string, string>} [args]
     * @returns {Promise<Nav | undefined>}
     */
    async function paste(s, args) {
        const e = await prepare(s, args || {});
        if (e.missing.length) return ask(s, "paste");
        await Paste.Text(e.text, { cursor: e.cursor, ...(e.html ? { rich: { html: e.html } } : {}) });
        return undefined;
    }

    /**
     * Copies the expanded snippet (a `{cursor}` has nowhere to go).
     * @param {Snippet} s
     * @param {Record<string, string>} [args]
     * @returns {Promise<Nav>}
     */
    async function copy(s, args) {
        const e = await prepare(s, args || {});
        if (e.missing.length) return ask(s, "copy");
        await (e.html ? Clipboard.WriteText(e.text, { html: e.html }) : Clipboard.WriteText(e.text));
        Toast.Show(`Copied “${s.name}”`);
        return { close: true };
    }

    /**
     * A keyword's expansion: the text and caret, or the launcher asking for arguments (the
     * host deletes the keyword first, and the paste lands where it was).
     * @param {string} id
     * @returns {Promise<Nav | TextExpansion | undefined>}
     */
    async function expandKeyword(id) {
        const s = load().find((x) => x.id === id);
        if (!s) return undefined;
        const e = await prepare(s, {});
        return e.missing.length ? ask(s, "paste") : { text: e.text, cursor: e.cursor, ...(e.html ? { html: e.html } : {}) };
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
                icon: { symbol: "scissors" },
                keywords: [s.keyword].filter(Boolean),
            })),
            run(id) {
                const s = load().find((x) => x.id === id);
                return s ? paste(s) : undefined;
            },
        });
        const now = all.filter((s) => s.keyword);
        for (const k of registered) {
            if (!now.some((s) => s.keyword === k)) ctx.RemoveTextTrigger({ keyword: k });
        }
        for (const s of now) {
            const id = s.id;
            if (s.formatted || place.has(s.text)) ctx.AddTextTrigger({ keyword: s.keyword, expand: () => expandKeyword(id) });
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

    // Paste and copy fill in the placeholders first, so they stay this plugin's own.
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

    /** Every tag in use, in order. */
    function allTags() {
        return exchange.tags(load().flatMap((s) => s.tags)).sort((a, b) => a.localeCompare(b));
    }

    /** The view's own actions. @type {(ActionSpec | ActionSection)[]} */
    const MORE = [
        { id: "new", title: "Create Snippet", shortcut: "cmd+n" },
        { kind: "Push", view: "import", title: "Import Snippets…" },
        { kind: "Push", view: "export", title: "Export Snippets…" },
    ];

    ctx.AddView({
        id: "search",
        title: "Search Snippets",
        icon: { symbol: "scissors" },
        keywords: ["snippets", "text", "expand", "expansion"],
        render(_props, _query, filter) {
            const tags = allTags();
            // `tag:` in front, so no tag can be taken for "every snippet".
            const picked = filter && filter.startsWith("tag:") ? filter.slice(4).toLowerCase() : "";
            return {
                kind: "list",
                placeholder: "Search snippets",
                dropdown: tags.length
                    ? { tooltip: "Tag", sections: [{ items: [{ title: "All Snippets", value: "", icon: { symbol: "scissors" } }] }, { title: "Tags", items: tags.map((t) => ({ title: t, value: `tag:${t}`, icon: { symbol: "tag" } })) }] }
                    : undefined,
                items: load().filter((s) => !picked || s.tags.some((t) => t.toLowerCase() === picked)).map((s) => ({
                    id: s.id,
                    title: s.name,
                    icon: { symbol: "scissors" },
                    keywords: [s.keyword, ...s.tags].filter(Boolean).concat(s.text.slice(0, 500).split(/\s+/).slice(0, 30)),
                    accessories: s.keyword ? [{ tag: s.keyword, color: "purple", tooltip: `Type “${s.keyword}” anywhere to expand` }] : [],
                    detail: place.preview(s),
                    metadata: s.tags.length ? [{ type: "tags", title: "Tags", tags: s.tags.map((t) => ({ text: t })) }] : [],
                    actions: ACTIONS,
                })),
                actions: MORE,
                emptyView: {
                    icon: { symbol: "scissors" },
                    title: "No Snippets Yet",
                    description: "Save text you type often, and expand it with a keyword.",
                    actions: [{ id: "new", title: "Create Snippet", shortcut: "cmd+n" }, { kind: "Push", view: "import", title: "Import Snippets…" }],
                },
            };
        },
        onAction(action, id) {
            if (action === "new") return { push: "edit" };
            const all = load();
            const s = all.find((x) => x.id === id);
            if (!s) return undefined;
            if (action === "paste") return paste(s);
            if (action === "copy") return copy(s);
            if (action === "edit") return { push: "edit", props: { id: s.id } };
            if (action === "duplicate") return { push: "edit", props: { name: `${s.name} copy`, text: s.text, tags: s.tags, formatted: s.formatted } };
            if (action === "delete") {
                save(all.filter((x) => x !== s));
                Toast.Show(`Deleted “${s.name}”`);
                return { reload: true };
            }
            return undefined;
        },
    });

    // A snippet's arguments, asked before it pastes (or copies): a text field each, or a
    // dropdown starting on its first option for `options=`.
    ctx.AddView({
        id: "fill",
        title: "Fill Snippet",
        icon: { symbol: "scissors" },
        hidden: true,
        render(props) {
            const s = load().find((x) => x.id === props.id);
            if (!s) return { kind: "detail", markdown: "This snippet is gone." };
            return {
                kind: "form",
                title: s.name,
                fields: owed(s).map((a, i) =>
                    a.options.length
                        ? { id: `arg${i}`, title: a.name, type: "dropdown", options: a.options, value: a.options[0] }
                        : { id: `arg${i}`, title: a.name, type: "text", placeholder: a.name },
                ),
                actions: [{ id: "go", title: props.how === "copy" ? "Copy to Clipboard" : "Paste Snippet" }],
            };
        },
        onSubmit(values, props) {
            const s = load().find((x) => x.id === props.id);
            if (!s) return { pop: true };
            /** @type {Record<string, string>} */
            const args = {};
            owed(s).forEach((a, i) => {
                args[a.name] = String(values[`arg${i}`] ?? "");
            });
            return props.how === "copy" ? copy(s, args) : paste(s, args);
        },
    });

    /** What's wrong with the form's last submit, by field id; shown under each field until it changes. */
    /** @type {Record<string, string>} */
    let errors = {};

    ctx.AddView({
        id: "edit",
        title: "Create Snippet",
        icon: { symbol: "file-plus" },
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
                    { id: "tags", title: "Tags", type: "text", placeholder: "Optional, like work, email", value: exchange.tags(given.tags).join(", "), info: allTags().length ? `In use: ${allTags().slice(0, 8).join(", ")}` : undefined },
                    { id: "text", title: "Snippet", type: "textarea", placeholder: "Text to paste. {date}, {clipboard}, {cursor}, {argument name=\"To\"} and more are filled in.", value: given.text || "", error: shown.text },
                    { id: "formatted", title: "Formatted", type: "checkbox", placeholder: "Write it in Markdown, paste it with formatting", value: given.formatted === true, info: "**bold**, *italic*, [links](https://…), # headings, lists. Apps without formatting get the plain text." },
                ],
                actions: [{ id: "save", title: s ? "Save Snippet" : "Create Snippet" }],
            };
        },
        onSubmit(values, props) {
            const name = String(values.name || "").trim();
            const keyword = String(values.keyword || "").trim();
            const text = String(values.text || "");
            const tags = exchange.tags(values.tags);
            const rich = values.formatted === true ? { formatted: true } : {};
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
                editing.tags = tags;
                delete editing.formatted;
                Object.assign(editing, rich);
            } else {
                all.push({ id: `${Date.now().toString(36)}-${all.length}`, name, keyword, text, tags, at: Date.now(), ...rich });
            }
            save(all);
            Toast.Show(editing ? `Saved “${name}”` : `Created “${name}”${keyword ? ` · type ${keyword} anywhere` : ""}`);
            // Back to where the form was opened from (the snippet list re-renders with it).
            return { pop: true };
        },
    });

    transfer.add(ctx, load, save);
});
