// Quicklinks: saved links, folders and files you open by name from root search.
//
// A link with {query} (Raycast's {argument} works too) takes text: type its keyword, a space and
// the text ("gh bloodtype") and the host offers it first; picked without text, it asks for some.
// The host ranks the rows and matches the keyword (`ItemSpec.argument`), so no JavaScript runs
// while the user types. Follows Tinycast's quicklinks (`Tinycast/Features/Quicklinks/`), less
// its per-link "open with" app and pinning.

const plugin = require("@bloodtype/plugin");
const links = require("./links");

/**
 * @typedef {{ id: string, name: string, link: string, keyword: string, at: number }} Quicklink
 */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Open = ctx.GetService("Open");
    const Toast = ctx.GetService("Toast");

    /** @returns {Quicklink[]} */
    function load() {
        const all = Store.Get("links");
        return Array.isArray(all) ? all : [];
    }

    /** @param {Quicklink} q */
    function subtitle(q) {
        const where = links.host(q.link) || q.link.replace(/\{(query|argument)\}/g, "…");
        return q.keyword ? `${q.keyword} · ${where}` : where;
    }

    /** Hands the host every quicklink as a root-search row. */
    function publish() {
        ctx.AddItems({
            id: "links",
            items: load().map((q) => ({
                id: q.id,
                title: q.name,
                subtitle: subtitle(q),
                icon: links.icon(q.link),
                keywords: [q.keyword, links.host(q.link)].filter((k) => !!k),
                argument: links.takesQuery(q.link) ? "Query" : undefined,
            })),
            run(id, text) {
                const q = load().find((x) => x.id === id);
                if (!q) return undefined;
                if (links.takesQuery(q.link) && text === undefined) return { push: "query", props: { id: q.id } };
                return open(q, text || "");
            },
        });
    }

    /**
     * Opens a quicklink, its {query} filled with `text`.
     * @param {Quicklink} q
     * @param {string} text
     */
    function open(q, text) {
        const r = links.resolve(links.fill(q.link, text));
        if (!r) {
            Toast.Show(`“${q.link}” isn't a URL, a website or a path`);
            return undefined;
        }
        const opened = r.kind === "path" ? Open.Path(r.target) : Open.Url(r.target);
        return opened.then(
            () => ({ close: true }),
            (/** @type {unknown} */ e) => {
                Toast.Show(`Couldn't open ${q.name}: ${e}`);
                return undefined;
            },
        );
    }

    /** @param {Quicklink[]} all */
    function save(all) {
        Store.Set("links", all);
        publish();
    }

    publish();

    /** @param {Quicklink} q @returns {(ActionSpec | ActionSection)[]} */
    function actions(q) {
        return [
            { id: "open", title: "Open Quicklink" },
            { kind: "Copy", title: "Copy Link", content: q.link, shortcut: "cmd+c" },
            {
                section: "Quicklink",
                actions: [
                    { id: "edit", title: "Edit Quicklink", shortcut: "cmd+e" },
                    { id: "duplicate", title: "Duplicate Quicklink", shortcut: "cmd+d" },
                ],
            },
            { section: "", actions: [{ id: "delete", title: "Delete Quicklink", shortcut: "ctrl+x", style: "destructive" }] },
        ];
    }

    ctx.AddView({
        id: "search",
        title: "Search Quicklinks",
        icon: { symbol: "link" },
        keywords: ["quicklinks", "links", "bookmarks"],
        render() {
            const all = load().slice().sort((a, b) => a.name.localeCompare(b.name));
            return {
                kind: "list",
                placeholder: "Search quicklinks",
                items: all.map((q) => ({
                    id: q.id,
                    title: q.name,
                    icon: links.icon(q.link),
                    keywords: [q.keyword, q.link].filter((k) => !!k),
                    subtitle: links.host(q.link),
                    accessories: q.keyword ? [{ tag: q.keyword, color: "blue", tooltip: `Type “${q.keyword}” in root search` }] : [],
                    detail: preview(q),
                    actions: actions(q),
                })),
                actions: [{ id: "new", title: "Create Quicklink", shortcut: "cmd+n" }],
                emptyView: {
                    icon: { symbol: "link" },
                    title: "No Quicklinks Yet",
                    description: "A quicklink opens a URL with what you type: ↵ makes one.",
                    actions: [{ id: "new", title: "Create Quicklink", shortcut: "cmd+n" }],
                },
            };
        },
        onAction(action, id) {
            if (action === "new") return { push: "edit" };
            const all = load();
            const q = all.find((x) => x.id === id);
            if (!q) return undefined;
            if (action === "open") return links.takesQuery(q.link) ? { push: "query", props: { id: q.id } } : open(q, "");
            if (action === "edit") return { push: "edit", props: { id: q.id } };
            if (action === "duplicate") return { push: "edit", props: { name: `${q.name} copy`, link: q.link } };
            if (action === "delete") {
                save(all.filter((x) => x !== q));
                Toast.Show(`Deleted “${q.name}”`);
                return { reload: true };
            }
            return undefined;
        },
    });

    /** The side panel for a quicklink. @param {Quicklink} q */
    function preview(q) {
        const facts = [];
        if (links.takesQuery(q.link)) {
            facts.push(q.keyword ? `Type “${q.keyword}”, a space and your query in the launcher to open it with that query.` : "Asks for a query when opened. Give it a keyword to type the query in the launcher.");
        } else if (q.keyword) {
            facts.push(`Type “${q.keyword}” in the launcher to find it.`);
        }
        return `\`\`\`\n${q.link}\n\`\`\`\n\n${facts.join("\n\n")}`;
    }

    /** What's wrong with the form's last submit, by field id; shown under each field until it changes. */
    /** @type {Record<string, string>} */
    let errors = {};

    ctx.AddView({
        id: "edit",
        title: "Create Quicklink",
        icon: { symbol: "link-2" },
        keywords: ["new quicklink", "add quicklink", "bookmark"],
        // `props.id` edits that quicklink; otherwise `props.name`, `props.link` and `props.keyword`
        // fill in a new one (another plugin's CreateQuicklink action).
        render(props) {
            const q = props && props.id ? load().find((x) => x.id === props.id) : undefined;
            const shown = errors;
            errors = {};
            const given = q || props || {};
            return {
                kind: "form",
                title: q ? `Edit “${q.name}”` : "Create Quicklink",
                fields: [
                    { id: "name", title: "Name", type: "text", placeholder: "GitHub Search", value: given.name || "", error: shown.name },
                    { id: "link", title: "Link", type: "text", placeholder: "https://github.com/search?q={query}, ~/Projects", value: given.link || "", error: shown.link, info: "{query} takes the text typed after the keyword." },
                    { id: "keyword", title: "Keyword", type: "text", placeholder: "Optional, like gh", value: given.keyword || "", error: shown.keyword },
                ],
                actions: [{ id: "save", title: q ? "Save Quicklink" : "Create Quicklink" }],
            };
        },
        onSubmit(values, props) {
            const name = String(values.name || "").trim();
            const link = String(values.link || "").trim();
            const keyword = String(values.keyword || "").trim();
            const all = load();
            const editing = props && props.id ? all.find((x) => x.id === props.id) : undefined;
            const clash = keyword && all.find((x) => x.keyword.toLowerCase() === keyword.toLowerCase() && x !== editing);
            if (!name) errors.name = "A quicklink needs a name";
            if (!link) errors.link = "A quicklink needs a link";
            else if (!links.resolve(links.fill(link, "x"))) errors.link = "Not a URL, a website or a path (/… or ~/…)";
            if (/\s/.test(keyword) || keyword.length > 32) errors.keyword = "One word of at most 32 characters";
            else if (clash) errors.keyword = `“${clash.name}” already uses ${keyword}`;
            if (Object.keys(errors).length) return { reload: true };
            if (editing) {
                editing.name = name;
                editing.link = link;
                editing.keyword = keyword;
            } else {
                all.push({ id: `${Date.now().toString(36)}-${all.length}`, name, link, keyword, at: Date.now() });
            }
            save(all);
            const hint = keyword && links.takesQuery(link) ? ` · type “${keyword} …” to search` : "";
            Toast.Show(`${editing ? "Saved" : "Created"} “${name}”${hint}`);
            return { pop: true };
        },
    });

    ctx.AddView({
        id: "query",
        title: "Open Quicklink",
        hidden: true,
        render(props) {
            const q = load().find((x) => x.id === props.id);
            return {
                kind: "form",
                title: q ? q.name : "Quicklink",
                fields: [{ id: "query", title: "Query", type: "text", placeholder: q && q.keyword ? `Next time, type “${q.keyword} …” in the launcher` : "What to open it with" }],
                actions: [{ id: "open", title: "Open" }],
            };
        },
        onSubmit(values, props) {
            const q = load().find((x) => x.id === props.id);
            if (!q) return { pop: true };
            return open(q, String(values.query || "").trim());
        },
    });
});
