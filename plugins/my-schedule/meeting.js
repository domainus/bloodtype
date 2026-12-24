// An event's meeting link: found in its text, and the addresses that open it. No services here.

/** @typedef {"zoom" | "googleMeet" | "teams" | "webex" | "jitsi" | "whereby" | "chime" | "gotoMeeting" | "blueJeans" | "skype" | "telemost" | "slack" | "faceTime" | "around" | "chorus" | "riverside" | "streamYard" | "generic"} Provider */
/** @typedef {{ provider: Provider, url: string, account?: string }} Link */
/** @typedef {{ provider: Provider, meets: RegExp }} Site */

/** What each service is called, and the colour its icon is drawn in. */
/** @type {Record<Provider, { title: string, color: string }>} */
const LOOKS = {
    zoom: { title: "Zoom", color: "#0B5CFF" },
    googleMeet: { title: "Google Meet", color: "#00AC47" },
    teams: { title: "Microsoft Teams", color: "#6264A7" },
    webex: { title: "Webex", color: "#00BC70" },
    jitsi: { title: "Jitsi", color: "#5E87D4" },
    whereby: { title: "Whereby", color: "#7B61FF" },
    chime: { title: "Amazon Chime", color: "#527FFF" },
    gotoMeeting: { title: "GoTo Meeting", color: "#F98B1D" },
    blueJeans: { title: "BlueJeans", color: "#1C8DFF" },
    skype: { title: "Skype", color: "#0078D7" },
    telemost: { title: "Yandex Telemost", color: "#FF3333" },
    slack: { title: "Slack Huddle", color: "#E01E5A" },
    faceTime: { title: "FaceTime", color: "#32D74B" },
    around: { title: "Around", color: "#FF7A59" },
    chorus: { title: "Chorus", color: "#19B5A5" },
    riverside: { title: "Riverside", color: "#9671FF" },
    streamYard: { title: "StreamYard", color: "#2C6BFF" },
    generic: { title: "Meeting Link", color: "secondaryText" },
};

// Services whose every page but the first is a room.
const ANY_ROOM = /^\/[^/]/;
const ZOOM = /^\/(?:[jsw]|my)\//i;
const TEAMS = /^\/(?:l\/meetup-join|meet)\//i;

/**
 * Who runs meetings where. A subdomain is its parent's (`acme.zoom.us`). `meets` is the paths that
 * are a meeting: a link to anything else there (a download, a sign-up) is no link at all.
 * @type {Map<string, Site>}
 */
const SITES = new Map([
    ["zoom.us", { provider: "zoom", meets: ZOOM }],
    ["zoom.com", { provider: "zoom", meets: ZOOM }],
    ["zoomgov.com", { provider: "zoom", meets: ZOOM }],
    ["meet.google.com", { provider: "googleMeet", meets: /^\/[a-z-]+$/i }],
    ["teams.microsoft.com", { provider: "teams", meets: TEAMS }],
    ["teams.microsoft.us", { provider: "teams", meets: TEAMS }],
    ["teams.live.com", { provider: "teams", meets: TEAMS }],
    ["webex.com", { provider: "webex", meets: ANY_ROOM }],
    ["webex.com.cn", { provider: "webex", meets: ANY_ROOM }],
    ["meet.jit.si", { provider: "jitsi", meets: ANY_ROOM }],
    ["8x8.vc", { provider: "jitsi", meets: ANY_ROOM }],
    ["whereby.com", { provider: "whereby", meets: ANY_ROOM }],
    ["chime.aws", { provider: "chime", meets: ANY_ROOM }],
    ["gotomeeting.com", { provider: "gotoMeeting", meets: ANY_ROOM }],
    ["gotomeet.me", { provider: "gotoMeeting", meets: ANY_ROOM }],
    ["app.goto.com", { provider: "gotoMeeting", meets: ANY_ROOM }],
    ["bluejeans.com", { provider: "blueJeans", meets: ANY_ROOM }],
    ["join.skype.com", { provider: "skype", meets: ANY_ROOM }],
    ["telemost.yandex.ru", { provider: "telemost", meets: ANY_ROOM }],
    ["telemost.yandex.com", { provider: "telemost", meets: ANY_ROOM }],
    ["telemost.360.yandex.ru", { provider: "telemost", meets: ANY_ROOM }],
    ["app.slack.com", { provider: "slack", meets: /^\/huddle\/[^/]/i }],
    ["facetime.apple.com", { provider: "faceTime", meets: /^\/join(?:\/|$)/i }],
    ["around.co", { provider: "around", meets: ANY_ROOM }],
    ["chorus.ai", { provider: "chorus", meets: ANY_ROOM }],
    ["riverside.fm", { provider: "riverside", meets: /^\/studio(?:\/|$)/i }],
    ["riverside.com", { provider: "riverside", meets: /^\/studio(?:\/|$)/i }],
    ["streamyard.com", { provider: "streamYard", meets: ANY_ROOM }],
]);

/** What an address in running text ends before: a space, a quote or a bracket of HTML's. */
const END = /[\s"'<>«»]/;
// An address's host (past any sign-in, short of any port), path and query.
const PARTS = /^https?:\/\/(?:[^/?#@]*@)?([^/?#:]+)(?::\d+)?([^?#]*)(?:\?([^#]*))?/i;
/** What ends a sentence or closes a bracket around an address, rather than being part of it. */
const AFTER = /[.,;:!?)\]}]+$/;

/**
 * Every web address in `text`. Looks for the `://`, which is rare, rather than the `h`, which isn't.
 * @param {string} text
 */
function addresses(text) {
    /** @type {string[]} */
    const found = [];
    for (let at = text.indexOf("://"); at >= 0; at = text.indexOf("://", at + 3)) {
        const before = text.slice(Math.max(0, at - 5), at).toLowerCase();
        const scheme = before === "https" ? 5 : before.endsWith("http") ? 4 : 0;
        if (!scheme) continue;
        const rest = text.slice(at - scheme);
        const end = rest.search(END);
        found.push((end < 0 ? rest : rest.slice(0, end)).replace(AFTER, ""));
        if (end < 0) break;
        at += end - scheme - 3;
    }
    return found;
}

/** @param {string} host @returns {Site | undefined} */
function siteOf(host) {
    for (let name = host.toLowerCase(); ; ) {
        const site = SITES.get(name);
        if (site) return site;
        const dot = name.indexOf(".");
        if (dot < 0) return undefined;
        name = name.slice(dot + 1);
    }
}

/**
 * The link to join an event by: the first to a service we know in any of `fields`, else the first
 * link there is.
 * @param {(string | null | undefined)[]} fields
 * @param {string} [account] Who was invited.
 * @returns {Link | null}
 */
function detect(fields, account) {
    /** @param {Provider} provider @param {string} url @returns {Link} */
    const link = (provider, url) => (account ? { provider, url, account } : { provider, url });
    let other = "";
    for (const text of fields) {
        if (!text) continue;
        for (const url of addresses(text)) {
            const parts = PARTS.exec(url);
            if (!parts) continue;
            const site = siteOf(parts[1]);
            if (!site) other ||= url;
            else if (site.meets.test(parts[2])) return link(site.provider, url);
        }
    }
    return other ? link("generic", other) : null;
}

/**
 * The link for a browser. Google Meet opens as the invited account, which may not be the one the
 * browser is signed in with first.
 * @param {Link} link
 */
function webUrl({ provider, url, account }) {
    if (provider !== "googleMeet" || !account || /[?&]authuser=/.test(url)) return url;
    return `${url}${url.includes("?") ? "&" : "?"}authuser=${encodeURIComponent(account).replaceAll("%40", "@")}`;
}

/**
 * The link for the service's own app, for those that have an address for it.
 * @param {Link} link
 * @returns {string | null}
 */
function appUrl({ provider, url }) {
    if (provider !== "zoom" && provider !== "teams") return null;
    const parts = PARTS.exec(url);
    if (!parts) return null;
    if (provider === "zoom") {
        const number = /^\/[jsw]\/([^/]+)/i.exec(parts[2]);
        const password = parts[3] && /(?:^|&)(pwd=[^&]+)/.exec(parts[3]);
        return number ? `zoommtg://zoom.us/join?confno=${number[1]}${password ? `&${password[1]}` : ""}` : null;
    }
    // The app takes work accounts' meetings, not teams.live.com's.
    if (parts[1].toLowerCase() !== "teams.microsoft.com") return null;
    return `msteams:${parts[2]}${parts[3] ? `?${parts[3]}` : ""}`;
}

module.exports = { detect, webUrl, appUrl, LOOKS };
