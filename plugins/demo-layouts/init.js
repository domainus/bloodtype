// Demo plugin (delete plugins/demo-* to drop the demos): app layouts. Each layout below is a
// command that opens its apps and puts each app's window in its share of the main display's
// usable area. Add a layout by adding a row to LAYOUTS: nothing else here knows about any app.
//
// It is built only from general pieces: `BloodType.Run("actions")` finds an installed app by its
// name, `BloodType.Run("run")` opens it (or brings it forward, which also reopens a window for an
// app running with none), `Apps.Running` gives its process once it has started, and
// `Windows.Focused(pid)` waits for its window, which `Windows.Move` then places.
const plugin = require("@bloodtype/plugin");

/** A share of the display's usable area: 0..1 from its top left. @typedef {{ x: number, y: number, w: number, h: number }} Share */
/** @typedef {{ app: string, at: Share }} Slot */
/** @typedef {{ id: string, title: string, slots: Slot[] }} Layout */

/** Apps are named as the launcher shows them. Later slots end up in front. @type {Layout[]} */
const LAYOUTS = [
    {
        id: "code",
        title: "Demo Layout: Code and Browser",
        slots: [
            { app: "OpenCode", at: { x: 0, y: 0, w: 2 / 3, h: 1 } },
            { app: "Safari", at: { x: 2 / 3, y: 0, w: 1 / 3, h: 1 } },
        ],
    },
    {
        id: "write",
        title: "Demo Layout: Notes Beside Browser",
        slots: [
            { app: "Safari", at: { x: 0, y: 0, w: 1 / 2, h: 1 } },
            { app: "Notes", at: { x: 1 / 2, y: 0, w: 1 / 2, h: 1 } },
        ],
    },
];

// A cold start of a large app (an Electron one) can take several seconds to show a window.
const WAIT_MS = 15000;
const POLL_MS = 150;

/** @param {number} ms */
const sleep = (ms) => new Promise((done) => setTimeout(() => done(undefined), ms));

module.exports = plugin.defineLauncher((ctx) => {
    const BloodType = ctx.GetService("BloodType");
    const Apps = ctx.GetService("Apps");
    const Windows = ctx.GetService("Windows");
    const Accessibility = ctx.GetService("Accessibility");
    const Alert = ctx.GetService("Alert");
    const HUD = ctx.GetService("HUD");

    /** @param {string} s */
    const norm = (s) => s.toLowerCase().replace(/\.app$/, "");

    /** The installed app the launcher calls `name`. @param {string} name */
    async function find(name) {
        const { items } = await BloodType.Run("actions", { prefix: "app:" });
        return items.find((i) => norm(i.title) === norm(name));
    }

    /** Its window once it has one, or `undefined` after WAIT_MS.
     * @param {string} name @param {string | null} path */
    async function windowOf(name, path) {
        for (let waited = 0; waited < WAIT_MS; waited += POLL_MS) {
            const running = (await Apps.Running()).find((a) => (path && a.path === path) || norm(a.name) === norm(name));
            const win = running && (await Windows.Focused(running.pid));
            if (win) return win;
            await sleep(POLL_MS);
        }
        return undefined;
    }

    /** @param {Layout} layout */
    async function apply(layout) {
        if (!(await Accessibility.Granted())) {
            const open = await Alert.Confirm({
                title: "Allow Control of Other Apps",
                message: "Moving other apps' windows needs your permission. In System Settings, turn Blood Type on under System & App Protection Override (Accessibility before macOS 27.3), then run the layout again.",
                primaryAction: { title: "Open System Settings" },
                dismissAction: { title: "Not Now" },
            });
            if (open) await Accessibility.Request();
            return;
        }
        const screen = (await Windows.Screens())[0];
        if (!screen) return HUD.Show("No display");
        const area = screen.visible;

        // Open every app first, so they start up side by side rather than one after another.
        const apps = [];
        for (const slot of layout.slots) {
            const item = await find(slot.app);
            if (!item) {
                await HUD.Show(`${slot.app} isn't installed`);
                return;
            }
            await BloodType.Run("run", { action: item.action });
            apps.push({ slot, item });
        }

        const missing = [];
        for (const { slot, item } of apps) {
            const win = await windowOf(slot.app, item.path);
            if (!win) {
                missing.push(slot.app);
                continue;
            }
            const { x, y, w, h } = slot.at;
            await Windows.Move(win, { x: area.x + x * area.w, y: area.y + y * area.h, w: w * area.w, h: h * area.h }, { within: area });
            await Windows.Focus(win);
        }
        if (missing.length) await HUD.Show(`No window from ${missing.join(" and ")}`);
    }

    for (const layout of LAYOUTS) {
        ctx.AddCommand({
            id: layout.id,
            title: layout.title,
            keywords: ["layout", "workspace", ...layout.slots.map((s) => s.app)],
            icon: "▥",
            run: () => apply(layout),
        });
    }
});
