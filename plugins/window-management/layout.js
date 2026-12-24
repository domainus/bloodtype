// Where each command puts a window. No services here: frames in, a frame out.
//
// A frame is two spans, one across and one down, and no command needs to look at both at once. So
// a command is a pair of rules, each a small function from one span to another:
//
//   Left Half    across: the first half     down: all of it
//   Move Up      across: stay               down: 5% back
//
// and a screen that is taller than it is wide just swaps the pair, for the commands that go along
// its long side.

/** @typedef {[from: number, to: number]} Span */
/** @typedef {-1 | 0 | 1} Side Which end a window keeps to when it won't take the size it is given; 0 is the middle. */

/**
 * What a rule sees of one direction.
 * @typedef {object} Axis
 * @property {Span} window
 * @property {Span} screen The part windows may use.
 * @property {Span} box `screen`, less the gap around it.
 * @property {number} gap
 */
/** @typedef {{ to: (a: Axis) => Span, side: Side }} Rule */
/**
 * @typedef {object} Command
 * @property {Rule} across
 * @property {Rule} down
 * @property {boolean} [longways] `across` goes along the screen's long side.
 * @property {boolean} [slides] It moves the window and never resizes it.
 * @property {boolean} [tile] The window is a tile afterwards, and stays one on another display.
 */
/**
 * @typedef {object} Options
 * @property {number} gap Points between tiles and around the screen's edge.
 * @property {"off" | "sizes" | "displays"} cycle What pressing a half again does.
 * @property {boolean} wraps The display after the last is the first.
 * @property {boolean} keepsProportions Another display gives a window its share of the screen, not its size in points.
 */
/**
 * @typedef {object} Placement
 * @property {Frame} frame
 * @property {ScreenInfo} screen
 * @property {Frame} within What a window that takes another size than it is given must stay in.
 * @property {Anchor} anchor
 * @property {boolean} resize
 * @property {string} [tile] The tile the window now is.
 */

/** How much of the screen one nudge, or one step larger or smaller, is. */
const STEP = 0.05;
/** In points: no smaller than this by Make Smaller, and this much of a restored window must show. */
const LEAST = { across: 200, down: 150 };
const SHOWING = 40;
/** The sizes a half goes through when it is pressed again. */
const SIZES = [1 / 2, 1 / 3, 2 / 3];

/** @param {number} from @param {number} to @param {Span} within Moved into `within`, but not made to fit. @returns {Span} */
function slidInto(from, to, within) {
    if (from >= within[0] && to <= within[1]) return [from, to];
    const by = Math.max(within[0] - from, Math.min(0, within[1] - to));
    return [from + by, to + by];
}

/** @param {Span} within @param {number} size @returns {Span} */
function centered(within, size) {
    const from = (within[0] + within[1] - size) / 2;
    return [from, from + size];
}

/** The part of the screen between two shares of it. Neighbours leave one gap between them. */
/** @param {number} start @param {number} end @param {Side} [side] @returns {Rule} */
function part(start, end, side = start > 0 ? (end < 1 ? 0 : 1) : -1) {
    return {
        side,
        to({ screen, box, gap }) {
            const size = screen[1] - screen[0];
            return [start > 0 ? screen[0] + start * size + gap / 2 : box[0], end < 1 ? screen[0] + end * size - gap / 2 : box[1]];
        },
    };
}

/** @param {number} share @param {number} [most] In points. @returns {Rule} */
function share(share, most = Infinity) {
    return {
        side: 0,
        to: ({ box }) => centered(box, Math.min((box[1] - box[0]) * share, most)),
    };
}

/** Larger or smaller about its middle, a whole point at each end, so one undoes the other. */
/** @param {1 | -1} way @param {number} least @returns {Rule} */
function grown(way, least) {
    return {
        side: 0,
        to({ window, box }) {
            const room = box[1] - box[0];
            const each = Math.round((room * STEP) / 2) * way;
            const wanted = centered(window, Math.min(Math.max(window[1] - window[0] + 2 * each, least), room));
            return slidInto(wanted[0], wanted[1], box);
        },
    };
}

/** @param {1 | -1} way @returns {Rule} */
function nudged(way) {
    return {
        side: -1,
        to({ window, box }) {
            const by = Math.round((box[1] - box[0]) * STEP) * way;
            return slidInto(window[0] + by, window[1] + by, box);
        },
    };
}

/** @param {1 | -1} end @returns {Rule} */
function against(end) {
    return {
        side: -1,
        to({ window, box }) {
            const by = end < 0 ? box[0] - window[0] : box[1] - window[1];
            return slidInto(window[0] + by, window[1] + by, box);
        },
    };
}

/** @type {Rule} */
const KEEP = { side: -1, to: ({ window, box }) => slidInto(window[0], window[1], box) };
const ALL = part(0, 1);
const FIRST_HALF = part(0, 1 / 2);
const LAST_HALF = part(1 / 2, 1);
/** @type {Rule} */
const MIDDLE = {
    side: 0,
    to: ({ window, box }) => centered(box, Math.min(window[1] - window[0], box[1] - box[0])),
};

/** @param {Rule} across @param {Rule} down @returns {Command} */
const tile = (across, down) => ({ across, down, tile: true });
/** @param {Rule} along @returns {Command} */
const strip = (along) => ({ across: along, down: ALL, tile: true, longways: true });
/** @param {Rule} across @param {Rule} down @returns {Command} */
const slide = (across, down) => ({ across, down, slides: true });

/** @type {Record<string, Command>} */
const COMMANDS = {
    "left-half": tile(FIRST_HALF, ALL),
    "right-half": tile(LAST_HALF, ALL),
    "top-half": tile(ALL, FIRST_HALF),
    "bottom-half": tile(ALL, LAST_HALF),
    "top-left-quarter": tile(FIRST_HALF, FIRST_HALF),
    "top-right-quarter": tile(LAST_HALF, FIRST_HALF),
    "bottom-left-quarter": tile(FIRST_HALF, LAST_HALF),
    "bottom-right-quarter": tile(LAST_HALF, LAST_HALF),
    "top-left-sixth": tile(part(0, 1 / 3), FIRST_HALF),
    "top-center-sixth": tile(part(1 / 3, 2 / 3), FIRST_HALF),
    "top-right-sixth": tile(part(2 / 3, 1), FIRST_HALF),
    "bottom-left-sixth": tile(part(0, 1 / 3), LAST_HALF),
    "bottom-center-sixth": tile(part(1 / 3, 2 / 3), LAST_HALF),
    "bottom-right-sixth": tile(part(2 / 3, 1), LAST_HALF),
    "first-fourth": strip(part(0, 1 / 4)),
    "second-fourth": strip(part(1 / 4, 1 / 2)),
    "third-fourth": strip(part(1 / 2, 3 / 4)),
    "last-fourth": strip(part(3 / 4, 1)),
    "first-three-fourths": strip(part(0, 3 / 4)),
    "last-three-fourths": strip(part(1 / 4, 1)),
    "first-third": strip(part(0, 1 / 3)),
    "center-third": strip(part(1 / 3, 2 / 3)),
    "last-third": strip(part(2 / 3, 1)),
    "first-two-thirds": strip(part(0, 2 / 3)),
    "last-two-thirds": strip(part(1 / 3, 1)),
    "center-half": strip(part(1 / 4, 3 / 4)),
    "center-two-thirds": strip(part(1 / 6, 5 / 6)),
    "maximize": { across: ALL, down: ALL },
    "maximize-height": { across: KEEP, down: ALL },
    "maximize-width": { across: ALL, down: KEEP },
    "almost-maximize": { across: share(0.9), down: share(0.9) },
    "reasonable-size": { across: share(0.6, 1025), down: share(0.6, 900) },
    "center": { across: MIDDLE, down: MIDDLE },
    "make-larger": { across: grown(1, LEAST.across), down: grown(1, LEAST.down) },
    "make-smaller": { across: grown(-1, LEAST.across), down: grown(-1, LEAST.down) },
    "move-left": slide(nudged(-1), KEEP),
    "move-right": slide(nudged(1), KEEP),
    "move-up": slide(KEEP, nudged(-1)),
    "move-down": slide(KEEP, nudged(1)),
    "move-to-left-edge": slide(against(-1), KEEP),
    "move-to-right-edge": slide(against(1), KEEP),
    "move-to-top-edge": slide(KEEP, against(-1)),
    "move-to-bottom-edge": slide(KEEP, against(1)),
};

/** The halves that can cycle: which direction they split, and which end they take. */
/** @type {Record<string, { split: "across" | "down", end: Side }>} */
const HALVES = {
    "left-half": { split: "across", end: -1 },
    "right-half": { split: "across", end: 1 },
    "top-half": { split: "down", end: -1 },
    "bottom-half": { split: "down", end: 1 },
    "center-half": { split: "across", end: 0 },
};

/** @param {Side} end @param {number} size @returns {Rule} */
const sized = (end, size) => (end < 0 ? part(0, size) : end > 0 ? part(1 - size, 1) : part((1 - size) / 2, (1 + size) / 2));

/** @type {Record<string, Rule[]>} Each half's rule for each size. */
const SIZED = Object.fromEntries(Object.entries(HALVES).map(([name, { end }]) => [name, SIZES.map((size) => sized(end, size))]));

/** @type {Record<string, Side>} */
const DISPLAYS = { "next-display": 1, "previous-display": -1 };

/** @param {number} at @param {number} size @param {number} low @param {number} length @param {number} gap @returns {Axis} */
const axis = (at, size, low, length, gap) => ({ window: [at, at + size], screen: [low, low + length], box: [low + gap, low + length - gap], gap });

/** The two edges are rounded, not the size, so tiles that share an edge meet. */
/** @param {Span} across @param {Span} down @returns {Frame} */
function frameOf(across, down) {
    const x = Math.round(across[0]);
    const y = Math.round(down[0]);
    return { x, y, w: Math.round(across[1]) - x, h: Math.round(down[1]) - y };
}

/** @type {Anchor[]} Three across, then the next three down. */
const ANCHORS = ["topLeft", "top", "topRight", "left", "center", "right", "bottomLeft", "bottom", "bottomRight"];

/** A gap wider than a tenth of the screen would leave its tiles no room. */
/** @param {number} gap @param {Frame} visible */
const fitting = (gap, visible) => (gap > 0 ? Math.min(gap, visible.w / 10, visible.h / 10) : 0);

/** Both directions of a window on a screen. */
/** @param {Frame} window @param {ScreenInfo} screen @param {number} wantedGap @returns {[across: Axis, down: Axis]} */
function axes(window, screen, wantedGap) {
    const visible = screen.visible;
    const gap = fitting(wantedGap, visible);
    return [axis(window.x, window.w, visible.x, visible.w, gap), axis(window.y, window.h, visible.y, visible.h, gap)];
}

/** @param {Rule} across @param {Rule} down @param {boolean} resize @param {ScreenInfo} screen @param {Frame} window @param {number} gap @param {string} [tile] @returns {Placement} */
function put(across, down, resize, screen, window, gap, tile) {
    const on = axes(window, screen, gap);
    return {
        frame: frameOf(across.to(on[0]), down.to(on[1])),
        screen,
        within: frameOf(on[0].box, on[1].box),
        anchor: ANCHORS[(down.side + 1) * 3 + across.side + 1],
        resize,
        tile,
    };
}

/** @param {string} name @param {ScreenInfo} screen @param {Frame} window @param {number} gap @returns {Placement} */
function apply(name, screen, window, gap) {
    const c = COMMANDS[name];
    const turned = c.longways && screen.frame.h > screen.frame.w;
    return put(turned ? c.down : c.across, turned ? c.across : c.down, !c.slides, screen, window, gap, c.tile ? name : undefined);
}

/** The screen that has most of `window`, if any has some of it. */
/** @param {Frame} window @param {ScreenInfo[]} screens @returns {ScreenInfo | undefined} */
function screenOf(window, screens) {
    const { x, y, w, h } = window;
    /** @type {ScreenInfo | undefined} */
    let best;
    let most = 0;
    for (let i = 0; i < screens.length; i++) {
        const f = screens[i].frame;
        const wide = (x + w < f.x + f.w ? x + w : f.x + f.w) - (x > f.x ? x : f.x);
        const tall = (y + h < f.y + f.h ? y + h : f.y + f.h) - (y > f.y ? y : f.y);
        if (wide > 0 && tall > 0 && wide * tall > most) {
            best = screens[i];
            most = wide * tall;
        }
    }
    return best;
}

/** Left to right, then top to bottom, however the OS lists them. @param {ScreenInfo[]} screens */
const ordered = (screens) => [...screens].sort((a, b) => a.frame.x - b.frame.x || a.frame.y - b.frame.y);

/** The screen `by` places after `from`. */
/** @param {ScreenInfo[]} screens @param {ScreenInfo} from @param {number} by @param {boolean} wraps @returns {ScreenInfo | undefined} */
function neighbour(screens, from, by, wraps) {
    const row = ordered(screens);
    const at = row.indexOf(from) + by;
    return row[wraps ? ((at % row.length) + row.length) % row.length : at];
}

/** One direction of a window's move from one screen to another. */
/** @param {Axis} from @param {Axis} to @param {boolean} inProportion @returns {Span} */
function carried(from, to, inProportion) {
    const scale = inProportion ? (to.box[1] - to.box[0]) / (from.box[1] - from.box[0]) : 1;
    const start = to.box[0] + (from.window[0] - from.box[0]) * scale;
    const size = Math.min((from.window[1] - from.window[0]) * scale, to.screen[1] - to.screen[0]);
    return slidInto(start, start + size, to.screen);
}

/** A half that `rule` decides, whichever way it is split. A tall screen splits the long way too, for Center Half. */
/** @param {string} name @param {Rule} rule @param {ScreenInfo} screen @param {Frame} window @param {number} gap */
function putHalf(name, rule, screen, window, gap) {
    const { split, end } = HALVES[name];
    const across = (split === "across") !== (end === 0 && screen.frame.h > screen.frame.w);
    return put(across ? rule : ALL, across ? ALL : rule, true, screen, window, gap, name);
}

/**
 * How many places a command goes through when it is pressed again and again.
 * @param {string} command
 * @param {ScreenInfo[]} screens
 * @param {Options["cycle"]} cycle
 */
function turnsOf(command, screens, cycle) {
    const half = HALVES[command];
    if (!half || cycle === "off") return 1;
    if (cycle === "sizes") return SIZES.length;
    return half.end !== 0 && screens.length > 1 ? 2 * screens.length : 1;
}

/**
 * Where `command` puts `window`, or undefined when there is nowhere to go.
 * @param {string} command
 * @param {Frame} window
 * @param {ScreenInfo} host The screen it is on.
 * @param {ScreenInfo[]} screens
 * @param {Options} options
 * @param {{ turn?: number, from?: number, tile?: string }} [last] The press's place in a cycle, the
 *     display the cycle began on, and the tile the window is now.
 * @returns {Placement | undefined}
 */
function place(command, window, host, screens, options, last = {}) {
    const { gap, cycle } = options;
    const step = DISPLAYS[command];
    if (step) {
        const to = neighbour(screens, host, step, options.wraps);
        if (!to || to === host) return undefined;
        // A tile is that tile there, not a copy of what this screen made of it.
        if (last.tile && options.keepsProportions) return { ...apply(last.tile, to, window, gap), anchor: "center" };
        const here = axes(window, host, gap);
        const there = axes(window, to, gap);
        const frame = frameOf(carried(here[0], there[0], options.keepsProportions), carried(here[1], there[1], options.keepsProportions));
        return { frame, screen: to, within: frameOf(there[0].box, there[1].box), anchor: "center", resize: true };
    }
    if (!COMMANDS[command]) return undefined;
    const turn = last.turn ?? 0;
    if (turn === 0 || cycle === "off" || !HALVES[command]) return apply(command, host, window, gap);
    if (cycle === "sizes") return putHalf(command, SIZED[command][turn % SIZES.length], host, window, gap);
    // Across the displays the way the half points: its own end of one, the far end of the next, then
    // its own end of that.
    const { end } = HALVES[command];
    const first = screens.find((s) => s.id === last.from) ?? host;
    const on = neighbour(screens, first, end * Math.ceil(turn / 2), true) ?? host;
    return putHalf(command, (turn % 2 ? end : -end) > 0 ? FIRST_HALF : LAST_HALF, on, window, gap);
}

/**
 * Back to `frame`. A place that no longer shows on any display becomes the middle of the one the window is on.
 * @param {Frame} frame
 * @param {ScreenInfo} host
 * @param {ScreenInfo[]} screens
 * @param {number} gap
 * @returns {Placement}
 */
function restore(frame, host, screens, gap) {
    const screen = screenOf(frame, screens);
    if (screen) {
        const v = screen.visible;
        const wide = Math.min(frame.x + frame.w, v.x + v.w) - Math.max(frame.x, v.x);
        const tall = Math.min(frame.y + frame.h, v.y + v.h) - Math.max(frame.y, v.y);
        if (wide >= SHOWING && tall >= SHOWING) {
            const on = axes(frame, screen, gap);
            return { frame, screen, within: frameOf(on[0].box, on[1].box), anchor: "center", resize: true };
        }
    }
    return apply("center", host, frame, gap);
}

/** @param {Frame} frame @param {ScreenInfo} screen @param {boolean} resize @returns {Placement} An exact place, whatever the gap. */
const exactly = (frame, screen, resize) => ({ frame, screen, within: screen.visible, anchor: "topLeft", resize });

/** An exact size: the top left stays, unless the window would leave the screen. */
/** @param {number} w @param {number} h @param {Frame} window @param {ScreenInfo} screen */
function resized(w, h, window, screen) {
    const v = screen.visible;
    return exactly(frameOf(slidInto(window.x, window.x + w, [v.x, v.x + v.w]), slidInto(window.y, window.y + h, [v.y, v.y + v.h])), screen, true);
}

/** An exact place, counted from the screen's top left. */
/** @param {number} x @param {number} y @param {Frame} window @param {ScreenInfo} screen */
function movedTo(x, y, window, screen) {
    const left = screen.frame.x + x, top = screen.frame.y + y;
    return exactly(frameOf([left, left + window.w], [top, top + window.h]), screen, false);
}

/** The tile between two shares of the screen each way: what the grid picks. */
/** @param {Span} across @param {Span} down @param {Frame} window @param {ScreenInfo} screen @param {number} gap */
const region = (across, down, window, screen, gap) => put(part(...across), part(...down), true, screen, window, gap);

/** The shares of a screen that a tile takes, or undefined for a command that isn't one. */
/** @param {string} command @returns {{ across: Span, down: Span } | undefined} */
function sharesOf(command) {
    const c = COMMANDS[command];
    const whole = axis(0, 1, 0, 1, 0);
    return c?.tile ? { across: c.across.to(whole), down: c.down.to(whole) } : undefined;
}

module.exports = { ANCHORS, place, restore, resized, movedTo, region, sharesOf, screenOf, ordered, frameOf, turnsOf };
