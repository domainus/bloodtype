// What Search Files asks the OS's index beyond a plain name (which is `Files.Search`'s): one kind
// of file, the text inside files, and what was used last. Pure: the programs to run and how to read
// what they print. Nothing typed is ever part of a shell script, and a Spotlight question holds it
// escaped (names) or as bare words (contents), so quotes in it can't end the string.

/** @typedef {{ folders: string[], skip: string[], home: string }} Scope `folders` are absolute. */
/** @typedef {{ program: string, args: string[] }} Command */
/** @typedef {{ path: string, folder: boolean, modified: number }} Found */

/** As many lines as are read from one question: enough to rank, never a flood. */
const MOST_LINES = 1000;
/** Folders whose insides are never wanted: the ones the host's own search leaves out (`libs/os/files.blood`). */
const SKIPPED = ["node_modules", ".git", ".cache", ".Trash", ".zig-cache", "zig-cache", "zig-out", "target", ".venv", "__pycache__", "DerivedData"];

/** Spotlight's types and, for Linux's indexes that know only names, the endings. */
const KINDS = {
    folders: { title: "Folders", icon: "folder", types: ["public.folder"], endings: [] },
    images: { title: "Images", icon: "image", types: ["public.image"], endings: "png jpg jpeg gif webp bmp svg heic heif tif tiff avif ico psd raw".split(" ") },
    documents: {
        title: "Documents",
        icon: "file-text",
        types: ["public.composite-content", "public.presentation", "public.spreadsheet", "public.plain-text", "public.rtf", "org.openxmlformats.openxml", "org.oasis-open.opendocument"],
        endings: "pdf doc docx odt rtf txt md pages xls xlsx ods csv numbers ppt pptx odp key epub".split(" "),
    },
    code: {
        title: "Code",
        icon: "file-code",
        types: ["public.source-code", "public.script", "public.json", "public.yaml", "public.xml"],
        endings: "js jsx ts tsx py rb rs go c h cc cpp hpp m mm swift java kt cs php sh zsh fish lua pl r sql html css scss json yaml yml toml xml vue svelte zig blood".split(" "),
    },
    media: { title: "Audio & Video", icon: "clapperboard", types: ["public.audiovisual-content"], endings: "mp3 m4a flac wav ogg opus aac mp4 mov mkv webm avi m4v".split(" ") },
    archives: { title: "Archives", icon: "file-archive", types: ["public.archive", "public.disk-image"], endings: "zip tar gz tgz xz zst bz2 7z rar dmg iso".split(" ") },
};

/** The search bar's filter: `names`, `names:images`, `contents`, `contents:code`. @returns {Dropdown} */
function dropdown() {
    const kind = (/** @type {string} */ where, /** @type {string} */ id) => ({ title: KINDS[id].title, value: `${where}:${id}`, icon: { symbol: KINDS[id].icon } });
    return {
        tooltip: "Search In",
        sections: [
            { title: "File Names", items: [{ title: "All Names", value: "names", icon: { symbol: "file-search" } }, ...Object.keys(KINDS).map((id) => kind("names", id))] },
            {
                title: "Text Inside",
                items: [{ title: "All Contents", value: "contents", icon: { symbol: "text-search" } }, ...["documents", "code"].map((id) => ({ ...kind("contents", id), title: `Inside ${KINDS[id].title}` }))],
            },
        ],
    };
}

/** @param {string | null | undefined} filter @returns {{ inside: boolean, kind: string | undefined }} */
function readFilter(filter) {
    const [where, kind] = String(filter || "names").split(":");
    return { inside: where === "contents", kind: kind in KINDS ? kind : undefined };
}

/** A preference's list. @param {unknown} text */
function entries(text) {
    return String(text || "").split(/[,\n]/).map((t) => t.trim()).filter(Boolean);
}

/** @param {string} path @param {string} home */
function expand(path, home) {
    const full = path === "~" || path.startsWith("~/") ? home + path.slice(1) : path;
    return full.length > 1 ? full.replace(/\/+$/, "") : full;
}

/** The plugin's preferences as the host reads them. @param {unknown} folders @param {unknown} skip @param {string} home @returns {Scope} */
function scope(folders, skip, home) {
    const named = entries(folders);
    return {
        folders: (named.length ? named : ["~"]).map((f) => expand(f, home)).filter((f) => f.startsWith("/")),
        skip: [`${home}/Library`, ...entries(skip).map((s) => expand(s, home))],
        home,
    };
}

/** @param {string} path @param {string} folder */
function within(path, folder) {
    return folder === "/" || path === folder || path.startsWith(`${folder}/`);
}

/** Whether results should have `path`. @param {string} path @param {Scope} s */
function wanted(path, s) {
    if (!path.startsWith("/") || !s.folders.some((f) => within(path, f))) return false;
    if (s.skip.some((k) => k.startsWith("/") && within(path, k))) return false;
    const names = s.skip.filter((k) => !k.startsWith("/"));
    return !path.split("/").some((part) => SKIPPED.includes(part) || names.includes(part));
}

/** The words of a query, punctuation dropped: what an index of words can answer. @param {string} text */
function words(text) {
    return text.split(/[\x00-\x2f:-@[-`{-\x7f]+/).filter(Boolean).slice(0, 12);
}

/** Text inside a Spotlight string. @param {string} text */
function escaped(text) {
    return text.replace(/[\x00-\x1f\x7f]/g, " ").replace(/["*\\?]/g, "\\$&");
}

/** @param {string | undefined} kind */
function typed(kind) {
    return kind ? ` && (${KINDS[kind].types.map((t) => `kMDItemContentTypeTree == "${t}"`).join(" || ")})` : "";
}

/** Spotlight's question for `text`, or undefined when it has no words. @param {string} text @param {boolean} inside @param {string | undefined} kind */
function predicate(text, inside, kind) {
    const parts = inside ? words(text).map((w) => `kMDItemTextContent == "${w}*"cdw`) : text.trim().split(/\s+/).filter(Boolean).map((w) => `kMDItemFSName == "*${escaped(w)}*"cd`);
    return parts.length ? parts.join(" && ") + typed(kind) : undefined;
}

/** Runs `$2 …`, keeping its first `$1` lines. The script is fixed: everything else is an argument. */
const FIRST_LINES = 'n=$1; shift; command -v "$1" >/dev/null 2>&1 || exit 69; '
    // The index of the home folder that `plugins/linux-tools` keeps where the system has none.
    + 'db="${XDG_DATA_HOME:-$HOME/.local/share}/bloodtype/files.db"; if [ "$1" = plocate ] && [ -r "$db" ]; then shift; set -- plocate -d "$db" "$@"; fi; '
    + '"$@" 2>/dev/null | head -n "$n"';
/** The exit status when the program isn't installed. */
const MISSING = 69;

/** @param {string} program @param {string[]} args @param {number} [lines] @returns {Command} */
function firstLines(program, args, lines = MOST_LINES) {
    return { program: "/bin/sh", args: ["-c", FIRST_LINES, "sh", String(lines), program, ...args] };
}

/** @param {string} question @param {Scope} s @param {string[]} [extra] */
function spotlight(question, s, extra) {
    return firstLines("/usr/bin/mdfind", [...(extra || []), ...s.folders.flatMap((f) => ["-onlyin", f]), question]);
}

/** Spotlight, for one kind or the text inside. @param {string} text @param {{ inside: boolean, kind: string | undefined }} f @param {Scope} s @returns {Command | undefined} */
function macSearch(text, f, s) {
    const question = predicate(text, f.inside, f.kind);
    return question ? spotlight(question, s) : undefined;
}

/** Linux's ways to answer, the best first, each one question or several. The next is tried when one
 * isn't installed or finds nothing. @param {string} text @param {{ inside: boolean, kind: string | undefined }} f @param {Scope} s @returns {Command[][]} */
function linuxSearch(text, f, s) {
    if (!f.inside) {
        const args = ["-i", "-b", "-A", "-l", "20000", "--", ...text.trim().split(/\s+/)];
        return [[firstLines("plocate", args, 20000)], [firstLines("locate", args, 20000)]];
    }
    const plain = words(text).map((w) => w.toLowerCase());
    if (!plain.length) return [];
    const phrase = text.trim();
    const skip = [...SKIPPED, ...s.skip.filter((k) => !/[/*?[\]{}!\\]/.test(k))];
    // Without an index the files are read, for a few seconds.
    const read = (/** @type {string} */ p, /** @type {string[]} */ args) => [firstLines("timeout", ["4", p, ...args, "-e", phrase, "--", ...s.folders])];
    return [
        // KDE's index takes one folder at a time.
        ...["baloosearch6", "baloosearch"].map((p) => s.folders.map((d) => firstLines(p, ["-l", "300", "-d", d, ...plain]))),
        read("rg", ["-l", "-i", "-F", "--max-filesize", "2M", ...skip.flatMap((n) => ["-g", `!**/${n}/**`])]),
        read("grep", ["-r", "-I", "-l", "-i", "-F", ...skip.map((n) => `--exclude-dir=${n}`)]),
    ];
}

/** The paths among what a search printed. @param {string} out @param {Scope} s @param {string | undefined} endingsOf */
function paths(out, s, endingsOf) {
    const endings = endingsOf ? KINDS[endingsOf].endings : [];
    const seen = new Set();
    // On image-based systems (Bazzite) `/home` is a link to `/var/home`, and an index has the latter.
    const linked = !s.folders.some((f) => f.startsWith("/var/home"));
    for (const line of out.split("\n")) {
        const found = line.replace(/\x1b\[[0-9;]*m/g, "");
        const path = linked && found.startsWith("/var/home/") ? found.slice("/var".length) : found;
        if (!wanted(path, s) || seen.has(path)) continue;
        if (endings.length && !endings.includes(path.slice(path.lastIndexOf(".") + 1).toLowerCase())) continue;
        seen.add(path);
    }
    return [...seen];
}

/** @param {string} path */
function nameOf(path) {
    return path.slice(path.lastIndexOf("/") + 1) || path;
}

/** Best name first: the whole name, its start, a word's start, anywhere; then the shorter. @param {string} text @param {string[]} all */
function ranked(text, all) {
    const q = text.trim().toLowerCase();
    const score = (/** @type {string} */ path) => {
        const name = nameOf(path).toLowerCase();
        if (name === q || name.replace(/\.[^.]+$/, "") === q) return 0;
        if (name.startsWith(q)) return 1;
        const at = name.indexOf(q);
        return at < 0 ? 4 : /[a-z0-9]/.test(name[at - 1]) ? 3 : 2;
    };
    return all
        .map((path) => ({ path, score: score(path), length: nameOf(path).length }))
        .sort((a, b) => a.score - b.score || a.length - b.length || (a.path < b.path ? -1 : 1))
        .map((x) => x.path);
}

/** Asks what is at each path. @param {string[]} all @param {boolean} mac @returns {Command} */
function facts(all, mac) {
    // By its full path on macOS: Homebrew's GNU `stat` may come first on PATH.
    return mac ? { program: "/usr/bin/stat", args: ["-L", "-f", "%HT%t%m%t%N", "--", ...all] } : { program: "stat", args: ["-L", "--printf", "%F\\t%Y\\t%n\\n", "--", ...all] };
}

/** @param {string} out @returns {Map<string, Found>} */
function readFacts(out) {
    const found = new Map();
    for (const line of out.split("\n")) {
        const m = /^([^\t]*)\t(\d+)\t(.+)$/.exec(line);
        if (m) found.set(m[3], { path: m[3], folder: /directory/i.test(m[1]), modified: Number(m[2]) * 1000 });
    }
    return found;
}

/** What was opened in the last `days` days, with when. @param {number} days @param {Scope} s */
function recentSpotlight(days, s) {
    return spotlight(`kMDItemLastUsedDate >= $time.today(-${days}) && kMDItemContentTypeTree != "com.apple.application"`, s, ["-attr", "kMDItemLastUsedDate"]);
}

/** `mdfind -attr`'s lines, newest first. @param {string} out @param {Scope} s @returns {{ path: string, used: number }[]} */
function readRecentSpotlight(out, s) {
    const all = [];
    for (const line of out.split("\n")) {
        const m = /^(\/.*?)\s+kMDItemLastUsedDate = (\d{4}-\d\d-\d\d) (\d\d:\d\d:\d\d) \+0000$/.exec(line);
        if (m && wanted(m[1], s)) all.push({ path: m[1], used: Date.parse(`${m[2]}T${m[3]}Z`) });
    }
    return all.sort((a, b) => b.used - a.used);
}

/** The desktop's shared list of recent files (freedesktop's `recently-used.xbel`: KDE and GTK apps write it), newest first.
 * @param {string} xml @param {Scope} s @returns {{ path: string, used: number }[]} */
function readRecentXbel(xml, s) {
    const all = [];
    for (const tag of xml.match(/<bookmark\s[^>]*>/g) || []) {
        const at = (/** @type {string} */ name) => (new RegExp(`\\s${name}="([^"]*)"`).exec(tag) || [])[1] || "";
        const href = at("href").replace(/&(amp|quot|apos|lt|gt);/g, (_, e) => ({ amp: "&", quot: '"', apos: "'", lt: "<", gt: ">" })[e]);
        if (!href.startsWith("file:///")) continue;
        let path;
        try { path = decodeURIComponent(href.slice(7)); } catch { continue; }
        const used = Math.max(...["visited", "modified", "added"].map((n) => Date.parse(at(n)) || 0));
        if (wanted(path, s)) all.push({ path, used });
    }
    return all.sort((a, b) => b.used - a.used);
}

/** @param {string} path @param {string} home */
function folderOf(path, home) {
    const dir = path.slice(0, path.lastIndexOf("/")) || "/";
    return within(dir, home) ? `~${dir.slice(home.length)}` : dir;
}

module.exports = {
    KINDS, MISSING, dropdown, readFilter, scope, wanted, words, predicate, macSearch, linuxSearch, paths, ranked, facts, readFacts,
    recentSpotlight, readRecentSpotlight, readRecentXbel, nameOf, folderOf,
};
