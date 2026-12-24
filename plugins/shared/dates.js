// Dates in snippets: the everyday styles, and Unicode date patterns (`yyyy-MM-dd'T'HH:mm`).
//
// A pattern is compiled once into a list of parts, literal text and small functions of the date,
// and the lists are kept: the same few patterns are asked for again and again.

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/** @typedef {string | ((d: Date) => string)} Part */

/** @param {number} n @param {number} width */
const padded = (n, width) => (n < 0 ? `-${String(-n).padStart(width, "0")}` : String(n).padStart(width, "0"));

/** @param {string} word @param {number} count How many letters the pattern had: three is short, five is one letter. */
const named = (word, count) => (count === 4 ? word : count === 5 ? word.slice(0, 1) : count === 6 ? word.slice(0, 2) : word.slice(0, 3));

/** @param {Date} d */
function dayOfYear(d) {
    return Math.round((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(d.getFullYear(), 0, 1)) / 86400000) + 1;
}

/** @param {Date} d @param {string} colon What stands between the hours and minutes. */
function offset(d, colon) {
    const east = -d.getTimezoneOffset();
    const m = Math.abs(east);
    return `${east < 0 ? "-" : "+"}${padded(Math.floor(m / 60), 2)}${colon}${padded(m % 60, 2)}`;
}

/** @param {Date} d @param {number} n One letter leaves out zero minutes, three put a colon in. */
function shortOffset(d, n) {
    const s = offset(d, n === 3 || n === 5 ? ":" : "");
    return n === 1 && s.endsWith("00") ? s.slice(0, 3) : s;
}

/** @param {(d: Date) => number} read @returns {(n: number) => Part} A number, as wide as its letters. */
const number = (read) => (n) => (n === 1 ? (d) => String(read(d)) : (d) => padded(read(d), n));

/** @param {Date} d */
const quarter = (d) => Math.floor(d.getMonth() / 3) + 1;
const ORDINALS = ["1st", "2nd", "3rd", "4th"];

/** @type {(n: number) => Part} */
const year = (n) => (n === 2 ? (d) => padded(d.getFullYear() % 100, 2) : number((d) => d.getFullYear())(n));
/** @type {(n: number) => Part} */
const month = (n) => (n < 3 ? number((d) => d.getMonth() + 1)(n) : (d) => named(MONTHS[d.getMonth()], n));
/** @type {(n: number) => Part} */
const quarters = (n) => (n < 3 ? number(quarter)(n) : n === 3 ? (d) => `Q${quarter(d)}` : (d) => `${ORDINALS[quarter(d) - 1]} quarter`);
/** @type {(n: number) => Part} */
const weekday = (n) => (d) => named(DAYS[d.getDay()], n);
/** @type {(n: number) => Part} */
const weekdayNumber = (n) => (n < 3 ? number((d) => d.getDay() + 1)(n) : weekday(n));
/** @type {(n: number) => Part} */
const zoneName = () => (d) => `GMT${offset(d, ":")}`;

/** What each pattern letter stands for, given how often it is repeated. Other letters stay as written. */
/** @type {Record<string, (n: number) => Part>} */
const LETTERS = {
    G: (n) => (d) => {
        const after = d.getFullYear() > 0;
        return n === 4 ? (after ? "Anno Domini" : "Before Christ") : n === 5 ? (after ? "A" : "B") : after ? "AD" : "BC";
    },
    y: year,
    Y: year,
    u: number((d) => d.getFullYear()),
    Q: quarters,
    q: quarters,
    M: month,
    L: month,
    d: number((d) => d.getDate()),
    D: number(dayOfYear),
    E: weekday,
    e: weekdayNumber,
    c: weekdayNumber,
    a: () => (d) => (d.getHours() < 12 ? "AM" : "PM"),
    h: number((d) => d.getHours() % 12 || 12),
    H: number((d) => d.getHours()),
    K: number((d) => d.getHours() % 12),
    k: number((d) => d.getHours() || 24),
    m: number((d) => d.getMinutes()),
    s: number((d) => d.getSeconds()),
    S: (n) => (d) => padded(d.getMilliseconds(), 3).padEnd(n, "0").slice(0, n),
    z: zoneName,
    O: zoneName,
    v: zoneName,
    V: zoneName,
    Z: (n) => (n === 4 ? zoneName(n) : (d) => shortOffset(d, n === 5 ? 5 : 2)),
    x: (n) => (d) => shortOffset(d, n),
    X: (n) => (d) => (d.getTimezoneOffset() === 0 ? "Z" : shortOffset(d, n)),
};

/** @param {string} pattern @returns {Part[]} */
function compile(pattern) {
    /** @type {Part[]} */
    const parts = [];
    // A quoted run ('' in it, or alone, is a quote), a repeated letter, or anything else.
    for (const [run, quoted] of pattern.matchAll(/'((?:[^']|'')+)(?:'|$)|''|([A-Za-z])\2*|[^A-Za-z']+|'/g)) {
        const letter = LETTERS[run[0]];
        if (quoted !== undefined) parts.push(quoted.replaceAll("''", "'"));
        else if (run[0] === "'") parts.push(run.length > 1 ? "'" : "");
        else parts.push(letter ? letter(run.length) : run);
    }
    return parts;
}

/** @type {Map<string, Part[]>} */
const compiled = new Map();

/**
 * `d` written as a Unicode date pattern, in English.
 * @param {string} pattern
 * @param {Date} d
 */
function formatPattern(pattern, d) {
    let parts = compiled.get(pattern);
    if (!parts) {
        // The edit form tries out patterns as they are typed, so the list is kept short.
        if (compiled.size >= 200) compiled.clear();
        compiled.set(pattern, (parts = compile(pattern)));
    }
    let out = "";
    for (const p of parts) out += typeof p === "string" ? p : p(d);
    return out;
}

/** @typedef {"date" | "time" | "datetime" | "day"} Style */

/** @type {Record<Style, string>} */
const ENGLISH = { date: "MMM d, yyyy", time: "h:mm a", datetime: "MMM d, yyyy 'at' h:mm a", day: "EEEE" };

/** @param {Style} style @param {Date} d @param {string} locale */
function localized(style, d, locale) {
    if (style === "day") return d.toLocaleDateString(locale, { weekday: "long" });
    const date = style === "time" ? "" : d.toLocaleDateString(locale, { year: "numeric", month: "short", day: "numeric" });
    const time = style === "date" ? "" : d.toLocaleTimeString(locale, { hour: "numeric", minute: "2-digit" });
    return date && time ? `${date} ${time}` : date || time;
}

/**
 * `d` in one of the everyday styles, as `locale` writes it. A locale nobody knows is English.
 * @param {Style} style
 * @param {Date} d
 * @param {string} [locale]
 */
function styled(style, d, locale) {
    if (locale) {
        try {
            return localized(style, d, locale.replaceAll("_", "-"));
        } catch {
            // Not a locale: English, below.
        }
    }
    return formatPattern(ENGLISH[style], d);
}

/** @typedef {{ unit: string, by: number }} Shift */

/**
 * `+3h -1d` as steps: minutes `m`, hours `h`, days `d`, months `M`, years `y`. Undefined when it
 * says anything else.
 * @param {string} text
 * @returns {Shift[] | undefined}
 */
function parseShifts(text) {
    const words = text.trim().split(/\s+/);
    if (!words.every((w) => /^[+-]?\d+[mhdMy]$/.test(w))) return undefined;
    return words.map((w) => ({ unit: w.slice(-1), by: Number(w.slice(0, -1)) }));
}

/**
 * `from` moved by each step in turn. A month or year on lands on the month's last day when the
 * day doesn't exist there.
 * @param {Date} from
 * @param {Shift[]} shifts
 */
function shifted(from, shifts) {
    const d = new Date(from.getTime());
    for (const { unit, by } of shifts) {
        if (unit === "m") d.setTime(d.getTime() + by * 60000);
        else if (unit === "h") d.setTime(d.getTime() + by * 3600000);
        else if (unit === "d") d.setDate(d.getDate() + by);
        else {
            const day = d.getDate();
            d.setDate(1);
            d.setMonth(d.getMonth() + (unit === "y" ? by * 12 : by));
            d.setDate(Math.min(day, new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate()));
        }
    }
    // Further off than a date can say.
    return Number.isNaN(d.getTime()) ? from : d;
}

module.exports = { formatPattern, styled, parseShifts, shifted };
