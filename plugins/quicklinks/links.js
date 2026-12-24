// What a quicklink's link points at, and the link with its {query} filled in.
//
// Detection by shape alone, as Tinycast does it
// (`Tinycast/Features/Quicklinks/Model/QuicklinkDestination.swift`): an absolute or `~` path is a
// file or folder, anything with a scheme is a URL (`https:`, `mailto:`, `slack:`), and a bare
// host ("github.com/anomalyco") is a website and gets `https://`.

/** Placeholders the typed text fills: `{query}`, and Raycast's `{argument name="To" default="en" options="en, fr"}`. */
const PLACEHOLDER = /\{(query|argument)((?:\s+[a-z]+="[^"]*")*)\s*\}/g;

/** @typedef {{ name: string, fallback: string | undefined, options: string[] }} Argument */

/** @param {string} written @returns {Argument} */
function argument(written) {
    const at = (/** @type {string} */ key) => (new RegExp(`\\s${key}="([^"]*)"`).exec(written) || [])[1];
    return { name: at("name") || "Query", fallback: at("default"), options: (at("options") || "").split(",").map((o) => o.trim()).filter(Boolean) };
}

/** What the link asks for, in order, each name once. @param {string} link @returns {Argument[]} */
function asks(link) {
    /** @type {Argument[]} */
    const all = [];
    for (const m of link.matchAll(PLACEHOLDER)) {
        const a = argument(m[2]);
        if (!all.some((x) => x.name === a.name)) all.push(a);
    }
    return all;
}

/** Whether the link takes typed text. @param {string} link */
function takesQuery(link) {
    return asks(link).length > 0;
}

/** A link from Raycast: any other `{Word}` is an argument there. @param {string} link */
function fromRaycast(link) {
    return link.replace(/\{([^{}"=|\s]+)\}/g, (all, name) => (/^(query|argument|clipboard|selection|date|time|datetime|day|uuid|cursor|calculator|browser-tab)$/.test(name) ? all : `{argument name="${name}"}`));
}

/** @param {string} link */
function isPath(link) {
    return link.startsWith("/") || link === "~" || link.startsWith("~/");
}

/** A scheme of two or more characters ("C:" is a drive letter, "host:8080" a port). @param {string} link */
function scheme(link) {
    const m = /^([a-zA-Z][a-zA-Z0-9+.-]+):(.*)$/.exec(link);
    if (!m || m[2] === "" || /^\d+(\/|$)/.test(m[2])) return undefined;
    return m[1].toLowerCase();
}

/** "github.com", "localhost:3000/x" is not one (no dot); the last label is letters. @param {string} link */
function isBareHost(link) {
    if (/\s/.test(link)) return false;
    const host = link.split(/[/?#]/)[0].replace(/:\d+$/, "");
    const labels = host.split(".");
    return labels.length >= 2 && labels.every((l) => l.length > 0) && /^[a-zA-Z]{2,}$/.test(labels[labels.length - 1]);
}

/**
 * What `link` opens, or undefined when it is none of a path, a URL or a website.
 * @param {string} link
 * @returns {{ kind: "path" | "url", target: string } | undefined}
 */
function resolve(link) {
    const t = link.trim();
    if (!t) return undefined;
    if (isPath(t)) return { kind: "path", target: t };
    const s = scheme(t);
    if (s === "file") return { kind: "path", target: decodeURIComponent(t.replace(/^file:\/\//, "")) };
    if (s) return { kind: "url", target: t };
    if (isBareHost(t)) return { kind: "url", target: `https://${t}` };
    return undefined;
}

/**
 * The link with its placeholders filled: percent-encoded into a URL, as typed into a path. Text
 * alone is the first argument's; one without a value takes its default.
 * @param {string} link
 * @param {string | Record<string, string>} given
 */
function fill(link, given) {
    const encode = !isPath(link.trim());
    const first = asks(link)[0];
    const values = typeof given === "string" ? (first ? { [first.name]: given } : {}) : given;
    return link.replace(PLACEHOLDER, (_all, _kind, written) => {
        const a = argument(written);
        const text = values[a.name] || a.fallback || "";
        return encode ? encodeURIComponent(text) : text;
    });
}

/** Whether `text` for the first argument is all the link needs. @param {string} link @param {string} text */
function ready(link, text) {
    return asks(link).every((a, i) => (i === 0 && text !== "") || a.fallback !== undefined);
}

/** The row's glyph. @param {string} link */
function icon(link) {
    const r = resolve(link.replace(PLACEHOLDER, "x"));
    if (!r) return "🔗";
    if (r.kind === "path") return /\/$|^~$|\/[^./]+$/.test(r.target) ? "📁" : "📄";
    if (takesQuery(link)) return "🔎";
    return /^https?:/i.test(r.target) ? "🌐" : "🔗";
}

/** The website's host ("github.com"), so typing it finds the link. @param {string} link */
function host(link) {
    const r = resolve(link.replace(PLACEHOLDER, "x"));
    if (!r || r.kind !== "url") return undefined;
    const m = /^[a-z][a-z0-9+.-]*:\/\/([^/?#:]+)/i.exec(r.target);
    return m ? m[1].replace(/^www\./, "") : undefined;
}

module.exports = { asks, ready, fromRaycast, takesQuery, resolve, fill, icon, host };
