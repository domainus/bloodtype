// What Search Files shows of what the Files service found, and how it asks a file for its facts. Pure: the
// programs to run and how to read what they print. Nothing typed is ever part of a shell script.

/** @typedef {{ program: string, args: string[] }} Command */
/** @typedef {{ path: string, folder: boolean, modified: number }} Found */

/** The filter's kinds; which files each is, the host knows (`libs/recall/sieve.blood`).
 * @type {Record<FileKind, { title: string, icon: string }>} */
const KINDS = {
    folders: { title: "Folders", icon: "folder" },
    images: { title: "Images", icon: "image" },
    documents: { title: "Documents", icon: "file-text" },
    code: { title: "Code", icon: "file-code" },
    media: { title: "Audio & Video", icon: "clapperboard" },
    archives: { title: "Archives", icon: "file-archive" },
};

/** @typedef {"folders" | "images" | "documents" | "code" | "media" | "archives"} FileKind */

/** What asking in plain words does with the user's files. */
const PROMISE = "Blood Type reads the first pages of the files you can search here. It keeps numbers that say what each is about, never their text, and nothing leaves this computer.";

/** Search Files' answers in order: names with every word typed, what the words are about, other names.
 * @param {string} query @param {FileHit[]} named @param {FileAnswer} about */
function sections(query, named, about) {
    const typed = query.toLowerCase().split(/\s+/).filter(Boolean);
    const whole = named.filter((h) => typed.every((w) => h.name.toLowerCase().includes(w)));
    const shown = new Set(whole.map((h) => h.path));
    const meant = about.hits.filter((h) => !shown.has(h.path));
    for (const h of meant) shown.add(h.path);
    const loose = named.filter((h) => !shown.has(h.path));
    const read = about.read.length ? ` · ${about.read.join(" · ")}` : "";
    const left = about.left ? ` · ${about.left.toLocaleString("en-US")} files left to read` : "";
    const out = [
        { title: "Names", hits: whole },
        { title: `By What They're About${read}${left}`, hits: meant },
        { title: meant.length || whole.length ? "Similar Names" : "Names", hits: loose },
    ];
    return out.filter((s) => s.hits.length);
}

/** The search bar's filter: `names`, `names:images`, `contents`, `contents:code`. @returns {Dropdown} */
function dropdown() {
    const kinds = /** @type {FileKind[]} */ (Object.keys(KINDS));
    const inside = /** @type {("documents" | "code")[]} */ (["documents", "code"]);
    const kind = (/** @type {string} */ where, /** @type {FileKind} */ id) => ({ title: KINDS[id].title, value: `${where}:${id}`, icon: { symbol: KINDS[id].icon } });
    return {
        tooltip: "Search In",
        sections: [
            { title: "File Names", items: [{ title: "All Files", value: "names", icon: { symbol: "file-search" } }, ...kinds.map((id) => kind("names", id))] },
            {
                title: "Text Inside",
                items: [{ title: "All Contents", value: "contents", icon: { symbol: "text-search" } }, ...inside.map((id) => ({ ...kind("contents", id), title: `Inside ${KINDS[id].title}` }))],
            },
        ],
    };
}

/** @param {string | null | undefined} filter @returns {{ inside: boolean, kind: FileKind | undefined }} */
function readFilter(filter) {
    const [where, kind] = String(filter || "names").split(":");
    return { inside: where === "contents", kind: kind in KINDS ? /** @type {FileKind} */ (kind) : undefined };
}

/** @param {string} path */
function nameOf(path) {
    return path.slice(path.lastIndexOf("/") + 1) || path;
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

module.exports = { KINDS, PROMISE, sections, dropdown, readFilter, facts, readFacts, nameOf };
