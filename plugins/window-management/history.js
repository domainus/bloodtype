// What was last done to each window: enough to put it back, and to tell pressing a command again
// from pressing it afresh. Kept for this run only.

/**
 * @typedef {object} Mark
 * @property {Frame} before Where the window was before our first command, which Restore goes to.
 * @property {boolean} beforeFullscreen It was in fullscreen then.
 * @property {Frame} landed Where it ended up, which may not be where it was put.
 * @property {boolean} landedFullscreen
 * @property {string} command
 * @property {string} [tile]
 * @property {number} turn The command's place in its cycle.
 * @property {number} from The display the cycle began on.
 * @property {number} screen The display it is on.
 */
/** @typedef {Pick<Mark, "before" | "beforeFullscreen" | "turn" | "from" | "tile"> & { known: boolean }} Past */

/** Apps round what they are given, so a window this near is where we left it. */
const NEAR = 2;
/** The windows remembered: those used last. */
const MOST = 64;

/** @type {Map<string, Mark>} The one used longest ago first. */
const marks = new Map();

/** @param {WindowInfo} w Its number, or failing that its place in its app's list. */
const nameOf = (w) => (w.id === undefined ? `${w.pid}@${w.index}` : `${w.pid}#${w.id}`);

/** @param {Frame} a @param {Frame} b */
const near = (a, b) => Math.abs(a.x - b.x) <= NEAR && Math.abs(a.y - b.y) <= NEAR && Math.abs(a.w - b.w) <= NEAR && Math.abs(a.h - b.h) <= NEAR;

/**
 * What came before `command` for this window. One the user has moved since starts over from where
 * it is now.
 * @param {WindowInfo} w
 * @param {string} command
 * @param {number} screen The display it is on.
 * @param {number} turns How many places the command cycles through.
 * @returns {Past}
 */
function recall(w, command, screen, turns) {
    const mark = marks.get(nameOf(w));
    const untouched = mark && (w.fullscreen ? mark.landedFullscreen : near(mark.landed, w.frame));
    if (!untouched) return { before: w.frame, beforeFullscreen: w.fullscreen, turn: 0, from: screen, known: mark !== undefined };
    const again = mark.command === command && mark.screen === screen;
    return {
        before: mark.before,
        beforeFullscreen: mark.beforeFullscreen,
        turn: again ? (mark.turn + 1) % turns : 0,
        from: again ? mark.from : screen,
        tile: mark.tile,
        known: true,
    };
}

/** @param {WindowInfo} w @param {Mark} mark */
function remember(w, mark) {
    const name = nameOf(w);
    marks.delete(name);
    marks.set(name, mark);
    if (marks.size > MOST) marks.delete(/** @type {string} */ (marks.keys().next().value));
}

/** The window went in or out of fullscreen by our own command, which Restore still goes back past. */
/** @param {WindowInfo} w @param {boolean} fullscreen */
function toggled(w, fullscreen) {
    const mark = marks.get(nameOf(w));
    if (mark) mark.landedFullscreen = fullscreen;
}

module.exports = { nameOf, recall, remember, toggled };
