// Currency: exchange and crypto rates as calculator names (docs/calculator.md), so `100 usd to eur`
// and `1 btc to usd` answer in root search. No JavaScript runs per keystroke: a background task
// fetches the table, and each fetch hands the calculator whole new sets under the same ids.
//
// Rates come from fawazahmed0/exchange-api (github.com/fawazahmed0/exchange-api): a free, keyless
// daily snapshot of fiat and crypto rates, served from jsDelivr with a Cloudflare Pages mirror as
// its documented fallback. Tinycast reads the same dataset (through a cache of its own, which we
// skip). The last table is kept in the Store, so a launch offline answers with it and its date;
// before the first fetch there are no currency names at all, never a made-up rate.

const plugin = require("@rycast/plugin");
const rates = require("./rates");

/** The euro table, then the fallback the dataset documents for when jsDelivr fails. */
const URLS = [
    "https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/eur.json",
    "https://latest.currency-api.pages.dev/v1/currencies/eur.json",
];
/** Seconds between checks. */
const INTERVAL = 3600;
/** The snapshot changes daily: a stored table younger than this isn't fetched again. */
const FRESH_MS = 6 * 3600 * 1000;

/**
 * @typedef {{ asOf: string, rates: Record<string, unknown>, fetchedAt: number }} Table
 */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Http = ctx.GetService("Http");
    const Log = ctx.GetService("Log");

    /** @param {Table} t */
    function apply(t) {
        ctx.AddCalc(rates.fxSet(t));
        ctx.AddCalc(rates.cryptoSet(t));
    }

    /** The dataset's reply: `{ date: "2026-12-09", eur: { usd: 1.0842, btc: 0.0000125, … } }`. @param {any} j */
    function read(j) {
        if (!j || typeof j.date !== "string" || !j.eur || typeof j.eur !== "object") throw new Error("unexpected reply");
        return { asOf: j.date, rates: rates.used(j.eur) };
    }

    /** The first URL that answers with a table. */
    async function fetchTable() {
        const errors = [];
        for (const url of URLS) {
            try {
                const res = await Http.Fetch(url, { headers: { accept: "application/json" } });
                if (res.status !== 200) throw new Error(`HTTP ${res.status}`);
                return read(JSON.parse(res.body));
            } catch (e) {
                errors.push(`${url}: ${e}`);
            }
        }
        throw new Error(errors.join("; "));
    }

    // The last table, so the first answer needs no network.
    /** @type {Table | undefined} */
    const last = Store.Get("rates");
    if (last && last.rates) apply(last);

    ctx.AddBackgroundTask({
        id: "refresh",
        interval: INTERVAL,
        async run() {
            /** @type {Table | undefined} */
            const old = Store.Get("rates");
            if (old && Date.now() - old.fetchedAt < FRESH_MS) return;
            try {
                const t = await fetchTable();
                /** @type {Table} */
                const table = { asOf: t.asOf, rates: t.rates, fetchedAt: Date.now() };
                Store.Set("rates", table);
                apply(table);
            } catch (e) {
                Log.Warn(`currency rates not refreshed: ${e}`);
            }
        },
    });
});
