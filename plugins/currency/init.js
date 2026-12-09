// Currency: exchange and crypto rates as calculator names (docs/calculator.md), so `100 usd to eur`
// and `1 btc to usd` answer in root search. No JavaScript runs per keystroke: a background task
// fetches the tables, and each fetch hands the calculator a whole new set under the same id.
//
// Fiat: the ECB's daily reference rates, served as JSON by Frankfurter (keyless). Crypto: Coinbase's
// public exchange rates (keyless). Both are kept in the Store, so a launch offline answers with the
// last table and its date; before the first fetch there are no currency names at all, never a
// made-up rate. Background-refreshed rates follow Raycast's calculator currency conversion; the ECB
// publishes once a working day, so the hourly check mostly finds nothing new.

const plugin = require("@rycast/plugin");
const rates = require("./rates");

const FX_URL = "https://api.frankfurter.dev/v1/latest";
const CRYPTO_URL = "https://api.coinbase.com/v2/exchange-rates?currency=EUR";
/** Seconds between checks. */
const INTERVAL = 3600;
/** A stored table younger than this isn't fetched again (each launch runs the task once). */
const FRESH_MS = 50 * 60 * 1000;

/**
 * @typedef {{ asOf: string, rates: Record<string, unknown>, fetchedAt: number }} Table
 */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Http = ctx.GetService("Http");
    const Log = ctx.GetService("Log");

    const SOURCES = [
        { key: "fx", url: FX_URL, toSet: rates.fxSet, read: readFx },
        { key: "crypto", url: CRYPTO_URL, toSet: rates.cryptoSet, read: readCrypto },
    ];

    /** Frankfurter: `{ base: "EUR", date: "2026-12-09", rates: { USD: 1.0842, … } }`. @param {any} j */
    function readFx(j) {
        if (!j || j.base !== "EUR" || typeof j.date !== "string" || !j.rates) throw new Error("unexpected reply");
        return { asOf: j.date, rates: j.rates };
    }

    /** Coinbase: `{ data: { currency: "EUR", rates: { BTC: "0.0000125", … } } }`, no date: stamp the fetch time. @param {any} j */
    function readCrypto(j) {
        const d = j && j.data;
        if (!d || d.currency !== "EUR" || !d.rates) throw new Error("unexpected reply");
        const now = new Date().toISOString();
        return { asOf: `${now.slice(0, 10)} ${now.slice(11, 16)} UTC`, rates: rates.coinRates(d.rates) };
    }

    // The last tables, so the first answer needs no network.
    for (const s of SOURCES) {
        /** @type {Table | undefined} */
        const t = Store.Get(s.key);
        if (t && t.rates) ctx.AddCalc(s.toSet(t));
    }

    ctx.AddBackgroundTask({
        id: "refresh",
        interval: INTERVAL,
        async run() {
            for (const s of SOURCES) {
                /** @type {Table | undefined} */
                const old = Store.Get(s.key);
                if (old && Date.now() - old.fetchedAt < FRESH_MS) continue;
                try {
                    const res = await Http.Fetch(s.url, { headers: { accept: "application/json" } });
                    if (res.status !== 200) throw new Error(`HTTP ${res.status}`);
                    const t = s.read(JSON.parse(res.body));
                    /** @type {Table} */
                    const table = { asOf: t.asOf, rates: t.rates, fetchedAt: Date.now() };
                    Store.Set(s.key, table);
                    ctx.AddCalc(s.toSet(table));
                } catch (e) {
                    Log.Warn(`${s.key} rates not refreshed from ${s.url}: ${e}`);
                }
            }
        },
    });
});
