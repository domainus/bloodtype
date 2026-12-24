// An extension, from the store's API or from its package.json, cut down to what the store shows.

/**
 * @typedef {{ id: string, name: string, title: string, description: string, author: string, handle: string,
 *   icon?: string, darkIcon?: string, downloads: number, url: string, source: string, path: string,
 *   commit: string, updated: number, platforms: string[], categories: string[], tree?: string, shots?: string[],
 *   commands: { title: string, description: string, mode: string }[] }} Listing
 *
 * `tree` is the version of the extension's own files. Only a listing from GitHub has it: its `commit` is the
 * repository's, which changes with every other extension too.
 */

/** `extensions/timers/` is `raycast-timers` here: the id tools/raycast/src/store.ts gives it.
 * @param {string} path */
function idOf(path) {
    const name = path.replace(/\/+$/, "").split("/").pop() || "";
    return "raycast-" + name.replace(/([a-z0-9])([A-Z])/g, "$1-$2").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^[^a-z]+|-+$/g, "");
}

/** @param {any} v */
const text = (v) => (typeof v === "string" ? v : "");
/** @param {any} v @returns {string[]} */
const texts = (v) => (Array.isArray(v) ? v.filter((x) => typeof x === "string") : []);
/** @param {any} v */
const link = (v) => (/^https:\/\/[^\s"'()<>]+$/.test(text(v)) ? v : undefined);
/** @param {any} v */
const commandsOf = (v) => (Array.isArray(v) ? v : []).filter((c) => c && text(c.title)).map((c) => ({ title: c.title, description: text(c.description), mode: text(c.mode) }));
/** @param {(Listing | null)[]} all @returns {Listing[]} */
const keep = (all) => /** @type {Listing[]} */ (all.filter((x) => x));

/** One extension of the API, or null when it doesn't have what an install needs. @param {any} x @returns {Listing | null} */
function listing(x) {
    if (!x || typeof x !== "object") return null;
    const path = text(x.relative_path).replace(/\/+$/, "");
    if (!text(x.name) || !text(x.title) || !/^extensions\/[A-Za-z0-9][\w.-]*$/.test(path) || !/^[0-9a-f]{40}$/.test(text(x.commit_sha))) return null;
    const icons = x.icons || {}, by = x.owner || x.author || {}, handle = text(by.handle), dark = link(icons.dark);
    return {
        id: idOf(path), name: x.name, title: x.title, description: text(x.description),
        author: text(by.name) || handle, handle,
        icon: link(icons.light) || dark, darkIcon: dark,
        downloads: Number(x.download_count) || 0,
        url: link(x.store_url) || storePage(handle, x.name),
        source: link(x.source_url) || `https://github.com/raycast/extensions/tree/${x.commit_sha}/${path}`,
        path, commit: x.commit_sha,
        updated: (Number(x.updated_at) || 0) * 1000,
        platforms: texts(x.platforms).length ? texts(x.platforms) : ["macOS"],
        categories: texts(x.categories),
        commands: commandsOf(x.commands),
    };
}

/** One extension from its package.json in the repository, at `commit`.
 * @param {any} pkg @param {string} folder @param {string} commit @param {string} tree @returns {Listing | null} */
function fromPackage(pkg, folder, commit, tree) {
    if (!pkg || !text(pkg.name) || !text(pkg.title)) return null;
    const path = `extensions/${folder}`, handle = text(pkg.owner) || text(pkg.author);
    const icon = /^[\w@. -]+\.(png|jpe?g|svg|webp)$/i.test(text(pkg.icon)) ? `https://raw.githubusercontent.com/raycast/extensions/${commit}/${path}/assets/${encodeURIComponent(pkg.icon)}` : undefined;
    return {
        id: idOf(path), name: pkg.name, title: pkg.title, description: text(pkg.description), author: handle, handle, icon, darkIcon: undefined,
        downloads: 0, url: storePage(handle, pkg.name), source: `https://github.com/raycast/extensions/tree/${commit}/${path}`,
        path, commit, tree, updated: 0,
        platforms: texts(pkg.platforms).length ? texts(pkg.platforms) : ["macOS"],
        categories: texts(pkg.categories), commands: commandsOf(pkg.commands),
    };
}

/** @param {string} handle @param {string} name */
function storePage(handle, name) { return `https://www.raycast.com/${encodeURIComponent(handle)}/${encodeURIComponent(name)}`; }

/** What tells one version of an extension from another. @param {Listing} x */
function version(x) { return x.tree || x.commit; }

/** Whether `x` is newer than what was installed. The API and GitHub count versions differently, so an
 * extension installed from one and seen in the other counts as old only when a date says so.
 * @param {{ commit: string, at?: number, listing: Listing }} mine @param {Listing} x */
function outdated(mine, x) {
    /** @type {Partial<Listing>} */
    const was = mine.listing || {};
    if (!x.commit || x.commit === mine.commit) return false;
    if (x.tree) return !!was.tree && was.tree !== x.tree;
    if (was.tree) return !!mine.at && x.updated > mine.at;
    return true;
}

/** The service each of these signs in to. The lists don't say it, so these are the popular ones whose source
 * was read; others are learned when they are built. @type {Record<string, string>} */
const SIGN_INS = {
    "raycast-github": "GitHub", "raycast-google-calendar": "Google", "raycast-google-workspace": "Google", "raycast-jira": "Jira",
    "raycast-linear": "Linear", "raycast-music": "Apple Music", "raycast-notion": "Notion", "raycast-pomodoro": "Slack",
    "raycast-slack": "Slack", "raycast-spotify-player": "Spotify", "raycast-todoist": "Todoist", "raycast-zoom": "Zoom",
};

/** 136366 is `136k`. @param {number} n */
function short(n) {
    if (n >= 1e6) return (n / 1e6).toFixed(1).replace(/\.0$/, "") + "M";
    if (n >= 1e4) return Math.round(n / 1e3) + "k";
    if (n >= 1e3) return (n / 1e3).toFixed(1).replace(/\.0$/, "") + "k";
    return String(n);
}

/** Text from the store, with nothing in it read as Markdown. @param {string} text */
function plain(text) {
    return text.replace(/\s+/g, " ").replace(/([\\`*_\[\]<>#|~!])/g, "\\$1").trim();
}

module.exports = { listing, fromPackage, keep, version, outdated, SIGN_INS, short, plain };
