// What a session blocks: apps by name or id, websites by address, and the categories that hold both.
// Pure.

/** @typedef {import("./session").Setup} Setup */
/** @typedef {import("./session").App} App */
/** @typedef {{ id: string, name: string, icon: string, apps: App[], sites: string[] }} Category */

/** @param {string[]} names @returns {App[]} */
const apps = (...names) => names.map((name) => ({ name }));

/** The ones that come with Blood Type. @type {Category[]} */
const CATEGORIES = [
    { id: "social", name: "Social", icon: "users", apps: apps("X", "Twitter", "Facebook", "Instagram", "Threads", "Bluesky", "Ivory", "Mona", "Reddit", "TikTok"), sites: ["x.com", "twitter.com", "facebook.com", "instagram.com", "threads.net", "threads.com", "bsky.app", "mastodon.social", "reddit.com", "tiktok.com", "snapchat.com", "pinterest.com", "tumblr.com", "linkedin.com/feed"] },
    { id: "messages", name: "Messages", icon: "message-circle", apps: apps("Messages", "WhatsApp", "Telegram", "Signal", "Discord", "Messenger", "Beeper", "Slack", "Microsoft Teams"), sites: ["web.whatsapp.com", "web.telegram.org", "discord.com", "messenger.com", "app.slack.com", "teams.microsoft.com"] },
    { id: "games", name: "Games", icon: "gamepad-2", apps: apps("Steam", "Epic Games Launcher", "Battle.net", "GOG Galaxy", "Minecraft", "Roblox", "Chess", "Games", "Lutris", "Heroic Games Launcher", "Bottles"), sites: ["store.steampowered.com", "steamcommunity.com", "epicgames.com", "chess.com", "lichess.org", "roblox.com", "itch.io", "miniclip.com", "nytimes.com/games"] },
    { id: "news", name: "News", icon: "newspaper", apps: apps("News", "NetNewsWire", "Reeder", "Feedly"), sites: ["news.google.com", "news.ycombinator.com", "cnn.com", "bbc.com", "bbc.co.uk", "nytimes.com", "theguardian.com", "washingtonpost.com", "foxnews.com", "reuters.com", "apnews.com", "bloomberg.com", "theverge.com"] },
    { id: "video", name: "Video", icon: "tv", apps: apps("TV", "Netflix", "Prime Video", "Disney+", "Plex", "Twitch", "YouTube", "Stremio"), sites: ["youtube.com", "netflix.com", "twitch.tv", "primevideo.com", "disneyplus.com", "hulu.com", "max.com", "tv.apple.com", "vimeo.com", "crunchyroll.com"] },
    { id: "shopping", name: "Shopping", icon: "shopping-bag", apps: apps("Amazon", "eBay", "Etsy"), sites: ["amazon.com", "amazon.co.uk", "amazon.de", "ebay.com", "etsy.com", "aliexpress.com", "temu.com", "walmart.com", "target.com", "bestbuy.com"] },
];

// Without these there is no way to go on using the computer, or to end the session.
const ALWAYS = new Set([
    "app.bloodtype.bloodtype", "bloodtype", "blood type", "com.apple.finder", "finder", "com.apple.systempreferences", "system settings", "com.apple.loginwindow", "loginwindow",
    "com.apple.dock", "com.apple.controlcenter", "com.apple.notificationcenterui", "com.apple.usernotificationcenter", "com.apple.coreservices.uiagent", "com.apple.securityagent",
    "plasmashell", "org.kde.plasmashell", "kwin_wayland", "ksmserver", "systemsettings", "org.kde.systemsettings", "org.kde.dolphin", "dolphin", "gnome-shell", "org.gnome.nautilus",
]);

/** @param {string} s */
const norm = (s) => s.toLowerCase().replace(/\.(app|desktop)$/, "").trim();
/** `com.valvesoftware.Steam` also answers to `steam`: a Linux window says either. @param {App} a */
const names = (a) => [a.name, a.key || "", /^\w+(\.[\w-]+){2,}$/.test(a.key || "") ? String(a.key).split(".").pop() || "" : ""].map(norm).filter(Boolean);

/** Two ids of the same kind settle it; else a shared name does. @param {App} a @param {App} b */
function sameApp(a, b) {
    const dotted = (/** @type {App} */ x) => /^\w+(\.[\w-]+){2,}$/.test(x.key || "");
    if (dotted(a) && dotted(b)) return norm(String(a.key)) === norm(String(b.key));
    const theirs = names(b);
    return names(a).some((n) => theirs.includes(n));
}

/** @param {App} app */
const always = (app) => [app.name, app.key || ""].some((n) => ALWAYS.has(norm(n)));

/** A website as a rule: no scheme, no `www.`, no query. `undefined` for something that isn't one.
 * @param {string} text @returns {string | undefined} */
function site(text) {
    const t = text.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^(\*\.|www\.)/, "").replace(/[?#].*$/, "").replace(/\/+$/, "");
    return /^([a-z0-9\u0080-\uffff-]+\.)+[a-z0-9\u0080-\uffff-]{2,}(:\d+)?(\/\S*)?$/.test(t) || /^localhost(:\d+)?(\/\S*)?$/.test(t) ? t : undefined;
}

/** Splits a list typed with commas, spaces or lines. @param {string} text @returns {{ sites: string[], wrong: string[] }} */
function sites(text) {
    /** @type {{ sites: string[], wrong: string[] }} */
    const out = { sites: [], wrong: [] };
    for (const word of text.split(/[\s,;]+/).filter(Boolean)) {
        const s = site(word);
        if (!s) out.wrong.push(word);
        else if (!out.sites.includes(s)) out.sites.push(s);
    }
    return out;
}

/** The rule `url` falls under: its host or one above it, and the start of its path. Only web pages have one.
 * @param {string} url @param {string[]} rules @returns {string | undefined} */
function ruleFor(url, rules) {
    const m = /^https?:\/\/(?:[^/@?#]*@)?([^/?#]+)([^?#]*)/i.exec(url);
    if (!m) return undefined;
    const host = m[1].toLowerCase().replace(/^www\./, ""), path = m[2].toLowerCase();
    return rules.find((r) => {
        const cut = r.indexOf("/"), h = cut < 0 ? r : r.slice(0, cut), p = cut < 0 ? "" : r.slice(cut);
        const named = h.includes(":") ? host : host.replace(/:\d+$/, "");
        return (named === h || named.endsWith(`.${h}`)) && (path === p || path.startsWith(`${p}/`) || !p);
    });
}

/** Everything a setup names, its categories opened up. @param {Setup} setup @param {Category[]} own */
function listed(setup, own) {
    const chosen = [...CATEGORIES, ...own].filter((c) => setup.categories.includes(c.id));
    return { apps: [...setup.apps, ...chosen.flatMap((c) => c.apps)], sites: [...new Set([...setup.sites, ...chosen.flatMap((c) => c.sites)])] };
}

/** Whether a session keeps `app` away. A browser is let through when websites are allowed, for without it they couldn't be.
 * @param {"block" | "allow"} mode @param {{ apps: App[], sites: string[] }} list @param {App} app @param {boolean} browser */
function blocksApp(mode, list, app, browser) {
    if (always(app)) return false;
    const named = list.apps.some((a) => sameApp(a, app));
    return mode === "block" ? named : !named && !(browser && list.sites.length > 0);
}

/** The site a session keeps `url` away under, or `undefined`. With no website named, allowing says nothing about them.
 * @param {"block" | "allow"} mode @param {string[]} rules @param {string} url @returns {string | undefined} */
function blocksSite(mode, rules, url) {
    const rule = ruleFor(url, rules);
    if (mode === "block") return rule;
    if (rule || !rules.length) return undefined;
    const m = /^https?:\/\/(?:[^/@?#]*@)?([^/?#:]+)/i.exec(url);
    return m ? m[1].toLowerCase().replace(/^www\./, "") : undefined;
}

module.exports = { CATEGORIES, sameApp, always, site, sites, ruleFor, listed, blocksApp, blocksSite };
