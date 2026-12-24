// Finding an event's meeting link, and the URL that opens it: pure, no services. A port of
// Tinycast's `Tinycast/Features/Calendar/Model/MeetingLink.swift` (AGPL-3.0-or-later, as this
// folder is; see LICENSE), whose `docs/features/calendar.md` explains each rule.

/** @typedef {"zoom" | "googleMeet" | "teams" | "webex" | "jitsi" | "whereby" | "chime" | "gotoMeeting" | "blueJeans" | "skype" | "telemost" | "slack" | "faceTime" | "around" | "chorus" | "riverside" | "streamYard" | "generic"} Provider */
/** @typedef {{ provider: Provider, url: string, account?: string }} Link */

/** @type {Record<Provider, string>} */
const TITLES = {
    zoom: "Zoom",
    googleMeet: "Google Meet",
    teams: "Microsoft Teams",
    webex: "Webex",
    jitsi: "Jitsi",
    whereby: "Whereby",
    chime: "Amazon Chime",
    gotoMeeting: "GoTo Meeting",
    blueJeans: "BlueJeans",
    skype: "Skype",
    telemost: "Yandex Telemost",
    slack: "Slack Huddle",
    faceTime: "FaceTime",
    around: "Around",
    chorus: "Chorus",
    riverside: "Riverside",
    streamYard: "StreamYard",
    generic: "Meeting Link",
};

// Each provider's colour, for its icon in a row. Tinycast ships no brand artwork either: the
// icon is a plain camera, and the colour and name say which service it is.
/** @type {Record<Provider, string>} */
const COLORS = {
    zoom: "#2D8CFF",
    googleMeet: "#34A853",
    teams: "#7B83EB",
    webex: "#07C160",
    jitsi: "#1D76BA",
    whereby: "#6A5AE0",
    chime: "#3F8CFF",
    gotoMeeting: "#F68D2E",
    blueJeans: "#2C6EF2",
    skype: "#00AFF0",
    telemost: "#FC3F1D",
    slack: "#E01E5A",
    faceTime: "#32D74B",
    around: "#FF7A59",
    chorus: "#19B5A5",
    riverside: "#9671FF",
    streamYard: "#2C6BFF",
    generic: "secondaryText",
};

// Host suffixes, matched whole or as a subdomain. Disjoint by construction.
/** @type {[Provider, string[]][]} */
const HOSTS = [
    ["zoom", ["zoom.us", "zoom.com", "zoomgov.com"]],
    ["googleMeet", ["meet.google.com"]],
    ["teams", ["teams.microsoft.com", "teams.microsoft.us", "teams.live.com"]],
    ["webex", ["webex.com", "webex.com.cn"]],
    ["jitsi", ["meet.jit.si", "8x8.vc"]],
    ["whereby", ["whereby.com"]],
    ["chime", ["chime.aws"]],
    ["gotoMeeting", ["gotomeeting.com", "gotomeet.me", "app.goto.com"]],
    ["blueJeans", ["bluejeans.com"]],
    ["skype", ["join.skype.com"]],
    ["telemost", ["telemost.yandex.ru", "telemost.yandex.com", "telemost.360.yandex.ru"]],
    ["slack", ["app.slack.com"]],
    ["faceTime", ["facetime.apple.com"]],
    ["around", ["around.co"]],
    ["chorus", ["chorus.ai"]],
    ["riverside", ["riverside.fm", "riverside.com"]],
    ["streamYard", ["streamyard.com"]],
];

const TERMINATORS = " \t\n\r\"'<>«» ";
const TRAILING_NOISE = ".,;:)]}!?";

/** The http(s) runs in `text`, trailing punctuation trimmed: `(https://whereby.com/acme).` gives the URL alone. */
function webUrls(text) {
    const found = [];
    const lower = text.toLowerCase();
    let cursor = 0;
    for (;;) {
        const start = lower.indexOf("http", cursor);
        if (start < 0) break;
        let end = start;
        while (end < text.length && !TERMINATORS.includes(text[end])) end++;
        let candidate = text.slice(start, end);
        while (candidate && TRAILING_NOISE.includes(candidate[candidate.length - 1])) candidate = candidate.slice(0, -1);
        const l = candidate.toLowerCase();
        if (l.startsWith("http://") || l.startsWith("https://")) found.push(candidate);
        cursor = end > start ? end : start + 1;
    }
    return found;
}

/** `url`'s host, path and query, or null when it isn't http(s). */
function parts(url) {
    const m = /^https?:\/\/([^/?#]+)([^?#]*)(\?[^#]*)?/i.exec(url);
    if (!m) return null;
    const host = m[1].replace(/^[^@]*@/, "").replace(/:\d+$/, "").toLowerCase();
    return { host, path: m[2] || "/", query: m[3] ? m[3].slice(1) : "" };
}

/** Whether the path shape is a meeting rather than a download page or a dial-in helper. */
function admits(provider, path) {
    const segments = path.split("/").filter(Boolean).map((s) => s.toLowerCase());
    switch (provider) {
        case "zoom":
            return segments.some((s) => ["j", "w", "s", "my"].includes(s));
        case "googleMeet":
            return segments.length === 1 && segments[0] !== "tel";
        case "teams":
            return segments.includes("meetup-join") || segments.includes("meet");
        case "telemost":
            return segments[0] === "j" && segments.length > 1;
        case "slack":
            return segments[0] === "huddle" && segments.length > 1;
        case "faceTime":
            return segments[0] === "join";
        case "riverside":
            return segments[0] === "studio";
        default:
            return segments.length > 0;
    }
}

/** A URL's provider; null when a known host fails its path rule (`zoom.us/download` is no meeting). */
function classify(url) {
    const p = parts(url);
    if (!p) return null;
    const hit = HOSTS.find(([, suffixes]) => suffixes.some((s) => p.host === s || p.host.endsWith("." + s)));
    if (!hit) return "generic";
    return admits(hit[0], p.path) ? hit[0] : null;
}

/**
 * The meeting link among `fields`, in precedence order (URL, location, notes). A named provider
 * anywhere beats a bare link found earlier, so a "reset your password" URL at the top of an
 * invite never wins over the Meet link below it.
 * @param {(string | null | undefined)[]} fields
 * @param {string} [account]
 * @returns {Link | null}
 */
function detect(fields, account) {
    /** @type {Link | null} */
    let fallback = null;
    for (const field of fields) {
        if (!field) continue;
        for (const url of webUrls(field)) {
            const provider = classify(url);
            if (!provider) continue;
            if (provider !== "generic") return { provider, url, account };
            if (!fallback) fallback = { provider, url, account };
        }
    }
    return fallback;
}

/**
 * The link to open in a browser: a Google Meet link names the account whose calendar carried it
 * (`authuser`), so someone signed into several Google accounts doesn't land on the chooser. A
 * link that names its own account was written deliberately and is left alone.
 * @param {Link} link
 */
function webUrl(link) {
    if (link.provider !== "googleMeet" || !link.account || /[?&]authuser=/.test(link.url)) return link.url;
    const encoded = encodeURIComponent(link.account).replace(/%40/g, "@");
    return link.url + (link.url.includes("?") ? "&" : "?") + "authuser=" + encoded;
}

/**
 * The desktop app's own URL, only where Apple's handlers make the rewrite unambiguous (Zoom and
 * Teams); null means open the web.
 * @param {Link} link
 */
function appUrl(link) {
    const p = parts(link.url);
    if (!p) return null;
    if (link.provider === "zoom") {
        const segments = p.path.split("/").filter(Boolean);
        const marker = segments.findIndex((s) => ["j", "w", "s"].includes(s.toLowerCase()));
        const conference = marker >= 0 ? segments[marker + 1] : undefined;
        if (!conference) return null;
        const pwd = p.query.split("&").find((kv) => kv.startsWith("pwd="));
        return `zoommtg://zoom.us/join?confno=${conference}${pwd ? "&" + pwd : ""}`;
    }
    if (link.provider === "teams" && p.host.endsWith("teams.microsoft.com")) {
        return "msteams:" + p.path + (p.query ? "?" + p.query : "");
    }
    return null;
}

module.exports = { detect, webUrl, appUrl, TITLES, COLORS };
