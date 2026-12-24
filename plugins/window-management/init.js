// Window Management: Rectangle-style commands for the window in front (halves, quarters,
// thirds, fourths, sizing, nudges, edge moves, display moves, fullscreen, Restore), each a root
// search command that can have a hotkey. A port of Tinycast's
// `Tinycast/Features/WindowManagement/` (AGPL-3.0-or-later, as this folder is; see LICENSE):
// `engine.js` is its placement engine, `memory.js` its action memory, and `perform` below its
// `WindowMover`. The OS side (finding the window, the size → position → size write, the
// read-back, fullscreen) is the `Windows` service in libs/os.
//
// Sizes and layouts the user makes are in `layouts.js`, over `custom.js`.
//
// Left out for now: Tinycast's Space switching (a synthetic Dock swipe on undocumented event
// fields), Rooms and shortcut presets. The hotkeys below are
// Rectangle's, as Tinycast's Rectangle preset gives them; like every plugin hotkey they are only
// suggested until accepted in Settings.
//
// Everything here lives in this folder: deleting it removes the feature.

const plugin = require("@bloodtype/plugin");
const engine = require("./engine");
const memory = require("./memory");
const custom = require("./custom");
const layouts = require("./layouts");

/** @typedef {{ id: string, title: string, icon: Image, group: string, hotkey?: string, keywords?: string[] }} Command */

/** @param {string} name @returns {Image} A window diagram from `assets/`, drawn in the text colour. */
const pic = (name) => ({ asset: `assets/${name}.png`, tint: "primaryText", fallback: "▢" });
/** @param {string} symbol A Lucide icon. @returns {Image} */
const sym = (symbol) => ({ symbol });

/** Tinycast's catalog (`Model/WindowCommand.swift`), in its group order, without Spaces. @type {Command[]} */
const COMMANDS = [
    { id: "left-half", title: "Left Half", icon: pic("left-half"), group: "Halves", hotkey: "ctrl+alt+left" },
    { id: "right-half", title: "Right Half", icon: pic("right-half"), group: "Halves", hotkey: "ctrl+alt+right" },
    { id: "top-half", title: "Top Half", icon: pic("top-half"), group: "Halves", hotkey: "ctrl+alt+up" },
    { id: "bottom-half", title: "Bottom Half", icon: pic("bottom-half"), group: "Halves", hotkey: "ctrl+alt+down" },
    { id: "top-left-quarter", title: "Top Left Quarter", icon: pic("top-left-quarter"), group: "Quarters", hotkey: "ctrl+alt+u" },
    { id: "top-right-quarter", title: "Top Right Quarter", icon: pic("top-right-quarter"), group: "Quarters", hotkey: "ctrl+alt+i" },
    { id: "bottom-left-quarter", title: "Bottom Left Quarter", icon: pic("bottom-left-quarter"), group: "Quarters", hotkey: "ctrl+alt+j" },
    { id: "bottom-right-quarter", title: "Bottom Right Quarter", icon: pic("bottom-right-quarter"), group: "Quarters", hotkey: "ctrl+alt+k" },
    { id: "first-three-fourths", title: "First Three Fourths", icon: pic("first-three-fourths"), group: "Fourths" },
    { id: "last-three-fourths", title: "Last Three Fourths", icon: pic("last-three-fourths"), group: "Fourths" },
    { id: "first-third", title: "First Third", icon: pic("first-third"), group: "Thirds", hotkey: "ctrl+alt+d" },
    { id: "center-third", title: "Center Third", icon: pic("center-third"), group: "Thirds", hotkey: "ctrl+alt+f" },
    { id: "last-third", title: "Last Third", icon: pic("last-third"), group: "Thirds", hotkey: "ctrl+alt+g" },
    { id: "first-two-thirds", title: "First Two Thirds", icon: pic("first-two-thirds"), group: "Thirds", hotkey: "ctrl+alt+e" },
    { id: "last-two-thirds", title: "Last Two Thirds", icon: pic("last-two-thirds"), group: "Thirds", hotkey: "ctrl+alt+t" },
    { id: "maximize", title: "Maximize", icon: pic("maximize"), group: "Sizing", hotkey: "ctrl+alt+enter", keywords: ["fill", "full"] },
    { id: "almost-maximize", title: "Almost Maximize", icon: pic("almost-maximize"), group: "Sizing" },
    { id: "reasonable-size", title: "Reasonable Size", icon: pic("reasonable-size"), group: "Sizing" },
    { id: "maximize-height", title: "Maximize Height", icon: pic("maximize-height"), group: "Sizing", hotkey: "ctrl+alt+shift+up" },
    { id: "maximize-width", title: "Maximize Width", icon: pic("maximize-width"), group: "Sizing" },
    { id: "center", title: "Center", icon: pic("center"), group: "Sizing", hotkey: "ctrl+alt+c" },
    { id: "center-half", title: "Center Half", icon: pic("center-half"), group: "Sizing" },
    { id: "center-two-thirds", title: "Center Two Thirds", icon: pic("center-two-thirds"), group: "Sizing", hotkey: "ctrl+alt+r" },
    { id: "make-larger", title: "Make Larger", icon: sym("plus"), group: "Sizing", hotkey: "ctrl+alt+equal", keywords: ["bigger", "grow"] },
    { id: "make-smaller", title: "Make Smaller", icon: sym("minus"), group: "Sizing", hotkey: "ctrl+alt+minus", keywords: ["shrink"] },
    { id: "restore", title: "Restore Window", icon: sym("undo-2"), group: "Sizing", hotkey: "ctrl+alt+backspace", keywords: ["undo", "back"] },
    { id: "move-left", title: "Move Left", icon: sym("arrow-left"), group: "Moving", keywords: ["nudge"] },
    { id: "move-right", title: "Move Right", icon: sym("arrow-right"), group: "Moving", keywords: ["nudge"] },
    { id: "move-up", title: "Move Up", icon: sym("arrow-up"), group: "Moving", keywords: ["nudge"] },
    { id: "move-down", title: "Move Down", icon: sym("arrow-down"), group: "Moving", keywords: ["nudge"] },
    { id: "move-to-left-edge", title: "Move to Left Edge", icon: sym("arrow-left-to-line"), group: "Moving" },
    { id: "move-to-right-edge", title: "Move to Right Edge", icon: sym("arrow-right-to-line"), group: "Moving" },
    { id: "move-to-top-edge", title: "Move to Top Edge", icon: sym("arrow-up-to-line"), group: "Moving" },
    { id: "move-to-bottom-edge", title: "Move to Bottom Edge", icon: sym("arrow-down-to-line"), group: "Moving" },
    { id: "next-display", title: "Move to Next Display", icon: pic("next-display"), group: "Moving", hotkey: "cmd+ctrl+alt+right", keywords: ["screen", "monitor"] },
    { id: "previous-display", title: "Move to Previous Display", icon: pic("previous-display"), group: "Moving", hotkey: "cmd+ctrl+alt+left", keywords: ["screen", "monitor"] },
    { id: "toggle-fullscreen", title: "Toggle Fullscreen", icon: sym("fullscreen"), group: "Fullscreen", keywords: ["full screen"] },
];

/** @type {Record<string, import("./engine").Cycle>} */
const CYCLES = { "None": "off", "Cycle ½, ⅓ and ⅔": "sizes", "Cycle displays": "displays" };

// Outlasts macOS's exit animation, before which some apps undo a frame write (Tinycast's
// `WindowMover.fullScreenSettleDelay`; the `AXFullScreen` flag flips ~550 ms before it ends).
const FULLSCREEN_SETTLE_MS = 750;

/** @param {number} ms */
const sleep = (ms) => new Promise((done) => setTimeout(() => done(undefined), ms));

/** @param {import("./engine").Pin} a @returns {Anchor} */
function anchorName(a) {
    const y = { start: "top", center: "", end: "bottom" }[a.y];
    const x = { start: "left", center: "", end: "right" }[a.x];
    if (!x && !y) return "center";
    if (!y) return /** @type {Anchor} */ (x);
    if (!x) return /** @type {Anchor} */ (y);
    return /** @type {Anchor} */ (y + x[0].toUpperCase() + x.slice(1));
}

module.exports = plugin.defineLauncher((ctx) => {
    const Windows = ctx.GetService("Windows");
    const Accessibility = ctx.GetService("Accessibility");
    const Alert = ctx.GetService("Alert");
    const Preferences = ctx.GetService("Preferences");
    const HUD = ctx.GetService("HUD");
    const Log = ctx.GetService("Log");

    ctx.AddPreference({
        id: "gap",
        title: "Gap between windows",
        type: "dropdown",
        description: "Points between tiled windows and around the screen's edge.",
        options: ["0", "4", "8", "12", "16", "24"],
        default: "0",
    });
    ctx.AddPreference({
        id: "cycle",
        title: "Repeating a half",
        type: "dropdown",
        description: "What pressing Left, Right, Top or Bottom Half (or Center Half) again does.",
        options: Object.keys(CYCLES),
        default: "None",
    });
    ctx.AddPreference({
        id: "wraps",
        title: "Wrap around displays",
        type: "checkbox",
        description: "Next Display on the last display goes to the first.",
        default: true,
    });
    ctx.AddPreference({
        id: "keepsProportions",
        title: "Keep proportions on another display",
        type: "checkbox",
        description: "A window moved to another display keeps its share of the screen, not its size in points.",
        default: true,
    });

    const settings = () => ({
        gap: Number(Preferences.Get("gap")) || 0,
        cycle: CYCLES[String(Preferences.Get("cycle"))] || "off",
        wraps: Preferences.Get("wraps") !== false,
        keepsProportions: Preferences.Get("keepsProportions") !== false,
    });

    /** A newer command on a window supersedes one waiting out its fullscreen exit. @type {Map<string, number>} */
    const pending = new Map();
    let presses = 0;

    /** Without Accessibility access no window can move: ask in the launcher (it opens if a
     * hotkey fired the command), with a button to the settings pane, rather than fail in a HUD.
     * Tinycast's `Permissions.ensureAccessibility` shows the system prompt the same way.
     * @returns {Promise<boolean>} Whether Blood Type has the access. */
    async function allowed() {
        if (await Accessibility.Granted()) return true;
        const open = await Alert.Confirm({
            title: "Allow Accessibility Access",
            message: "Moving other apps' windows needs Accessibility access. Turn it on for this app in System Settings, then try again.",
            primaryAction: { title: "Open System Settings" },
            dismissAction: { title: "Not Now" },
        });
        if (open) await Accessibility.Request();
        return false;
    }

    /** @param {string} command @param {import("./custom").Spec=} spec A custom command's size and place. */
    async function perform(command, spec) {
        if (!(await allowed())) return;
        const win = await Windows.Focused();
        if (!win) {
            await HUD.Show("No window to move");
            return;
        }
        const k = memory.key(win);
        const press = ++presses;
        pending.set(k, press);
        const opts = settings();

        if (command === "toggle-fullscreen") {
            await Windows.SetFullscreen(win, !win.fullscreen);
            // The size chain is moot, but the frame before it is still what Restore goes back to.
            memory.forgetCycle(k, !win.fullscreen);
            return;
        }

        let screens = await Windows.Screens();
        const host = engine.screenOf(win.frame, screens);
        if (!host) return;
        const d = memory.decide(k, command, win.frame, host.id, engine.cycleLength(command, screens, opts.cycle), win.fullscreen);
        // Whatever chain led here, Restore after leaving fullscreen goes back into it.
        if (win.fullscreen && command !== "restore") d.restoresFullscreen = true;

        if (command === "restore" && d.canRestore && d.restoresFullscreen) {
            if (win.fullscreen) return;
            await Windows.SetFullscreen(win, true);
            memory.commit(k, command, undefined, d, win.frame, host.id, true);
            return;
        }

        /** @param {Frame} frame @param {ScreenInfo[]} on */
        const plan = (frame, on) =>
            spec ? custom.placement(spec, frame, on) : engine.placement({ command, window: frame, screens: on, gap: opts.gap, step: d.step, cycle: opts.cycle, origin: d.origin, restore: d.canRestore ? d.restore : undefined, lastTile: d.lastTile, wraps: opts.wraps, keepsProportions: opts.keepsProportions });

        /** @param {WindowInfo} w @param {boolean} endsFullscreen */
        const apply = async (w, endsFullscreen) => {
            const p = plan(w.frame, screens);
            if (!p) return;
            const to = screens.find((s) => s.id === p.screen);
            const within = to && engine.canvas(to.visible, spec ? 0 : engine.sanitizedGap(opts.gap, to.visible));
            const landed = await Windows.Move(w, p.frame, { anchor: anchorName(p.anchor), resize: p.resizes, within });
            const on = engine.screenOf(landed, screens);
            memory.commit(k, command, p.tile, d, landed, on ? on.id : p.screen, endsFullscreen);
        };

        if (!win.fullscreen) return apply(win, false);

        // Resolved first, so a command with nowhere to go never takes a window out of fullscreen.
        if (!plan(win.frame, screens)) return;
        const back = command === "next-display" || command === "previous-display";
        await Windows.SetFullscreen(win, false);
        await sleep(FULLSCREEN_SETTLE_MS);
        if (pending.get(k) !== press) return;
        // A fresh frame and fresh displays: one may have gone while the window was fullscreen.
        const settled = await Windows.Focused();
        if (!settled || memory.key(settled) !== k) return;
        screens = await Windows.Screens();
        await apply(settled, back);
        // Back into fullscreen, which macOS does on the display now holding the window.
        if (back) await Windows.SetFullscreen(settled, true);
    }

    /** @param {string} id @param {string} title @param {import("./custom").Spec=} spec */
    async function run(id, title, spec) {
        const started = Date.now();
        try {
            await perform(id, spec);
        } catch (e) {
            await HUD.Show(`${title}: ${e}`);
        }
        // From the press to the window landing: `bloodtype plugins log window-management`.
        Log.Info(`${title}: ${Date.now() - started} ms`);
    }

    layouts.add(ctx, { allowed, runCustom: (c) => run(`custom:${c.id}`, c.name, c) });

    for (const c of COMMANDS) {
        ctx.AddCommand({
            id: c.id,
            title: c.title,
            subtitle: "Window Management",
            icon: c.icon,
            hotkey: c.hotkey,
            keywords: ["window", c.group.toLowerCase(), ...(c.keywords || [])],
            run: () => run(c.id, c.title),
        });
    }
});
