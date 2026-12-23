// Demo plugin (delete plugins/demo-* to drop the demos). A pretend issue tracker: list rows with images and accessories, an action panel with sections,
// a submenu, built-in actions, Pick Date and Quick Look, a detail view with metadata, and a form.
const plugin = require("@bloodtype/plugin");

const NOW = Date.now();
const H = 3600e3, D = 86400e3;
const PEOPLE = {
    ana: { name: "Ana", icon: { asset: "assets/ana.png", mask: "circle" } },
    ben: { name: "Ben", icon: { asset: "assets/ben.png", mask: "circle" } },
};
const ISSUES = [
    { id: "12", title: "Dropdown ignores ⌥↑", who: "ana", state: "open", prio: "High", label: "forms", color: "red", at: NOW - 2 * H, note: "/etc/hosts" },
    { id: "15", title: "Paging stalls after page 3", who: "ben", state: "open", prio: "Medium", label: "lists", color: "blue", at: NOW - 26 * H, note: "/etc/shells" },
    { id: "17", title: "Tinted assets look washed out", who: "ana", state: "open", prio: "Low", label: "images", color: "purple", at: NOW - 4 * D, note: "~/Downloads" },
    { id: "9", title: "Quick Look steals focus", who: "ben", state: "closed", prio: "High", label: "actions", color: "orange", at: NOW - 9 * D, note: "/etc" },
];
const PRIO = { High: { glyph: "⬆", tint: "red" }, Medium: { glyph: "◆", tint: "orange" }, Low: { glyph: "⬇", tint: "blue" } };

module.exports = plugin.defineLauncher((ctx) => {
    const Toast = ctx.GetService("Toast");

    /** @returns {ViewItem} */
    const row = (i) => {
        // Quick Look, Open With and Show in Finder need a real file: these exist on every Mac.
        const path = i.note;
        return {
            id: i.id,
            title: i.title,
            subtitle: `#${i.id}`,
            icon: i.state === "open" ? { asset: "assets/mono.png", tint: i.color } : { glyph: "✅" },
            tooltip: `Opened by ${PEOPLE[i.who].name}`,
            quickLook: path,
            accessories: [
                { tag: i.label, color: i.color, tooltip: "Label" },
                { text: i.prio, icon: { glyph: PRIO[i.prio].glyph, tint: PRIO[i.prio].tint }, tooltip: "Priority" },
                { date: i.at, tooltip: "Updated" },
                { icon: PEOPLE[i.who].icon, tooltip: PEOPLE[i.who].name },
            ],
            actions: [
                { kind: "Push", title: "Open Issue", view: "issue", props: { id: i.id }, icon: "📄" },
                { kind: "ToggleQuickLook", title: "Quick Look Attachment" },
                {
                    section: "Edit",
                    actions: [
                        {
                            kind: "Submenu", title: "Set Priority", icon: "🚦", shortcut: "cmd+shift+p",
                            actions: [
                                { section: "Priority", actions: ["High", "Medium", "Low"].map((p) => ({ id: `prio:${p}`, title: p, icon: { glyph: PRIO[p].glyph, tint: PRIO[p].tint } })) },
                                { section: "", actions: [{ id: "prio:none", title: "Clear Priority", style: "destructive" }] },
                            ],
                        },
                        { kind: "PickDate", id: "due", title: "Set Due Date…", icon: "📅", shortcut: "cmd+d" },
                    ],
                },
                {
                    section: "Share",
                    actions: [
                        { kind: "Copy", title: "Copy Issue Link", content: `https://example.com/issues/${i.id}`, shortcut: "cmd+shift+c" },
                        { kind: "OpenWith", target: path },
                        { kind: "ShowInFinder", target: path },
                        { kind: "CreateSnippet", title: "Save as Snippet", content: i.title, name: `Issue ${i.id}` },
                    ],
                },
            ],
        };
    };

    ctx.AddView({
        id: "board",
        title: "Demo Issue Board",
        icon: { asset: "assets/logo.png" },
        render() {
            return {
                kind: "list",
                placeholder: "Search issues",
                sections: [
                    { title: "Open", subtitle: "3", items: ISSUES.filter((i) => i.state === "open").map(row) },
                    { title: "Closed", subtitle: "1", items: ISSUES.filter((i) => i.state === "closed").map(row) },
                ],
                actions: [{ kind: "Push", title: "New Issue", view: "new", icon: "➕", shortcut: "cmd+n" }],
            };
        },
        onAction(action, id, props, date) {
            if (action === "due") Toast.Show(`#${id} due ${date.slice(0, 10)}`);
            else if (action.startsWith("prio:")) Toast.Show(`#${id} priority: ${action.slice(5)}`);
            return undefined;
        },
    });

    ctx.AddView({
        id: "issue",
        title: "Issue",
        hidden: true,
        render(props) {
            const i = ISSUES.find((x) => x.id === (props && props.id)) || ISSUES[0];
            return {
                kind: "detail",
                title: `#${i.id} ${i.title}`,
                markdown: `# ${i.title}\n\n![logo](asset:assets/logo.png?w=48&h=48)\n\nThe dropdown opened with ⌘P doesn't move to its first choice on ⌥↑.\n\n1. Open a view with a dropdown\n2. Press ⌘P, then ⌥↑\n\nExpected: the first choice is picked.\n\n![screenshot](asset:assets/photo.jpg?w=320&h=180)`,
                metadata: [
                    { title: "Status", text: i.state === "open" ? "Open" : "Closed", icon: i.state === "open" ? "🟢" : "✅", color: "green" },
                    { title: "Priority", text: i.prio, icon: { glyph: PRIO[i.prio].glyph, tint: PRIO[i.prio].tint }, color: PRIO[i.prio].tint },
                    { title: "Assignee", text: PEOPLE[i.who].name, icon: PEOPLE[i.who].icon },
                    { type: "separator" },
                    { type: "tags", title: "Labels", tags: [{ text: i.label, color: i.color }, { text: "macOS", color: "blue" }, { text: "good first issue" }] },
                    { type: "separator" },
                    { type: "link", title: "Tracker", text: `example.com/issues/${i.id}`, url: `https://example.com/issues/${i.id}` },
                ],
                actions: [{ kind: "Copy", title: "Copy Title", content: i.title }],
            };
        },
    });

    let titleError = null;
    ctx.AddView({
        id: "new",
        title: "Demo New Issue",
        icon: "➕",
        render() {
            return {
                kind: "form",
                title: "New Issue",
                drafts: true,
                link: { title: "Tracker", url: "https://example.com/issues" },
                fields: [
                    { id: "about", type: "description", text: "Files an issue on the board. Every field here is plugin data." },
                    { id: "title", type: "text", title: "Title", placeholder: "What went wrong?", error: titleError || undefined },
                    { id: "due", type: "date", title: "Due", info: "Type a date: 2026-12-24, dec 24, next fri. ↑ ↓ step a day." },
                    { id: "labels", type: "tags", title: "Labels", options: ["bug", "forms", "lists", "images", "actions", "macOS"] },
                    { id: "prio", type: "dropdown", title: "Priority", options: ["High", "Medium", "Low"], value: "Medium", storeValue: true },
                    { id: "sep", type: "separator" },
                    { id: "attach", type: "file", title: "Attach", info: "Opens the system's file picker" },
                    { id: "urgent", type: "checkbox", title: "Urgent", placeholder: "Page whoever is on call" },
                ],
                actions: [{ id: "file", title: "File Issue" }],
            };
        },
        onSubmit(values) {
            const title = typeof values.title === "string" ? values.title : "";
            if (title.length < 8) {
                titleError = "Give it at least 8 characters";
                return { reload: true };
            }
            titleError = null;
            Toast.Show(`Filed “${values.title}”, due ${values.due || "never"}`);
            return { pop: true };
        },
        onChange(field) {
            if (field === "title" && titleError) { titleError = null; return { reload: true }; }
            return undefined;
        },
    });
});
