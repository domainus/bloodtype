// What a quicklink's link points at, and the link with its {query} filled in.
//
// Told by its shape alone: an absolute or `~` path is a
// file or folder, anything with a scheme is a URL (`https:`, `mailto:`, `slack:`), and a bare
// host ("github.com/anomalyco") is a website and gets `https://`.

const place = require("../shared/placeholders");

/** @typedef {{ name: string, fallback: string | undefined, options: string[] }} Argument */

/** A placeholder's argument without a name of its own. @param {string} name */
const named = (name) => (name === place.DEFAULT_ARGUMENT ? "Query" : name);

/** What the link asks for, in order, each name once. @param {string} link @returns {Argument[]} */
function asks(link) {
    return place.asks(link).map((a) => ({ ...a, name: named(a.name) }));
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

/** A file link's path; one with a bare `%` in it was never encoded. @param {string} path */
function decoded(path) {
    try { return decodeURIComponent(path); } catch { return path; }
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
    if (s === "file") return { kind: "path", target: decoded(t.replace(/^file:\/\//, "")) };
    if (s) return { kind: "url", target: t };
    if (isBareHost(t)) return { kind: "url", target: `https://${t}` };
    return undefined;
}

/** @param {string} link @param {string | Record<string, string>} given @param {Record<string, string>} values */
function expanded(link, given, values) {
    /** @type {Record<string, string>} */
    const args = {};
    place.asks(link).forEach((a, i) => {
        args[a.name] = (typeof given === "string" ? (i === 0 ? given : "") : given[named(a.name)]) || a.fallback || "";
    });
    const encode = isPath(link.trim()) ? undefined : encodeURIComponent;
    return place.expand({ id: "", name: "", keyword: "", text: link }, [], { now: new Date(), values, encode }, args);
}

/** What the link takes from outside: the clipboard, the selection, a sum. @param {string} link */
function needs(link) {
    return expanded(link, "", {}).needs;
}

/**
 * The link with its placeholders filled: percent-encoded into a URL (but `| raw`), as they are into a
 * path. Text alone is the first argument's; one without a value takes its default.
 * @param {string} link
 * @param {string | Record<string, string>} given
 * @param {Record<string, string>} [values] what `needs` named
 */
function fill(link, given, values = {}) {
    return expanded(link, given, values).text;
}

/** Whether it can open something. One that starts with a raw placeholder is known only then.
 * @param {string} link */
function opens(link) {
    return !!resolve(place.blanked(link, "x")) || /^\{[^}]*\|\s*raw\s*\}/.test(link.trim());
}

/** Whether `text` for the first argument is all the link needs. @param {string} link @param {string} text */
function ready(link, text) {
    return asks(link).every((a, i) => (i === 0 && text !== "") || a.fallback !== undefined);
}

/** The row's glyph. @param {string} link */
function icon(link) {
    const r = resolve(place.blanked(link, "x"));
    if (!r) return "🔗";
    if (r.kind === "path") return /\/$|^~$|\/[^./]+$/.test(r.target) ? "📁" : "📄";
    if (takesQuery(link)) return "🔎";
    return /^https?:/i.test(r.target) ? "🌐" : "🔗";
}

/** The website's host ("github.com"), so typing it finds the link. @param {string} link */
function host(link) {
    const r = resolve(place.blanked(link, "x"));
    if (!r || r.kind !== "url") return undefined;
    const m = /^[a-z][a-z0-9+.-]*:\/\/([^/?#:]+)/i.exec(r.target);
    return m ? m[1].replace(/^www\./, "") : undefined;
}

module.exports = { has: place.has, asks, needs, opens, ready, fromRaycast, takesQuery, resolve, fill, icon, host };
