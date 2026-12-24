// Twelve Data's answers, and a price series drawn in block characters.

/** The ranges a chart shows: the bar length and how many bars. */
const RANGES = {
    "1D": { interval: "15min", bars: 26 },
    "1W": { interval: "1h", bars: 35 },
    "1M": { interval: "1day", bars: 22 },
    "1Y": { interval: "1week", bars: 52 },
};

/** A symbol as typed: "$aapl", "brk.b", "VOD:LSE". @param {string} typed */
function symbol(typed) {
    const s = typed.trim().replace(/^\$/, "").toUpperCase();
    return /^[A-Z0-9][A-Z0-9.\-]{0,11}(:[A-Z]{2,8})?$/.test(s) ? s : undefined;
}

/** "1,234.50", with as many decimals as a cheap share needs. @param {number} n */
function price(n) {
    const [whole, part] = Math.abs(n).toFixed(Math.abs(n) < 1 ? 4 : 2).split(".");
    return `${n < 0 ? "-" : ""}${whole.replace(/\B(?=(\d{3})+$)/g, ",")}.${part}`;
}

/** Throws what the service says is wrong. @param {any} j */
function check(j) {
    if (j && j.status !== "error" && !(j.code >= 400)) return j;
    const code = j && j.code;
    if (code === 401) throw new Error("Twelve Data doesn't accept the key. Check it in Settings → Extensions → Stocks.");
    if (code === 429) throw new Error("The free plan's limit is used up: 8 requests a minute, 800 a day. Try again in a minute.");
    if (code === 404) throw new Error("Twelve Data knows no such share, or the free plan leaves out its exchange.");
    throw new Error((j && j.message) || "Twelve Data gave no answer.");
}

/** @param {any} j */
function quote(j) {
    const q = check(j);
    const n = (/** @type {unknown} */ v) => (v === undefined || v === null || !isFinite(Number(v)) ? undefined : Number(v));
    const last = n(q.close);
    if (last === undefined) throw new Error("Twelve Data gave no price.");
    const change = n(q.percent_change) || 0;
    const year = q.fifty_two_week || {};
    return {
        symbol: String(q.symbol),
        name: String(q.name || q.symbol),
        exchange: String(q.exchange || ""),
        currency: String(q.currency || ""),
        price: last,
        move: n(q.change) || 0,
        percent: change,
        open: n(q.open),
        high: n(q.high),
        low: n(q.low),
        before: n(q.previous_close),
        yearLow: n(year.low),
        yearHigh: n(year.high),
        trading: q.is_market_open === true,
        at: (n(q.last_quote_at) || n(q.timestamp) || 0) * 1000,
    };
}

/** "+0.62%" @param {number} p */
const percent = (p) => `${p > 0 ? "+" : p < 0 ? "−" : ""}${Math.abs(p).toFixed(2)}%`;

/** Closing prices, oldest first. @param {any} j @returns {number[]} */
function closes(j) {
    const s = check(j);
    return (Array.isArray(s.values) ? s.values : []).map((v) => Number(v.close)).filter((v) => isFinite(v)).reverse();
}

/** Columns of a chart: what a heading beside the metadata has room for. */
const COLUMNS = 17;
const BLOCKS = "▁▂▃▄▅▆▇█";

/** The series as one line of blocks: taller ones would show the gaps between lines. @param {number[]} values */
function chart(values) {
    if (values.length < 2) return "";
    const low = Math.min(...values);
    const span = Math.max(...values) - low;
    const shown = values.length <= COLUMNS ? values : Array.from({ length: COLUMNS }, (_, i) => values[Math.round((i * (values.length - 1)) / (COLUMNS - 1))]);
    return shown.map((v) => BLOCKS[span ? Math.round(((v - low) / span) * 7) : 3]).join("");
}

module.exports = { RANGES, symbol, price, percent, check, quote, closes, chart };
