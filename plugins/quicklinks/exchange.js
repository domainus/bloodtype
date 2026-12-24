// Quicklinks to and from Raycast's JSON (manual.raycast.com/quicklinks). Pure.

const links = require("./links");

/** @typedef {{ name: string, link: string, keyword: string, app?: string, tags: string[] }} Given */

/** Tags as typed: separated by commas, each once. @param {unknown} text @returns {string[]} */
function tags(text) {
    const all = Array.isArray(text) ? text : String(text || "").split(",");
    /** @type {string[]} */
    const out = [];
    for (const t of all) {
        const tag = String(t).trim();
        if (tag && !out.some((o) => o.toLowerCase() === tag.toLowerCase())) out.push(tag);
    }
    return out;
}

/** Raycast's `{ name, link, openWith, iconName }`, and the keyword and tags this plugin adds. The
 * icon isn't kept: a quicklink's comes from its link. @param {string} json @returns {{ found: Given[], left: number }} */
function fromJson(json) {
    let all;
    try { all = JSON.parse(json); } catch { throw new Error("it isn't valid JSON"); }
    if (!Array.isArray(all)) throw new Error("it isn't a list of quicklinks");
    /** @type {Given[]} */
    const found = [];
    for (const x of all) {
        if (!x || typeof x.link !== "string") continue;
        const link = links.fromRaycast(x.link.trim());
        if (!links.resolve(links.fill(link, "x"))) continue;
        const keyword = String(x.keyword || "").trim();
        found.push({
            name: String(x.name || "").trim() || links.host(link) || link,
            link,
            keyword: /\s/.test(keyword) || keyword.length > 32 ? "" : keyword,
            ...(typeof x.openWith === "string" && x.openWith.trim() ? { app: x.openWith.trim() } : {}),
            tags: tags(Array.isArray(x.tags) ? x.tags : []),
        });
    }
    return { found, left: all.length - found.length };
}

/** @param {{ name: string, link: string, keyword: string, app?: string, tags?: string[] }[]} all */
function toJson(all) {
    return `${JSON.stringify(all.map((q) => ({ name: q.name, link: q.link, ...(q.app ? { openWith: q.app } : {}), ...(q.keyword ? { keyword: q.keyword } : {}), ...(q.tags && q.tags.length ? { tags: q.tags } : {}) })), null, 2)}\n`;
}

/** What to do with `incoming`: a name and link already here is the `same`, and each keyword in
 * `taken` belongs to another quicklink. @param {{ name: string, link: string, keyword: string }[]} here @param {Given[]} incoming */
function plan(here, incoming) {
    const key = (/** @type {{ name: string, link: string }} */ q) => JSON.stringify([q.name, q.link]);
    const known = new Set(here.map(key));
    const words = new Set(here.map((q) => q.keyword.toLowerCase()).filter(Boolean));
    /** @type {{ add: Given[], taken: Given[], same: number }} */
    const out = { add: [], taken: [], same: 0 };
    for (const q of incoming) {
        if (known.has(key(q))) { out.same += 1; continue; }
        known.add(key(q));
        const word = q.keyword.toLowerCase();
        if (word && words.has(word)) { out.taken.push(q); continue; }
        if (word) words.add(word);
        out.add.push(q);
    }
    return out;
}

module.exports = { tags, fromJson, toJson, plan };
