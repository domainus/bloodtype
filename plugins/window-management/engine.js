// The window commands' geometry: pure, no services, no clock. A port of Tinycast's
// `Tinycast/Features/WindowManagement/Model/WindowPlacementEngine.swift` (AGPL-3.0-or-later, as
// this folder is; see LICENSE), whose `docs/features/window-management.md` explains each rule.
//
// Everything is in the space `Windows` gives frames in: points, origin at the top left of the
// main display, +y down. A Top Half's top is its display's usable top.

/** @typedef {{ x: number, y: number, w: number, h: number }} Rect */
/** @typedef {"start" | "center" | "end"} Align */
/** @typedef {{ x: Align, y: Align }} Pin */
/** @typedef {{ x0: number, x1: number, y0: number, y1: number, anchor: Pin }} Fractions */
/** @typedef {"off" | "sizes" | "displays"} Cycle */
/**
 * @typedef {object} Input
 * @property {string} command
 * @property {Rect} window The window's frame now.
 * @property {ScreenInfo[]} screens
 * @property {number} gap Points between tiles and around the screen's edge.
 * @property {number} step The press's place in a cycle, from `memory.js`.
 * @property {Cycle} cycle
 * @property {number=} origin The display a cycle started on.
 * @property {Rect=} restore Read only by Restore.
 * @property {string=} lastTile The tile that last placed this window, so a display move re-derives it.
 * @property {boolean} wraps Whether Next/Previous Display wrap around.
 * @property {boolean} keepsProportions Off, a display move keeps the window's size in points.
 */
/**
 * @typedef {object} Placement
 * @property {Rect} frame
 * @property {number} screen The display it lands on.
 * @property {Pin} anchor Where it sits in `frame` if it keeps another size.
 * @property {boolean} resizes False for the nudges and edge moves.
 * @property {string=} tile The tile the window now is.
 */

/** @type {Pin} */
const TL = { x: "start", y: "start" };
/** @type {Pin} */
const CENTERED = { x: "center", y: "center" };
/** @param {Align} x @param {Align} y @returns {Pin} */
const anchor = (x, y) => ({ x, y });

// Make Larger/Smaller and the nudges step by this fraction of the screen, never of the window,
// so the two sizes are exact inverses and feel the same at any window size.
const STEP = 0.05;
const ALMOST_MAXIMIZE = 0.9;
const REASONABLE = 0.6;
// 60% of a 5K display is no reasonable size for a window.
const REASONABLE_MAX = { w: 1025, h: 900 };
const ONE_THIRD = 1 / 3;
const TWO_THIRDS = 2 / 3;
const SIZE_CYCLE = [0.5, ONE_THIRD, TWO_THIRDS];

/** @param {Rect} r @returns {Rect} Its four edges rounded, so tiles sharing a fractional edge round it alike. */
function rounded(r) {
    const x0 = Math.round(r.x), y0 = Math.round(r.y), x1 = Math.round(r.x + r.w), y1 = Math.round(r.y + r.h);
    return { x: x0, y: y0, w: Math.max(0, x1 - x0), h: Math.max(0, y1 - y0) };
}

/** @param {Rect} r @param {Rect} box @returns {Rect} Moved, never resized, into `box`; one too big pins its leading edge. */
function clamped(r, box) {
    const x = Math.min(Math.max(r.x, box.x), Math.max(box.x, box.x + box.w - r.w));
    const y = Math.min(Math.max(r.y, box.y), Math.max(box.y, box.y + box.h - r.h));
    return { x, y, w: r.w, h: r.h };
}

/** @param {Pin} a @param {number} w @param {number} h @param {Rect} slot @returns {Rect} */
function place(a, w, h, slot) {
    /** @param {Align} al @param {number} start @param {number} room @param {number} len */
    const along = (al, start, room, len) => (al === "start" ? start : al === "center" ? start + (room - len) / 2 : start + room - len);
    return { x: along(a.x, slot.x, slot.w, w), y: along(a.y, slot.y, slot.h, h), w, h };
}

/** @param {Rect} a @param {Rect} b */
function overlap(a, b) {
    const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
    const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
    return w > 0 && h > 0 ? w * h : 0;
}

/** @param {Rect} r @param {number} px @param {number} py */
const contains = (r, px, py) => px >= r.x && px < r.x + r.w && py >= r.y && py < r.y + r.h;

/** @param {Rect} frame @param {ScreenInfo[]} screens @returns {ScreenInfo | undefined} Most overlap wins, else the one holding its centre. */
function screenOf(frame, screens) {
    let best, area = 0;
    for (const s of screens) {
        const a = overlap(s.frame, frame);
        if (a > area) (best = s), (area = a);
    }
    if (best) return best;
    const cx = frame.x + frame.w / 2, cy = frame.y + frame.h / 2;
    return screens.find((s) => contains(s.frame, cx, cy)) || screens[0];
}

/** @param {ScreenInfo[]} screens Left to right, then top to bottom, however the OS lists them. */
function ordered(screens) {
    return [...screens].sort((a, b) => (a.frame.x !== b.frame.x ? a.frame.x - b.frame.x : a.frame.y - b.frame.y));
}

/** @param {number} gap @param {Rect} visible A gap wider than a tenth of the screen would make zero-width tiles. */
function sanitizedGap(gap, visible) {
    if (!isFinite(gap) || gap <= 0 || visible.w <= 0 || visible.h <= 0) return 0;
    return Math.min(gap, Math.min(visible.w, visible.h) / 10);
}

/** @param {Rect} visible @param {number} gap The box free-floating commands use: the full gap on every side. */
function canvas(visible, gap) {
    return rounded({ x: visible.x + gap, y: visible.y + gap, w: visible.w - 2 * gap, h: visible.h - 2 * gap });
}

/** A tile from fractions of `visible`: an edge on the screen's boundary takes the full gap, an
 * inner edge half, so two tiles leave exactly `gap` between them.
 * @param {Rect} v @param {Fractions} f @param {number} gap @returns {Rect} */
function tile(v, f, gap) {
    const left = v.x + f.x0 * v.w + (f.x0 === 0 ? gap : gap / 2);
    const right = v.x + f.x1 * v.w - (f.x1 === 1 ? gap : gap / 2);
    const top = v.y + f.y0 * v.h + (f.y0 === 0 ? gap : gap / 2);
    const bottom = v.y + f.y1 * v.h - (f.y1 === 1 ? gap : gap / 2);
    return rounded({ x: left, y: top, w: Math.max(1, right - left), h: Math.max(1, bottom - top) });
}

/** @param {number} value @param {number} length */
const wrapped = (value, length) => ((value % length) + length) % length;

/** The halves as (axis, edge), so both cycle modes are one expression.
 * @type {Record<string, { axis: "h" | "v", leads: boolean }>} */
const HALVES = {
    "left-half": { axis: "h", leads: true },
    "right-half": { axis: "h", leads: false },
    "top-half": { axis: "v", leads: true },
    "bottom-half": { axis: "v", leads: false },
};

/** @param {{ axis: "h" | "v", leads: boolean }} half @param {number} fraction @returns {Fractions} */
function halfFractions(half, fraction) {
    const [a, b] = half.leads ? [0, fraction] : [1 - fraction, 1];
    /** @type {Align} */
    const along = half.leads ? "start" : "end";
    return half.axis === "h" ? { x0: a, x1: b, y0: 0, y1: 1, anchor: anchor(along, "start") } : { x0: 0, x1: 1, y0: a, y1: b, anchor: anchor("start", along) };
}

/** @param {number} width @returns {Fractions} */
const centered = (width) => ({ x0: (1 - width) / 2, x1: (1 + width) / 2, y0: 0, y1: 1, anchor: anchor("center", "start") });

/** @param {string} command @returns {Fractions | undefined} A tile command's fractions at its base position. */
function tileFractions(command) {
    const half = HALVES[command];
    if (half) return halfFractions(half, 0.5);
    switch (command) {
        case "top-left-quarter": return { x0: 0, x1: 0.5, y0: 0, y1: 0.5, anchor: TL };
        case "top-right-quarter": return { x0: 0.5, x1: 1, y0: 0, y1: 0.5, anchor: anchor("end", "start") };
        case "bottom-left-quarter": return { x0: 0, x1: 0.5, y0: 0.5, y1: 1, anchor: anchor("start", "end") };
        case "bottom-right-quarter": return { x0: 0.5, x1: 1, y0: 0.5, y1: 1, anchor: anchor("end", "end") };
        case "first-three-fourths": return { x0: 0, x1: 0.75, y0: 0, y1: 1, anchor: TL };
        case "last-three-fourths": return { x0: 0.25, x1: 1, y0: 0, y1: 1, anchor: anchor("end", "start") };
        case "first-fourth": return { x0: 0, x1: 0.25, y0: 0, y1: 1, anchor: TL };
        case "second-fourth": return { x0: 0.25, x1: 0.5, y0: 0, y1: 1, anchor: anchor("center", "start") };
        case "third-fourth": return { x0: 0.5, x1: 0.75, y0: 0, y1: 1, anchor: anchor("center", "start") };
        case "last-fourth": return { x0: 0.75, x1: 1, y0: 0, y1: 1, anchor: anchor("end", "start") };
        case "top-left-sixth": return { x0: 0, x1: ONE_THIRD, y0: 0, y1: 0.5, anchor: TL };
        case "top-center-sixth": return { x0: ONE_THIRD, x1: TWO_THIRDS, y0: 0, y1: 0.5, anchor: anchor("center", "start") };
        case "top-right-sixth": return { x0: TWO_THIRDS, x1: 1, y0: 0, y1: 0.5, anchor: anchor("end", "start") };
        case "bottom-left-sixth": return { x0: 0, x1: ONE_THIRD, y0: 0.5, y1: 1, anchor: anchor("start", "end") };
        case "bottom-center-sixth": return { x0: ONE_THIRD, x1: TWO_THIRDS, y0: 0.5, y1: 1, anchor: anchor("center", "end") };
        case "bottom-right-sixth": return { x0: TWO_THIRDS, x1: 1, y0: 0.5, y1: 1, anchor: anchor("end", "end") };
        case "first-third": return { x0: 0, x1: ONE_THIRD, y0: 0, y1: 1, anchor: TL };
        case "center-third": return { x0: ONE_THIRD, x1: TWO_THIRDS, y0: 0, y1: 1, anchor: anchor("center", "start") };
        case "last-third": return { x0: TWO_THIRDS, x1: 1, y0: 0, y1: 1, anchor: anchor("end", "start") };
        case "first-two-thirds": return { x0: 0, x1: TWO_THIRDS, y0: 0, y1: 1, anchor: TL };
        case "last-two-thirds": return { x0: ONE_THIRD, x1: 1, y0: 0, y1: 1, anchor: anchor("end", "start") };
        // Half the screen's area: the family sibling of Center Third.
        case "center-half": return centered(0.5);
        case "center-two-thirds": return { x0: ONE_THIRD / 2, x1: 1 - ONE_THIRD / 2, y0: 0, y1: 1, anchor: anchor("center", "start") };
        default: return undefined;
    }
}

/** @param {string} command */
const isTile = (command) => tileFractions(command) !== undefined;

// Named by order, not by side, so on a portrait display they stack top to bottom.
const FOLLOWS_LONG_SIDE = new Set(["first-fourth", "second-fourth", "third-fourth", "last-fourth", "first-three-fourths", "last-three-fourths", "first-third", "center-third", "last-third", "first-two-thirds", "last-two-thirds", "center-half", "center-two-thirds"]);

/** Reads the display's whole frame, so a side or bottom Dock never decides the orientation.
 * @param {Fractions} f @param {string} command @param {ScreenInfo} screen @returns {Fractions} */
function oriented(f, command, screen) {
    if (!(screen.frame.h > screen.frame.w && FOLLOWS_LONG_SIDE.has(command))) return f;
    return { x0: f.y0, x1: f.y1, y0: f.x0, y1: f.x1, anchor: anchor(f.anchor.y, f.anchor.x) };
}

/** @param {Fractions} f @param {ScreenInfo} screen @param {number} gap @returns {Placement} */
function tilePlacement(f, screen, gap) {
    return { frame: tile(screen.visible, f, sanitizedGap(gap, screen.visible)), screen: screen.id, anchor: f.anchor, resizes: true };
}

// Only the four halves and Center Half cycle on a repeat press.
const CYCLES = new Set(["left-half", "right-half", "top-half", "bottom-half", "center-half"]);

/** Presses before a chain wraps; 1 means the command doesn't cycle at all.
 * @param {string} command @param {ScreenInfo[]} screens @param {Cycle} cycle */
function cycleLength(command, screens, cycle) {
    if (!CYCLES.has(command) || cycle === "off") return 1;
    if (cycle === "sizes") return SIZE_CYCLE.length;
    // Only an edge half has a slot on the strip; one display is a no-op, not a flip in place.
    return screens.length > 1 && HALVES[command] ? screens.length * 2 : 1;
}

/** A half this press: its own edge on the host, or a slot walked along the strip of half-slots
 * every display gives (Left and Top walk backwards, so one shortcut sweeps the desktop one way).
 * @param {Input} input @param {{ axis: "h" | "v", leads: boolean }} half @param {ScreenInfo} host @param {number} step */
function halfPlacement(input, half, host, step) {
    if (input.cycle !== "displays") return tilePlacement(halfFractions(half, SIZE_CYCLE[step]), host, input.gap);
    const strip = ordered(input.screens);
    // Mid-chain the window sits on another display; counting from it would overshoot a slot.
    let origin = strip.findIndex((s) => s.id === input.origin);
    if (origin < 0) origin = strip.findIndex((s) => s.id === host.id);
    if (strip.length < 2 || origin < 0) return tilePlacement(halfFractions(half, 0.5), host, input.gap);
    const slot = wrapped(origin * 2 + (half.leads ? 0 : 1) + (half.leads ? -step : step), strip.length * 2);
    return tilePlacement(halfFractions({ axis: half.axis, leads: slot % 2 === 0 }, 0.5), strip[Math.floor(slot / 2)], input.gap);
}

/** @param {Input} input @param {ScreenInfo} from @param {ScreenInfo} to @returns {Rect} */
function moved(input, from, to) {
    const frame = input.window;
    const toGap = sanitizedGap(input.gap, to.visible);
    const source = canvas(from.visible, sanitizedGap(input.gap, from.visible));
    const target = canvas(to.visible, toGap);
    if (!input.keepsProportions) {
        const kept = { x: target.x + frame.x - source.x, y: target.y + frame.y - source.y, w: Math.min(to.visible.w, frame.w), h: Math.min(to.visible.h, frame.h) };
        return rounded(clamped(kept, to.visible));
    }
    // Exactness beats proportion: an untouched tile is re-derived, not scaled.
    const base = input.lastTile && tileFractions(input.lastTile);
    if (input.lastTile && base) return tile(to.visible, oriented(base, input.lastTile, to), toGap);
    if (source.w <= 0 || source.h <= 0) return frame;
    const scaled = {
        x: target.x + ((frame.x - source.x) / source.w) * target.w,
        y: target.y + ((frame.y - source.y) / source.h) * target.h,
        w: Math.min(to.visible.w, (frame.w / source.w) * target.w),
        h: Math.min(to.visible.h, (frame.h / source.h) * target.h),
    };
    return rounded(clamped(scaled, to.visible));
}

/** @param {Input} input @param {ScreenInfo} host @returns {Placement | undefined} */
function displayPlacement(input, host) {
    const strip = ordered(input.screens);
    const index = strip.findIndex((s) => s.id === host.id);
    // One display makes both a quiet no-op rather than a pointless re-place.
    if (strip.length < 2 || index < 0) return undefined;
    const next = index + (input.command === "next-display" ? 1 : -1);
    if (!input.wraps && (next < 0 || next >= strip.length)) return undefined;
    const to = strip[wrapped(next, strip.length)];
    return { frame: moved(input, host, to), screen: to.id, anchor: CENTERED, resizes: true };
}

/** @param {Input} input @returns {Placement | undefined} */
function restorePlacement(input) {
    const r = input.restore;
    const host = r && screenOf(r, input.screens);
    if (!r || !host) return undefined;
    const ow = Math.min(r.x + r.w, host.visible.x + host.visible.w) - Math.max(r.x, host.visible.x);
    const oh = Math.min(r.y + r.h, host.visible.y + host.visible.h) - Math.max(r.y, host.visible.y);
    // A restore point stranded off every display comes back centred, not out of reach.
    const stranded = ow < 40 || oh < 40;
    const frame = stranded ? rounded(clamped(place(CENTERED, r.w, r.h, host.visible), host.visible)) : r;
    return { frame, screen: host.id, anchor: CENTERED, resizes: true };
}

/** @param {Rect} box Never let shrinking collapse a window. */
const minimum = (box) => ({ w: Math.min(box.w, Math.max(200, box.w * 0.15)), h: Math.min(box.h, Math.max(150, box.h * 0.15)) });
/** @param {number} d Even, so each edge moves a whole point and the two sizes stay inverses. */
const evenStep = (d) => Math.max(2, Math.round((d * STEP) / 2) * 2);

/** @param {Rect} f @param {Rect} box @param {boolean} larger @returns {Rect} About the centre. */
function resized(f, box, larger) {
    const dir = larger ? 1 : -1, floor = minimum(box);
    const w = Math.min(box.w, Math.max(floor.w, f.w + dir * evenStep(box.w)));
    const h = Math.min(box.h, Math.max(floor.h, f.h + dir * evenStep(box.h)));
    return rounded(clamped({ x: f.x - (w - f.w) / 2, y: f.y - (h - f.h) / 2, w, h }, box));
}

/** @param {Rect} f @param {Rect} box @param {string} command @returns {Rect} */
function shifted(f, box, command) {
    const dx = Math.round(box.w * STEP), dy = Math.round(box.h * STEP);
    const m = { ...f };
    switch (command) {
        case "move-left": m.x -= dx; break;
        case "move-right": m.x += dx; break;
        case "move-up": m.y -= dy; break;
        case "move-down": m.y += dy; break;
        case "move-to-left-edge": m.x = box.x; break;
        case "move-to-right-edge": m.x = box.x + box.w - f.w; break;
        case "move-to-top-edge": m.y = box.y; break;
        case "move-to-bottom-edge": m.y = box.y + box.h - f.h; break;
    }
    return rounded(clamped(m, box));
}

/** Where a command puts the window, or `undefined` when nothing should be written.
 * @param {Input} input @returns {Placement | undefined} */
function placement(input) {
    const p = geometry(input);
    if (!p) return undefined;
    // Off, Keep Proportions moves a window in points, so it stops being the tile it was.
    const displays = input.command === "next-display" || input.command === "previous-display";
    if (displays) p.tile = input.keepsProportions && input.lastTile && isTile(input.lastTile) ? input.lastTile : undefined;
    else p.tile = isTile(input.command) ? input.command : undefined;
    return p;
}

/** @param {Input} input @returns {Placement | undefined} */
function geometry(input) {
    if (input.screens.length === 0) return undefined;
    if (input.command === "restore") return restorePlacement(input);
    const host = screenOf(input.window, input.screens);
    if (!host || host.visible.w <= 0 || host.visible.h <= 0) return undefined;
    if (input.command === "next-display" || input.command === "previous-display") return displayPlacement(input, host);

    const gap = sanitizedGap(input.gap, host.visible);
    // 1 for a command that doesn't cycle, so a stale step can't leak in.
    const step = wrapped(input.step, cycleLength(input.command, input.screens, input.cycle));
    const half = HALVES[input.command];
    if (half) return halfPlacement(input, half, host, step);
    const base = input.command === "center-half" ? centered(SIZE_CYCLE[step]) : tileFractions(input.command);
    if (base) return tilePlacement(oriented(base, input.command, host), host, gap);

    const box = canvas(host.visible, gap);
    if (box.w <= 0 || box.h <= 0) return undefined;
    const cur = input.window;
    /** @param {Rect} frame @param {Pin} a @param {boolean=} resizes @returns {Placement} */
    const at = (frame, a, resizes = true) => ({ frame, screen: host.id, anchor: a, resizes });
    switch (input.command) {
        case "maximize":
            return at(box, TL);
        case "almost-maximize":
            return at(rounded(place(CENTERED, box.w * ALMOST_MAXIMIZE, box.h * ALMOST_MAXIMIZE, box)), CENTERED);
        // The cap makes it display-independent: a laptop gets the fraction, a 5K display a
        // moderate window. It ignores the window's size, so it is idempotent.
        case "reasonable-size":
            return at(rounded(place(CENTERED, Math.min(box.w * REASONABLE, REASONABLE_MAX.w), Math.min(box.h * REASONABLE, REASONABLE_MAX.h), box)), CENTERED);
        // Both keep the untouched axis, but clamp it, so a window off the display comes back.
        case "maximize-height":
            return at(rounded(clamped({ x: cur.x, y: box.y, w: cur.w, h: box.h }, box)), TL);
        case "maximize-width":
            return at(rounded(clamped({ x: box.x, y: cur.y, w: box.w, h: cur.h }, box)), TL);
        case "center":
            return at(rounded(place(CENTERED, Math.min(cur.w, box.w), Math.min(cur.h, box.h), box)), CENTERED);
        case "make-larger":
        case "make-smaller":
            return at(resized(cur, box, input.command === "make-larger"), CENTERED);
        case "move-left":
        case "move-right":
        case "move-up":
        case "move-down":
        case "move-to-left-edge":
        case "move-to-right-edge":
        case "move-to-top-edge":
        case "move-to-bottom-edge":
            // A window with no area pushed to an edge would sit on the boundary and change display.
            if (cur.w <= 0 || cur.h <= 0) return undefined;
            return at(shifted(cur, box, input.command), TL, false);
        default:
            return undefined;
    }
}

/** An exact size, whatever the display's: the top left stays, moved only if the window would leave
 * the display. @param {number} w @param {number} h @param {Rect} window @param {ScreenInfo[]} screens
 * @returns {Placement | undefined} */
function sized(w, h, window, screens) {
    const host = screenOf(window, screens);
    return host && { frame: rounded(clamped({ x: window.x, y: window.y, w, h }, host.visible)), screen: host.id, anchor: TL, resizes: true };
}

/** An exact place, counted from the top left of the window's display.
 * @param {number} x @param {number} y @param {Rect} window @param {ScreenInfo[]} screens
 * @returns {Placement | undefined} */
function movedTo(x, y, window, screens) {
    const host = screenOf(window, screens);
    return host && { frame: rounded({ x: host.frame.x + x, y: host.frame.y + y, w: window.w, h: window.h }), screen: host.id, anchor: TL, resizes: false };
}

/** A part of one display, in fractions of what windows may use: what the grid picks.
 * @param {{ x0: number, x1: number, y0: number, y1: number }} part @param {number} id @param {number} gap
 * @param {ScreenInfo[]} screens @returns {Placement | undefined} */
function region(part, id, gap, screens) {
    const host = screens.find((s) => s.id === id);
    return host && tilePlacement({ ...part, anchor: TL }, host, gap);
}

module.exports = { placement, sized, movedTo, region, tileFractions, cycleLength, screenOf, canvas, sanitizedGap, ordered, place, rounded };
