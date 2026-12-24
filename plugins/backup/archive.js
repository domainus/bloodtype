// What a backup holds, and whether a file is one that may be restored. Pure.
//
// A backup is a `.tar.gz` with `bloodtype-backup.json` (what it is), `config/` (the user's own
// themes and plugins) and `data/` (everything else), the same on macOS, where both folders are
// one, and on Linux, so a backup of one can be restored on the other.

const MANIFEST = "bloodtype-backup.json";
const FORMAT = 1;

/** Not worth keeping, or not to be moved: what can be made again, what belongs to this run, what
 * this plugin itself keeps, and the permissions the user gave (`grants.json`): a plugin that comes
 * out of a file asks for its own again. */
const LEFT_OUT = [
    /^(apps|grants)\.json$/,
    /^restore(\.new|-failed)?\//,
    /^plugins\/backup\//,
    // The text read in screenshots.
    /^plugins\/screenshots\//,
    /^plugins\/\.[^/]+\.(saving|old)\//,
    /(^|\/)(\.DS_Store|\.git|node_modules)(\/|$)/,
    /(\.sock|\.lock|\.bad|\.part|\.partial)$/,
];
const CLIPBOARD = /^plugins\/clipboard-history\//;

/** The files of `find`'s answer (`./a/b`), without the ones a list can't hold. @param {string} out */
function listed(out) {
    return out.split("\n").filter((l) => l.startsWith("./") && !/[\\\x00-\x1f\x7f]/.test(l)).map((l) => l.slice(2)).sort();
}

/** Whether `path`, below the config or the data folder, may be in a backup. @param {string} path @param {boolean} clipboard */
function kept(path, clipboard) {
    return !LEFT_OUT.some((r) => r.test(path)) && (clipboard || !CLIPBOARD.test(path));
}

/** The folders of the user's own plugins among `files`. @param {string[]} files */
function ownPlugins(files) {
    return files.map((f) => /^plugins\/([^/]+)\/plugin\.toml$/.exec(f)).filter(Boolean).map((m) => m[1]);
}

/** Whether a file is the user's own work (a theme, a plugin's code) and not data. @param {string} path @param {string[]} plugins */
function isConfig(path, plugins) {
    if (path.startsWith("themes/")) return true;
    const m = /^plugins\/([^/]+)\/(.+)$/.exec(path);
    return !!m && plugins.includes(m[1]) && !/^(store\.json|forms\.json|support\/.*)$/.test(m[2]);
}

/** What goes in a backup, by its side. `data` is undefined where both folders are one.
 * @param {string[]} config @param {string[] | undefined} data @param {boolean} clipboard @returns {{ config: string[], data: string[] }} */
function chosen(config, data, clipboard) {
    const plugins = ownPlugins(config);
    return {
        config: config.filter((f) => kept(f, clipboard) && isConfig(f, plugins)),
        data: (data || config.filter((f) => !isConfig(f, plugins))).filter((f) => kept(f, clipboard)),
    };
}

/** @param {{ version: string, platform: string, made: number, clipboard: boolean, files: number }} about */
function manifest(about) {
    return `${JSON.stringify({ app: "Blood Type", format: FORMAT, ...about }, null, 2)}\n`;
}

/** Reads a manifest, refusing one that isn't. @param {string} json @returns {{ version: string, platform: string, made: number, clipboard: boolean, files: number }} */
function readManifest(json) {
    let m;
    try { m = JSON.parse(json); } catch { throw new Error("it isn't a Blood Type backup"); }
    if (!m || m.app !== "Blood Type" || typeof m.format !== "number") throw new Error("it isn't a Blood Type backup");
    if (m.format > FORMAT) throw new Error("it was made by a newer Blood Type");
    return m;
}

/** Why an archive mustn't be unpacked, from `tar -t`'s names and `tar -tv`'s lines, or undefined.
 * Only plain files and folders, only below the folders a backup has. @param {string} names @param {string} long */
function danger(names, long) {
    const all = names.split("\n").filter(Boolean);
    const kinds = long.split("\n").filter(Boolean);
    if (!all.length) return "it is empty";
    if (kinds.length !== all.length || kinds.some((l) => !/^[-d]/.test(l))) return "it holds links or special files";
    for (const raw of all) {
        if (raw.startsWith("/")) return "it holds an absolute path";
        const name = raw.replace(/^\.\//, "").replace(/\/$/, "");
        if (name === "" || name === ".") continue;
        if (name.split("/").some((p) => p === ".." || p === "." || p === "")) return "it holds a path that leaves its folder";
        if (name !== MANIFEST && name !== "config" && name !== "data" && !/^(config|data)\//.test(name)) return "it isn't a Blood Type backup";
    }
    if (!all.some((n) => n.replace(/^\.\//, "") === MANIFEST)) return "it isn't a Blood Type backup";
    return undefined;
}

/** What of an unpacked backup is put back. `config/` may hold only themes and plugins, and what a
 * backup never has is dropped. @param {string[]} files below the unpacked folder @returns {{ config: string[], data: string[], plugins: string[] }} */
function restorable(files) {
    const under = (/** @type {string} */ side) => files.filter((f) => f.startsWith(`${side}/`)).map((f) => f.slice(side.length + 1)).filter((f) => kept(f, true));
    const config = under("config");
    const plugins = ownPlugins(config);
    // On macOS the two sides land in one folder: a plugin's code comes from `config/` alone.
    return { config: config.filter((f) => isConfig(f, plugins)), data: under("data").filter((f) => !/^themes\/|^plugins\/[^/]+\/plugin\.toml$/.test(f)), plugins };
}

/** `tar -T -`'s list. @param {string[]} files */
function list(files) {
    return files.map((f) => `./${f}\n`).join("");
}

const DAY = 86400000;

/** When the next scheduled backup is due, or undefined when there is no schedule. @param {unknown} schedule @param {number} last when the last was made, 0 for never */
function due(schedule, last) {
    if (schedule !== "Daily" && schedule !== "Weekly") return undefined;
    return last + (schedule === "Daily" ? DAY : 7 * DAY);
}

/** @typedef {{ path: string, at: number, kind: "scheduled" | "exported" | "before" }} Made */

/** Which of the backups made here to delete, keeping the newest `keep` of `kind`. @param {Made[]} made @param {Made["kind"]} kind @param {number} keep @returns {Made[]} */
function extra(made, kind, keep) {
    return made.filter((m) => m.kind === kind).sort((a, b) => b.at - a.at).slice(Math.max(1, keep));
}

module.exports = { MANIFEST, listed, chosen, manifest, readManifest, danger, restorable, ownPlugins, list, due, extra };
