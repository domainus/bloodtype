// The saved history as plain data: what a copy becomes, and which entries stay.

const { newId } = require("./format");

/** Longer copies are kept up to this many characters: the whole history is one Store value, rewritten on each copy. */
const MAX_CHARS = 20000;
/** Copies of more files than this aren't kept, for the same reason. */
const MAX_FILES = 500;

/**
 * `text` is a text entry's text, a file entry's paths (a line each), and the text read in a picture:
 * a picture without `read` hasn't been looked at yet.
 * @typedef {{ path: string, width: number, height: number, bytes: number }} Picture
 * @typedef {{ id: string, text: string, at: number, pinned: boolean, app?: string, files?: string[], image?: Picture, read?: boolean }} Entry
 */

/** What a copy holds, or null for one that isn't kept.
 * @param {TaskEvent} event @returns {Pick<Entry, "text" | "files" | "image"> | null} */
function copied(event) {
    if (event.image) return { text: "", image: event.image };
    if (event.files && event.files.length) return event.files.length > MAX_FILES ? null : { text: event.files.join("\n"), files: event.files };
    if (typeof event.text !== "string" || !event.text.trim()) return null;
    return { text: event.text.slice(0, MAX_CHARS) };
}

/** Whether two copies are the same thing. A picture's file is named by its content.
 * @param {Pick<Entry, "text" | "files" | "image">} a @param {Pick<Entry, "text" | "files" | "image">} b */
function same(a, b) {
    if (a.image || b.image) return !!a.image && !!b.image && a.image.path === b.image.path;
    return !a.files === !b.files && a.text === b.text;
}

/** The history with a copy on top. One already in it moves up, and stays pinned.
 * @param {Entry[]} entries @param {Pick<Entry, "text" | "files" | "image">} what @param {string | undefined} app @param {number} now @returns {Entry[]} */
function add(entries, what, app, now) {
    const old = entries.find((e) => same(e, what));
    /** @type {Entry} */
    const entry = { ...what, id: old ? old.id : newId(), at: now, pinned: !!old && old.pinned };
    if (app) entry.app = app;
    if (old && old.read) Object.assign(entry, { text: old.text, read: true });
    return [entry, ...entries.filter((e) => e !== old)];
}

/** Drops the oldest unpinned entries over `keep`, and the oldest unpinned pictures over `bytes` in all.
 * @param {Entry[]} entries newest first @param {number} keep @param {number} bytes @returns {Entry[]} */
function trim(entries, keep, bytes) {
    let count = 0;
    let used = 0;
    return entries.filter((e) => {
        if (e.pinned) return true;
        if (e.image) {
            if (used + e.image.bytes > bytes) return false;
            used += e.image.bytes;
        }
        return count++ < keep;
    });
}

/** The pictures the entries use. @param {Entry[]} entries @returns {string[]} */
function pictures(entries) {
    return entries.flatMap((e) => (e.image ? [e.image.path] : []));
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

module.exports = { copied, add, trim, pictures, isDisabled, bytesOf };
