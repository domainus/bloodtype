// What a tool answered, as something to look at: a list when it gave things with names, Markdown when
// it gave text, and JSON otherwise.

const { words, shown } = require("./schema");

const NAMES = ["title", "name", "subject", "summary", "identifier", "full_name", "path", "id"];
const LINKS = ["url", "html_url", "webUrl", "web_url", "link", "permalink", "href"];
const STATES = ["status", "state", "stateName", "priority"];

/** @param {any} v */
const isRecord = (v) => !!v && typeof v === "object" && !Array.isArray(v);

/** The first of `keys` that `row` has as text or a number, or as a thing with a name. @param {any} row @param {string[]} keys */
function pick(row, keys) {
    for (const k of keys) {
        const v = isRecord(row[k]) ? row[k].name : row[k];
        if ((typeof v === "string" && v) || typeof v === "number") return { key: k, text: String(v) };
    }
    return undefined;
}

/** The records in `value`: itself, or the one list of them it holds (`{ issues: […], cursor }`). @param {any} value @returns {any[] | undefined} */
function records(value) {
    const lists = Array.isArray(value) ? [value] : isRecord(value) ? Object.values(value).filter((v) => Array.isArray(v)) : [];
    if (lists.length !== 1 || !lists[0].length) return undefined;
    return lists[0].every((/** @type {any} */ r) => isRecord(r) && pick(r, NAMES)) ? lists[0] : undefined;
}

/** @param {any} value */
function json(value) {
    return "```json\n" + JSON.stringify(value, null, 2) + "\n```";
}

/** The answer as text to copy. @param {any} value */
function text(value) {
    return typeof value === "string" ? value : JSON.stringify(value, null, 2);
}

/** @param {any} value */
function markdown(value) {
    if (value === null || value === undefined || value === "") return "Done. The tool had nothing to say.";
    return typeof value === "string" ? value : json(value);
}

/** One record's row. @param {any} r @param {number} i @returns {ViewItem} */
function row(r, i) {
    const name = pick(r, NAMES) || { key: "", text: "" };
    const id = pick(r, ["identifier", "number", "key", "id"].filter((k) => k !== name.key));
    const state = pick(r, STATES);
    const link = LINKS.map((k) => r[k]).find((v) => typeof v === "string" && /^https?:/.test(v));
    const flat = Object.entries(r).filter(([k, v]) => k !== name.key && v !== null && v !== "" && (!isRecord(v) || v.name) && !Array.isArray(v) && String(v).length < 80);
    const long = Object.entries(r).filter(([, v]) => typeof v === "string" && v.length >= 80);
    return {
        id: String(i),
        title: name.text,
        icon: { symbol: "circle-dot" },
        subtitle: id && id.text.length < 16 ? id.text : undefined,
        accessories: state ? [{ tag: state.text }] : [],
        detail: long.length ? long.map(([, v]) => v).join("\n\n") : `### ${name.text}`,
        metadata: flat.map(([k, v]) => (typeof v === "string" && /^https?:/.test(v) ? { type: "link", title: words(k), url: v } : { title: words(k), text: shown(isRecord(v) ? v.name : v) })),
        actions: [
            ...(link ? [{ kind: /** @type {const} */ ("OpenInBrowser"), title: "Open in Browser", target: link }] : []),
            { kind: "Copy", title: "Copy as JSON", content: JSON.stringify(r, null, 2) },
        ],
    };
}

module.exports = { records, markdown, text, row };
