// Window Management: commands for the window in front (halves, quarters, thirds, fourths, sizing,
// nudges, edges, displays, fullscreen, Restore), each a root search command that can have a hotkey.
// `layout.js` works out where a window goes and `history.js` what was done to it before; the OS
// side (finding the window, moving it, fullscreen) is the `Windows` service in libs/os.
//
// The hotkeys are Rectangle's, for hands that know them; like every plugin hotkey they are only
// suggested until accepted in Settings.
//
// Everything here lives in this folder: deleting it removes the feature.

const plugin = require("@bloodtype/plugin");
const layout = require("./layout");
const history = require("./history");

/** @typedef {{ id: string, title: string, icon: Image, group: string, hotkey?: string, keywords?: string[] }} Command */

/** @param {string} name @returns {Image} A window diagram from `assets/`, drawn in the text colour. */
const pic = (name) => ({ asset: `assets/${name}.png`, tint: "primaryText", fallback: "▢" });
/** @param {string} symbol A Lucide icon. @returns {Image} */
const sym = (symbol) => ({ symbol });

/** @type {Command[]} */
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

/** @type {Record<string, import("./layout").Options["cycle"]>} */
const CYCLES = { "None": "off", "Cycle ½, ⅓ and ⅔": "sizes", "Cycle displays": "displays" };

// macOS says a window has left fullscreen some half a second before its animation ends, and until
// then some apps undo a move.
const LEAVES_FULLSCREEN_MS = 750;

/** @param {number} ms */
const sleep = (ms) => new Promise((done) => setTimeout(() => done(undefined), ms));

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

    /** The last press for each window: one that waited has nothing to do once there is a newer. @type {Map<string, number>} */
    const presses = new Map();
    let pressed = 0;

    /** Without Accessibility access no window can move: ask in the launcher (it opens if a
     * hotkey fired the command), with a button to the settings pane, rather than fail in a HUD.
     */
    async function askForAccess() {
        const open = await Alert.Confirm({
            title: "Allow Accessibility Access",
            message: "Moving other apps' windows needs Accessibility access. Turn it on for this app in System Settings, then try again.",
            primaryAction: { title: "Open System Settings" },
            dismissAction: { title: "Not Now" },
        });
        if (open) await Accessibility.Request();
    }

    /**
     * Where `command` puts `win`, given what came before.
     * @param {string} command
     * @param {WindowInfo} win
     * @param {ScreenInfo[]} screens
     * @param {import("./layout").Options} options
     * @param {import("./history").Past} past
     */
    function plan(command, win, screens, options, past) {
        const host = layout.screenOf(win.frame, screens);
        if (!host) return undefined;
        if (command === "restore") return past.known ? layout.restore(past.before, host, screens, options.gap) : undefined;
        return layout.place(command, win.frame, host, screens, options, past);
    }

    /** @param {string} command */
    async function perform(command) {
        // Asked together, as each answer is a trip to another thread. Without access the last two
        // may fail, which then says nothing new.
        const asked = [Accessibility.Granted(), Windows.Focused().catch(() => null), Windows.Screens().catch(() => [])];
        let [granted, win, screens] = /** @type {[boolean, WindowInfo | null, ScreenInfo[]]} */ (await Promise.all(asked));
        if (!granted) return askForAccess();
        if (!win) {
            await HUD.Show("No window to move");
            return;
        }
        const name = history.nameOf(win);
        const press = ++pressed;
        presses.set(name, press);
        if (command === "toggle-fullscreen") {
            await Windows.SetFullscreen(win, !win.fullscreen);
            history.toggled(win, !win.fullscreen);
            return;
        }

        const options = settings();
        const host = layout.screenOf(win.frame, screens);
        if (!host) return;
        const past = history.recall(win, command, host.id, layout.turnsOf(command, screens, options.cycle));
        /** @param {Frame} landed @param {number} screen @param {boolean} landedFullscreen @param {string} [tile] */
        const remember = (landed, screen, landedFullscreen, tile) =>
            history.remember(/** @type {WindowInfo} */ (win), { ...past, landed, landedFullscreen, command, tile, screen });

        if (command === "restore" && past.known && past.beforeFullscreen) {
            if (win.fullscreen) return;
            await Windows.SetFullscreen(win, true);
            remember(win.frame, host.id, true);
            return;
        }

        // On another display a fullscreen window is fullscreen again; anything else takes it out,
        // and Restore puts it back in. With nowhere to go it is left alone.
        const wasFullscreen = win.fullscreen;
        const entersAgain = wasFullscreen && (command === "next-display" || command === "previous-display");
        if (wasFullscreen) {
            if (command !== "restore") past.beforeFullscreen = true;
            if (!plan(command, win, screens, options, past)) return;
            await Windows.SetFullscreen(win, false);
            await sleep(LEAVES_FULLSCREEN_MS);
            if (presses.get(name) !== press) return;
            [win, screens] = await Promise.all([Windows.Focused(), Windows.Screens()]);
            if (!win || history.nameOf(win) !== name) return;
        }

        const to = plan(command, win, screens, options, past);
        if (!to) return;
        const landed = await Windows.Move(win, to.frame, { anchor: to.anchor, resize: to.resize, within: to.within });
        // Most windows land where they are put.
        const { x, y, w, h } = to.frame;
        const asPut = landed.x === x && landed.y === y && landed.w === w && landed.h === h;
        const on = asPut ? to.screen : (layout.screenOf(landed, screens) ?? to.screen);
        remember(landed, on.id, entersAgain, to.tile);
        if (entersAgain) await Windows.SetFullscreen(win, true);
    }

    for (const c of COMMANDS) {
        ctx.AddCommand({
            id: c.id,
            title: c.title,
            subtitle: "Window Management",
            icon: c.icon,
            hotkey: c.hotkey,
            keywords: ["window", c.group.toLowerCase(), ...(c.keywords || [])],
            async run() {
                const started = Date.now();
                try {
                    await perform(c.id);
                } catch (e) {
                    await HUD.Show(`${c.title}: ${e}`);
                }
                // From the press to the window landing: `bloodtype plugins log window-management`.
                Log.Info(`${c.title}: ${Date.now() - started} ms`);
            },
        });
    }
});
