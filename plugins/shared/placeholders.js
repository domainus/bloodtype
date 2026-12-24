// Placeholders in snippets and quicklinks, ported from Tinycast's template engine
// (`Tinycast/Features/Snippets/Model/SnippetTemplateEngine.swift`, documented in
// `docs/features/snippets.md` § Template tokens), so one copied over from Tinycast or
// Raycast keeps working:
//
//   {clipboard}  {clipboard offset=1}*   {calculator expression="12 * 7"}   {selection} / {selectedText}   {uuid}
//   {date}  {time}  {datetime}  {day}, each with format="yyyy-MM-dd", locale="fr-FR", offset="+3h -1d"
//   {argument} / {query}, {argument name="To" default="Hi" options="a, b, c"}
//   {snippet:Name} / {snippet name="Name"}   {cursor}
//   modifiers on any value: {clipboard | trim | uppercase}: uppercase, lowercase, trim,
//   percent-encode, json-stringify, raw
//
// A token that doesn't parse (an unknown name or modifier, a repeated or unknown parameter, an
// unclosed quote) stays in the text exactly as written, as Tinycast leaves it.
//
// * An earlier copy, up to five back, comes from Clipboard History; with it off, nothing does.
//
// Expanding is pure. What it reads from outside is named in `needs`, `gather` reads that, and
// expanding again with the values fills it in.

/** @typedef {"uppercase" | "lowercase" | "trim" | "percent-encode" | "json-stringify" | "raw"} Modifier */
/** @typedef {{ unit: "m" | "h" | "d" | "M" | "y", value: number }} Offset */
/** @typedef {{ name: string, options: string[], fallback: string | undefined }} ArgumentToken */
/**
 * @typedef {{ kind: "literal", text: string }
 *   | { kind: "read", key: string, source: string, modifiers: Modifier[] }
 *   | { kind: "uuid", modifiers: Modifier[] }
 *   | { kind: "date", what: "date" | "time" | "datetime" | "day", offsets: Offset[], format?: string, locale?: string, modifiers: Modifier[] }
 *   | { kind: "argument", token: ArgumentToken, source: string, modifiers: Modifier[] }
 *   | { kind: "cursor" }
 *   | { kind: "snippet", key: string, source: string }} Segment
 */
/** @typedef {{ id: string, name: string, keyword: string, text: string }} SnippetLike */
/**
 * What expansion takes from outside. `values` holds what `needs` named (`clipboard:0`, `selection`,
 * `calculator:1+1`). `encode` fits each value into its surroundings (a link's percent signs), unless it
 * has `| raw`.
 * @typedef {{ now: Date, values: Record<string, string>, encode?: (value: string) => string,
 *   wrap?: (key: string, value: string) => string }} Context
 * `wrap` puts each value read from outside in what it has to stand in, whatever its modifiers.
 */
/**
 * @typedef {{ text: string, cursor: number | undefined, missing: { name: string, options: string[] }[],
 *   needs: string[], at: number | undefined }} Expansion
 * `cursor` counts characters from the end of `text` (where `{cursor}` was), or is undefined; `at` is
 * the same place as an index.
 */

const DEFAULT_ARGUMENT = "Argument";
const MAX_DEPTH = 5;
const MODIFIERS = ["uppercase", "lowercase", "trim", "percent-encode", "json-stringify", "raw"];

// MARK: - Parsing

/** Curly quotes count: a text editor's smart quotes write them. @param {string} c */
function closingQuote(c) {
    if (c === '"') return '"';
    if (c === "“") return "”";
    return undefined;
}

/** @param {string} c */
function isSpace(c) {
    return c === " " || c === "\t" || c === "\n" || c === "\r";
}

/**
 * The token body split on pipes outside quotes, each part trimmed; undefined when malformed.
 * @param {string} body
 */
function splitOnPipes(body) {
    /** @type {string[]} */
    const parts = [];
    let current = "";
    /** @type {string | undefined} */
    let quoteEnd;
    let escaped = false;
    for (const c of body) {
        if (escaped) escaped = false;
        else if (quoteEnd !== undefined) {
            if (c === "\\") escaped = true;
            else if (c === quoteEnd) quoteEnd = undefined;
        } else if (c === "|") {
            parts.push(current.trim());
            current = "";
            continue;
        } else quoteEnd = closingQuote(c);
        current += c;
    }
    if (quoteEnd !== undefined || escaped) return undefined;
    parts.push(current.trim());
    return parts.every((p) => p.length > 0) ? parts : undefined;
}

/** Whether `s` starts with `key=` (spaces allowed around `=`). @param {string} s */
function startsParameter(s) {
    return /^[^\s=]+\s*=/.test(s);
}

/**
 * `date offset="+1d"` → its command and parameters. A value is quoted or bare; a bare one runs to
 * the next `key=`, so `format=MMM d, yyyy` keeps its spaces.
 * @param {string} head
 * @returns {{ command: string, params: Record<string, string> } | undefined}
 */
function parseToken(head) {
    let rest = head.replace(/^\s+/, "");
    const cmd = /^[^\s=]+/.exec(rest);
    if (!cmd) return undefined;
    rest = rest.slice(cmd[0].length);
    /** @type {Record<string, string>} */
    const params = {};
    for (;;) {
        rest = rest.replace(/^\s+/, "");
        if (!rest) break;
        const key = /^[^\s=]+/.exec(rest);
        if (!key) return undefined;
        rest = rest.slice(key[0].length).replace(/^\s+/, "");
        if (rest[0] !== "=") return undefined;
        rest = rest.slice(1).replace(/^\s+/, "");
        let value = "";
        const close = rest ? closingQuote(rest[0]) : undefined;
        if (close !== undefined) {
            let i = 1;
            let done = false;
            while (i < rest.length) {
                const c = rest[i++];
                if (c === "\\") {
                    const e = rest[i++];
                    const map = { "\\": "\\", '"': '"', n: "\n", r: "\r", t: "\t" };
                    if (e === undefined || !(e in map)) return undefined;
                    value += map[/** @type {keyof typeof map} */ (e)];
                } else if (c === close) {
                    done = true;
                    break;
                } else value += c;
            }
            if (!done) return undefined;
            rest = rest.slice(i);
        } else {
            let i = 0;
            let end = 0;
            while (i < rest.length) {
                if (isSpace(rest[i])) {
                    let j = i;
                    while (j < rest.length && isSpace(rest[j])) j++;
                    if (startsParameter(rest.slice(j))) break;
                    i = j;
                } else end = ++i;
            }
            if (end === 0) return undefined;
            value = rest.slice(0, end);
            rest = rest.slice(end);
        }
        if (Object.prototype.hasOwnProperty.call(params, key[0])) return undefined;
        params[key[0]] = value;
    }
    return { command: cmd[0].toLowerCase(), params };
}

/** @param {Record<string, string>} params @param {string[]} allowed */
function hasOnly(params, allowed) {
    return Object.keys(params).every((k) => allowed.includes(k));
}

/** `"+2y -5M"` → offsets applied in written order. @param {string} raw @returns {Offset[] | undefined} */
function parseOffsets(raw) {
    const pieces = raw.split(/\s+/).filter(Boolean);
    if (!pieces.length) return undefined;
    /** @type {Offset[]} */
    const out = [];
    for (const p of pieces) {
        const m = /^([+-]?\d+)([mhdMy])$/.exec(p);
        if (!m) return undefined;
        out.push({ unit: /** @type {Offset["unit"]} */ (m[2]), value: parseInt(m[1], 10) });
    }
    return out;
}

/**
 * One `{…}` body as a segment, or undefined when it isn't a token.
 * @param {string} body
 * @param {string} source the token as written, braces included
 * @returns {Segment | undefined}
 */
function segment(body, source) {
    const parts = splitOnPipes(body);
    if (!parts) return undefined;
    const head = parts[0];
    /** @type {Modifier[]} */
    const modifiers = [];
    for (const raw of parts.slice(1)) {
        if (!MODIFIERS.includes(raw)) return undefined;
        modifiers.push(/** @type {Modifier} */ (raw));
    }
    // Structural tokens produce no text, so a modifier on one is malformed.
    if (head === "cursor") return modifiers.length ? undefined : { kind: "cursor" };
    if (head.startsWith("snippet:")) {
        const key = head.slice("snippet:".length).trim();
        return key && !modifiers.length ? { kind: "snippet", key, source } : undefined;
    }
    const t = parseToken(head);
    if (!t) return undefined;
    const p = t.params;
    switch (t.command) {
        case "clipboard": {
            if (!hasOnly(p, ["offset"])) return undefined;
            if (p.offset !== undefined && !/^[0-5]$/.test(p.offset)) return undefined;
            return { kind: "read", key: `clipboard:${p.offset || 0}`, source, modifiers };
        }
        case "calculator":
            return hasOnly(p, ["expression"]) && (p.expression || "").trim() ? { kind: "read", key: `calculator:${p.expression.trim()}`, source, modifiers } : undefined;
        // `selectedText` is an imported spelling, accepted on the way in.
        case "selection":
        case "selectedtext":
            return Object.keys(p).length ? undefined : { kind: "read", key: "selection", source, modifiers };
        case "uuid":
            return Object.keys(p).length ? undefined : { kind: "uuid", modifiers };
        case "date":
        case "time":
        case "datetime":
        case "day": {
            if (!hasOnly(p, ["offset", "format", "locale"])) return undefined;
            // Mutually exclusive: a template asking for both is ambiguous.
            if (p.format !== undefined && p.locale !== undefined) return undefined;
            if (p.format === "" || p.locale === "") return undefined;
            /** @type {Offset[] | undefined} */
            let offsets = [];
            if (p.offset !== undefined) offsets = parseOffsets(p.offset);
            if (!offsets) return undefined;
            return { kind: "date", what: /** @type {"date" | "time" | "datetime" | "day"} */ (t.command), offsets, format: p.format, locale: p.locale, modifiers };
        }
        // `query` is an imported spelling of the same token.
        case "argument":
        case "query": {
            if (!hasOnly(p, ["name", "default", "options"])) return undefined;
            const name = p.name !== undefined ? p.name.trim() : DEFAULT_ARGUMENT;
            if (!name) return undefined;
            const options = (p.options || "")
                .split(",")
                .map((o) => o.trim())
                .filter(Boolean);
            if (p.options !== undefined && !options.length) return undefined;
            return { kind: "argument", token: { name, options, fallback: p.default }, source, modifiers };
        }
        case "snippet": {
            const name = (p.name || "").trim();
            if (!name || !hasOnly(p, ["name"]) || modifiers.length) return undefined;
            return { kind: "snippet", key: name, source };
        }
        default:
            return undefined;
    }
}

/** @param {string} text @returns {Segment[]} */
function parse(text) {
    /** @type {Segment[]} */
    const out = [];
    let pos = 0;
    while (pos < text.length) {
        const open = text.indexOf("{", pos);
        if (open < 0) break;
        if (pos < open) out.push({ kind: "literal", text: text.slice(pos, open) });
        const close = text.indexOf("}", open + 1);
        if (close < 0) {
            out.push({ kind: "literal", text: text.slice(open) });
            return out;
        }
        const seg = segment(text.slice(open + 1, close), text.slice(open, close + 1));
        if (seg) {
            out.push(seg);
            pos = close + 1;
        } else {
            out.push({ kind: "literal", text: "{" });
            pos = open + 1;
        }
    }
    if (pos < text.length) out.push({ kind: "literal", text: text.slice(pos) });
    return out;
}

// MARK: - Values

/** @param {Modifier[]} modifiers @param {string} value */
function apply(modifiers, value) {
    return modifiers.reduce((v, m) => {
        if (m === "uppercase") return v.toUpperCase();
        if (m === "lowercase") return v.toLowerCase();
        if (m === "trim") return v.trim();
        // RFC 3986's unreserved set only; encodeURIComponent also keeps !'()*.
        if (m === "percent-encode") return encodeURIComponent(v).replace(/[!'()*]/g, (c) => "%" + c.charCodeAt(0).toString(16).toUpperCase());
        if (m === "json-stringify") return jsonEscaped(v);
        return v;
    }, value);
}

/** Escapes for use inside a JSON string; the quotes stay the template's job. @param {string} v */
function jsonEscaped(v) {
    let out = "";
    for (const c of v) {
        const code = c.charCodeAt(0);
        if (c === '"') out += '\\"';
        else if (c === "\\") out += "\\\\";
        else if (c === "\n") out += "\\n";
        else if (c === "\r") out += "\\r";
        else if (c === "\t") out += "\\t";
        else if (code < 0x20) out += "\\u" + code.toString(16).padStart(4, "0");
        else out += c;
    }
    return out;
}

function uuid() {
    const hex = "0123456789ABCDEF";
    let out = "";
    for (let i = 0; i < 36; i++) {
        if (i === 8 || i === 13 || i === 18 || i === 23) out += "-";
        else if (i === 14) out += "4";
        else if (i === 19) out += hex[8 + Math.floor(Math.random() * 4)];
        else out += hex[Math.floor(Math.random() * 16)];
    }
    return out;
}

// MARK: - Dates

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/** Calendar arithmetic as Foundation's: Jan 31 + 1 month is Feb 28, not Mar 3. @param {Date} d @param {Offset} o */
function shift(d, o) {
    const out = new Date(d.getTime());
    if (o.unit === "m") out.setMinutes(out.getMinutes() + o.value);
    else if (o.unit === "h") out.setHours(out.getHours() + o.value);
    else if (o.unit === "d") out.setDate(out.getDate() + o.value);
    else {
        const months = o.unit === "M" ? o.value : o.value * 12;
        const day = out.getDate();
        out.setDate(1);
        out.setMonth(out.getMonth() + months);
        const last = new Date(out.getFullYear(), out.getMonth() + 1, 0).getDate();
        out.setDate(Math.min(day, last));
    }
    return out;
}

/** @param {number} n @param {number} width */
function pad(n, width) {
    return String(n).padStart(width, "0");
}

/** "-0500" (`colon`: "-05:00"). @param {Date} d @param {boolean} colon */
function zone(d, colon) {
    const off = -d.getTimezoneOffset();
    const sign = off < 0 ? "-" : "+";
    const a = Math.abs(off);
    return `${sign}${pad(Math.floor(a / 60), 2)}${colon ? ":" : ""}${pad(a % 60, 2)}`;
}

/**
 * One run of a pattern letter, as Unicode's date patterns (Foundation's `DateFormatter`) read it.
 * @param {string} letter @param {number} n @param {Date} d
 */
function field(letter, n, d) {
    const h = d.getHours();
    switch (letter) {
        case "G":
            return n === 4 ? (d.getFullYear() > 0 ? "Anno Domini" : "Before Christ") : d.getFullYear() > 0 ? "AD" : "BC";
        case "y":
        case "Y":
        case "u":
            return n === 2 ? pad(d.getFullYear() % 100, 2) : pad(d.getFullYear(), n);
        case "Q":
        case "q": {
            const q = Math.floor(d.getMonth() / 3) + 1;
            return n >= 4 ? ["1st", "2nd", "3rd", "4th"][q - 1] + " quarter" : n === 3 ? `Q${q}` : pad(q, n);
        }
        case "M":
        case "L":
            if (n >= 5) return MONTHS[d.getMonth()][0];
            if (n === 4) return MONTHS[d.getMonth()];
            if (n === 3) return MONTHS[d.getMonth()].slice(0, 3);
            return pad(d.getMonth() + 1, n);
        case "d":
            return pad(d.getDate(), n);
        case "D": {
            const start = new Date(d.getFullYear(), 0, 1);
            const day = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - start.getTime()) / 86400000) + 1;
            return pad(day, n);
        }
        case "E":
        case "e":
        case "c":
            if ((letter === "e" || letter === "c") && n <= 2) return pad(d.getDay() + 1, n);
            if (n === 4) return DAYS[d.getDay()];
            if (n === 5) return DAYS[d.getDay()][0];
            if (n === 6) return DAYS[d.getDay()].slice(0, 2);
            return DAYS[d.getDay()].slice(0, 3);
        case "a":
            return h < 12 ? "AM" : "PM";
        case "h":
            return pad(h % 12 === 0 ? 12 : h % 12, n);
        case "H":
            return pad(h, n);
        case "K":
            return pad(h % 12, n);
        case "k":
            return pad(h === 0 ? 24 : h, n);
        case "m":
            return pad(d.getMinutes(), n);
        case "s":
            return pad(d.getSeconds(), n);
        case "S":
            return pad(d.getMilliseconds(), 3).padEnd(n, "0").slice(0, n);
        case "Z":
            return n === 5 ? zone(d, true) : n === 4 ? `GMT${zone(d, true)}` : zone(d, false);
        case "x":
        case "X":
            if (letter === "X" && d.getTimezoneOffset() === 0) return "Z";
            return n === 1 ? zone(d, false).slice(0, 3) : n === 2 || n === 4 ? zone(d, false) : zone(d, true);
        case "z":
        case "O":
        case "v":
        case "V":
            return `GMT${zone(d, true)}`;
        default:
            return letter.repeat(n);
    }
}

/** A Unicode date pattern ("yyyy-MM-dd", "EEEE, MMM d 'at' h:mm a"). @param {string} pattern @param {Date} d */
function formatPattern(pattern, d) {
    let out = "";
    let i = 0;
    while (i < pattern.length) {
        const c = pattern[i];
        if (c === "'") {
            // '' is a quote; 'text' is literal.
            if (pattern[i + 1] === "'") {
                out += "'";
                i += 2;
                continue;
            }
            let j = i + 1;
            while (j < pattern.length) {
                if (pattern[j] === "'" && pattern[j + 1] === "'") {
                    out += "'";
                    j += 2;
                } else if (pattern[j] === "'") break;
                else out += pattern[j++];
            }
            i = j + 1;
        } else if (/[A-Za-z]/.test(c)) {
            let n = 1;
            while (pattern[i + n] === c) n++;
            out += field(c, n, d);
            i += n;
        } else {
            out += c;
            i++;
        }
    }
    return out;
}

/**
 * Tinycast's styles: medium date, short time ("Dec 14, 2026", "3:33 PM"). With `locale`, the
 * system's own words for it, where the runtime knows that locale.
 * @param {"date" | "time" | "datetime" | "day"} what @param {Date} d @param {string | undefined} locale
 */
function styled(what, d, locale) {
    if (locale) {
        try {
            const tag = locale.replace(/_/g, "-");
            if (what === "date") return d.toLocaleDateString(tag, { year: "numeric", month: "short", day: "numeric" });
            if (what === "time") return d.toLocaleTimeString(tag, { hour: "numeric", minute: "2-digit" });
            if (what === "day") return d.toLocaleDateString(tag, { weekday: "long" });
            return `${d.toLocaleDateString(tag, { year: "numeric", month: "short", day: "numeric" })} ${d.toLocaleTimeString(tag, { hour: "numeric", minute: "2-digit" })}`;
        } catch (_e) {
            // An unknown locale falls back to the default words.
        }
    }
    if (what === "date") return formatPattern("MMM d, y", d);
    if (what === "time") return formatPattern("h:mm a", d);
    if (what === "day") return formatPattern("EEEE", d);
    return formatPattern("MMM d, y 'at' h:mm a", d);
}

// MARK: - Expansion

/** @param {string} s */
function norm(s) {
    return s.toLowerCase();
}

/**
 * Another snippet by name, then keyword, case-insensitively; ties go to the lowest id.
 * @param {string} key @param {SnippetLike[]} snippets
 */
function resolveReference(key, snippets) {
    const k = norm(key);
    return snippets.find((s) => norm(s.name) === k) || snippets.find((s) => s.keyword && norm(s.keyword) === k);
}

/** Text length in what the caret steps over: characters, a CRLF as one. @param {string} text */
function caretLength(text) {
    // Psychoscript has no global `Intl`; a runtime with one counts what the caret really steps.
    const seg = typeof Intl === "undefined" ? undefined : /** @type {any} */ (Intl).Segmenter;
    if (seg) {
        let n = 0;
        for (const _ of new seg(undefined, { granularity: "grapheme" }).segment(text)) n++;
        return n;
    }
    return Array.from(text.replace(/\r\n/g, "\n")).length;
}

/**
 * @param {string} text
 * @param {SnippetLike[]} snippets
 * @param {Context} ctx
 * @param {Record<string, string>} args
 * @param {number} depth
 * @param {Set<string>} visited
 */
function expandText(text, snippets, ctx, args, depth, visited) {
    let out = "";
    /** @type {number | undefined} */
    let cursorAt;
    /** @type {{ name: string, options: string[] }[]} */
    const missing = [];
    /** @type {Set<string>} */
    const needs = new Set();
    const put = (/** @type {Modifier[]} */ modifiers, /** @type {string} */ value) => {
        const shaped = apply(modifiers, value);
        out += ctx.encode && !modifiers.includes("raw") && !modifiers.includes("percent-encode") ? ctx.encode(shaped) : shaped;
    };
    /** @param {{ name: string, options: string[] }} a */
    const owe = (a) => {
        if (!missing.some((m) => m.name === a.name)) missing.push(a);
    };
    for (const s of parse(text)) {
        switch (s.kind) {
            case "literal":
                out += s.text;
                break;
            case "read":
                needs.add(s.key);
                // A sum the calculator can't do stays as written.
                if (ctx.values[s.key] === undefined && s.key.startsWith("calculator:")) out += s.source;
                else if (ctx.wrap) out += ctx.wrap(s.key, apply(s.modifiers, ctx.values[s.key] || ""));
                else put(s.modifiers, ctx.values[s.key] || "");
                break;
            case "uuid":
                put(s.modifiers, uuid());
                break;
            case "date": {
                const d = s.offsets.reduce(shift, ctx.now);
                put(s.modifiers, s.format ? formatPattern(s.format, d) : styled(s.what, d, s.locale));
                break;
            }
            case "argument": {
                const given = Object.prototype.hasOwnProperty.call(args, s.token.name) ? args[s.token.name] : s.token.fallback;
                if (given !== undefined) put(s.modifiers, given);
                else {
                    out += s.source;
                    owe({ name: s.token.name, options: s.token.options });
                }
                break;
            }
            case "cursor":
                if (cursorAt === undefined) cursorAt = out.length;
                break;
            case "snippet": {
                const target = depth < MAX_DEPTH ? resolveReference(s.key, snippets) : undefined;
                if (!target || visited.has(target.id)) {
                    out += s.source;
                    break;
                }
                const inner = expandText(target.text, snippets, ctx, args, depth + 1, new Set([...visited, target.id]));
                if (cursorAt === undefined && inner.cursorAt !== undefined) cursorAt = out.length + inner.cursorAt;
                out += inner.text;
                inner.needs.forEach((n) => needs.add(n));
                inner.missing.forEach(owe);
                break;
            }
        }
    }
    return { text: out, cursorAt, missing, needs };
}

/**
 * A snippet with its placeholders filled. Arguments still owed (no value and no `default=`) stay
 * as written and are listed in `missing`, in first-appearance order, nested snippets' included.
 * @param {SnippetLike} snippet
 * @param {SnippetLike[]} snippets every snippet, for `{snippet:…}`
 * @param {Context} ctx
 * @param {Record<string, string>} [args]
 * @returns {Expansion}
 */
function expand(snippet, snippets, ctx, args) {
    const sorted = snippets.slice().sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
    const r = expandText(snippet.text, sorted, ctx, args || {}, 0, new Set([snippet.id]));
    const cursor = r.cursorAt === undefined ? undefined : caretLength(r.text.slice(r.cursorAt));
    return { text: r.text, cursor, missing: r.missing, needs: [...r.needs], at: r.cursorAt };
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

/** What `text` asks for, in order, each name once. @param {string} text @returns {ArgumentToken[]} */
function asks(text) {
    /** @type {ArgumentToken[]} */
    const all = [];
    for (const s of parse(text)) if (s.kind === "argument" && !all.some((a) => a.name === s.token.name)) all.push(s.token);
    return all;
}

/** `text` with `x` for every placeholder. @param {string} text @param {string} x */
function blanked(text, x) {
    return parse(text).map((s) => (s.kind === "literal" ? s.text : x)).join("");
}

/** Whether the text has any placeholder (so it can't be expanded as plain text). @param {string} text */
function has(text) {
    return parse(text).some((s) => s.kind !== "literal");
}

/** The preview pane for a snippet: the raw template, never an expansion. @param {{ text: string, keyword: string }} s */
function preview(s) {
    const body = s.text.replace(/\n```/g, "\n ```");
    const facts = [s.keyword ? `Type ${s.keyword} anywhere to expand it` : "No keyword", `${s.text.length} characters`];
    if (has(s.text)) facts.push("Has placeholders");
    return `\`\`\`\n${body}\n\`\`\`\n\n${facts.join(" · ")}`;
}

module.exports = { DEFAULT_ARGUMENT, has, expand, gather, asks, blanked, preview, formatPattern };
