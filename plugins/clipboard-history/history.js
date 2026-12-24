// The saved history as plain data: what a copy becomes, and which entries stay.

const { newId } = require("./format");

/** Longer copies are kept up to this many characters: the whole history is one Store value, rewritten on each copy. */
const MAX_CHARS = 20000;
/** Copies of more files than this aren't kept, for the same reason. */
const MAX_FILES = 500;
/** All formatting together; beyond it the oldest unpinned entries keep their text alone. */
const MAX_RICH = 50e6;

/**
 * `text` is a text entry's text, a file entry's paths (a line each), and the text read in a picture:
 * a picture without `read` hasn't been looked at yet. `rich` is the text's formatting, and `name` the
 * user's own title.
 * @typedef {{ path: string, width: number, height: number, bytes: number }} Picture
 * @typedef {{ files: string[], bytes: number }} Rich
 * @typedef {{ id: string, text: string, at: number, pinned: boolean, name?: string, app?: string, files?: string[], image?: Picture, rich?: Rich, read?: boolean }} Entry
 * @typedef {Pick<Entry, "text" | "files" | "image" | "rich">} Copy
 */

/** What a copy holds, or null for one that isn't kept.
 * @param {TaskEvent} event @returns {Copy | null} */
function copied(event) {
    if (event.image) return { text: "", image: event.image };
    if (event.files && event.files.length) return event.files.length > MAX_FILES ? null : { text: event.files.join("\n"), files: event.files };
    if (typeof event.text !== "string" || !event.text.trim()) return null;
    // Formatting of more than is kept would paste something else than the entry shows.
    return { text: event.text.slice(0, MAX_CHARS), ...(event.rich && event.text.length <= MAX_CHARS ? { rich: event.rich } : {}) };
}

/** Whether two copies are the same thing. A picture's file is named by its content.
 * @param {Pick<Entry, "text" | "files" | "image">} a @param {Pick<Entry, "text" | "files" | "image">} b */
function same(a, b) {
    if (a.image || b.image) return !!a.image && !!b.image && a.image.path === b.image.path;
    return !a.files === !b.files && a.text === b.text;
}

/** The history with a copy on top. One already in it moves up, and keeps its pin and name, and its
 * formatting when the copy has none (pasted as plain text).
 * @param {Entry[]} entries @param {Copy} what @param {string | undefined} app @param {number} now @returns {Entry[]} */
function add(entries, what, app, now) {
    const old = entries.find((e) => same(e, what));
    /** @type {Entry} */
    const entry = { ...what, id: old ? old.id : newId(), at: now, pinned: !!old && old.pinned };
    if (app) entry.app = app;
    if (old && old.read) Object.assign(entry, { text: old.text, read: true });
    if (old && old.name) entry.name = old.name;
    if (old && old.rich && !entry.rich) entry.rich = old.rich;
    return [entry, ...entries.filter((e) => e !== old)];
}

/** Drops unpinned entries from before `since`, the oldest over `keep`, and the oldest pictures over `bytes` in all.
 * @param {Entry[]} entries newest first @param {number} keep @param {number} bytes @param {number} [since] @returns {Entry[]} */
function trim(entries, keep, bytes, since = 0) {
    let count = 0;
    let used = 0;
    let rich = 0;
    return entries.map((e) => {
        if (e.pinned || !e.rich || (rich += e.rich.bytes) <= MAX_RICH) return e;
        const { rich: _, ...plain } = e;
        return plain;
    }).filter((e) => {
        if (e.pinned) return true;
        if (e.at < since) return false;
        if (e.image) {
            if (used + e.image.bytes > bytes) return false;
            used += e.image.bytes;
        }
        return count++ < keep;
    });
}

/** The files the entries use: pictures and formatting. @param {Copy[]} entries @returns {string[]} */
function keptFiles(entries) {
    return entries.flatMap((e) => (e.image ? [e.image.path] : e.rich ? e.rich.files : []));
}

/** Without the unpinned entries of the last `ms`. @param {Entry[]} entries @param {number} ms @param {number} now */
function without(entries, ms, now) {
    return entries.filter((e) => e.pinned || e.at < now - ms);
}

/** "1 Week" in milliseconds; "Forever" is 0. @param {unknown} text */
function ageOf(text) {
    const m = /^(\d+) (Day|Week|Month|Year)s?$/.exec(String(text));
    return m ? Number(m[1]) * { Day: 1, Week: 7, Month: 30, Year: 365 }[/** @type {"Day"} */ (m[2])] * 864e5 : 0;
}

/** Whether `app` is one of the comma-separated names. @param {string} names @param {string | undefined} app */
function isDisabled(names, app) {
    return !!app && names.split(",").some((n) => n.trim().toLowerCase() === app.toLowerCase());
}

/** "250 MB" or "1 GB" in bytes; "Off" is 0. @param {unknown} text */
function bytesOf(text) {
    const m = /^(\d+) (MB|GB)$/.exec(String(text));
    return m ? Number(m[1]) * (m[2] === "GB" ? 1e9 : 1e6) : 0;
}

module.exports = { copied, same, add, trim, keptFiles, without, isDisabled, bytesOf, ageOf };
