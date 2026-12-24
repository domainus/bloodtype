// A formatted snippet: Markdown as HTML for apps that take formatting, and as plain text for the rest.
// Headings, bold, italic, struck and code text, links, lists, quotes and code blocks. Pure.

/** @typedef {{ html: string, text: string }} Both */

/** Stands where the caret goes until both forms are made. */
const CARET = "\uE000";

/** @param {string} s */
const safe = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
/** @param {Both[]} all @param {string} [by] @returns {Both} */
const joined = (all, by = "") => ({ html: all.map((b) => b.html).join(by ? "<br>" : ""), text: all.map((b) => b.text).join(by) });

const INLINE = /\\([\\`*_{}[\]()#+\-.!~<>|])|(`+)(.+?)\2(?!`)|\*\*(?=\S)(.+?)\*\*(?!\*)|~~(?=\S)(.+?)~~|\*(?=[^\s*])(.+?)\*|(?<![A-Za-z\d\u00c0-\uffff])_(?=\S)(.+?)_(?![A-Za-z\d\u00c0-\uffff])|\[([^\]]+)\]\(([^\s)]+)\)|https?:\/\/[^\s<>"\uE000]+/;

/** @param {string} line @returns {Both} */
function inline(line) {
    /** @type {Both[]} */
    const out = [];
    let rest = line;
    for (let m = INLINE.exec(rest); m; m = INLINE.exec(rest)) {
        const before = rest.slice(0, m.index);
        out.push({ html: safe(before), text: before });
        const wrap = (/** @type {string} */ tag, /** @type {string} */ inner) => { const b = inline(inner); return { html: `<${tag}>${b.html}</${tag}>`, text: b.text }; };
        if (m[1]) out.push({ html: safe(m[1]), text: m[1] });
        else if (m[3]) out.push({ html: `<code>${safe(m[3])}</code>`, text: m[3] });
        else if (m[4]) out.push(wrap("b", m[4]));
        else if (m[5]) out.push(wrap("s", m[5]));
        else if (m[6]) out.push(wrap("i", m[6]));
        else if (m[7]) out.push(wrap("i", m[7]));
        else if (m[8]) {
            const b = inline(m[8]);
            out.push(/^(https?|mailto|tel):/i.test(m[9]) ? { html: `<a href="${safe(m[9])}">${b.html}</a>`, text: b.text } : { html: safe(m[0]), text: m[0] });
        } else out.push({ html: `<a href="${safe(m[0])}">${safe(m[0])}</a>`, text: m[0] });
        rest = rest.slice(m.index + m[0].length);
    }
    out.push({ html: safe(rest), text: rest });
    return joined(out);
}

const ITEM = /^(\s*)(?:[-*+]|(\d+)[.)])\s+(.*)$/;

/** A list from its lines, deeper ones inside the item above. @param {string[]} lines @returns {Both} */
function list(lines) {
    const depth = (/** @type {string} */ l) => /^\s*/.exec(l)[0].length;
    const first = ITEM.exec(lines[0]);
    /** @type {Both[]} */
    const items = [];
    for (let i = 0; i < lines.length; ) {
        let end = i + 1;
        while (end < lines.length && depth(lines[end]) > depth(lines[0])) end++;
        const m = ITEM.exec(lines[i]);
        const own = inline(m[3]);
        const under = end > i + 1 ? list(lines.slice(i + 1, end)) : undefined;
        items.push({ html: `<li>${own.html}${under ? under.html : ""}</li>`, text: `${m[2] ? `${m[2]}.` : "•"} ${own.text}${under ? `\n${under.text.replace(/^/gm, "  ")}` : ""}` });
        i = end;
    }
    const tag = first[2] ? "ol" : "ul";
    const from = first[2] && first[2] !== "1" ? ` start="${first[2]}"` : "";
    return { html: `<${tag}${from}>${items.map((b) => b.html).join("")}</${tag}>`, text: items.map((b) => b.text).join("\n") };
}

/** @param {string[]} lines @returns {Both[]} */
function blocks(lines) {
    /** @type {Both[]} */
    const out = [];
    const kind = (/** @type {string} */ l) => (!l.trim() ? "blank" : /^```/.test(l) ? "code" : /^#{1,6}\s/.test(l) ? "heading" : /^>/.test(l) ? "quote" : ITEM.test(l) ? "list" : "text");
    for (let i = 0; i < lines.length; ) {
        const is = kind(lines[i]);
        let end = i + 1;
        if (is === "code") {
            while (end < lines.length && !/^```\s*$/.test(lines[end])) end++;
            const body = lines.slice(i + 1, end).join("\n");
            out.push({ html: `<pre><code>${safe(body)}</code></pre>`, text: body });
            end += 1;
        } else if (is !== "blank") {
            while (is !== "heading" && end < lines.length && kind(lines[end]) === is) end++;
            const part = lines.slice(i, end);
            if (is === "heading") {
                const m = /^(#+)\s+(.*)$/.exec(part[0]);
                const b = inline(m ? m[2] : "");
                const level = m ? m[1].length : 1;
                out.push({ html: `<h${level}>${b.html}</h${level}>`, text: b.text });
            } else if (is === "quote") {
                const inner = blocks(part.map((l) => l.replace(/^>\s?/, "")));
                out.push({ html: `<blockquote>${inner.map((b) => b.html).join("")}</blockquote>`, text: inner.map((b) => b.text).join("\n\n") });
            } else if (is === "list") out.push(list(part));
            else { const b = joined(part.map(inline), "\n"); out.push({ html: `<p>${b.html}</p>`, text: b.text }); }
        }
        i = end;
    }
    return out;
}

/** Both forms of Markdown `text`, and how many characters the caret, at `caret` in it, is from the plain text's end.
 * @param {string} text @param {number} [caret] @returns {Both & { cursor?: number }} */
function render(text, caret) {
    const clean = (/** @type {string} */ s) => s.split(CARET).join("");
    const marked = caret === undefined ? text : clean(text.slice(0, caret)) + CARET + clean(text.slice(caret));
    const parts = blocks(marked.replace(/\r\n/g, "\n").split("\n"));
    // A lone paragraph goes into the line it is pasted in.
    const html = parts.length === 1 && parts[0].html.startsWith("<p>") ? parts[0].html.slice(3, -4) : parts.map((b) => b.html).join("");
    const plain = parts.map((b) => b.text).join("\n\n");
    const at = plain.indexOf(CARET);
    const out = { html: `<meta charset="utf-8">${clean(html)}`, text: clean(plain) };
    return at < 0 ? out : { ...out, cursor: Array.from(plain.slice(at + 1)).length };
}

/** A value to put into a formatted snippet, so none of it is taken for Markdown. @param {string} value */
function escaped(value) {
    return value.replace(/[\\`*_[\]~<>]/g, "\\$&").replace(/^(\s*)([-+#]|\d+[.)])(?=\s)/gm, (_all, space, sign) => `${space}${sign.slice(0, -1)}\\${sign.slice(-1)}`);
}

module.exports = { render, escaped };
