// Placeholders in snippets, quicklinks and AI commands. The syntax is the one other launchers' snippets use, so a snippet copied
// over from one of them keeps working:
//
//   {clipboard}   {clipboard offset=1}   {selection} or {selectedText}   {uuid}   {cursor}
//   {calculator expression="12 * 7"}
//   {date}  {time}  {datetime}  {day}, each with format="yyyy-MM-dd" or locale="fr-FR", and offset="+3h -1d"
//   {argument} or {query}, with name="To", default="Hi", options="a, b, c"
//   {snippet:Name} or {snippet name="Name"}
//   {clipboard | trim | uppercase}: uppercase, lowercase, trim, percent-encode, json-stringify, raw
//
// Anything else in braces stays as it is written: an unknown name, parameter or modifier, a
// parameter given twice, a value that doesn't parse. An earlier copy, up to five back, comes from
// Clipboard History; with it off, nothing does.
//
// Expanding is pure. What it reads from outside is named in `needs`, `gather` reads that, and
// expanding again with the values fills it in.
//
// A text is compiled once into its pieces, and the pieces are kept by text: a keyword typed in
// another app then only has to fill them in.

const dates = require("./dates");

/** @typedef {{ name: string, options: string[] }} Asked An argument that still needs a value. */
/** @typedef {{ id?: string, name: string, keyword?: string, text: string }} Template */
/**
 * What expansion takes from outside. `values` holds what `needs` named (`clipboard:0`, `selection`,
 * `calculator:1+1`). `encode` fits each value into its surroundings (a link's percent signs), unless it
 * has `| raw`. `wrap` puts each value read from outside in what it has to stand in, whatever its modifiers.
 * @typedef {{ now: Date, values: Record<string, string>, encode?: (value: string) => string,
 *   wrap?: (key: string, value: string) => string }} Context
 */
/**
 * @typedef {object} Expansion
 * @property {string} text
 * @property {number | undefined} cursor How many characters before the end the caret goes.
 * @property {Asked[]} missing
 * @property {string[]} needs
 * @property {number | undefined} at The same place as an index.
 */
/** @typedef {(value: string) => string} Modifier */
/**
 * @typedef {{ kind: "read", key: string, source: string, modifiers: Modifier[] }
 *   | { kind: "uuid", modifiers: Modifier[] }
 *   | { kind: "date", style: import("./dates").Style, format?: string, locale?: string, shifts: import("./dates").Shift[], modifiers: Modifier[] }
 *   | { kind: "argument", name: string, options: string[], fallback?: string, source: string, modifiers: Modifier[] }
 *   | { kind: "snippet", key: string, source: string }
 *   | { kind: "cursor" }} Placeholder
 */
/** @typedef {string | Placeholder} Piece Text to keep, or something to fill in. */
/** @typedef {Record<string, string>} Params */

/** What an argument without a name is called. */
const DEFAULT_ARGUMENT = "Argument";
/** How deep snippets may hold snippets. */
const MAX_DEPTH = 5;

/** @type {Map<string, Modifier>} */
const MODIFIERS = new Map([
    ["uppercase", (v) => v.toUpperCase()],
    ["lowercase", (v) => v.toLowerCase()],
    ["trim", (v) => v.trim()],
    ["percent-encode", (v) => encodeURIComponent(v).replace(/[!'()*]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`)],
    ["json-stringify", (v) => JSON.stringify(v).slice(1, -1)],
    ["raw", (v) => v],
]);
/** A value with one of these is already as it has to be. */
const AS_IS = [MODIFIERS.get("raw"), MODIFIERS.get("percent-encode")];

/** @param {import("./dates").Style} style @returns {(p: Params, modifiers: Modifier[]) => Placeholder | undefined} */
const date = (style) => (p, modifiers) => {
    const shifts = p.offset === undefined ? [] : dates.parseShifts(p.offset);
    // A pattern is written in English, so it can't take a locale too.
    if (!shifts || p.format === "" || p.locale === "" || (p.format && p.locale)) return undefined;
    return { kind: "date", style, format: p.format, locale: p.locale, shifts, modifiers };
};

/** @type {(p: Params, modifiers: Modifier[], source: string) => Placeholder | undefined} */
function argument(p, modifiers, source) {
    const name = p.name === undefined ? DEFAULT_ARGUMENT : p.name.trim();
    const options = (p.options ?? "").split(",").map((o) => o.trim()).filter(Boolean);
    if (!name || (p.options !== undefined && !options.length)) return undefined;
    return { kind: "argument", name, options, fallback: p.default, source, modifiers };
}

/** @type {(p: Params, modifiers: Modifier[], source: string) => Placeholder} */
const selection = (_, modifiers, source) => ({ kind: "read", key: "selection", source, modifiers });

/** @type {(p: Params, modifiers: Modifier[], source: string) => Placeholder | undefined} */
const clipboard = (p, modifiers, source) => (/^[0-5]$/.test(p.offset ?? "0") ? { kind: "read", key: `clipboard:${p.offset ?? 0}`, source, modifiers } : undefined);

/** @type {(p: Params, modifiers: Modifier[], source: string) => Placeholder | undefined} */
const calculator = (p, modifiers, source) => ((p.expression ?? "").trim() ? { kind: "read", key: `calculator:${p.expression.trim()}`, source, modifiers } : undefined);

/**
 * What may stand first in the braces: the parameters it takes, and what they make of it.
 * @type {Map<string, { takes: string[], make: (p: Params, modifiers: Modifier[], source: string) => Placeholder | undefined }>}
 */
const NAMES = new Map([
    ["clipboard", { takes: ["offset"], make: clipboard }],
    ["calculator", { takes: ["expression"], make: calculator }],
    ["selection", { takes: [], make: selection }],
    ["selectedtext", { takes: [], make: selection }],
    ["uuid", { takes: [], make: (_, modifiers) => ({ kind: "uuid", modifiers }) }],
    ["date", { takes: ["format", "locale", "offset"], make: date("date") }],
    ["time", { takes: ["format", "locale", "offset"], make: date("time") }],
    ["datetime", { takes: ["format", "locale", "offset"], make: date("datetime") }],
    ["day", { takes: ["format", "locale", "offset"], make: date("day") }],
    ["argument", { takes: ["name", "default", "options"], make: argument }],
    ["query", { takes: ["name", "default", "options"], make: argument }],
    ["cursor", { takes: [], make: (_, modifiers) => (modifiers.length ? undefined : { kind: "cursor" }) }],
    [
        "snippet",
        {
            takes: ["name"],
            make: (p, modifiers, source) => (modifiers.length || !(p.name ?? "").trim() ? undefined : { kind: "snippet", key: p.name.trim(), source }),
        },
    ],
]);

const HEAD = /\s*([A-Za-z]+)/y;
const REFERENCE = /^\s*snippet:([^|]*)$/;
// name=value, the value in straight or curly quotes, or bare up to the next name=.
const PARAM = /\s+([a-z]+)\s*=\s*(?:"((?:[^"\\]|\\["\\nrt])*)"|“((?:[^”\\]|\\["\\nrt])*)”|([^\s"“”|]+(?:\s+(?![a-z]+\s*=)[^\s"“”|]+)*))/y;
const PIPE = /\s*\|\s*([a-z-]+)/y;
const REST = /\s*$/y;
/** @type {Record<string, string>} */
const ESCAPES = { n: "\n", r: "\r", t: "\t" };

/** @param {RegExp} pattern @param {string} text @param {number} at */
function matchAt(pattern, text, at) {
    pattern.lastIndex = at;
    return pattern.exec(text);
}

/**
 * The placeholder that `body`, the text between two braces, spells.
 * @param {string} body
 * @param {string} source `body` with its braces, for when it can't be filled in.
 * @returns {Placeholder | undefined}
 */
function placeholder(body, source) {
    const reference = REFERENCE.exec(body);
    if (reference) return reference[1].trim() ? { kind: "snippet", key: reference[1].trim(), source } : undefined;
    const head = matchAt(HEAD, body, 0);
    const spec = head && NAMES.get(head[1].toLowerCase());
    if (!head || !spec) return undefined;

    let at = head[0].length;
    /** @type {Params} */
    const params = {};
    for (let m = matchAt(PARAM, body, at); m; m = matchAt(PARAM, body, at)) {
        if (!spec.takes.includes(m[1]) || params[m[1]] !== undefined) return undefined;
        const quoted = m[2] ?? m[3];
        params[m[1]] = quoted === undefined ? m[4] : quoted.replace(/\\(.)/g, (_, c) => ESCAPES[c] ?? c);
        at += m[0].length;
    }
    /** @type {Modifier[]} */
    const modifiers = [];
    for (let m = matchAt(PIPE, body, at); m; m = matchAt(PIPE, body, at)) {
        const modifier = MODIFIERS.get(m[1]);
        if (!modifier) return undefined;
        modifiers.push(modifier);
        at += m[0].length;
    }
    return matchAt(REST, body, at) ? spec.make(params, modifiers, source) : undefined;
}

/** @param {string} text @returns {Piece[]} */
function compile(text) {
    /** @type {Piece[]} */
    const pieces = [];
    let kept = 0;
    for (let open = text.indexOf("{"); open >= 0; open = text.indexOf("{", open)) {
        const close = text.indexOf("}", open);
        if (close < 0) break;
        const found = placeholder(text.slice(open + 1, close), text.slice(open, close + 1));
        if (!found) {
            open += 1;
            continue;
        }
        if (open > kept) pieces.push(text.slice(kept, open));
        pieces.push(found);
        open = kept = close + 1;
    }
    if (kept < text.length) pieces.push(text.slice(kept));
    return pieces;
}

/** @type {Map<string, Piece[]>} */
const compiled = new Map();

/** @param {string} text */
function piecesOf(text) {
    let pieces = compiled.get(text);
    if (!pieces) {
        // Edited snippets leave their old text here, so now and then it starts over.
        if (compiled.size >= 1000) compiled.clear();
        compiled.set(text, (pieces = text.includes("{") ? compile(text) : [text]));
    }
    return pieces;
}

/** @param {string} text Whether anything in `text` would be filled in. */
function has(text) {
    return piecesOf(text).some((p) => typeof p !== "string");
}

function uuid() {
    let digits = "";
    for (let i = 0; i < 32; i++) {
        // Version 4: a fixed digit, and one whose top two bits are 10.
        digits += i === 12 ? "4" : (i === 16 ? 8 + Math.floor(Math.random() * 4) : Math.floor(Math.random() * 16)).toString(16);
    }
    return digits.toUpperCase().replace(/^(.{8})(.{4})(.{4})(.{4})/, "$1-$2-$3-$4-");
}

/** @type {RegExp | undefined} */
let character;

/** @param {string} text How many characters it is, as a person counts them and the arrow keys step. */
function characters(text) {
    // Nothing below U+0300 joins to what's before it, but for a line break's second half.
    if (!/[\r\u0300-\uffff]/.test(text)) return text.length;
    // A line break, a flag, an emoji with all it is joined to, a Korean syllable, or anything with
    // the marks that sit on it. Made when it's first needed, as it is slow to make.
    character ??=
        /\r\n|\p{Regional_Indicator}{2}|\p{Extended_Pictographic}[\p{M}\u{1f3fb}-\u{1f3ff}\u{e0020}-\u{e007f}]*(?:\u200d\p{Extended_Pictographic}[\p{M}\u{1f3fb}-\u{1f3ff}\u{e0020}-\u{e007f}]*)*\u200d?|[\u1100-\u115f]+[\u1160-\u11a7]*[\u11a8-\u11ff]*\p{M}*|[^][\p{M}\u200d]*/gu;
    return text.match(character)?.length ?? 0;
}

/** @param {string} name */
const folded = (name) => name.trim().toLowerCase();

/** The snippet called `key`: by name first, else by keyword. @param {Template[]} snippets @param {string} key */
function named(snippets, key) {
    const wanted = folded(key);
    return snippets.find((s) => folded(s.name) === wanted) ?? snippets.find((s) => folded(s.keyword ?? "") === wanted);
}

/**
 * `snippet` with everything filled in. An argument with no value in `args` and no default is
 * `missing`, and stays in the text as written.
 * @param {Template} snippet
 * @param {Template[]} snippets Those it may refer to.
 * @param {Context} context
 * @param {Record<string, string>} [args] By name.
 * @returns {Expansion}
 */
function expand(snippet, snippets, context, args = {}) {
    /** @type {Asked[]} */
    const missing = [];
    let text = "";
    /** Where in `text` the caret goes: the first `{cursor}`. */
    let caret = -1;
    /** @type {Set<string>} */
    const needs = new Set();

    /** @param {Exclude<Placeholder, { kind: "cursor" | "snippet" }>} p @returns {string | undefined} Undefined leaves it as written. */
    const valueOf = (p) => {
        if (p.kind === "uuid") return uuid();
        if (p.kind === "date") {
            const at = p.shifts.length ? dates.shifted(context.now, p.shifts) : context.now;
            return p.format ? dates.formatPattern(p.format, at) : dates.styled(p.style, at, p.locale);
        }
        if (p.kind === "read") {
            needs.add(p.key);
            // A sum the calculator can't do stays as written.
            return context.values[p.key] ?? (p.key.startsWith("calculator:") ? undefined : "");
        }
        const given = Object.hasOwn(args, p.name) ? args[p.name] : p.fallback;
        if (given === undefined && !missing.some((m) => m.name === p.name)) missing.push({ name: p.name, options: p.options });
        return given;
    };

    /** @param {Exclude<Placeholder, { kind: "cursor" | "snippet" }>} p */
    const filled = (p) => {
        const value = valueOf(p);
        if (value === undefined) return /** @type {{ source: string }} */ (p).source;
        const shaped = p.modifiers.reduce((v, modify) => modify(v), value);
        if (p.kind === "read" && context.wrap) return context.wrap(p.key, shaped);
        return context.encode && !p.modifiers.some((m) => AS_IS.includes(m)) ? context.encode(shaped) : shaped;
    };

    /** @param {Template} s @param {Template[]} within The snippets this one is inside of. */
    const fill = (s, within) => {
        for (const p of piecesOf(s.text)) {
            if (typeof p === "string") {
                text += p;
                continue;
            }
            if (p.kind === "cursor") {
                if (caret < 0) caret = text.length;
                continue;
            }
            if (p.kind === "snippet") {
                const inner = named(snippets, p.key);
                if (!inner || within.length >= MAX_DEPTH || [s, ...within].some((w) => w === inner || (w.id && w.id === inner.id))) text += p.source;
                else fill(inner, [...within, s]);
                continue;
            }
            text += filled(p);
        }
    };
    fill(snippet, []);
    return { text, cursor: caret < 0 ? undefined : characters(text.slice(caret)), missing, needs: [...needs], at: caret < 0 ? undefined : caret };
}

/** Reads what an expansion `needs`. What can't be read is empty.
 * @param {string[]} needs @param {{ Clipboard: ClipboardService, Selection: SelectionService, BloodType: BloodTypeService }} from
 * @returns {Promise<Record<string, string>>} */
async function gather(needs, { Clipboard, Selection, BloodType }) {
    /** @type {Record<string, string>} */
    const values = {};
    await Promise.all(needs.map(async (key) => {
        const what = key.slice(key.indexOf(":") + 1);
        try {
            if (key === "selection") values[key] = await Selection.Get();
            else if (key.startsWith("clipboard:")) values[key] = await (what === "0" ? Clipboard.ReadText() : Clipboard.ReadText({ offset: Number(what) }));
            else {
                const { copy, answer } = await BloodType.Run("calc", { query: what });
                if (copy || answer) values[key] = copy || answer;
            }
        } catch (_e) {
            // Left out of `values`.
        }
    }));
    return values;
}

/** What `text` asks for, in order, each name once. @param {string} text */
function asks(text) {
    /** @type {{ name: string, options: string[], fallback: string | undefined }[]} */
    const all = [];
    for (const p of piecesOf(text)) if (typeof p !== "string" && p.kind === "argument" && !all.some((a) => a.name === p.name)) all.push({ name: p.name, options: p.options, fallback: p.fallback });
    return all;
}

/** `text` with `x` for every placeholder. @param {string} text @param {string} x */
const blanked = (text, x) => piecesOf(text).map((p) => (typeof p === "string" ? p : x)).join("");

/**
 * A snippet beside the list: its text, and what there is to know about it.
 * @param {{ keyword: string, text: string }} s
 */
function preview(s) {
    const facts = [s.keyword ? `Type ${s.keyword} anywhere to expand it` : "No keyword", `${s.text.length} characters`];
    if (has(s.text)) facts.push("Has placeholders");
    // A fence in the text would end the one around it, so it is moved in by a space.
    return ["```", s.text.replaceAll("\n```", "\n ```"), "```", "", facts.join(" · ")].join("\n");
}

module.exports = { DEFAULT_ARGUMENT, has, expand, gather, asks, blanked, preview, formatPattern: dates.formatPattern };
