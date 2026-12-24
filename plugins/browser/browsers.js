// The browsers this plugin knows, where each keeps its data, and what of it was found. Pure.
// Nothing here is ever written to: files are read, and databases from a copy (history.js).

/** @typedef {"chromium" | "firefox" | "safari"} Family */
/** @typedef {{ id: string, name: string, family: Family, mac: string[], linux: string[], names?: string[] }} Browser
 * `mac` and `linux` are folders under home; `names` are other names its app goes by. */
/** One profile of one browser. @typedef {{ id: string, browser: Browser, root: string, profile: string, dir: string, title: string, bookmarks: string[], history: string | undefined }} Source */

const LIBRARY = "Library/Application Support";

/** @type {Browser[]} */
const BROWSERS = [
    { id: "chrome", name: "Google Chrome", family: "chromium", mac: [`${LIBRARY}/Google/Chrome`], linux: [".config/google-chrome", ".var/app/com.google.Chrome/config/google-chrome"] },
    {
        id: "chromium",
        name: "Chromium",
        family: "chromium",
        mac: [`${LIBRARY}/Chromium`],
        linux: [".config/chromium", ".var/app/org.chromium.Chromium/config/chromium", ".var/app/io.github.ungoogled_software.ungoogled_chromium/config/chromium", "snap/chromium/common/chromium"],
        names: ["Chromium Web Browser", "Ungoogled Chromium"],
    },
    { id: "brave", name: "Brave Browser", family: "chromium", mac: [`${LIBRARY}/BraveSoftware/Brave-Browser`], linux: [".config/BraveSoftware/Brave-Browser", ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser"], names: ["Brave", "Brave Web Browser"] },
    { id: "edge", name: "Microsoft Edge", family: "chromium", mac: [`${LIBRARY}/Microsoft Edge`], linux: [".config/microsoft-edge", ".var/app/com.microsoft.Edge/config/microsoft-edge"] },
    { id: "vivaldi", name: "Vivaldi", family: "chromium", mac: [`${LIBRARY}/Vivaldi`], linux: [".config/vivaldi", ".var/app/com.vivaldi.Vivaldi/config/vivaldi"] },
    { id: "arc", name: "Arc", family: "chromium", mac: [`${LIBRARY}/Arc/User Data`], linux: [] },
    { id: "helium", name: "Helium", family: "chromium", mac: [`${LIBRARY}/net.imput.helium`], linux: [".config/net.imput.helium", ".var/app/net.imput.helium/config/net.imput.helium"] },
    { id: "firefox", name: "Firefox", family: "firefox", mac: [`${LIBRARY}/Firefox/Profiles`], linux: [".mozilla/firefox", ".config/mozilla/firefox", ".var/app/org.mozilla.firefox/.mozilla/firefox", ".var/app/org.mozilla.firefox/config/mozilla/firefox", "snap/firefox/common/.mozilla/firefox"], names: ["Firefox Web Browser"] },
    { id: "zen", name: "Zen", family: "firefox", mac: [`${LIBRARY}/zen/Profiles`], linux: [".zen", ".config/zen", ".var/app/app.zen_browser.zen/.zen", ".var/app/app.zen_browser.zen/config/zen"], names: ["Zen Browser"] },
    { id: "librewolf", name: "LibreWolf", family: "firefox", mac: [`${LIBRARY}/librewolf/Profiles`], linux: [".librewolf", ".config/librewolf/librewolf", ".var/app/io.gitlab.librewolf-community/.librewolf"] },
    { id: "safari", name: "Safari", family: "safari", mac: ["Library/Safari"], linux: [] },
];

/** The folders looked in, with their browsers. @param {string} home @param {boolean} mac */
function roots(home, mac) {
    return BROWSERS.filter((b) => b.family !== "safari").flatMap((b) => (mac ? b.mac : b.linux).map((dir) => ({ browser: b, root: `${home}/${dir}` })));
}

/** `find`'s arguments: every profile's files, wherever a browser's folder is. @param {string} home @param {boolean} mac */
function lookFor(home, mac) {
    return [...roots(home, mac).map((r) => r.root), "-maxdepth", "2", "-type", "f", "(", "-name", "Bookmarks", "-o", "-name", "AccountBookmarks", "-o", "-name", "History", "-o", "-name", "places.sqlite", ")"];
}

/** The profiles among the files found. @param {string} out @param {string} home @param {boolean} mac @returns {Source[]} */
function sources(out, home, mac) {
    /** @type {Map<string, Source>} */
    const found = new Map();
    const known = roots(home, mac);
    for (const path of out.split("\n")) {
        const at = known.find((r) => path.startsWith(`${r.root}/`));
        if (!at) continue;
        const [dir, file, more] = path.slice(at.root.length + 1).split("/");
        if (!file || more || (at.browser.family === "firefox") !== (file === "places.sqlite")) continue;
        // What Chromium shows before anyone signs in.
        if (dir === "System Profile" || dir === "Guest Profile") continue;
        const id = `${at.root}/${dir}`;
        const s = found.get(id) || { id, browser: at.browser, root: at.root, profile: dir, dir: id, title: at.browser.name, bookmarks: [], history: undefined };
        if (file !== "History") s.bookmarks.push(path);
        if (file === "History" || file === "places.sqlite") s.history = path;
        found.set(id, s);
    }
    return [...found.values()].sort((a, b) => BROWSERS.indexOf(a.browser) - BROWSERS.indexOf(b.browser) || (a.profile < b.profile ? -1 : 1));
}

/** Safari's, which is always tried: macOS says whether it may be read. @param {string} home @returns {Source} */
function safari(home) {
    const browser = BROWSERS.find((b) => b.id === "safari");
    const dir = `${home}/${browser.mac[0]}`;
    return { id: dir, browser, root: dir, profile: "", dir, title: browser.name, bookmarks: [`${dir}/Bookmarks.plist`], history: `${dir}/History.db` };
}

/** What a browser calls its profiles, from Chromium's `Local State`. @param {string} json @returns {Record<string, string>} */
function profileNames(json) {
    try {
        const all = JSON.parse(json);
        const cache = all.profile && all.profile.info_cache ? all.profile.info_cache : {};
        return Object.fromEntries(Object.keys(cache).map((k) => [k, String(cache[k].name || k)]));
    } catch {
        return {};
    }
}

/** Names the profiles of browsers with more than one. @param {Source[]} all @param {Record<string, Record<string, string>>} names by `root` @returns {Source[]} */
function titled(all, names) {
    return all.map((s) => {
        if (all.filter((o) => o.browser === s.browser).length < 2) return s;
        // Firefox: `x8f2k1.default-release`.
        const name = (names[s.root] || {})[s.profile] || (s.browser.family === "firefox" ? s.profile.replace(/^[^.]*\./, "") : s.profile);
        return { ...s, title: `${s.browser.name} · ${name}` };
    });
}

/** The search bar's filter. @param {Source[]} all @returns {Dropdown | undefined} */
function dropdown(all) {
    if (all.length < 2) return undefined;
    return {
        tooltip: "Browser",
        storeValue: true,
        items: [{ title: "All Browsers", value: "", icon: { symbol: "globe" } }, ...all.map((s) => ({ title: s.title, value: s.id, icon: icon(s.browser) }))],
    };
}

/** @param {Browser} b @returns {ImageSpec} */
function icon(b) {
    return { app: b.name, fallback: { symbol: "globe" } };
}

module.exports = { BROWSERS, lookFor, sources, safari, profileNames, titled, dropdown, icon };
