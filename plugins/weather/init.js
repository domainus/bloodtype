// Weather: now, the next hours and the week, from Open-Meteo (open-meteo.com, no key; data under
// CC BY 4.0, which the views credit). The user says which place: nothing looks up where they are.

const plugin = require("@bloodtype/plugin");
const { searchUrl, places, forecastUrl, read, skyTint } = require("./forecast");
const { asked, called, body } = require("./asks");

/** @typedef {import("./forecast").Place} Place */
/** @typedef {ReturnType<typeof read>} Forecast */

const ICON = { symbol: "cloud-sun" };
const CREDIT = "Weather data by Open-Meteo.com (CC BY 4.0)";
const FRESH = 10 * 60e3;

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Http = ctx.GetService("Http");
    const Preferences = ctx.GetService("Preferences");
    const Toast = ctx.GetService("Toast");

    ctx.AddPreference({ id: "units", title: "Units", type: "dropdown", options: ["Metric", "Imperial"], default: "Metric", description: "°C, km/h and mm, or °F, mph and inches." });

    /** @returns {Place | undefined} */
    const home = () => Store.Get("place") || undefined;
    const why = (/** @type {unknown} */ e) => (e instanceof Error ? e.message : String(e));

    /** @param {string} url */
    async function get(url) {
        const res = await Http.Fetch(url);
        /** @type {any} */
        let j;
        try {
            j = JSON.parse(res.body);
        } catch {
            throw new Error(`Open-Meteo answered with HTTP ${res.status}.`);
        }
        if (res.status !== 200) throw new Error(j.reason || `Open-Meteo answered with HTTP ${res.status}.`);
        return j;
    }

    /** @type {Map<string, { at: number, forecast: Forecast }>} */
    const kept = new Map();

    /** @param {Place} p @returns {Promise<Forecast>} */
    async function forecast(p) {
        const url = forecastUrl(p, Preferences.Get("units") === "Imperial");
        const k = kept.get(url);
        if (k && Date.now() - k.at < FRESH) return k.forecast;
        const f = read(await get(url));
        kept.set(url, { at: Date.now(), forecast: f });
        return f;
    }

    /** @param {number} chance @returns {Accessory[]} */
    const rain = (chance) => (chance >= 5 ? [{ text: `${chance}%`, icon: { symbol: "droplet" }, color: "blue", tooltip: "Chance of rain or snow" }] : []);

    ctx.AddView({
        id: "forecast",
        title: "Weather",
        hidden: true,
        /** `props.place`, else the user's own. */
        async render(props) {
            /** @type {Place | undefined} */
            const place = (props && props.place) || home();
            /** @type {ActionSpec} */
            const choose = { kind: "Push", title: "Choose Place", view: "places", shortcut: "cmd+n" };
            if (!place) return { kind: "list", emptyView: { icon: ICON, title: "Weather Where?", description: "Choose your place, or type “weather oslo” in the launcher.", actions: [choose] } };
            /** @type {Forecast} */
            let f;
            try {
                f = await forecast(place);
            } catch (e) {
                return { kind: "list", emptyView: { icon: { symbol: "cloud-off" }, title: "No Forecast", description: why(e), actions: [{ id: "retry", title: "Try Again" }, choose] } };
            }
            const today = f.days[0];
            const summary = `${place.name}: ${f.temperature}, ${f.text.toLowerCase()}. High ${today.high}, low ${today.low}.`;
            const own = home();
            /** @type {(ActionSpec | ActionSection)[]} */
            const actions = [{ kind: "Copy", title: "Copy Weather", content: summary }, choose];
            /** @type {ActionSpec} */
            const mine = { id: "home", title: "Use as My Place", shortcut: "cmd+s" };
            // First while there is none: the widget waits for it.
            if (!own) actions.unshift(mine);
            else if (own.latitude !== place.latitude || own.longitude !== place.longitude) actions.push(mine);
            actions.push({ section: "", actions: [{ kind: "OpenInBrowser", title: "Open Open-Meteo", target: "https://open-meteo.com/" }] });
            return {
                kind: "list",
                placeholder: "Search hours and days",
                header: {
                    title: `${f.temperature} ${f.text}`,
                    body: `**${place.name}**${place.where ? `, ${place.where}` : ""}`,
                    caption: `Feels like ${f.feels} · Wind ${f.wind} · Humidity ${f.humidity}`,
                    aside: { label: `At ${f.time} there`, body: `High **${today.high}**, low **${today.low}**. Sun ${today.sunrise} – ${today.sunset}.` },
                },
                sections: [
                    { title: "Next Hours", subtitle: CREDIT, items: f.hours.map((h, i) => ({ id: `h${i}`, title: h.text, lead: `**${h.time}**`, icon: { symbol: h.icon }, accessories: [...rain(h.rain), { text: h.temperature }] })) },
                    { title: "This Week", items: f.days.map((d, i) => ({ id: `d${i}`, title: d.day, subtitle: d.text, icon: { symbol: d.icon }, accessories: [...rain(d.rain), ...(d.amount ? [{ text: d.amount }] : []), { text: `${d.low} – ${d.high}` }] })) },
                ],
                actions,
            };
        },
        onAction(action, _item, props) {
            if (action === "home") {
                Store.Set("place", props.place);
                Toast.Show(`${props.place.name} is your place now`);
            }
            return { reload: true };
        },
    });

    /** What the open search found, by row. @type {Place[]} */
    let found = [];
    /** Counts the searches: an older one that answers late changes nothing. */
    let searches = 0;

    /** @param {string} query @returns {Promise<ViewData>} */
    async function search(query) {
        /** @type {ViewData} */
        const view = { kind: "list", placeholder: "Search a city or a postal code", searchable: true, throttle: true, items: [] };
        const mine = ++searches;
        if (query.trim().length < 2) return { ...view, emptyView: { icon: { symbol: "map-pin" }, title: "Search a Place", description: home() ? undefined : "The one you pick becomes your place, and the widget shows its weather." } };
        try {
            const answer = places(await get(searchUrl(query)));
            if (mine !== searches) return view;
            found = answer;
        } catch (e) {
            return { ...view, emptyView: { icon: { symbol: "cloud-off" }, title: "Couldn't Search", description: why(e) } };
        }
        view.items = found.map((p, i) => ({
            id: String(i),
            title: p.name,
            subtitle: p.where,
            icon: { symbol: "map-pin" },
            actions: [{ id: "show", title: "Show Weather" }, { id: "home", title: "Use as My Place", shortcut: "cmd+s" }],
        }));
        return view;
    }

    ctx.AddView({
        id: "places",
        title: "Choose Weather Place",
        icon: { symbol: "map-pin" },
        keywords: ["weather location", "city"],
        render: (_props, query) => search(query || ""),
        onSearch: search,
        onAction(action, id) {
            const place = found[Number(id)];
            if (!place) return undefined;
            if (action === "home" || !home()) Store.Set("place", place);
            return { push: "forecast", props: { place } };
        },
    });

    ctx.AddCommand({
        id: "weather",
        title: "Weather",
        icon: ICON,
        keywords: ["weather", "forecast", "temperature", "rain"],
        arguments: [{ name: "place", placeholder: "Place" }],
        async run(props) {
            const name = props.arguments.place.trim().replace(/^in\s+/i, "");
            if (!name) return { push: home() ? "forecast" : "places", props: {} };
            try {
                const [place] = places(await get(searchUrl(name)));
                if (place) return { push: "forecast", props: { place } };
                Toast.Show(`No place called “${name}”`);
            } catch (e) {
                Toast.Show({ style: "failure", title: "Couldn't look it up", message: why(e) });
            }
            return undefined;
        },
    });

    /** What the calculator was told, by the words that ask it. @type {Map<string, { at: number, body: string, by: string }>} */
    let told = new Map();

    // "humidity in paris" in root search: fetched once typing pauses, then answered by the calculator.
    ctx.AddBackgroundTask({
        id: "ask",
        on: { typed: ["weather", "temperature", "humidity", "wind", "precipitation"] },
        async run(event) {
            const ask = asked(event.text || "");
            // Another home place or other units make every earlier answer a wrong one.
            const by = JSON.stringify([home(), Preferences.Get("units")]);
            const fresh = new Map([...told].filter(([, t]) => t.by === by && Date.now() - t.at < FRESH));
            if (!ask || fresh.has(ask.pattern)) return;
            try {
                const place = ask.place ? called(places(await get(searchUrl(ask.place))), ask.place) : home();
                if (!place) return;
                fresh.set(ask.pattern, { at: Date.now(), by, body: body(ask, await forecast(place)) });
            } catch {
                // Offline or refused: no answer row, as for anything else the calculator can't read.
            }
            told = fresh;
            ctx.AddCalc({ id: "weather", phrases: [...told].map(([pattern, t]) => ({ pattern, body: t.body })) });
        },
    });

    // A newer host shows widgets; this contract doesn't have them yet.
    const { AddWidget } = /** @type {any} */ (ctx);
    if (AddWidget) {
        AddWidget({
            id: "weather",
            title: "Weather",
            description: "The weather at your place, which you choose from the card itself.",
            icon: ICON,
            every: "30m",
            async render() {
                const place = home();
                /** @type {ActionSpec} */
                const choose = { kind: "Push", title: "Choose Place", view: "places" };
                if (!place) return { title: "Weather", subtitle: "Click to choose your place", actions: [choose] };
                const actions = [{ kind: "Push", title: "Open Weather", view: "forecast" }, choose];
                // One that fails keeps the last weather it showed, marked as from before.
                const f = await forecast(place);
                return { title: place.name, value: f.temperature, subtitle: `${f.text} · ${f.days[0].low} – ${f.days[0].high}`, image: { symbol: f.icon, tint: skyTint(f.icon) }, actions };
            },
        });
    }
});
