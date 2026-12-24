// Navigation: Search Menu Bar Items lists every menu item of the app that was in front when
// Blood Type opened, grouped by menu ("Helium (18 items)"), each with its menu path and shortcut;
// ↵ presses the picked one. After Raycast's Search Menu Bar Items and
// `Tinycast/Features/MenuSearch/` (the walk, its limits and the press live in libs/os).
// Disabled items are left out, as Tinycast does (`MenuSearchItem.isEligible`): pressing one
// would do nothing.
// Switch Windows (`windows.js`) lists every app's open windows.

const plugin = require("@bloodtype/plugin");
const { addSwitchWindows } = require("./windows");

module.exports = plugin.defineLauncher((ctx) => {
    const Menus = ctx.GetService("Menus");
    const Apps = ctx.GetService("Apps");
    const Toast = ctx.GetService("Toast");

    /** The open listing's paths by row id, so ↵ presses what the row showed. @type {Map<string, string[]>} */
    let paths = new Map();

    ctx.AddView({
        id: "search-menu-items",
        title: "Search Menu Bar Items",
        keywords: ["menu", "menubar", "menu bar", "commands"],
        icon: { symbol: "menu" },
        async render() {
            const app = await Apps.Frontmost();
            const placeholder = "Filter by menu item title…";
            if (!app) {
                return { kind: "list", placeholder, emptyView: { icon: "☰", title: "No App in Front", description: "Open the launcher from the app whose menus you want to search." } };
            }
            /** @type {MenuItemInfo[]} */
            let items;
            try {
                items = await Menus.List();
            } catch (e) {
                return { kind: "list", placeholder, emptyView: { icon: "⚠️", title: `Can't Read ${app.name}'s Menus`, description: String(e) } };
            }
            const icon = { app: app.bundleId || app.path || app.name, fallback: "☰" };
            paths = new Map();
            /** @type {Map<string, ViewItem[]>} */
            const menus = new Map();
            for (const item of items) {
                if (!item.enabled || item.path.length < 2) continue;
                const id = item.path.join("\u001f");
                paths.set(id, item.path);
                const parents = item.path.slice(0, -1);
                /** @type {ViewItem} */
                const row = {
                    id,
                    title: item.path[item.path.length - 1],
                    // Its section names the top menu; the subtitle is the rest of the way down.
                    subtitle: parents.slice(1).join(" › "),
                    // The menu path finds a row too ("services trace"), without ranking it.
                    keywords: parents,
                    icon,
                    accessories: item.shortcut ? [{ keys: item.shortcut }] : [],
                    actions: [
                        // macOS chooses a menu item (Apple's Human Interface Guidelines).
                        { id: "press", title: "Choose Menu Item" },
                        { kind: "Copy", title: "Copy Menu Path", content: item.path.join(" › ") },
                    ],
                };
                const menu = menus.get(parents[0]);
                if (menu) menu.push(row);
                else menus.set(parents[0], [row]);
            }
            const sections = [...menus].map(([title, rows]) => ({ title, subtitle: String(rows.length), items: rows }));
            return {
                kind: "list",
                placeholder,
                sections,
                emptyView: { icon: "☰", title: "No Menu Items", description: `${app.name} has no menu items to press right now.` },
            };
        },
        async onAction(action, id) {
            const path = action === "press" && id ? paths.get(id) : undefined;
            if (!path) return undefined;
            try {
                // Pressing closes the launcher; the next summon starts at root search.
                await Menus.Press(path);
                return { popToRoot: true, clearSearchBar: true };
            } catch (e) {
                Toast.Show({ title: `Couldn't press “${path[path.length - 1]}”`, message: String(e), style: "failure" });
                return undefined;
            }
        },
    });

    addSwitchWindows(ctx);
});
