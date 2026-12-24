// How long each picked app has not been in front. Pure: the time and what runs are handed in.

/** `key` is the app's bundle id, or its path where it has none. @typedef {{ name: string, key: string, path: string, minutes: number }} Rule */
/** `front` is the key of the picked app in front, if one is; `seen` when each running one last was; `checked` the last look.
 * @typedef {{ front: string | null, seen: { [key: string]: number }, checked: number }} Watch */

const MINUTE = 60000;
/** Longer than this between two looks, which come every minute, and the computer slept. */
const GAP = 3 * MINUTE;

/** @param {number} now @returns {Watch} */
const begin = (now) => ({ front: null, seen: {}, checked: now });

/** Sleep isn't idle time: whatever passed beyond a look's own minute is taken off. @param {Watch} w @param {number} now @returns {Watch} */
function awake(w, now) {
    const gap = now - w.checked;
    if (gap >= 0 && gap <= GAP) return { ...w, checked: now };
    // A clock set back starts everything again, too: better late than early.
    const shift = gap - (gap > 0 ? MINUTE : 0);
    return { ...w, checked: now, seen: Object.fromEntries(Object.entries(w.seen).map(([k, at]) => [k, Math.min(now, at + shift)])) };
}

/** `key` came to the front, `null` for an app nobody picked. The one that was there counts from now.
 * @param {Watch} w @param {string | null} key @param {number} now @returns {Watch} */
function front(w, key, now) {
    const next = awake(w, now), seen = { ...next.seen };
    if (w.front) seen[w.front] = now;
    if (key) seen[key] = now;
    return { ...next, front: key, seen };
}

/** A look at what runs: the picked apps that are due. Each is counted again from now, so one that stays
 * (it asked about unsaved work) isn't asked every minute.
 * @param {Watch} w @param {Rule[]} rules @param {Set<string>} running Keys. @param {number} now @returns {[Watch, Rule[]]} */
function look(w, rules, running, now) {
    const next = awake(w, now), due = [];
    /** @type {{ [key: string]: number }} */
    const seen = {};
    for (const r of rules) {
        if (!running.has(r.key)) continue;
        const at = r.key === w.front ? now : (next.seen[r.key] ?? now);
        const over = now - at >= r.minutes * MINUTE;
        if (over) due.push(r);
        seen[r.key] = over ? now : at;
    }
    return [{ ...next, front: w.front && running.has(w.front) ? w.front : null, seen }, due];
}

/** Programs that make another app's sound: any app that shows web pages could be the one, but it is nearly always Safari. */
const FOR = /** @type {{ [id: string]: string }} */ ({ "com.apple.WebKit.GPU": "com.apple.Safari", "com.apple.WebKit.WebContent": "com.apple.Safari" });

/** Whether the app `key` is one of the programs `sounding`, or one of them is its helper (`com.google.Chrome.helper`).
 * @param {string} key @param {string[]} sounding */
const uses = (key, sounding) => sounding.some((id) => (FOR[id] || id) === key || id.startsWith(`${key}.`));

/** `30 Minutes`, `1 Hour`. @param {number} minutes */
function span(minutes) {
    const h = minutes / 60;
    return minutes < 60 ? `${minutes} Minutes` : `${h} Hour${h === 1 ? "" : "s"}`;
}

module.exports = { begin, front, look, uses, span, MINUTE };
