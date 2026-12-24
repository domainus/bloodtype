// Quicklinks: saved links, folders and files you open by name from root search.
//
// Placeholders are the snippets' ({clipboard}, {selection}, {date}…: shared/placeholders.js).
// A link with {query} (or Raycast's {argument name="…"}, several if need be) takes text: type its keyword, a space and
// the text ("gh bloodtype") and the host offers it first; picked without text, it asks for some.
// The host ranks the rows and matches the keyword (`ItemSpec.argument`), so no JavaScript runs
// while the user types. Follows Tinycast's quicklinks (`Tinycast/Features/Quicklinks/`), less
// its pinning; tags, the library and the JSON format are Raycast's.

const plugin = require("@bloodtype/plugin");
const { gather } = require("../shared/placeholders");
const links = require("./links");
const exchange = require("./exchange");
const transfer = require("./transfer");
const { LIBRARY } = require("./library");

/**
 * @typedef {{ id: string, name: string, link: string, keyword: string, app?: string, tags?: string[], at: number }} Quicklink
 * `app` opens the link, when it isn't the default one.
 */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Open = ctx.GetService("Open");
    const Toast = ctx.GetService("Toast");
    const BloodType = ctx.GetService("BloodType");
    const outside = { Clipboard: ctx.GetService("Clipboard"), Selection: ctx.GetService("Selection"), BloodType };
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    /** @returns {Quicklink[]} */
    function load() {
        const all = Store.Get("links");
        return Array.isArray(all) ? all : [];
    }

    /** @param {Quicklink} q */
    function subtitle(q) {
        const where = links.host(q.link) || q.link.replace(/\{[^}]*\}/g, "…");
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
                argument: (links.asks(q.link)[0] || {}).name,
            })),
            run(id, text) {
                const q = load().find((x) => x.id === id);
                if (!q) return undefined;
                return start(q, text);
            },
        });
    }

    /** Opens a quicklink, asking first for what it needs beyond `text`. @param {Quicklink} q @param {string} [text] */
    function start(q, text) {
        if (!links.takesQuery(q.link)) return open(q, "");
        if (text === undefined || !links.ready(q.link, text)) return { push: "query", props: { id: q.id, text: text || "" } };
        return open(q, text);
    }

    /**
     * Opens a quicklink, its placeholders filled with `text`.
     * @param {Quicklink} q
     * @param {string | Record<string, string>} text
     */
    async function open(q, text) {
        const link = links.fill(q.link, text, await gather(links.needs(q.link), outside));
        const r = links.resolve(link);
        if (!r) {
            Toast.Show(`“${link || q.link}” isn't a URL, a website or a path`);
            return undefined;
        }
        const opened = q.app ? Open.With(r.target, q.app) : r.kind === "path" ? Open.Path(r.target) : Open.Url(r.target);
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
                    ...(links.has(q.link) ? [] : [/** @type {ActionSpec} */ ({ kind: "OpenWith", target: links.resolve(q.link)?.target || q.link })]),
                    { id: "edit", title: "Edit Quicklink", shortcut: "cmd+e" },
                    { id: "duplicate", title: "Duplicate Quicklink", shortcut: "cmd+d" },
                ],
            },
            { section: "", actions: [{ id: "delete", title: "Delete Quicklink", shortcut: "ctrl+x", style: "destructive" }] },
        ];
    }

    /** Every tag in use, in order. */
    function allTags() {
        return exchange.tags(load().flatMap((q) => q.tags || [])).sort((a, b) => a.localeCompare(b));
    }

    /** The view's own actions. @type {ActionSpec[]} */
    const MORE = [
        { id: "new", title: "Create Quicklink", shortcut: "cmd+n" },
        { kind: "Push", view: "library", title: "Add from Library…", shortcut: "cmd+l" },
        { kind: "Push", view: "import", title: "Import Quicklinks…" },
        { kind: "Push", view: "export", title: "Export Quicklinks…" },
    ];

    ctx.AddView({
        id: "search",
        title: "Search Quicklinks",
        icon: { symbol: "link" },
        keywords: ["quicklinks", "links", "bookmarks"],
        render(_props, _query, filter) {
            const tags = allTags();
            // `tag:` in front, so no tag can be taken for "every quicklink".
            const picked = filter && filter.startsWith("tag:") ? filter.slice(4).toLowerCase() : "";
            const all = load().filter((q) => !picked || (q.tags || []).some((t) => t.toLowerCase() === picked)).sort((a, b) => a.name.localeCompare(b.name));
            return {
                kind: "list",
                placeholder: "Search quicklinks",
                dropdown: tags.length
                    ? { tooltip: "Tag", sections: [{ items: [{ title: "All Quicklinks", value: "", icon: { symbol: "link" } }] }, { title: "Tags", items: tags.map((t) => ({ title: t, value: `tag:${t}`, icon: { symbol: "tag" } })) }] }
                    : undefined,
                items: all.map((q) => ({
                    id: q.id,
                    title: q.name,
                    icon: links.icon(q.link),
                    keywords: [q.keyword, q.link, ...(q.tags || [])].filter((k) => !!k),
                    subtitle: links.host(q.link),
                    accessories: q.keyword ? [{ tag: q.keyword, color: "blue", tooltip: `Type “${q.keyword}” in root search` }] : [],
                    detail: preview(q),
                    metadata: facts(q),
                    actions: actions(q),
                })),
                actions: MORE,
                emptyView: {
                    icon: { symbol: "link" },
                    title: "No Quicklinks Yet",
                    description: "A quicklink opens a URL with what you type: ↵ makes one, or add some from the library.",
                    actions: MORE.slice(0, 3),
                },
            };
        },
        onAction(action, id) {
            if (action === "new") return { push: "edit" };
            const all = load();
            const q = all.find((x) => x.id === id);
            if (!q) return undefined;
            if (action === "open") return start(q);
            if (action === "edit") return { push: "edit", props: { id: q.id } };
            if (action === "duplicate") return { push: "edit", props: { name: `${q.name} copy`, link: q.link, app: q.app, tags: q.tags } };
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

    /** @param {Quicklink} q @returns {MetadataItem[]} */
    function facts(q) {
        /** @type {MetadataItem[]} */
        const out = [];
        if (q.app) out.push({ title: "Opens In", text: q.app, icon: { app: q.app } });
        if (q.tags && q.tags.length) out.push({ type: "tags", title: "Tags", tags: q.tags.map((t) => ({ text: t })) });
        return out;
    }

    const DEFAULT_APP = "Default App";
    /** The installed apps' names. */
    async function apps() {
        const reply = await BloodType.Run("actions", { prefix: "app:" }).catch(() => ({ items: [] }));
        return [...new Set(reply.items.map((a) => a.title))].sort((a, b) => a.localeCompare(b));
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
        // fill in a new one (another plugin's CreateQuicklink action, the library, a browser's tab).
        async render(props) {
            const q = props && props.id ? load().find((x) => x.id === props.id) : undefined;
            const shown = errors;
            errors = {};
            const given = q || props || {};
            const names = await apps();
            if (given.app && !names.includes(given.app)) names.unshift(given.app);
            const tags = allTags();
            return {
                kind: "form",
                title: q ? `Edit “${q.name}”` : "Create Quicklink",
                fields: [
                    { id: "name", title: "Name", type: "text", placeholder: "GitHub Search", value: given.name || "", error: shown.name },
                    { id: "link", title: "Link", type: "text", placeholder: "https://github.com/search?q={query}, ~/Projects", value: given.link || "", error: shown.link, info: "{query} takes the text typed after the keyword; {argument name=\"To\" default=\"en\"} asks for more. {clipboard}, {selection}, {date} and {time} fill themselves in. Values are percent-encoded; {clipboard | raw} isn't." },
                    { id: "keyword", title: "Keyword", type: "text", placeholder: "Optional, like gh", value: given.keyword || "", error: shown.keyword },
                    { id: "app", title: "Open With", type: "dropdown", options: [DEFAULT_APP, ...names], value: given.app || DEFAULT_APP },
                    { id: "tags", title: "Tags", type: "text", placeholder: "Optional, like work, docs", value: (given.tags || []).join(", "), info: tags.length ? `In use: ${tags.slice(0, 8).join(", ")}` : undefined },
                ],
                actions: [{ id: "save", title: q ? "Save Quicklink" : "Create Quicklink" }],
            };
        },
        onSubmit(values, props) {
            const name = String(values.name || "").trim();
            const link = String(values.link || "").trim();
            const keyword = String(values.keyword || "").trim();
            const app = values.app && values.app !== DEFAULT_APP ? String(values.app) : undefined;
            const tags = exchange.tags(values.tags);
            const all = load();
            const editing = props && props.id ? all.find((x) => x.id === props.id) : undefined;
            const clash = keyword && all.find((x) => x.keyword.toLowerCase() === keyword.toLowerCase() && x !== editing);
            if (!name) errors.name = "A quicklink needs a name";
            if (!link) errors.link = "A quicklink needs a link";
            else if (!links.opens(link)) errors.link = /^\{/.test(link) ? "A link that starts with a placeholder needs it raw, like {clipboard | raw}" : "Not a URL, a website or a path (/… or ~/…)";
            if (/\s/.test(keyword) || keyword.length > 32) errors.keyword = "One word of at most 32 characters";
            else if (clash) errors.keyword = `“${clash.name}” already uses ${keyword}`;
            if (Object.keys(errors).length) return { reload: true };
            if (editing) {
                editing.name = name;
                editing.link = link;
                editing.keyword = keyword;
                editing.app = app;
                editing.tags = tags;
            } else {
                all.push({ id: `${Date.now().toString(36)}-${all.length}`, name, link, keyword, app, tags, at: Date.now() });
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
            const hint = q && q.keyword ? `Next time, type “${q.keyword} …” in the launcher` : "What to open it with";
            return {
                kind: "form",
                title: q ? q.name : "Quicklink",
                // The first takes what was typed already.
                fields: links.asks(q ? q.link : "{query}").map((a, i) => ({
                    id: `arg${i}`,
                    title: a.name,
                    value: (i === 0 && props.text) || a.fallback || (a.options.length ? a.options[0] : ""),
                    ...(a.options.length ? { type: /** @type {const} */ ("dropdown"), options: a.options } : { type: /** @type {const} */ ("text"), placeholder: i === 0 ? hint : a.fallback === undefined ? "" : "Optional" }),
                })),
                actions: [{ id: "open", title: "Open" }],
            };
        },
        onSubmit(values, props) {
            const q = load().find((x) => x.id === props.id);
            if (!q) return { pop: true };
            return open(q, Object.fromEntries(links.asks(q.link).map((a, i) => [a.name, String(values[`arg${i}`] || "").trim()])));
        },
    });

    ctx.AddView({
        id: "library",
        title: "Quicklink Library",
        icon: { symbol: "library" },
        keywords: ["add quicklink", "ready-made", "search engines", "google", "github", "youtube"],
        render() {
            const have = new Set(load().map((q) => q.link));
            return {
                kind: "list",
                placeholder: "Search ready-made quicklinks",
                sections: LIBRARY.map((group) => ({
                    title: group.title,
                    items: group.links.map((l) => ({
                        id: l.link,
                        title: l.name,
                        subtitle: links.host(l.link),
                        keywords: [l.keyword, group.title],
                        icon: links.icon(l.link),
                        accessories: have.has(l.link) ? [{ text: "Added", icon: { symbol: "check" } }] : [{ tag: l.keyword, color: "blue" }],
                        actions: [
                            // The form is the place to change it first; a second key adds it as it is.
                            { kind: "Push", view: "edit", props: l, title: "Add Quicklink…" },
                            { id: "add", title: "Add as It Is", shortcut: "cmd+enter" },
                            { kind: "Copy", title: "Copy Link", content: l.link, shortcut: "cmd+c" },
                        ],
                    })),
                })),
            };
        },
        onAction(action, id) {
            const l = LIBRARY.flatMap((g) => g.links).find((x) => x.link === id);
            if (action !== "add" || !l) return undefined;
            const all = load();
            const taken = all.some((q) => q.keyword.toLowerCase() === l.keyword);
            if (!all.some((q) => q.link === l.link)) save([...all, { id: `${Date.now().toString(36)}-${all.length}`, ...l, keyword: taken ? "" : l.keyword, at: Date.now() }]);
            Toast.Show(taken ? `Added “${l.name}” without a keyword: ${l.keyword} is taken` : `Added “${l.name}” · type “${l.keyword} …” to search`);
            return { reload: true };
        },
    });

    // The page's address comes with the window the user is in, which only macOS tells.
    if (mac) {
        ctx.AddCommand({
            id: "from-tab",
            title: "Create Quicklink from Browser Tab",
            icon: { symbol: "globe" },
            keywords: ["bookmark", "page", "save", "website", "current tab"],
            window: true,
            run({ window }) {
                if (!window || !window.url) Toast.Show("There is no web page in front");
                const url = (window && window.url) || "";
                // "Page - Google Chrome - Profile" is the window; the page is its first part.
                const title = url ? window.title.split(` - ${window.app}`)[0].trim() : "";
                return { push: "edit", props: { name: title || links.host(url) || "", link: url } };
            },
        });
    }

    transfer.add(ctx, load, save);
});
