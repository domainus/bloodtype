// Copied HTML as Markdown: headings, bold, italic, struck and code text, links, pictures on the web,
// lists, quotes and tables. Anything else keeps its text. Pure.

/** @typedef {{ open: string, close: string, on: boolean }} Mark `on` once its opening is written. */
/** @typedef {{ name: string, end?: () => void }} Element an open tag, and what closing it does */

const VOID = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);
const SILENT = new Set(["head", "style", "script", "title", "template", "noscript", "svg"]);
const BLOCK = new Set(["p", "div", "section", "article", "header", "footer", "main", "aside", "figure", "figcaption", "address", "dl", "dt", "dd", "form"]);
/** @type {Record<string, string>} */
const NAMED = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " ", ndash: "–", mdash: "—", hellip: "…", lsquo: "‘", rsquo: "’", ldquo: "“", rdquo: "”", bull: "•", copy: "©", reg: "®", trade: "™", euro: "€", times: "×", middot: "·" };

/** @param {string} s */
function decode(s) {
    return s.replace(/&(#\d{1,7}|#x[0-9a-f]{1,6}|[a-z]{2,8});/gi, (all, /** @type {string} */ name) => {
        if (name[0] !== "#") return NAMED[name] ?? all;
        const code = /^#x/i.test(name) ? parseInt(name.slice(2), 16) : Number(name.slice(1));
        return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : "";
    });
}

/** Where the tag starting at `at` ends (after its `>`), or -1. @param {string} html @param {number} at */
function tagEnd(html, at) {
    let quote = "";
    for (let i = at + 1; i < html.length; i++) {
        const c = html[i];
        if (quote) quote = c === quote ? "" : quote;
        else if (c === ">") return i + 1;
        else if ((c === '"' || c === "'") && html[i - 1] === "=") quote = c;
    }
    return -1;
}

/** @param {string} tag @param {string} name */
function attribute(tag, name) {
    const m = new RegExp(`\\s${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, "i").exec(tag);
    return m ? decode(m[1] ?? m[2] ?? m[3]).trim() : "";
}

/** Text that Markdown would otherwise read as its own signs. (`\p{L}` is a hundred times slower here.) @param {string} text */
function escaped(text) {
    return text.replace(/[\\`*[\]]|<(?=[a-z/!])|(?<![a-z\d\u00c0-\uffff])_|_(?![a-z\d\u00c0-\uffff])/gi, "\\$&");
}

/** @param {string} html @returns {string} */
function toMarkdown(html) {
    /** The finished lines, and the one being written. @type {string[]} */
    const lines = [];
    let out = "";
    /** Line breaks owed before the next text. */
    let owed = 0;
    let space = false;
    let quotes = 0;
    /** How deep in quotes the last line was. */
    let quoted = 0;
    /** What the lines of each open list item start with. @type {string[]} */
    const indents = [];
    let bullet = "";
    /** @type {{ next: number }[]} */
    const lists = [];
    /** @type {Mark[]} */
    const marks = [];
    /** @type {Element[]} */
    const open = [];
    let cell = 0;
    let row = 0;
    let cells = 0;
    /** Text of a `pre` or `code` element, kept as it is. @type {string | undefined} */
    let verbatim;

    const fence = (/** @type {string} */ body, /** @type {number} */ least) => "`".repeat(Math.max(least, ...(body.match(/`+/g) || []).map((m) => m.length + 1)));
    const breakLine = (/** @type {number} */ n) => {
        if (cell) space = true;
        else if (!bullet) owed = Math.max(owed, n);
    };
    const start = () => "> ".repeat(quotes) + indents.join("");
    /** @param {string} text */
    const raw = (text) => {
        if (owed || !out) {
            for (const m of marks) if (m.on) { out = out.trimEnd() + m.close; m.on = false; }
            // Two spaces keep a line break that isn't a paragraph's.
            if (out) lines.push(out.trimEnd() + (owed === 1 && !bullet && !text.startsWith("|") ? "  " : ""));
            if (out && owed > 1) lines.push("> ".repeat(Math.min(quotes, quoted)).trimEnd());
            // The item's own first line has its bullet where the others are indented.
            out = bullet ? "> ".repeat(quotes) + indents.slice(0, -1).join("") + bullet : start();
            quoted = quotes;
            bullet = "";
            owed = 0;
            space = false;
        }
        if (space) out += " ";
        space = false;
        for (const m of marks) if (!m.on) { out += m.open; m.on = true; }
        out += text;
    };
    /** @param {string} text */
    const write = (text) => {
        const flat = text.replace(/[\s\u00a0]+/g, " ");
        const words = flat.trim();
        if (flat.startsWith(" ") && out && !owed) space = true;
        if (!words) return;
        let said = escaped(words);
        if (owed || !out) said = said.replace(/^(#{1,6}|[-+>])(?=\s|$)/, "\\$1").replace(/^(\d+)([.)])(?=\s|$)/, "$1\\$2");
        raw(cell ? said.replace(/\|/g, "\\|") : said);
        space = flat.endsWith(" ");
    };
    /** @param {string} name @param {string} before @param {string} [after] @returns {Element} */
    const mark = (name, before, after = before) => {
        if (marks.some((m) => m.open === before)) return { name };
        const m = { open: before, close: after, on: false };
        marks.push(m);
        return { name, end: () => { marks.splice(marks.indexOf(m), 1); if (m.on) out += m.close; } };
    };
    /** @param {string} name */
    const close = (name) => {
        const at = open.map((e) => e.name).lastIndexOf(name);
        if (at < 0) return;
        for (const e of open.splice(at).reverse()) if (e.end) e.end();
    };

    /** Closes an open `name`, unless a newer `within` is around what comes. @param {string} name @param {RegExp} within */
    const closeIn = (name, within) => {
        for (let i = open.length - 1; i >= 0 && !within.test(open[i].name); i--) if (open[i].name === name) return close(name);
    };

    /** @param {string} name @param {string} tag @returns {Element} */
    const enter = (name, tag) => {
        const style = attribute(tag, "style");
        const heading = /^h([1-6])$/.exec(name);
        if (heading) {
            breakLine(2);
            if (!cell) { raw(""); out += `${"#".repeat(Number(heading[1]))} `; }
            return { name, end: () => breakLine(2) };
        }
        if (/^(b|strong)$/.test(name)) return /font-weight:\s*(normal|400)/.test(style) ? { name } : mark(name, "**");
        if (/^(i|em)$/.test(name)) return mark(name, "*");
        if (/^(s|del|strike)$/.test(name)) return mark(name, "~~");
        if (name === "span") {
            if (/font-weight:\s*(bold|[6-9]00)/.test(style)) return mark(name, "**");
            return /font-style:\s*italic/.test(style) ? mark(name, "*") : { name };
        }
        if (name === "code" && verbatim === undefined) {
            verbatim = "";
            return { name, end: () => {
                const body = (verbatim || "").replace(/\s+/g, " ").trim();
                verbatim = undefined;
                if (!body) return;
                const by = fence(body, 1);
                const pad = body.startsWith("`") || body.endsWith("`") ? " " : "";
                raw(by + pad + (cell ? body.replace(/\|/g, "\\|") : body) + pad + by);
            } };
        }
        if (name === "a") {
            const to = attribute(tag, "href");
            return /^(https?|mailto|tel):/i.test(to) ? mark(name, "[", `](${/[\s()]/.test(to) ? `<${to.replace(/[<>\s]/g, (c) => encodeURIComponent(c))}>` : to})`) : { name };
        }
        if (name === "pre") {
            breakLine(2);
            verbatim = "";
            return { name, end: () => {
                const body = (verbatim || "").replace(/^\n/, "").trimEnd();
                verbatim = undefined;
                if (!body) return;
                const by = fence(body, 3);
                raw([by, ...[...body.split("\n"), by].map((l) => start() + l)].join("\n"));
                breakLine(2);
            } };
        }
        if (name === "blockquote") { breakLine(2); quotes += 1; return { name, end: () => { quotes -= 1; breakLine(2); } }; }
        if (name === "ul" || name === "ol") {
            breakLine(lists.length ? 1 : 2);
            lists.push({ next: name === "ol" ? Number(attribute(tag, "start")) || 1 : 0 });
            return { name, end: () => { lists.pop(); bullet = ""; breakLine(lists.length ? 1 : 2); } };
        }
        if (name === "li") {
            const list = lists[lists.length - 1];
            breakLine(1);
            bullet = list && list.next ? `${list.next++}. ` : "- ";
            indents.push(" ".repeat(bullet.length));
            return { name, end: () => { indents.pop(); bullet = ""; breakLine(1); } };
        }
        if (name === "table") { breakLine(2); row = 0; return { name, end: () => breakLine(2) }; }
        if (name === "tr" && !cell) {
            breakLine(1);
            cells = 0;
            return { name, end: () => {
                if (!cells) return;
                out += " |";
                if (row++ === 0) { breakLine(1); raw(`|${" --- |".repeat(cells)}`); }
                breakLine(1);
            } };
        }
        if (name === "td" || name === "th") {
            if (!cell) { raw(cells++ ? " |" : "|"); space = true; }
            cell += 1;
            return { name, end: () => { cell -= 1; space = false; } };
        }
        if (BLOCK.has(name)) { const gap = name === "p" ? 2 : 1; breakLine(gap); return { name, end: () => breakLine(gap) }; }
        return { name };
    };

    /** @param {string} text */
    const say = (text) => { if (verbatim === undefined) write(text); else verbatim += text; };

    let at = 0;
    while (at < html.length) {
        const tagAt = html.indexOf("<", at);
        const text = html.slice(at, tagAt < 0 ? undefined : tagAt);
        if (text) say(decode(text));
        if (tagAt < 0) break;
        if (html.startsWith("<!--", tagAt)) { const end = html.indexOf("-->", tagAt); at = end < 0 ? html.length : end + 3; continue; }
        const end = /[a-z/!?]/i.test(html[tagAt + 1] || "") ? tagEnd(html, tagAt) : -1;
        if (end < 0) {
            // A tag cut off at the end is dropped; any other `<` is text.
            if (/[a-z/!?]/i.test(html[tagAt + 1] || "")) break;
            say("<");
            at = tagAt + 1;
            continue;
        }
        const tag = html.slice(tagAt, end);
        at = end;
        const m = /^<(\/?)([a-z][a-z0-9]*)/i.exec(tag);
        if (!m) continue;
        const name = m[2].toLowerCase();
        if (m[1]) { close(name); continue; }
        if (SILENT.has(name) && !tag.endsWith("/>")) {
            const shut = html.slice(at).search(new RegExp(`</${name}\\s*>`, "i"));
            if (shut < 0 && name !== "head") break;
            if (shut >= 0) at += shut;
        } else if (name === "br") verbatim === undefined ? breakLine(1) : say("\n");
        else if (name === "hr") { breakLine(2); raw("---"); breakLine(2); }
        else if (name === "img") {
            const src = attribute(tag, "src");
            if (/^https?:/i.test(src)) raw(`![${escaped(attribute(tag, "alt"))}](${src.replace(/[\s()]/g, encodeURIComponent)})`);
        } else if (!VOID.has(name)) {
            // What HTML lets a writer leave open.
            if (name === "li") closeIn("li", /^[uo]l$/);
            if (name === "p" && open.length && open[open.length - 1].name === "p") close("p");
            if (/^t[rdh]$/.test(name)) for (const cellName of ["td", "th"]) closeIn(cellName, /^table$/);
            if (name === "tr") closeIn("tr", /^table$/);
            open.push(enter(name, tag));
        }
    }
    for (const e of open.reverse()) if (e.end) e.end();
    return [...lines, out].join("\n").trim();
}

module.exports = { toMarkdown };
