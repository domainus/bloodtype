// Where the store's lists come from: Raycast's own API, and when that fails or changes, the public
// repository the extensions are published from, github.com/raycast/extensions.

const { listing, fromPackage, keep } = require("./listing");

/** @typedef {import("./listing").Listing} Listing */
/** @typedef {{ at: number, page: number, more: boolean, items: Listing[], why: string, saved: number }} Found */

const API = "https://backend.raycast.com/api/v1";
const REPO = "raycast/extensions";
const PAGE = 20;
const MINUTE = 60 * 1000;
/** How long the lists stay as they were fetched, and how long an API that failed is left alone. */
const FRESH_MS = 10 * MINUTE;
/** GitHub answers 60 requests an hour without a sign-in, so its folder names are kept this long. */
const NAMES_MS = 24 * 60 * MINUTE;

/** @param {{ Http: any, Store: any }} services */
function makeSource({ Http, Store }) {
    /** What each search found so far, by its text. @type {Record<string, Found>} */
    let found = {};
    /** Why the API was given up, and when. */
    let down = { at: 0, why: "" };
    /** The repository's folders in this session: `names[folder]` is the version of its files. @type {{ at: number, commit: string, names: Record<string, string> } | null} */
    let repo = null;

    const isDown = () => Date.now() - down.at < FRESH_MS;
    /** @param {any} e */
    const said = (e) => String((e && e.message) || e);

    /** @param {string} path */
    async function api(path) {
        const r = await Http.Fetch(API + path, { headers: { accept: "application/json" } });
        if (r.status !== 200) throw new Error(`Raycast's store answered ${r.status}`);
        try { return JSON.parse(r.body); } catch (e) { throw new Error("Raycast's store changed how it answers"); }
    }

    /** One page of the API's list. It is documented nowhere, so an answer of another shape counts as a failure.
     * @param {string} query @param {number} page */
    async function apiPage(query, page) {
        const at = `page=${page}&per_page=${PAGE}`;
        const answer = await api(query ? `/store_listings/search?q=${encodeURIComponent(query)}&${at}` : `/store_listings?${at}`);
        const data = answer && answer.data;
        const items = Array.isArray(data) ? keep(data.map(listing)) : [];
        const wrong = !Array.isArray(data) || items.length * 2 < data.length || (!query && page === 1 && !items.length);
        if (wrong) throw new Error("Raycast's store changed how it answers");
        return { items, more: data.length === PAGE };
    }

    /** The repository's folders at its latest commit. */
    async function folders() {
        if (repo && Date.now() - repo.at < NAMES_MS) return repo;
        const kept = Store.Get("github");
        const old = kept && typeof kept.names === "string" ? { ...kept, names: Object.fromEntries(kept.names.split("\n").map((l) => l.split(" "))) } : null;
        if (old && Date.now() - old.at < NAMES_MS) return (repo = old);
        try {
            const commit = (await github(`/commits/main`, "application/vnd.github.sha")).trim();
            if (!/^[0-9a-f]{40}$/.test(commit)) throw new Error("GitHub changed how it answers");
            const { tree } = JSON.parse(await github(`/git/trees/${commit}:extensions`, "application/json"));
            /** @type {Record<string, string>} */
            const names = {};
            for (const f of Array.isArray(tree) ? tree : []) if (f.type === "tree" && /^[A-Za-z0-9][\w.-]*$/.test(f.path)) names[f.path] = String(f.sha).slice(0, 10);
            const all = Object.keys(names);
            if (!all.length) throw new Error("GitHub changed how it answers");
            repo = { at: Date.now(), commit, names };
            Store.Set("github", { at: repo.at, commit, names: all.map((n) => `${n} ${names[n]}`).join("\n") });
            return repo;
        } catch (e) {
            if (old) return (repo = old);
            throw e;
        }
    }

    /** @param {string} path @param {string} accept @returns {Promise<string>} */
    async function github(path, accept) {
        const r = await Http.Fetch(`https://api.github.com/repos/${REPO}${path}`, { headers: { accept } });
        if (r.status === 403 || r.status === 429) throw new Error("GitHub is busy: it allows 60 requests an hour");
        if (r.status !== 200) throw new Error(`GitHub answered ${r.status}`);
        return r.body;
    }

    /** An extension as its package.json tells it. These files don't count towards GitHub's hourly limit.
     * @param {{ commit: string, names: Record<string, string> }} at @param {string} folder */
    async function fromFolder(at, folder) {
        const r = await Http.Fetch(`https://raw.githubusercontent.com/${REPO}/${at.commit}/extensions/${folder}/package.json`);
        if (r.status !== 200) throw new Error(`GitHub answered ${r.status}`);
        return fromPackage(JSON.parse(r.body), folder, at.commit, at.names[folder]);
    }

    /** The next extensions whose folder has every word of the search in its name, nearest first.
     * @param {string} query @param {Listing[]} had */
    async function githubPage(query, had) {
        const at = await folders();
        const words = query.toLowerCase().split(/\s+/).filter(Boolean), whole = words.join("-");
        const known = new Set(had.map((x) => x.path));
        const rank = (n) => (n === whole ? 0 : n.startsWith(whole) ? 1 : 2);
        const left = Object.keys(at.names)
            .filter((n) => !known.has(`extensions/${n}`) && words.every((w) => n.toLowerCase().includes(w)))
            .sort((a, b) => rank(a.toLowerCase()) - rank(b.toLowerCase()) || (a < b ? -1 : 1));
        /** @type {any} */
        let wrong = null;
        // One unreadable package.json is left out; all of them failing is GitHub failing.
        const items = keep(await Promise.all(left.slice(0, PAGE).map((n) => fromFolder(at, n).catch((e) => { wrong = e; return null; }))));
        if (wrong && !items.length) throw wrong;
        return { items, more: left.length > PAGE };
    }

    /** The next page of a search ("" is the store's own order). @param {string} query @returns {Promise<Found>} */
    async function more(query) {
        const now = found[query] || { at: Date.now(), page: 0, more: true, items: [], why: "", saved: 0 };
        const next = await after(query, now);
        const had = new Set(now.items.map((x) => x.id));
        next.items = now.items.concat(next.items.filter((x) => !had.has(x.id)));
        // Another call for the same page may have landed first.
        if (!found[query] || found[query].items.length <= next.items.length) found[query] = next;
        return found[query];
    }

    /** @param {string} query @param {Found} now @returns {Promise<Found>} */
    async function after(query, now) {
        if (!isDown()) {
            try {
                const got = await apiPage(query, now.page + 1);
                if (!query && !now.page) Store.Set("front", { at: Date.now(), items: got.items });
                return { ...now, ...got, page: now.page + 1, why: "" };
            } catch (e) { down = { at: Date.now(), why: said(e) }; }
        }
        const why = down.why;
        const kept = Store.Get("front") || { at: 0, items: [] };
        // The last good front page shows at once; the repository follows as the list scrolls.
        if (!query && !now.items.length && kept.items.length) return { ...now, items: kept.items, more: true, why, saved: kept.at };
        try { return { ...now, ...(await githubPage(query, now.items)), why }; } catch (e) {
            const q = query.toLowerCase();
            const items = now.items.length ? [] : kept.items.filter((x) => `${x.title} ${x.description}`.toLowerCase().includes(q));
            if (!now.items.length && !items.length) throw new Error(`${why}. ${said(e)}.`);
            return { ...now, items, more: false, why, saved: now.saved || (items.length ? kept.at : 0) };
        }
    }

    return {
        PAGE,
        more,
        /** @param {string} query @returns {Promise<Found>} */
        first(query) {
            const now = found[query];
            if (now && Date.now() - now.at < FRESH_MS) return Promise.resolve(now);
            // One search is kept besides the front page.
            found = query && found[""] ? { "": found[""] } : {};
            return more(query);
        },
        /** Forgets what failed, so that everything is asked again. */
        retry() { found = {}; down = { at: 0, why: "" }; },
        /** The listing of an installed extension as it is now, or as it was kept when nothing answers.
         * @param {Listing} kept @returns {Promise<Listing>} */
        async one(kept) {
            if (!isDown()) {
                try {
                    const x = listing(await api(`/extensions/${encodeURIComponent(kept.handle)}/${encodeURIComponent(kept.name)}`));
                    if (x) return x;
                } catch (e) { /* It may only have left the store. */ }
            }
            try {
                const at = await folders(), folder = String(kept.path || kept.name).split("/").pop() || "";
                return (at.names[folder] && (await fromFolder(at, folder))) || kept;
            } catch (e) { return kept; }
        },
        /** The screenshots, which only the API's answer for one extension has. @param {Listing} x @returns {Promise<string[]>} */
        async shots(x) {
            if (isDown()) return [];
            try {
                const { metadata } = await api(`/extensions/${encodeURIComponent(x.handle)}/${encodeURIComponent(x.name)}`);
                return (Array.isArray(metadata) ? metadata : []).filter((u) => /^https:\/\/files\.raycast\.com\/\w+$/.test(u)).slice(0, 4);
            } catch (e) { return []; }
        },
    };
}

module.exports = { makeSource };
