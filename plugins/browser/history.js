// Browsing history, asked of each browser's own database with the `sqlite3` program. Pure: the
// question and how to read its answer.

/** @typedef {{ title: string, url: string, at: number }} Visit `at` is in milliseconds since 1970. */

/**
 * Asks `$2` of a copy of the database `$1`, so a browser that has it locked neither waits nor is
 * waited for, and nothing is written to the browser's own. The copy (a clone where the disk can)
 * goes as soon as the answer is in. The script is fixed: everything else is an argument.
 */
const ASK = `command -v sqlite3 >/dev/null 2>&1 || exit 69
umask 077; d=$(mktemp -d) || exit 1
trap 'rm -rf "$d"' EXIT; trap 'exit 1' HUP INT TERM
c() { cp -c "$1" "$2" 2>/dev/null || cp "$1" "$2"; }
c "$1" "$d/db" || exit 70
if [ -f "$1-wal" ]; then c "$1-wal" "$d/db-wal"; fi
sqlite3 -batch -init /dev/null -json "$d/db" "$2"`;
/** Its exit when `sqlite3` isn't installed, and when the file can't be read. */
const MISSING = 69;
const REFUSED = 70;

/** @param {string} path @param {string} sql */
function ask(path, sql) {
    return ["-c", ASK, "sh", path, sql];
}

/** Text as an SQL string. @param {string} text */
function literal(text) {
    return `'${text.replace(/[\x00-\x1f\x7f]/g, " ").replace(/'/g, "''")}'`;
}

/** @param {string} word @param {string[]} columns */
function has(word, columns) {
    const like = literal(`%${word.replace(/[\\%_]/g, "\\$&")}%`);
    return `(${columns.map((c) => `${c} LIKE ${like} ESCAPE '\\'`).join(" OR ")})`;
}

/** The latest visits whose title or address has every word. @param {import("./browsers").Family} family @param {string} query @param {number} most */
function question(family, query, most) {
    const words = query.trim().split(/\s+/).filter(Boolean).slice(0, 10);
    const limit = Math.max(1, Math.floor(most));
    const where = (/** @type {string[]} */ columns, /** @type {string} */ first) => [first, ...words.map((w) => has(w, columns))].join(" AND ");
    if (family === "chromium") {
        return `SELECT title, url, last_visit_time / 1000 - 11644473600000 AS at FROM urls WHERE ${where(["title", "url"], "hidden = 0 AND last_visit_time > 0")} ORDER BY last_visit_time DESC LIMIT ${limit}`;
    }
    if (family === "firefox") {
        return `SELECT title, url, last_visit_date / 1000 AS at FROM moz_places WHERE ${where(["IFNULL(title, '')", "url"], "hidden = 0 AND last_visit_date > 0")} ORDER BY last_visit_date DESC LIMIT ${limit}`;
    }
    return `SELECT v.title AS title, i.url AS url, CAST((MAX(v.visit_time) + 978307200) * 1000 AS INTEGER) AS at FROM history_visits v JOIN history_items i ON i.id = v.history_item WHERE ${where(["IFNULL(v.title, '')", "i.url"], "1")} GROUP BY i.id ORDER BY at DESC LIMIT ${limit}`;
}

/** Several browsers' visits as one list, newest first, each address once. @template {Visit} T @param {T[]} all @param {number} most @returns {T[]} */
function merged(all, most) {
    const seen = new Set();
    return all.filter((v) => /^https?:\/\//i.test(v.url)).sort((a, b) => b.at - a.at).filter((v) => !seen.has(v.url) && seen.add(v.url)).slice(0, most);
}

module.exports = { MISSING, REFUSED, ask, literal, question, merged };
