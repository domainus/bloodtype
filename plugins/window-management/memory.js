// What the window commands remember per window, for cycling and Restore: a port of Tinycast's
// `Tinycast/Features/WindowManagement/Model/WindowActionMemory.swift` (AGPL-3.0-or-later; see
// LICENSE). Both answer one question: has the user moved this window themselves since our last
// command? Nothing is saved to disk; a reload of the plugin forgets.

/** @typedef {import("./engine").Rect} Rect */
/**
 * @typedef {object} Record
 * @property {Rect} restore Where the window was before the chain's first command.
 * @property {boolean} restoresFullscreen Restore re-enters fullscreen instead of placing `restore`.
 * @property {Rect} applied Where we saw it after our last write: never the frame we asked for.
 * @property {boolean} appliedFullscreen We left it fullscreen, so fullscreen still counts as untouched.
 * @property {string} command
 * @property {string=} tile
 * @property {number} step
 * @property {number} screen Where it landed; a press from another display starts a new chain.
 * @property {number} origin The display the chain started on.
 */
/**
 * @typedef {object} Decision
 * @property {number} step The press's place in a cycle.
 * @property {number} origin
 * @property {Rect} restore
 * @property {boolean} restoresFullscreen
 * @property {boolean} canRestore False on first sight: there is nothing to go back to.
 * @property {string=} lastTile Set only while the window sits where a tile left it.
 */

// Subpixel drift in, a real drag out.
const TOLERANCE = 2;
// Bounded, so a long session over many windows can't grow without limit.
const CAPACITY = 64;

/** @param {Rect} a @param {Rect} b */
const near = (a, b) => Math.abs(a.x - b.x) <= TOLERANCE && Math.abs(a.y - b.y) <= TOLERANCE && Math.abs(a.w - b.w) <= TOLERANCE && Math.abs(a.h - b.h) <= TOLERANCE;

/** Least recently used first, so eviction drops the first key. @type {Map<string, Record>} */
const records = new Map();

/** A window's key: its window-server number where the OS gives one (it outlives the window's
 * place in its app's list), else that place. A closed window's key can come back; `decide`
 * then rejects the stale record on its frame.
 * @param {WindowInfo} w */
function key(w) {
    return w.id !== undefined ? `${w.pid}#${w.id}` : `${w.pid}@${w.index}`;
}

/** Resolves the cycle step and restore point; `commit` records once the window is placed.
 * @param {string} k @param {string} command @param {Rect} frame @param {number} screen
 * @param {number} cycleLength @param {boolean} fullscreen @returns {Decision} */
function decide(k, command, frame, screen, cycleLength, fullscreen) {
    const r = records.get(k);
    // First sight: capture where it is, so Restore works for a never-moved window.
    if (!r) return { step: 0, origin: screen, restore: frame, restoresFullscreen: fullscreen, canRestore: false };
    // Against the frame we observed, never the one we asked for: Terminal sizes in whole cells
    // and never lands exactly on target, which would otherwise read as "the user moved it".
    const untouched = fullscreen ? r.appliedFullscreen : near(frame, r.applied);
    if (!untouched) return { step: 0, origin: screen, restore: frame, restoresFullscreen: fullscreen, canRestore: true };
    // A length of 1 covers both a command that doesn't cycle and cycling switched off.
    const continues = cycleLength > 1 && command === r.command && screen === r.screen;
    return {
        step: continues ? (r.step + 1) % cycleLength : 0,
        origin: continues ? r.origin : screen,
        restore: r.restore,
        restoresFullscreen: r.restoresFullscreen,
        canRestore: true,
        lastTile: r.tile,
    };
}

/** Records what really landed: `applied` is read back from the window.
 * @param {string} k @param {string} command @param {string | undefined} tile @param {Decision} d
 * @param {Rect} applied @param {number} screen @param {boolean} appliedFullscreen */
function commit(k, command, tile, d, applied, screen, appliedFullscreen) {
    records.delete(k);
    records.set(k, { restore: d.restore, restoresFullscreen: d.restoresFullscreen, applied, appliedFullscreen, command, tile, step: d.step, screen, origin: d.origin });
    while (records.size > CAPACITY) {
        const oldest = records.keys().next().value;
        if (oldest === undefined) break;
        records.delete(oldest);
    }
}

/** Breaks a cycle but keeps the restore point: what toggling fullscreen needs.
 * @param {string} k @param {boolean} fullscreen */
function forgetCycle(k, fullscreen) {
    const r = records.get(k);
    if (!r) return;
    r.step = 0;
    r.origin = r.screen;
    r.appliedFullscreen = fullscreen;
}

module.exports = { key, decide, commit, forgetCycle };
