// Turns fetched rate tables into calculator sets (docs/calculator.md). Pure: no services.
//
// Both tables are quoted per euro (1 eur = <rate> of the other), so every name is `eur / <rate>`:
// the rate's decimal text is read as an exact fraction, so `100 usd to eur` loses nothing.

/** ISO codes that collide with names other sets own: `cup` (Cuban peso) is the units plugin's cup, `all` (Albanian lek) is the core's `all(xs, f)`. */
const SKIP = ["cup", "all"];

/** Spellings beyond the lowercase ISO code. Symbols only where one currency is the usual reading; the calculator reads `$5` as `5 $`. */
const FIAT_ALIASES = {
    eur: ["€", "euro", "euros"],
    usd: ["$", "dollar", "dollars"],
    gbp: ["£"],
    jpy: ["¥", "yen"],
};

/** The coins the crypto set names: Coinbase code -> extra spellings. Coins show 8 decimals (a satoshi), not money's 2. */
const COINS = {
    BTC: ["bitcoin", "bitcoins"],
    ETH: ["ether", "ethereum"],
    SOL: ["solana"],
    XRP: [],
    DOGE: ["dogecoin"],
    ADA: ["cardano"],
    LTC: ["litecoin"],
    BNB: [],
    USDT: ["tether"],
    USDC: [],
};

/** Dollar-pegged coins keep money's 2 decimals. */
const STABLE = ["USDT", "USDC"];

const COIN_DECIMALS = 8;

/** A rate as calculator text, or null when it isn't a positive decimal. @param {unknown} r */
function rateText(r) {
    const t = typeof r === "number" ? String(r) : typeof r === "string" ? r.trim() : "";
    return /^\d+(\.\d+)?(e-?\d+)?$/i.test(t) && Number(t) > 0 ? t : null;
}

/**
 * The `fx` set: `eur` is the money base, every other currency a Unit of it.
 * @param {{ asOf: string, rates: Record<string, unknown> }} table per-euro rates keyed by ISO code (`USD`)
 * @returns {CalcSetSpec}
 */
function fxSet(table) {
    /** @type {CalcName[]} */
    const names = [{ name: "eur", aliases: FIAT_ALIASES.eur, kind: "BaseUnit", dimension: "money", decimals: 2 }];
    for (const code of Object.keys(table.rates).sort()) {
        const name = code.toLowerCase();
        const rate = rateText(table.rates[code]);
        if (!/^[a-z]{3}$/.test(name) || name === "eur" || SKIP.includes(name) || !rate) continue;
        /** @type {CalcName} */
        const n = { name, kind: "Unit", value: `eur / ${rate}` };
        if (FIAT_ALIASES[name]) n.aliases = FIAT_ALIASES[name];
        names.push(n);
    }
    return { id: "fx", asOf: table.asOf, names };
}

/**
 * The `crypto` set: each coin a Unit of the `fx` set's `eur`.
 * @param {{ asOf: string, rates: Record<string, unknown> }} table per-euro rates keyed by coin code (`BTC`)
 * @returns {CalcSetSpec}
 */
function cryptoSet(table) {
    /** @type {CalcName[]} */
    const names = [];
    for (const code of Object.keys(COINS)) {
        const rate = rateText(table.rates[code]);
        if (!rate) continue;
        /** @type {CalcName} */
        const n = { name: code.toLowerCase(), kind: "Unit", value: `eur / ${rate}` };
        if (!STABLE.includes(code)) n.decimals = COIN_DECIMALS;
        if (COINS[code].length) n.aliases = COINS[code];
        names.push(n);
    }
    return { id: "crypto", asOf: table.asOf, names };
}

/** Keeps only the coins the set names, so the stored table stays small. @param {Record<string, unknown>} rates */
function coinRates(rates) {
    /** @type {Record<string, unknown>} */
    const out = {};
    for (const code of Object.keys(COINS)) if (code in rates) out[code] = rates[code];
    return out;
}

module.exports = { fxSet, cryptoSet, coinRates };
