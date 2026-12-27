// Snippets to and from files: Raycast's JSON (manual.raycast.com/snippets), Espanso's match files
// and plain text files. Pure: text in, snippets out.

/** @typedef {{ name: string, text: string, keyword: string, tags: string[], formatted?: boolean }} Given `formatted` is Blood Type's own: the text is Markdown. */
/** @typedef {{ found: Given[], left: number }} Reading `left` counts what can't be a snippet here. */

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

/** @param {any} name @param {any} text @param {any} keyword @param {any} [tagged] @returns {Given} */
function given(name, text, keyword, tagged) {
    const word = String(keyword || "").trim();
    return {
        name: String(name || "").trim() || String(text).trim().split("\n")[0].slice(0, 40),
        text: String(text),
        // The host's limits: one word of at most 64 characters.
        keyword: /\s/.test(word) || word.length > 64 ? "" : word,
        tags: tags(Array.isArray(tagged) ? tagged : []),
    };
}

/** Raycast's export: a list of `{ name, text, keyword }`. @param {string} json @returns {Reading} */
function fromJson(json) {
    let all;
    try { all = JSON.parse(json); } catch { throw new Error("it isn't valid JSON"); }
    if (!Array.isArray(all)) throw new Error("it isn't a list of snippets");
    const good = all.filter((x) => x && typeof x === "object" && typeof x.text === "string" && x.text.trim());
    return { found: good.map((x) => ({ ...given(x.name, x.text, x.keyword, x.tags), ...(x.formatted === true ? { formatted: true } : {}) })), left: all.length - good.length };
}

/** @param {Given[]} all */
function toJson(all) {
    return `${JSON.stringify(all.map((s) => ({ name: s.name, text: s.text, ...(s.keyword ? { keyword: s.keyword } : {}), ...(s.tags.length ? { tags: s.tags } : {}), ...(s.formatted ? { formatted: true } : {}) })), null, 2)}\n`;
}

/** A one-line YAML value, or undefined for one this doesn't read. @param {string} raw @returns {string | undefined} */
function scalar(raw) {
    const v = raw.trim();
    if (v.startsWith('"')) {
        const m = /^("(?:[^"\\]|\\.)*")\s*(#.*)?$/.exec(v);
        try { return m ? JSON.parse(m[1]) : undefined; } catch { return undefined; }
    }
    if (v.startsWith("'")) {
        const m = /^'((?:[^']|'')*)'\s*(#.*)?$/.exec(v);
        return m ? m[1].replace(/''/g, "'") : undefined;
    }
    if (/^[[{&*!|>]/.test(v)) return undefined;
    return v.replace(/\s+#.*$/, "");
}

/** @param {string} line */
function indent(line) {
    return line.length - line.trimStart().length;
}

/** A value with the lines under it: a scalar, or a `|` or `>` block. @param {string} head @param {string[]} under */
function value(head, under) {
    const block = /^([|>])([+-]?)\s*(#.*)?$/.exec(head.trim());
    if (!block) return under.some((l) => l.trim()) ? undefined : scalar(head);
    const first = under.find((l) => l.trim());
    if (!first) return "";
    const lines = under.map((l) => l.slice(Math.min(indent(first), indent(l) || (l.trim() ? 0 : l.length))));
    const body = lines.join("\n").replace(/\n+$/, "");
    // The last line break is the block's own, and a snippet is better without it unless asked (`+`).
    const text = block[1] === ">" ? body.replace(/([^\n])\n(?=[^\n\s])/g, "$1 ") : body;
    return block[2] === "+" ? `${text}\n` : text;
}

/** A list written `[a, b]`, or a dash a line. @param {string} head @param {string[]} under @returns {string[]} */
function listOf(head, under) {
    const inline = /^\[(.*)\]\s*$/.exec(head.trim());
    const items = inline ? inline[1].match(/"(?:[^"\\]|\\.)*"|'(?:[^']|'')*'|[^,\s][^,]*/g) || [] : under.filter((l) => /^\s*-\s/.test(l)).map((l) => l.replace(/^\s*-\s+/, ""));
    return items.map(scalar).filter((x) => x !== undefined);
}

/** Espanso's match file: `matches:` with a `trigger` and a `replace` each. Matches with variables,
 * forms, pictures or patterns are left: a snippet can't do what they do. @param {string} yaml @returns {Reading} */
function fromEspanso(yaml) {
    const lines = yaml.replace(/\r\n/g, "\n").split("\n");
    const start = lines.findIndex((l) => /^matches:\s*(#.*)?$/.test(l));
    /** @type {string[][]} */
    const items = [];
    let dash = -1;
    for (const line of start < 0 ? [] : lines.slice(start + 1)) {
        const at = indent(line);
        const blank = !line.trim();
        if (!blank && at === 0 && !line.startsWith("-") && !line.startsWith("#")) break;
        if (dash < 0 && /^\s*-\s/.test(line)) dash = at;
        if (at === dash && /^\s*-\s/.test(line)) items.push([line.replace("-", " ")]);
        else if (items.length) items[items.length - 1].push(line);
    }
    /** @type {Reading} */
    const out = { found: [], left: 0 };
    for (const item of items) {
        const column = indent(item[0]);
        /** @type {Record<string, { head: string, under: string[] }>} */
        const keys = {};
        let last;
        for (const line of item) {
            const m = indent(line) === column ? /^\s*([a-z_]+):(?:\s+(.*))?$/.exec(line) : null;
            if (m) keys[m[1]] = last = { head: m[2] || "", under: [] };
            else if (last && !(indent(line) <= column && line.trim().startsWith("#"))) last.under.push(line);
        }
        const text = keys.replace && value(keys.replace.head, keys.replace.under);
        const triggers = keys.trigger ? [value(keys.trigger.head, keys.trigger.under)] : keys.triggers ? listOf(keys.triggers.head, keys.triggers.under) : [];
        if (!text || !triggers[0] || keys.vars || /\{\{.*\}\}/.test(text)) { out.left += 1; continue; }
        const label = keys.label ? value(keys.label.head, keys.label.under) : "";
        for (const t of triggers) if (t) out.found.push(given(label || t, text.replace("$|$", "{cursor}"), t));
    }
    if (!items.length) throw new Error("it has no Espanso matches");
    return out;
}

/** macOS's Text Replacements (System Settings, Keyboard) as `plutil` gives them: `replace` is typed,
 * `with` takes its place. One turned off is left. @param {string} json @returns {Reading} */
function fromReplacements(json) {
    const all = JSON.parse(json);
    const good = all.filter((/** @type {any} */ x) => x && typeof x.with === "string" && x.with.trim() && x.replace && String(x.on) !== "0");
    return { found: good.map((/** @type {any} */ x) => given(x.replace, x.with, x.replace)), left: all.length - good.length };
}

/** What a file holds, by its ending. @param {string} path @param {string} text @returns {Reading} */
function fromFile(path, text) {
    const file = path.slice(path.lastIndexOf("/") + 1);
    if (/\.json$/i.test(file)) return fromJson(text);
    if (/\.ya?ml$/i.test(file)) return fromEspanso(text);
    const body = text.replace(/\r\n/g, "\n").replace(/\n+$/, "");
    return body.trim() ? { found: [given(file.replace(/\.[^.]+$/, ""), body, "")], left: 0 } : { found: [], left: 1 };
}

/** What to do with `incoming`: `add` as it is, `same` is here already, and the keyword of each in
 * `taken` belongs to another snippet. @param {{ name: string, text: string, keyword: string }[]} here @param {Given[]} incoming */
function plan(here, incoming) {
    const key = (/** @type {{ name: string, text: string, keyword: string }} */ s) => JSON.stringify([s.name, s.text, s.keyword]);
    const known = new Set(here.map(key));
    const words = new Set(here.map((s) => s.keyword).filter(Boolean));
    /** @type {{ add: Given[], taken: Given[], same: number }} */
    const out = { add: [], taken: [], same: 0 };
    for (const s of incoming) {
        // One added earlier without its keyword is a duplicate too.
        if (known.has(key(s)) || (words.has(s.keyword) && known.has(key({ ...s, keyword: "" })))) { out.same += 1; continue; }
        known.add(key(s));
        if (s.keyword && words.has(s.keyword)) { out.taken.push(s); continue; }
        if (s.keyword) words.add(s.keyword);
        out.add.push(s);
    }
    return out;
}

module.exports = { tags, fromJson, toJson, fromEspanso, fromReplacements, fromFile, plan };
