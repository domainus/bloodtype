// Demo plugin (delete plugins/demo-* to drop the demos): a tour of list and grid views:
// sections, accessories, the search bar dropdown, the empty view, loading, pagination,
// selection and navigation. Type "demo" in root search to list every demo view.
const plugin = require("@bloodtype/plugin");

const FRUIT = [
    { id: "apple", title: "Apple", kind: "fruit", color: "red", stock: 12, at: -5 * 60e3 },
    { id: "banana", title: "Banana", kind: "fruit", color: "yellow", stock: 0, at: -3 * 3600e3 },
    { id: "cherry", title: "Cherry", kind: "fruit", color: "red", stock: 40, at: -2 * 86400e3 },
    { id: "kiwi", title: "Kiwi", kind: "fruit", color: "green", stock: 7, at: -40 * 86400e3 },
    { id: "carrot", title: "Carrot", kind: "veg", color: "orange", stock: 3, at: -20e3 },
    { id: "pea", title: "Pea", kind: "veg", color: "green", stock: 100, at: -9 * 3600e3 },
    { id: "leek", title: "Leek", kind: "veg", color: "green", stock: 0, at: -4 * 86400e3 },
];
const ICON = { apple: "🍎", banana: "🍌", cherry: "🍒", kiwi: "🥝", carrot: "🥕", pea: "🫛", leek: "🥬" };

module.exports = plugin.defineLauncher((ctx) => {
    const Toast = ctx.GetService("Toast");
    let pages = 1;
    let picked = null;

    const row = (f, now) => ({
        id: f.id,
        title: f.title,
        subtitle: f.kind === "fruit" ? "Fruit" : "Vegetable",
        icon: ICON[f.id],
        tooltip: `${f.title}: ${f.stock} in stock`,
        accessories: [
            f.stock === 0 ? { tag: "Sold out", color: "red" } : { text: `${f.stock} left`, icon: "📦" },
            { date: now + f.at, tooltip: "Last restocked" },
            { tag: f.color, color: f.color },
        ],
        actions: [{ id: "pick", title: "Pick" }, { id: "root", title: "Back to Root Search" }],
    });

    ctx.AddView({
        id: "produce",
        title: "Demo Produce",
        icon: "🧺",
        render(props, query, filter) {
            const now = Date.now();
            const shown = FRUIT.filter((f) => filter === "all" || !filter || f.kind === filter);
            const sections = [
                { title: "In Stock", subtitle: String(shown.filter((f) => f.stock > 0).length), items: shown.filter((f) => f.stock > 0).map((f) => row(f, now)) },
                { title: "Sold Out", subtitle: String(shown.filter((f) => f.stock === 0).length), items: shown.filter((f) => f.stock === 0).map((f) => row(f, now)) },
            ].filter((s) => s.items.length);
            return {
                kind: "list",
                placeholder: "Search produce",
                sections,
                dropdown: {
                    tooltip: "Kind",
                    storeValue: true,
                    items: [{ title: "All", value: "all", icon: "🧺" }],
                    sections: [{ title: "Kinds", items: [{ title: "Fruit", value: "fruit", icon: "🍎" }, { title: "Vegetables", value: "veg", icon: "🥕" }] }],
                },
                emptyView: { icon: "🫙", title: "Nothing Here", description: "Try another kind in the dropdown (⌘P).", actions: [{ id: "toast", title: "Say Hello" }] },
            };
        },
        onSelectionChange(id) {
            picked = id;
        },
        onDropdownChange(value) {
            Toast.Show(`Kind: ${value}`);
        },
        onAction(action, id) {
            if (action === "toast") Toast.Show("Hello from the empty view");
            if (action === "pick") Toast.Show(`Picked ${id} (selection says ${picked})`);
            if (action === "root") return { popToRoot: true, clearSearchBar: true };
            return undefined;
        },
    });

    ctx.AddView({
        id: "numbers",
        title: "Demo Numbers Paged",
        icon: "🔢",
        render() {
            return page();
        },
        onLoadMore() {
            pages += 1;
            return page();
        },
    });

    /** @returns {ViewData} */
    function page() {
        const items = [];
        for (let i = 1; i <= pages * 20; i++) items.push({ id: `n${i}`, title: `Number ${i}`, accessories: [{ text: i % 2 ? "odd" : "even" }] });
        return { kind: "list", items, pagination: { hasMore: pages < 3, pageSize: 20 }, selectedItemId: pages === 1 ? "n3" : undefined };
    }

    ctx.AddView({
        id: "swatches",
        title: "Demo Swatch Grid",
        icon: "🎨",
        render() {
            const cell = (id, glyph) => ({ id, title: id, icon: glyph, tooltip: `The ${id} one` });
            return {
                kind: "grid",
                columns: 5,
                sections: [
                    { title: "Warm", subtitle: "3", items: [cell("red", "🟥"), cell("orange", "🟧"), cell("yellow", "🟨")] },
                    { title: "Cool", subtitle: "3", items: [cell("green", "🟩"), cell("blue", "🟦"), cell("purple", "🟪")] },
                ],
            };
        },
    });

    ctx.AddView({
        id: "remote",
        title: "Demo Remote Search",
        icon: "🌐",
        render(props, query) {
            return search(query);
        },
        onSearch(query) {
            return search(query);
        },
    });

    /** @param {string} query @returns {ViewData} */
    function search(query) {
        const q = (query || "").toLowerCase();
        const items = FRUIT.filter((f) => f.title.toLowerCase().includes(q)).map((f) => ({ id: f.id, title: f.title, icon: ICON[f.id] }));
        return { kind: "list", searchable: true, throttle: true, isLoading: q.length === 1, items, searchText: q === "x" ? "kiwi" : undefined };
    }
});
