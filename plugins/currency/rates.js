// Turns the fetched rate table into calculator sets (docs/calculator.md). Pure: no services.
//
// The table is quoted per euro (1 eur = <rate> of the other), so every name is `eur / <rate>`:
// the rate's decimal text is read as an exact fraction, so `100 usd to eur` loses nothing.

/**
 * Active ISO 4217 currencies. The dataset mixes fiat with thousands of tokens and metals, many
 * of them 3-letter words (`cal`, `bar`) that would collide with other plugins' units, so `fx`
 * takes only these. `cup` (Cuban peso) is the units plugin's cup and `all` (Albanian lek) the
 * core's `all(xs, f)`, so both are left out.
 */
const ISO = (
    "aed afn amd ang aoa ars aud awg azn bam bbd bdt bgn bhd bif bmd bnd bob brl bsd btn bwp byn bzd " +
    "cad cdf chf clp cny cop crc cve czk djf dkk dop dzd egp ern etb eur fjd fkp gbp gel ghs gip gmd " +
    "gnf gtq gyd hkd hnl htg huf idr ils inr iqd irr isk jmd jod jpy kes kgs khr kmf kpw krw kwd kyd " +
    "kzt lak lbp lkr lrd lsl lyd mad mdl mga mkd mmk mnt mop mru mur mvr mwk mxn myr mzn nad ngn nio " +
    "nok npr nzd omr pab pen pgk php pkr pln pyg qar ron rsd rub rwf sar sbd scr sdg sek sgd shp sle " +
    "sos srd ssp stn svc syp szl thb tjs tmt tnd top try ttd twd tzs uah ugx usd uyu uzs ves vnd vuv " +
    "wst xaf xcd xcg xof xpf yer zar zmw zwg"
).split(" ");

/** Spellings beyond the lowercase ISO code. Symbols only where one currency is the usual reading; the calculator reads `$5` as `5 $`. */
const FIAT_ALIASES = {
    eur: ["€", "euro", "euros"],
    usd: ["$", "dollar", "dollars"],
    gbp: ["£"],
    jpy: ["¥", "yen"],
    krw: ["won"],
    idr: ["rupiah"],
    inr: ["rupee", "rupees"],
    pln: ["zl", "zł", "zloty", "złoty"],
    cny: ["yuan", "rmb", "renminbi"],
    chf: ["franc", "francs"],
    mxn: ["peso", "pesos"],
    brl: ["real", "reais"],
    rub: ["ruble", "rubles"],
    try: ["lira"],
    thb: ["baht"],
    zar: ["rand"],
    vnd: ["dong"],
    ils: ["shekel", "shekels"],
    huf: ["forint"],
    sek: ["krona", "kronor"],
    nok: ["krone", "kroner"],
};

/** Minor units: a name, its other spellings, and the currency it is a hundredth of. @type {[string, string[], string][]} */
const MINOR = [
    ["cents", ["cent"], "usd"],
    ["pence", ["penny"], "gbp"],
    ["euro_cents", ["euro_cent"], "eur"],
];

/** The coins the crypto set names, with extra spellings. */
const COINS = {
    btc: ["bitcoin", "bitcoins"],
    eth: ["ether", "ethereum"],
    sol: ["solana"],
    xrp: [],
    doge: ["dogecoin"],
    ada: ["cardano"],
    ltc: ["litecoin"],
    bnb: [],
    usdt: ["tether"],
    usdc: [],
};

/** Dollar-pegged coins keep money's 2 decimals; the rest show 8 (a satoshi). */
const STABLE = ["usdt", "usdc"];
const COIN_DECIMALS = 8;

/** A rate as calculator text, or null when it isn't a positive decimal. @param {unknown} r */
function rateText(r) {
    const t = typeof r === "number" ? String(r) : typeof r === "string" ? r.trim() : "";
    return /^\d+(\.\d+)?(e-?\d+)?$/i.test(t) && Number(t) > 0 ? t : null;
}

/**
 * The `fx` set: `eur` is the money base, every other currency a Unit of it.
 * @param {{ asOf: string, rates: Record<string, unknown> }} table per-euro rates keyed by lowercase code
 * @returns {CalcSetSpec}
 */
function fxSet(table) {
    /** @type {CalcName[]} */
    const names = [{ name: "eur", aliases: FIAT_ALIASES.eur, kind: "BaseUnit", dimension: "money", decimals: 2 }];
    for (const name of ISO) {
        const rate = rateText(table.rates[name]);
        if (name === "eur" || !rate) continue;
        /** @type {CalcName} */
        const n = { name, kind: "Unit", value: `eur / ${rate}` };
        if (FIAT_ALIASES[name]) n.aliases = FIAT_ALIASES[name];
        names.push(n);
    }
    for (const [name, aliases, of] of MINOR) if (of === "eur" || rateText(table.rates[of])) names.push({ name, aliases, kind: "Unit", value: `${of} / 100` });
    const phrases = ["euro cents", "euro cent"].map((pattern) => ({ pattern, body: "euro_cents" }));
    return { id: "fx", asOf: table.asOf, names, phrases };
}

/**
 * The `crypto` set: each coin a Unit of the `fx` set's `eur`.
 * @param {{ asOf: string, rates: Record<string, unknown> }} table per-euro rates keyed by lowercase code
 * @returns {CalcSetSpec}
 */
function cryptoSet(table) {
    /** @type {CalcName[]} */
    const names = [];
    for (const name of Object.keys(COINS)) {
        const rate = rateText(table.rates[name]);
        if (!rate) continue;
        /** @type {CalcName} */
        const n = { name, kind: "Unit", value: `eur / ${rate}` };
        if (COINS[name].length) n.aliases = COINS[name];
        if (!STABLE.includes(name)) n.decimals = COIN_DECIMALS;
        names.push(n);
    }
    return { id: "crypto", asOf: table.asOf, names };
}

/** Keeps only the rates the sets use, so the stored table stays small. @param {Record<string, unknown>} all */
function used(all) {
    /** @type {Record<string, unknown>} */
    const out = {};
    for (const code of ISO.concat(Object.keys(COINS))) if (code in all) out[code] = all[code];
    return out;
}

module.exports = { fxSet, cryptoSet, used };
