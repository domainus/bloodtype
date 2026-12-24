// Window sizes and places the user makes: a custom command is one, a layout is a list of them, each
// for an app. Pure, no services. Lengths are typed text, points (`800`) or a share of the display
// (`50%`), and stay text in the store, so a layout follows a display that changes size. Raycast's
// Create Command and Create Layout are the model (https://manual.raycast.com/window-management).

const layout = require("./layout");

/**
 * @typedef {object} Spec
 * @property {string} width Empty keeps the window's own.
 * @property {string} height
 * @property {string} position One of POSITIONS.
 * @property {string} x How far from that position, negative for left and up.
 * @property {string} y
 * @property {string} display SAME, MAIN or `Display 2`, counted from the left.
 */
/** @typedef {Spec & { id: string, name: string }} Custom */
/**
 * `path` is the app's bundle where the OS gives one; `open` what the app is told to open first: a file,
 * a folder, a link, or a quicklink's name.
 * @typedef {Spec & { app: string, path?: string, title: string, open?: string }} Slot
 */
/** What happens to the windows a layout doesn't place. @typedef {"leave" | "minimize" | "close"} Others */
/** @typedef {{ id: string, name: string, windows: Slot[], others?: Others }} Layout */

const SAME = "Same Display";
const MAIN = "Main Display";

/** In the order the form lists them. @type {Record<string, Anchor>} */
const POSITIONS = {
    "Top Left": "topLeft",
    "Top": "top",
    "Top Right": "topRight",
    "Left": "left",
    "Center": "center",
    "Right": "right",
    "Bottom Left": "bottomLeft",
    "Bottom": "bottom",
    "Bottom Right": "bottomRight",
};

/** @param {string} text @returns {{ value: number, share: boolean } | undefined} */
function length(text) {
    const m = /^([+-]?\d+(?:\.\d+)?)\s*(%|pt|px)?$/.exec(text.trim());
    return m ? { value: Number(m[1]), share: m[2] === "%" } : undefined;
}

/** @param {string} text @param {number} whole @returns {number | undefined} In points. */
function points(text, whole) {
    const l = length(text);
    return l && (l.share ? (l.value / 100) * whole : l.value);
}

/** What is wrong with a form's lengths, by field. @param {Record<string, unknown>} values */
function problems(values) {
    /** @type {Record<string, string>} */
    const out = {};
    for (const id of ["width", "height", "x", "y"]) {
        const text = String(values[id] ?? "").trim();
        if (!text) continue;
        const l = length(text), size = id === "width" || id === "height";
        if (!l) out[id] = "Points or a percentage: 800 or 50%";
        else if (size && l.value <= 0) out[id] = "More than zero";
        else if (l.share && Math.abs(l.value) > 100) out[id] = "At most 100%";
    }
    return out;
}

/** @param {Record<string, unknown>} values A form's values. @returns {Spec} */
function read(values) {
    /** @param {string} id */
    const text = (id) => String(values[id] ?? "").trim();
    const position = text("position");
    return { width: text("width"), height: text("height"), position: position in POSITIONS ? position : "Center", x: text("x"), y: text("y"), display: text("display") || SAME };
}

/** The main display's top left is the origin of every frame. @param {ScreenInfo[]} screens */
const mainOf = (screens) => screens.find((s) => s.frame.x === 0 && s.frame.y === 0) || screens[0];

/** The display a spec names, or `undefined` for one that isn't connected.
 * @param {string} display @param {Frame} window @param {ScreenInfo[]} screens */
function displayOf(display, window, screens) {
    if (display === MAIN) return mainOf(screens);
    const n = /^Display (\d+)$/.exec(display);
    return n ? layout.ordered(screens)[Number(n[1]) - 1] : layout.screenOf(window, screens);
}

// Numbered whether or not they are connected now: a layout can be made for the desk while away from it.
const DISPLAYS = [SAME, MAIN, "Display 1", "Display 2", "Display 3", "Display 4"];

/** Where `spec` puts a window. A display that isn't connected gives way to the main one.
 * @param {Spec} spec @param {Frame} window @param {ScreenInfo[]} screens
 * @returns {import("./layout").Placement | undefined} */
function placement(spec, window, screens) {
    const screen = displayOf(spec.display, window, screens) || mainOf(screens);
    if (!screen) return undefined;
    const v = screen.visible, anchor = POSITIONS[spec.position] || "center";
    const w = Math.min(v.w, points(spec.width, v.w) ?? window.w);
    const h = Math.min(v.h, points(spec.height, v.h) ?? window.h);
    // Three across, then the next three down: 0, 1 and 2 halves of the room left over.
    const at = layout.ANCHORS.indexOf(anchor);
    const x = v.x + ((v.w - w) * (at % 3)) / 2 + (points(spec.x, v.w) ?? 0);
    const y = v.y + ((v.h - h) * Math.floor(at / 3)) / 2 + (points(spec.y, v.h) ?? 0);
    return { frame: layout.frameOf([x, x + w], [y, y + h]), screen, within: v, anchor, resize: !!(spec.width || spec.height) };
}

/** A built-in tile as a custom command's fields, to start one from. @param {string} command @returns {Spec | undefined} */
function fromBuiltIn(command) {
    const tile = layout.sharesOf(command);
    if (!tile) return undefined;
    const [[left, right], [top, bottom]] = [tile.across, tile.down];
    return { width: share(right - left, 1), height: share(bottom - top, 1), position: "Top Left", x: left ? share(left, 1) : "", y: top ? share(top, 1) : "", display: SAME };
}

/** Two typed whole numbers: `1920 x 1080`, `100,100`. @param {string} text @returns {[number, number] | undefined} */
function pair(text) {
    const m = /^\s*(-?\d+)\s*(?:[,;x×\s])\s*(-?\d+)\s*$/.exec(text);
    return m ? [Number(m[1]), Number(m[2])] : undefined;
}

/** `50% × 100% · Left · Main Display`. @param {Spec} spec */
function describe(spec) {
    const size = spec.width || spec.height ? `${spec.width || "Same width"} × ${spec.height || "same height"}` : "Same size";
    const zero = (/** @type {string} */ t) => !points(t, 100);
    const offset = zero(spec.x) && zero(spec.y) ? "" : ` ${spec.x || "0"}, ${spec.y || "0"}`;
    return `${size} · ${spec.position}${offset}${spec.display === SAME ? "" : ` · ${spec.display}`}`;
}

/** @param {number} part @param {number} whole To a hundredth of a percent: less than a point on any display. */
const share = (part, whole) => `${Math.round((part / whole) * 10000) / 100}%`;

// Smaller than this is a palette or an invisible helper window, not something to arrange.
const SMALLEST = 100;

/** @param {WindowInfo} w @param {number} own */
const arrangeable = (w, own) => !(w.pid === own || w.minimized || w.fullscreen || w.frame.w < SMALLEST || w.frame.h < SMALLEST);

/** The windows on screen as a layout's: not minimized, fullscreen, tiny or `own` (Blood Type's).
 * @param {WindowInfo[]} windows @param {ScreenInfo[]} screens @param {RunningApp[]} running @param {number} own
 * @returns {Slot[]} */
function capture(windows, screens, running, own) {
    /** @type {Slot[]} */
    const out = [];
    const order = layout.ordered(screens), main = mainOf(screens);
    for (const w of windows) {
        if (!arrangeable(w, own)) continue;
        const s = layout.screenOf(w.frame, screens);
        if (!s) continue;
        const v = s.visible, app = running.find((r) => r.pid === w.pid);
        out.push({
            app: (app && app.name) || w.app, path: (app && app.path) || undefined, title: w.title,
            width: share(w.frame.w, v.w), height: share(w.frame.h, v.h), position: "Top Left",
            x: share(w.frame.x - v.x, v.w), y: share(w.frame.y - v.y, v.h),
            display: s === main ? MAIN : `Display ${order.indexOf(s) + 1}`,
        });
    }
    return out;
}

/** @param {string} s */
const norm = (s) => s.toLowerCase().replace(/\.app$/, "");

/** @param {{ app: string, path?: string }} a @param {{ name: string, path?: string }} b */
const sameApp = (a, b) => (a.path && b.path ? a.path === b.path : norm(a.app) === norm(b.name));

/** Gives each slot of one app a window: the one with its title, else the next in the app's order.
 * One that was told to open something gets a window that wasn't there before, if there is one.
 * @param {Slot[]} slots @param {WindowInfo[]} windows @param {(w: WindowInfo) => boolean=} isNew
 * @returns {(WindowInfo | undefined)[]} By slot. */
function match(slots, windows, isNew = () => false) {
    const left = windows.filter((w) => !w.minimized && !w.fullscreen);
    /** @param {number} at */
    const take = (at) => (at < 0 ? undefined : left.splice(at, 1)[0]);
    const out = slots.map((s) => take(s.title ? left.findIndex((w) => w.title === s.title) : -1));
    slots.forEach((s, i) => { if (s.open && !out[i]) out[i] = take(left.findIndex(isNew)); });
    return out.map((w) => w || take(0));
}

/** What a slot's `open` is. @param {string} text @returns {"link" | "path" | "quicklink"} */
const kindOf = (text) => (/^[a-z][a-z0-9+.-]*:/i.test(text) ? "link" : /^[~/]/.test(text) ? "path" : "quicklink");

/** `6 windows: Safari, Mail`. @param {{ app: string }[]} windows */
function summary(windows) {
    if (!windows.length) return "No windows";
    return `${windows.length} window${windows.length === 1 ? "" : "s"}: ${[...new Set(windows.map((w) => w.app))].join(", ")}`;
}

module.exports = { fromBuiltIn, pair, mainOf, SAME, MAIN, POSITIONS, length, problems, read, DISPLAYS, placement, describe, capture, sameApp, match, summary, norm, arrangeable, kindOf };
