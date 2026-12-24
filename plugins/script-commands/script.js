// What a script file says about itself, and how to start it: pure, no services. The metadata is
// Raycast's (https://github.com/raycast/script-commands#metadata), written `@raycast.title` or
// `@bloodtype.title` in the script's comments.

/** @typedef {"fullOutput" | "compact" | "silent" | "inline"} Mode */
/** @typedef {{ type: "text" | "password" | "dropdown", placeholder: string, optional: boolean, encode: boolean, data: DropdownItem[] }} Argument */
/**
 * @typedef {object} Script
 * @property {string} path
 * @property {string} title
 * @property {Mode} mode
 * @property {string} pack Raycast's `packageName`, else the folder's name.
 * @property {string} icon
 * @property {string} iconDark
 * @property {string} description
 * @property {string} author
 * @property {string} cwd
 * @property {boolean} confirm
 * @property {number} refresh Seconds between an inline script's runs.
 * @property {Argument[]} args
 * @property {string[]} command The program and its arguments, the script's path last.
 */
/** @typedef {{ path: string, problem: string }} Broken A script with metadata that can't be a command, and why. */

const MODES = ["fullOutput", "compact", "silent", "inline"];
const LINE = /^\s*(?:#|\/\/|--|'|\*)+\s*@(?:raycast|bloodtype)\.(\w+)\s*(.*?)\s*$/;

/** For a script with no `#!` line. @type {Record<string, string[]>} */
const BY_EXTENSION = {
    sh: ["/bin/sh"], bash: ["bash"], zsh: ["zsh"], fish: ["fish"], py: ["python3"], rb: ["ruby"], php: ["php"], pl: ["perl"],
    js: ["node"], mjs: ["node"], cjs: ["node"], swift: ["swift"], applescript: ["osascript"],
};

/** @param {string} path */
const folderOf = (path) => path.slice(0, path.lastIndexOf("/")) || "/";
/** @param {string} path */
const nameOf = (path) => path.slice(path.lastIndexOf("/") + 1);

/** @param {string} first The script's first line. @param {string} path @returns {string[] | undefined} */
function interpreter(first, path) {
    if (first.startsWith("#!")) {
        const words = first.slice(2).trim().split(/\s+/).filter(Boolean);
        // `env -S` splits the words that follow, which is done already.
        if (/(^|\/)env$/.test(words[0] || "") && words[1] === "-S") words.splice(1, 1);
        if (words.length) return words;
    }
    const dot = nameOf(path).lastIndexOf(".");
    return BY_EXTENSION[dot < 0 ? "" : nameOf(path).slice(dot + 1).toLowerCase()];
}

/** `10s`, `1m`, `12h`, `1d` in seconds, at least 10. @param {string} text */
function seconds(text) {
    const m = /^(\d+)\s*([smhd])$/.exec(text.trim());
    return m ? Math.max(10, Number(m[1]) * { s: 1, m: 60, h: 3600, d: 86400 }[m[2]]) : 0;
}

/** @param {string} json @returns {Argument | undefined} */
function argument(json) {
    let a;
    try {
        a = JSON.parse(json);
    } catch (e) {
        return undefined;
    }
    if (!a || typeof a !== "object") return undefined;
    const data = (Array.isArray(a.data) ? a.data : []).filter((d) => d && d.title !== undefined).map((d) => ({ title: String(d.title), value: String(d.value ?? d.title) }));
    if (a.type === "dropdown" && !data.length) return undefined;
    // `secure` is Raycast's older spelling of a password.
    const type = a.type === "dropdown" ? "dropdown" : a.type === "password" || a.secure === true ? "password" : "text";
    return { type, placeholder: String(a.placeholder || "Argument"), optional: a.optional === true, encode: a.percentEncoded === true, data };
}

/** Reads a file's first line and metadata lines. `undefined` for a file with no metadata: not a script command.
 * @param {string} path @param {string[]} lines @returns {Script | Broken | undefined} */
function read(path, lines) {
    /** @type {Record<string, string>} */
    const meta = {};
    for (const line of lines) {
        const m = LINE.exec(line);
        if (m && !(m[1] in meta)) meta[m[1]] = m[2];
    }
    if (!Object.keys(meta).length) return undefined;
    /** @param {string} problem @returns {Broken} */
    const broken = (problem) => ({ path, problem });
    // Raycast's name for a script whose values are still to be filled in.
    if (nameOf(path).includes(".template.")) return broken("A template: fill it in and take “.template” out of its name");
    if (meta.schemaVersion !== "1") return broken(meta.schemaVersion ? `Schema version ${meta.schemaVersion} isn't supported` : "Needs schemaVersion 1");
    if (!meta.title) return broken("Needs a title");
    if (!meta.mode) return broken("Needs a mode");
    const named = MODES.find((m) => m.toLowerCase() === meta.mode.toLowerCase());
    if (!named) return broken(`Unknown mode “${meta.mode}”`);
    const command = interpreter(lines[0] || "", path);
    if (!command) return broken("Needs a #! line that says what runs it");
    /** @type {Argument[]} */
    const args = [];
    for (const key of ["argument1", "argument2", "argument3"]) {
        if (!(key in meta)) continue;
        const a = argument(meta[key]);
        if (!a) return broken(`${key} isn't valid JSON for an argument`);
        args.push(a);
    }
    const refresh = seconds(meta.refreshTime || "");
    const folder = folderOf(path), at = meta.currentDirectoryPath || "";
    return {
        path, title: meta.title, args, refresh,
        // As Raycast has it: inline needs a refresh time.
        mode: /** @type {Mode} */ (named === "inline" && !refresh ? "compact" : named),
        pack: meta.packageName || nameOf(folder), icon: meta.icon || "", iconDark: meta.iconDark || "",
        description: meta.description || "", author: meta.author || "",
        cwd: !at ? folder : /^[/~]/.test(at) ? at : `${folder}/${at}`,
        confirm: meta.needsConfirmation === "true",
        command: [...command, path],
    };
}

// Lists the scripts under the folders given as its arguments: for each file its path, first line and
// metadata lines. Links aren't followed, so nothing outside a folder is ever listed. One `awk` reads
// all of them, a folder of hundreds in some tens of milliseconds.
const SCAN = `nl='
'
for d; do [ -d "$d" ] || printf '\\035%s\\n' "$d"; done
for d; do
  [ -d "$d" ] && find "$d/" -mindepth 1 -maxdepth 3 \\( -name '.*' -o -name node_modules -o -name "*$nl*" \\) -prune -o -type f -size -1000 -print0
done | LC_ALL=C xargs -0 awk '
  FNR == 1 { print "\\036" FILENAME; print; next }
  FNR > 100 { nextfile }
  /@(raycast|bloodtype)[.]/ { print }' /dev/null`;

/** Whether `path` is a file under `folder`. @param {string} path @param {string} folder */
const inside = (path, folder) => path.startsWith(`${folder.replace(/\/+$/, "")}/`) && !path.split("/").includes("..");

/** Reads what SCAN printed. @param {string} out @param {string[]} folders
 * @returns {{ scripts: Script[], broken: Broken[], missing: string[] }} */
function parseScan(out, folders) {
    /** @type {{ scripts: Script[], broken: Broken[], missing: string[] }} */
    const found = { scripts: [], broken: [], missing: [] };
    for (const m of out.matchAll(/^\x1d(.*)$/gm)) found.missing.push(m[1]);
    for (const record of out.split("\x1e").slice(1)) {
        const [name, ...lines] = record.split("\n");
        const path = name.replace(/\/{2,}/g, "/");
        if (!folders.some((f) => inside(path, f))) continue;
        const s = read(path, lines);
        if (!s) continue;
        if ("problem" in s) found.broken.push(s);
        else if (!found.scripts.some((x) => x.path === path)) found.scripts.push(s);
    }
    found.scripts.sort((a, b) => a.title.localeCompare(b.title));
    return found;
}

module.exports = { parseScan, inside, read, interpreter, seconds, folderOf, nameOf, SCAN };
