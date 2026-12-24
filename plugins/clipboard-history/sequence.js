// Paste Sequentially: the newest copy first, the next older one each time it runs. One state, one
// transition; the plugin keeps the state in memory, so quitting Blood Type starts over too.

const { same } = require("./history");

/** @typedef {import("./history").Entry} Entry */
/** `done` holds the ids pasted so far and `at` when the last one was. @typedef {{ kind: "idle" } | { kind: "going", done: string[], at: number }} State */
/** @typedef {{ kind: "run" } | { kind: "copied", what: Pick<Entry, "text" | "files" | "image"> } | { kind: "reset" }} Event */

/** @type {State} */
const IDLE = { kind: "idle" };
/** How soon after a paste its own copy comes back through the clipboard. */
const ECHO = 5000;

/** The entry to paste when it runs now. @param {State} state @param {Entry[]} entries @param {number} now @param {number} timeout @returns {Entry | undefined} */
function next(state, entries, now, timeout) {
    const done = state.kind === "going" && now - state.at <= timeout ? state.done : [];
    return entries.find((e) => !done.includes(e.id));
}

/** Whether a copy is one the sequence just pasted. @param {State} state @param {Pick<Entry, "text" | "files" | "image">} what @param {Entry[]} entries @param {number} now */
function isEcho(state, what, entries, now) {
    return state.kind === "going" && now - state.at < ECHO && entries.some((e) => state.done.includes(e.id) && (same(e, what) || (!what.image && !what.files && what.text === `${e.text}\n`)));
}

/** What `event` makes of the state, and the entry a run pastes: none after the last.
 * @param {State} state @param {Event} event @param {Entry[]} entries newest first @param {number} now @param {number} timeout
 * @returns {{ state: State, paste?: Entry }} */
function step(state, event, entries, now, timeout) {
    if (event.kind === "reset") return { state: IDLE };
    if (event.kind === "copied") return { state: isEcho(state, event.what, entries, now) ? state : IDLE };
    const paste = next(state, entries, now, timeout);
    if (!paste) return { state: IDLE };
    const going = state.kind === "going" && now - state.at <= timeout;
    return { state: { kind: "going", done: [...(going ? state.done : []), paste.id], at: now }, paste };
}

module.exports = { IDLE, step, next, isEcho };
