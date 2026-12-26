// The browsers this plugin knows, where each keeps its data, and what of it was found. Pure.
// Nothing here is ever written to: files are read, and databases from a copy (history.js).

/** @typedef {"chromium" | "firefox" | "safari"} Family */
/** @typedef {{ id: string, name: string, family: Family, mac: string[], linux: string[], names?: string[], marks?: string[] }} Browser
 * `mac` and `linux` are folders under home; `names` are other names its app goes by, and `marks` files
 * under home with more bookmarks than its profiles hold. */
/** One profile of one browser. @typedef {{ id: string, browser: Browser, root: string, profile: string, dir: string, title: string, bookmarks: string[], history: string | undefined }} Source */

const LIBRARY = "Library/Application Support";

/** Where Chromium's kin keep their data: below Application Support, below `.config`, and what their
 * Flatpaks are called, whose own `config` folder holds the same path.
 * @param {string} id @param {string} name @param {string} mac @param {string} [linux] @param {string[]} [flatpaks] @param {{ names?: string[], marks?: string[] }} [more] @returns {Browser} */
const chromium = (id, name, mac, linux, flatpaks = [], more = {}) => ({
    id,
    name,
    family: "chromium",
    mac: mac ? [`${LIBRARY}/${mac}`] : [],
    linux: linux ? [`.config/${linux}`, ...flatpaks.map((f) => `.var/app/${f}/config/${linux}`)] : [],
    ...more,
});
/** @param {string} id @param {string} name @param {string} mac @param {string[]} linux @param {string[]} [names] @returns {Browser} */
const firefox = (id, name, mac, linux, names) => ({ id, name, family: "firefox", mac: [`${LIBRARY}/${mac}/Profiles`], linux, names });

const CHROMIUM = chromium("chromium", "Chromium", "Chromium", "chromium", ["org.chromium.Chromium", "io.github.ungoogled_software.ungoogled_chromium"], { names: ["Chromium Web Browser", "Ungoogled Chromium"] });

/** @type {Browser[]} */
const BROWSERS = [
    // Its bookmarks are in a file of its own beside Chromium's (`fromArdia`).
    { ...chromium("ardia", "Ardia", "com.ardia.browser/Chromium", "ardia"), marks: [`${LIBRARY}/com.ardia.browser/bookmarks-cache.json`, ".local/share/ardia-gpui/bookmarks-cache.json"] },
    chromium("chrome", "Google Chrome", "Google/Chrome", "google-chrome", ["com.google.Chrome"]),
    chromium("chrome-beta", "Google Chrome Beta", "Google/Chrome Beta", "google-chrome-beta"),
    chromium("chrome-dev", "Google Chrome Dev", "Google/Chrome Dev", "google-chrome-unstable", ["com.google.ChromeDev"]),
    chromium("chrome-canary", "Google Chrome Canary", "Google/Chrome Canary", "google-chrome-canary"),
    { ...CHROMIUM, linux: [...CHROMIUM.linux, "snap/chromium/common/chromium"] },
    chromium("brave", "Brave Browser", "BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser", ["com.brave.Browser"], { names: ["Brave", "Brave Web Browser"] }),
    chromium("brave-beta", "Brave Browser Beta", "BraveSoftware/Brave-Browser-Beta", "BraveSoftware/Brave-Browser-Beta"),
    chromium("brave-nightly", "Brave Browser Nightly", "BraveSoftware/Brave-Browser-Nightly", "BraveSoftware/Brave-Browser-Nightly"),
    chromium("edge", "Microsoft Edge", "Microsoft Edge", "microsoft-edge", ["com.microsoft.Edge"]),
    chromium("edge-beta", "Microsoft Edge Beta", "Microsoft Edge Beta", "microsoft-edge-beta"),
    chromium("edge-dev", "Microsoft Edge Dev", "Microsoft Edge Dev", "microsoft-edge-dev", ["com.microsoft.EdgeDev"]),
    chromium("edge-canary", "Microsoft Edge Canary", "Microsoft Edge Canary"),
    chromium("vivaldi", "Vivaldi", "Vivaldi", "vivaldi", ["com.vivaldi.Vivaldi"]),
    chromium("vivaldi-snapshot", "Vivaldi Snapshot", "Vivaldi Snapshot", "vivaldi-snapshot"),
    chromium("opera", "Opera", "com.operasoftware.Opera", "opera", ["com.opera.Opera"]),
    chromium("opera-gx", "Opera GX", "com.operasoftware.OperaGX", "opera-gx"),
    chromium("opera-air", "Opera Air", "com.operasoftware.OperaAir"),
    chromium("ask", "Ask", "AskBrowser"),
    chromium("arc", "Arc", "Arc/User Data"),
    chromium("dia", "Dia", "Dia/User Data"),
    chromium("comet", "Comet", "Comet"),
    chromium("helium", "Helium", "net.imput.helium", "net.imput.helium", ["net.imput.helium"]),
    chromium("thorium", "Thorium", "Thorium", "thorium", [], { names: ["Thorium Browser"] }),
    chromium("yandex", "Yandex", "Yandex/YandexBrowser", "yandex-browser", ["ru.yandex.Browser"], { names: ["Yandex Browser"] }),
    firefox("firefox", "Firefox", "Firefox", [".mozilla/firefox", ".config/mozilla/firefox", ".var/app/org.mozilla.firefox/.mozilla/firefox", ".var/app/org.mozilla.firefox/config/mozilla/firefox", "snap/firefox/common/.mozilla/firefox"], ["Firefox Web Browser", "Firefox Developer Edition", "Firefox Nightly"]),
    firefox("zen", "Zen", "zen", [".zen", ".config/zen", ".var/app/app.zen_browser.zen/.zen", ".var/app/app.zen_browser.zen/config/zen"], ["Zen Browser"]),
    firefox("librewolf", "LibreWolf", "librewolf", [".librewolf", ".config/librewolf/librewolf", ".var/app/io.gitlab.librewolf-community/.librewolf"]),
    firefox("waterfox", "Waterfox", "Waterfox", [".waterfox", ".var/app/net.waterfox.waterfox/.waterfox"]),
    firefox("floorp", "Floorp", "Floorp", [".floorp", ".var/app/one.ablaze.floorp/.floorp"]),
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
        const parts = path.slice(at.root.length + 1).split("/");
        // Opera may keep its one profile in the folder itself.
        const [dir, file, more] = parts.length === 1 ? ["", ...parts] : parts;
        if (more || (at.browser.family === "firefox") !== (file === "places.sqlite")) continue;
        // What Chromium shows before anyone signs in.
        if (dir === "System Profile" || dir === "Guest Profile") continue;
        const id = dir ? `${at.root}/${dir}` : at.root;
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
