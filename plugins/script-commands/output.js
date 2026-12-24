// What a script printed, as the launcher shows it: pure.

// Colours, cursor moves, titles and links (CSI, OSC and the two-character sequences).
const ANSI = /\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[ -/]*[0-~]/g;
// A detail view draws its whole text: past this only the end is shown.
const MOST = 100000;

/** Without terminal codes, and with only the last state of a line that redrew itself (a progress bar).
 * @param {string} text */
function plain(text) {
    return text.replace(ANSI, "").replace(/\r\n/g, "\n").replace(/^.*\r(?=[^\n])/gm, "").replace(/[\x00-\x08\x0b-\x1f\x7f]/g, "");
}

/** @param {string} text */
const linesOf = (text) => plain(text).split("\n").map((l) => l.trim()).filter(Boolean);
/** @param {string} text */
const firstLine = (text) => linesOf(text)[0] || "";
/** @param {string} text */
const lastLine = (text) => linesOf(text).pop() || "";

/** The error a failed script shows: the last line it printed, whichever way. @param {ProcessResult} r */
const failure = (r) => lastLine(r.stdout) || lastLine(r.stderr) || `Exited with status ${r.status}`;

/** Text as a code block no line of it can end. @param {string} text */
function fenced(text) {
    const longest = Math.max(2, ...[...text.matchAll(/`+/g)].map((m) => m[0].length));
    const fence = "`".repeat(longest + 1);
    return `${fence}\n${text}\n${fence}`;
}

/** The output view's text. @param {ProcessResult} r */
function markdown(r) {
    const all = plain(r.stdout).trimEnd(), errors = plain(r.stderr).trimEnd();
    const out = all.length > MOST ? `…\n${all.slice(-MOST)}` : all;
    const parts = [];
    if (r.status !== 0) parts.push(`**Failed with status ${r.status}**`);
    if (out) parts.push(fenced(out));
    if (r.status !== 0 && errors) parts.push(fenced(errors.slice(-MOST)));
    return parts.length ? parts.join("\n\n") : "The script printed nothing.";
}

module.exports = { plain, firstLine, lastLine, failure, markdown };
