// What a quicklink's link points at, and the link with its {query} filled in.
//
// Detection by shape alone, as Tinycast does it
// (`Tinycast/Features/Quicklinks/Model/QuicklinkDestination.swift`): an absolute or `~` path is a
// file or folder, anything with a scheme is a URL (`https:`, `mailto:`, `slack:`), and a bare
// host ("github.com/anomalyco") is a website and gets `https://`.

/** Placeholders the typed text fills. `{argument}` is Raycast's spelling. */
const PLACEHOLDER = /\{(query|argument)\}/g;

/** Whether the link takes typed text. @param {string} link */
function takesQuery(link) {
    return /\{(query|argument)\}/.test(link);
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
 * The link with its placeholders filled: percent-encoded into a URL, as typed into a path.
 * @param {string} link
 * @param {string} text
 */
function fill(link, text) {
    const encode = !isPath(link.trim());
    return link.replace(PLACEHOLDER, () => (encode ? encodeURIComponent(text) : text));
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

module.exports = { takesQuery, resolve, fill, icon, host };
