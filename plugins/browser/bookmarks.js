// Bookmarks out of each browser's own format: Chromium's JSON, Firefox's rows, Safari's property
// list. Pure.

/** @typedef {{ title: string, url: string, folder: string }} Bookmark */

/** @param {string} url */
function opens(url) {
    return /^https?:\/\//i.test(url);
}

/** Chromium's `Bookmarks`. @param {string} json @returns {Bookmark[]} */
function fromChromium(json) {
    /** @type {Bookmark[]} */
    const out = [];
    const all = JSON.parse(json).roots || {};
    const walk = (/** @type {any} */ node, /** @type {string[]} */ path) => {
        if (!node || typeof node !== "object") return;
        if (node.type === "url") {
            if (opens(String(node.url))) out.push({ title: String(node.name || node.url), url: node.url, folder: path.join(" / ") });
        } else if (Array.isArray(node.children)) {
            for (const c of node.children) walk(c, c.type === "folder" ? [...path, String(c.name)] : path);
        }
    };
    // The bar and the other roots aren't folders of the user's.
    for (const key of Object.keys(all)) walk(all[key], []);
    return out;
}

/** Ardia's own lists, one for each profile. @param {string} json @param {string} profile @returns {Bookmark[]} */
function fromArdia(json, profile) {
    /** @type {Bookmark[]} */
    const out = [];
    const walk = (/** @type {any[]} */ nodes, /** @type {string[]} */ path) => {
        for (const n of nodes) {
            if (!n || typeof n !== "object") continue;
            if (Array.isArray(n.children)) walk(n.children, n.title ? [...path, String(n.title)] : path);
            else if (opens(String(n.url))) out.push({ title: String(n.title || n.url), url: n.url, folder: path.join(" / ") });
        }
    };
    const list = ((json.trim() ? JSON.parse(json) : {}).trees || {})[profile];
    walk(Array.isArray(list) ? list : [], []);
    return out;
}

/** What asks a Firefox `places.sqlite`. Tags are kept as folders there, so they are left out. */
const FIREFOX = `SELECT b.title AS title, p.url AS url, CASE WHEN f.guid LIKE '%\\_\\_\\_\\_' ESCAPE '\\' THEN '' ELSE f.title END AS folder
FROM moz_bookmarks b JOIN moz_places p ON p.id = b.fk LEFT JOIN moz_bookmarks f ON f.id = b.parent
WHERE b.type = 1 AND IFNULL(f.parent, 0) <> IFNULL((SELECT id FROM moz_bookmarks WHERE guid = 'tags________'), -1) ORDER BY b.dateAdded DESC`;

/** The rows `sqlite3 -json` prints; nothing at all when there are none. @param {string} json @returns {any[]} */
function rows(json) {
    return json.trim() ? JSON.parse(json) : [];
}

/** @param {string} json @returns {Bookmark[]} */
function fromFirefox(json) {
    return rows(json).filter((r) => opens(String(r.url))).map((r) => ({ title: String(r.title || r.url), url: r.url, folder: String(r.folder || "") }));
}

/** An XML property list as plain values; dates and data come as text. @param {string} xml */
function plist(xml) {
    const text = (/** @type {string} */ t) => t.replace(/&(lt|gt|quot|apos|amp|#(\d+)|#x([0-9a-f]+));/gi, (_, n, d, h) => (d || h ? String.fromCodePoint(d ? Number(d) : parseInt(h, 16)) : { lt: "<", gt: ">", quot: '"', apos: "'", amp: "&" }[n.toLowerCase()]));
    /** @type {any[]} */
    const open = [];
    /** @type {any} */
    let root;
    const put = (/** @type {any} */ v) => {
        const into = open[open.length - 1];
        if (!into) root = v;
        else if (Array.isArray(into.value)) into.value.push(v);
        else { into.value[into.key] = v; into.key = ""; }
    };
    for (const m of xml.matchAll(/<(\/?)(dict|array)\s*(\/?)>|<(key|string|integer|real|date|data)>([^<]*)<\/\4>|<(true|false|string|data)\s*\/>/g)) {
        if (m[2]) {
            if (m[1]) open.pop();
            else {
                const value = m[2] === "dict" ? {} : [];
                put(value);
                if (!m[3]) open.push({ value, key: "" });
            }
        } else if (m[4] === "key") open[open.length - 1].key = text(m[5]);
        else if (m[4]) put(text(m[5]));
        else put(m[6] === "true" ? true : m[6] === "false" ? false : "");
    }
    return root;
}

/** Safari's `Bookmarks.plist`, as XML. The Reading List is a folder of its own. @param {string} xml @returns {Bookmark[]} */
function fromSafari(xml) {
    /** @type {Bookmark[]} */
    const out = [];
    const named = { BookmarksBar: "", BookmarksMenu: "", "com.apple.ReadingList": "Reading List" };
    const walk = (/** @type {any} */ node, /** @type {string[]} */ path) => {
        for (const c of (node && node.Children) || []) {
            if (c.WebBookmarkType === "WebBookmarkTypeLeaf") {
                const url = String(c.URLString || "");
                if (opens(url)) out.push({ title: String((c.URIDictionary && c.URIDictionary.title) || url), url, folder: path.join(" / ") });
            } else if (c.WebBookmarkType === "WebBookmarkTypeList") {
                const title = c.Title in named ? named[c.Title] : String(c.Title || "");
                walk(c, title ? [...path, title] : path);
            }
        }
    };
    walk(plist(xml), []);
    return out;
}

/** The ones whose title, address or folder has every word, the best title first. @template {Bookmark} T @param {T[]} all @param {string} query @param {number} most @returns {T[]} */
function search(all, query, most) {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return all.slice(0, most);
    /** @type {{ b: T, score: number, at: number }[]} */
    const found = [];
    for (let i = 0; i < all.length; i += 1) {
        const b = all[i];
        const title = b.title.toLowerCase();
        const rest = `${b.url}\n${b.folder}`.toLowerCase();
        let score = 0;
        let has = true;
        for (const w of words) {
            const at = title.indexOf(w);
            if (at < 0 && !rest.includes(w)) { has = false; break; }
            score += at === 0 ? 0 : at > 0 && !/[a-z0-9]/.test(title[at - 1]) ? 1 : at > 0 ? 2 : 3;
        }
        if (has) found.push({ b, score, at: i });
    }
    return found.sort((x, y) => x.score - y.score || x.at - y.at).slice(0, most).map((f) => f.b);
}

module.exports = { FIREFOX, fromChromium, fromArdia, fromFirefox, fromSafari, plist, rows, search };
