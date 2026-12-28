// Stocks: a share's price and a small chart, from Twelve Data (twelvedata.com). Its free plan is for
// personal use, with a key of the user's own: 800 requests a day, 8 a minute, so answers are kept a
// few minutes and nothing is fetched while the launcher is closed.

const plugin = require("@bloodtype/plugin");
const { RANGES, symbol, price, percent, check, quote, closes, chart } = require("./quote");
const { cashtags, worth } = require("./cashtags");

const ICON = { symbol: "chart-line" };
const API = "https://api.twelvedata.com";
const KEY_PAGE = "https://twelvedata.com/register";
const FRESH = 5 * 60e3;
/** One request each: what a minute of the free plan allows. */
const MOST = 8;

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Http = ctx.GetService("Http");
    const Preferences = ctx.GetService("Preferences");
    const Toast = ctx.GetService("Toast");

    ctx.AddPreference({ id: "key", title: "Twelve Data key", type: "secret", description: "Free at twelvedata.com, for personal use." });

    /** @type {{ symbol: string, name: string }[]} */
    const NONE = [];
    /** @returns {{ symbol: string, name: string }[]} */
    const watched = () => Store.Get("watched") || NONE;
    const why = (/** @type {unknown} */ e) => (e instanceof Error ? e.message : String(e));

    /** @type {Map<string, { at: number, value: any }>} */
    const kept = new Map();

    /** @param {string} path @param {string} [key] sent as a header, which logs leave out @returns {Promise<any>} */
    async function get(path, key) {
        const k = kept.get(path);
        if (k && Date.now() - k.at < FRESH) return k.value;
        const res = await Http.Fetch(`${API}${path}`, { headers: key ? { authorization: `apikey ${key}` } : {} });
        /** @type {any} */
        let value;
        try {
            value = JSON.parse(res.body);
        } catch {
            throw new Error(`Twelve Data answered with HTTP ${res.status}.`);
        }
        check(value);
        kept.set(path, { at: Date.now(), value });
        return value;
    }

    /** "VOD:LSE" as the API's two parameters. @param {string} s */
    function asked(s) {
        const [name, exchange] = s.split(":");
        return `symbol=${encodeURIComponent(name)}${exchange ? `&exchange=${encodeURIComponent(exchange)}` : ""}`;
    }

    /** @returns {EmptyView} */
    const noKey = () => ({
        icon: { symbol: "key-round" },
        title: "Stocks Needs a Free Key",
        description: "Make one at twelvedata.com, then paste it in Settings → Extensions → Stocks.",
        actions: [{ kind: "OpenInBrowser", title: "Get a Key", target: KEY_PAGE }],
    });

    ctx.AddView({
        id: "quote",
        title: "Stock Price",
        hidden: true,
        async render(props) {
            const key = await Preferences.GetSecret("key");
            if (!key) return { kind: "list", emptyView: noKey() };
            const range = props.range in RANGES ? props.range : "1M";
            try {
                const { interval, bars } = RANGES[range];
                const [q, series] = await Promise.all([
                    get(`/quote?${asked(props.symbol)}`, key).then(quote),
                    // The price matters more than the chart.
                    get(`/time_series?${asked(props.symbol)}&interval=${interval}&outputsize=${bars}`, key).then(closes, () => []),
                ]);
                const color = q.move < 0 ? "red" : "green";
                const drawn = chart(series);
                const line = `${q.name} (${q.symbol}): ${price(q.price)} ${q.currency}, ${percent(q.percent)}`;
                const on = watched().some((w) => w.symbol === props.symbol);
                /** @param {string} title @param {number | undefined} n @returns {MetadataItem[]} */
                const fact = (title, n) => (n === undefined ? [] : [{ title, text: price(n) }]);
                const ago = Math.round((Date.now() - q.at) / 60e3);
                return {
                    kind: "detail",
                    title: `${q.name} · ${q.symbol}`,
                    markdown: [`# ${price(q.price)} ${q.currency}`, drawn ? `# ${drawn}` : "No chart for this range.", drawn ? `${range} · ${price(Math.min(...series))} – ${price(Math.max(...series))}` : ""].join("\n\n"),
                    metadata: [
                        { title: "Today", text: `${percent(q.percent)} (${q.move < 0 ? "−" : "+"}${price(Math.abs(q.move))})`, color },
                        { title: "Exchange", text: `${q.exchange}${q.trading ? "" : " (closed)"}` },
                        ...(q.at ? [{ title: "As of", text: ago < 2 ? "Now" : ago < 120 ? `${ago} minutes ago` : ago < 2880 ? `${Math.round(ago / 60)} hours ago` : `${Math.round(ago / 1440)} days ago` }] : []),
                        { type: "separator" },
                        ...fact("Open", q.open),
                        ...fact("High", q.high),
                        ...fact("Low", q.low),
                        ...fact("Previous Close", q.before),
                        ...(q.yearLow !== undefined && q.yearHigh !== undefined ? [{ title: "52 Weeks", text: `${price(q.yearLow)} – ${price(q.yearHigh)}` }] : []),
                        { type: "separator" },
                        { type: "link", title: "Source", text: "Twelve Data", url: "https://twelvedata.com" },
                    ],
                    actions: [
                        { kind: "Copy", title: "Copy Price", content: price(q.price).replace(/,/g, "") },
                        { kind: "Copy", title: "Copy Summary", content: line, shortcut: "cmd+shift+c" },
                        { id: "watch", title: on ? "Remove from Watchlist" : "Add to Watchlist", shortcut: "cmd+s" },
                        { section: "Chart", actions: Object.keys(RANGES).map((r, i) => /** @type {ActionSpec} */ ({ id: r, title: `Show ${r}`, shortcut: `cmd+${i + 1}` })) },
                    ],
                };
            } catch (e) {
                return { kind: "detail", title: props.symbol, markdown: `### No Price for ${props.symbol}\n\n${why(e)}`, actions: [{ id: "retry", title: "Try Again" }] };
            }
        },
        async onAction(action, _item, props) {
            if (action in RANGES) return { push: "quote", props: { ...props, range: action } };
            if (action !== "watch") return { reload: true };
            const all = watched();
            if (all.some((w) => w.symbol === props.symbol)) Store.Set("watched", all.filter((w) => w.symbol !== props.symbol));
            else {
                if (all.length >= MOST) {
                    Toast.Show({ style: "failure", title: "The watchlist is full", message: `${MOST} shares are what the free plan can refresh at once` });
                    return undefined;
                }
                const q = quote(await get(`/quote?${asked(props.symbol)}`, await Preferences.GetSecret("key")));
                Store.Set("watched", [...all, { symbol: props.symbol, name: q.name }]);
            }
            publish();
            return { reload: true };
        },
    });

    /** What each symbol is worth to the calculator, or null when it has no price. @type {Map<string, { at: number, price: string | null }>} */
    let told = new Map();

    // "25 $AAPL" in root search: priced once typing pauses, then answered by the calculator.
    ctx.AddBackgroundTask({
        id: "ask",
        on: { typed: "$?*" },
        async run(event) {
            const fresh = new Map([...told].filter(([, t]) => Date.now() - t.at < FRESH));
            const symbols = cashtags(event.text || "", 4).filter((s) => !fresh.has(s));
            const key = symbols.length > 0 && (await Preferences.GetSecret("key"));
            if (!key) return;
            await Promise.all(symbols.map(async (s) => {
                /** @type {string | null} */
                let worthNow = null;
                try {
                    worthNow = worth(quote(await get(`/quote?${asked(s)}`, key)));
                } catch {
                    // Not a share, or the plan's limit: not asked again until a price would be stale.
                }
                fresh.set(s, { at: Date.now(), price: worthNow });
            }));
            told = fresh;
            ctx.AddCalc({ id: "shares", asOf: new Date().toISOString().slice(0, 10), phrases: [...told].flatMap(([s, t]) => (t.price ? [{ pattern: `$${s}`, body: t.price }] : [])) });
        },
    });

    /** Watched shares are root-search rows, found by `$AAPL` too. */
    function publish() {
        ctx.AddItems({
            id: "watched",
            items: watched().map((w) => ({ id: w.symbol, title: w.name, subtitle: `${w.symbol} · Stocks`, icon: ICON, keywords: [w.symbol, `$${w.symbol}`, "stock"] })),
            run: (id) => ({ push: "quote", props: { symbol: id } }),
        });
    }

    ctx.AddView({
        id: "watchlist",
        title: "Stock Watchlist",
        icon: ICON,
        keywords: ["stocks", "shares", "portfolio"],
        async render() {
            const key = await Preferences.GetSecret("key");
            if (!key) return { kind: "list", emptyView: noKey() };
            const items = await Promise.all(watched().map(async (w) => {
                /** @type {ActionSpec[]} */
                const actions = [{ kind: "Push", title: "Show Price", view: "quote", props: { symbol: w.symbol } }];
                /** @type {ViewItem} */
                const row = { id: w.symbol, title: w.name, subtitle: w.symbol, icon: ICON, actions };
                try {
                    const q = quote(await get(`/quote?${asked(w.symbol)}`, key));
                    row.accessories = [{ text: `${price(q.price)} ${q.currency}` }, { tag: percent(q.percent), color: q.move < 0 ? "red" : "green" }];
                } catch (e) {
                    row.accessories = [{ text: "No price", tooltip: why(e) }];
                }
                return row;
            }));
            return { kind: "list", placeholder: "Search watched shares", items, emptyView: { icon: ICON, title: "Nothing Watched Yet", description: "Type “stock aapl” in the launcher, then add it with ⌘S.", actions: [{ kind: "Push", title: "Find a Share", view: "find" }] }, actions: [{ kind: "Push", title: "Find a Share", view: "find", shortcut: "cmd+n" }] };
        },
    });

    ctx.AddWidget({
        id: "watched",
        title: "Stocks",
        description: "The first shares of your watchlist, with today's change.",
        icon: ICON,
        every: "10m",
        async render() {
            const all = watched().slice(0, 3);
            /** @type {ActionSpec} */
            const add = { kind: "Push", title: "Find a Share", view: "find", icon: { symbol: "plus" } };
            if (!all.length) return { subtitle: "Click to choose a share", actions: [add] };
            const key = await Preferences.GetSecret("key");
            if (!key) return { subtitle: "Needs a free key from twelvedata.com", actions: [{ kind: "Push", title: "Show How", view: "watchlist" }] };
            // One share that has no price doesn't take the others' away; none at all is a failure.
            const quotes = await Promise.allSettled(all.map((w) => get(`/quote?${asked(w.symbol)}`, key).then(quote)));
            const [first] = quotes;
            if (quotes.every((q) => q.status === "rejected") && first.status === "rejected") throw first.reason;
            /** @type {ActionSpec[]} */
            const actions = [{ kind: "Push", title: "Open Watchlist", view: "watchlist" }, add];
            if (all.length === 1 && first.status === "fulfilled") {
                const q = first.value;
                return { title: q.name, value: price(q.price), subtitle: `${percent(q.percent)} today`, image: { symbol: q.move < 0 ? "trending-down" : "trending-up", tint: q.move < 0 ? "red" : "green" }, actions };
            }
            return { lines: quotes.map((q, i) => (q.status === "fulfilled" ? `${all[i].symbol}   ${price(q.value.price)}   ${percent(q.value.percent)}` : `${all[i].symbol}   No price`)), actions };
        },
    });

    /** @param {string} query @returns {Promise<ViewData>} */
    async function find(query) {
        /** @type {ViewData} */
        const view = { kind: "list", placeholder: "Search a company or a symbol", searchable: true, throttle: true, searchText: query, items: [] };
        if (!query.trim()) return { ...view, emptyView: { icon: ICON, title: "Search a Share" } };
        try {
            // The search needs no key.
            const { data } = await get(`/symbol_search?symbol=${encodeURIComponent(query.trim().replace(/^\$/, ""))}&outputsize=20`);
            view.items = data.map((d) => {
                const id = d.country === "United States" ? d.symbol : `${d.symbol}:${d.exchange}`;
                return { id: `${id}|${d.mic_code}`, title: d.instrument_name, subtitle: d.symbol, icon: ICON, accessories: [{ text: `${d.exchange} · ${d.currency}` }], actions: [{ kind: "Push", title: "Show Price", view: "quote", props: { symbol: id } }] };
            });
        } catch (e) {
            view.emptyView = { icon: ICON, title: "Couldn't Search", description: why(e) };
        }
        return view;
    }

    ctx.AddView({ id: "find", title: "Find a Share", icon: ICON, keywords: ["stock search", "ticker"], render: (props, query) => find(query || (props && props.query) || ""), onSearch: find });

    ctx.AddCommand({
        id: "stock",
        title: "Stock Price",
        icon: ICON,
        keywords: ["stock", "share price", "$"],
        arguments: [{ name: "share", placeholder: "AAPL or Apple", required: true }],
        async run(props) {
            const typed = props.arguments.share;
            const s = symbol(typed);
            // A name reads as a symbol too ("apple"): it is one only when the search says so.
            if (s) {
                if (s.includes(":")) return { push: "quote", props: { symbol: s } };
                const hits = await get(`/symbol_search?symbol=${encodeURIComponent(s)}&outputsize=20`).then((j) => j.data, () => []);
                if (hits.some((d) => d.symbol === s && d.country === "United States")) return { push: "quote", props: { symbol: s } };
            }
            return { push: "find", props: { query: typed } };
        },
    });

    publish();
});
