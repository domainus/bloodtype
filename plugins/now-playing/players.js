// Asking the players what they play, and telling them to go on: which program to run, and what its
// answer says. Nothing here runs anything, so it can be tested.
//
// macOS has no public API for whatever plays now, so only Music and Spotify are asked, by Apple
// events and only while they run: `running()` neither starts an app nor needs a permission.
// On Linux every player speaks MPRIS on the session bus.

/**
 * @typedef {{ player: string, playing: boolean, title: string, artist: string, art?: Image, progress?: number }} Track
 * @typedef {"toggle" | "next" | "previous"} Control
 */

const MAC = `function run([wanted, control]) {
    let paused = null, refused = null, answered = false;
    for (const name of wanted ? [wanted] : ["Music", "Spotify"]) {
        let app;
        try { app = Application(name); if (!app.running()) continue; } catch { continue; }
        if (control) { ({ toggle: () => app.playpause(), next: () => app.nextTrack(), previous: () => app.previousTrack() })[control](); return ""; }
        let now;
        try {
            const state = app.playerState();
            answered = true;
            if (state !== "playing" && state !== "paused") continue;
            const t = app.currentTrack;
            now = { player: name, playing: state === "playing", title: t.name(), artist: t.artist(), position: app.playerPosition(), length: name === "Spotify" ? t.duration() / 1000 : t.duration() };
            if (name === "Spotify") now.art = t.artworkUrl();
        } catch (e) { refused = refused || e; continue; }
        if (now.playing) return JSON.stringify(now);
        paused = paused || now;
    }
    // One player that may not be asked doesn't hide the other; with no answer at all, say why.
    if (refused && !answered) throw refused;
    return paused ? JSON.stringify(paused) : "";
}`;

/** The arguments for `osascript`. @param {string} [player] @param {Control} [control] */
const macArgs = (player, control) => ["-l", "JavaScript", "-e", MAC, ...(player && control ? [player, control] : [])];

/** @param {number} position @param {number} length */
const share = (position, length) => (length > 0 && position >= 0 ? Math.min(1, position / length) : undefined);

/** @param {string} stdout @returns {Track | null} */
function readMac(stdout) {
    if (!stdout.trim()) return null;
    const t = JSON.parse(stdout);
    return { player: t.player, playing: t.playing, title: t.title, artist: t.artist, art: t.art ? { url: t.art, fallback: { app: t.player } } : { app: t.player }, progress: share(t.position, t.length) };
}

const MPRIS = "org.mpris.MediaPlayer2";
const PLAYER = `${MPRIS}.Player`;
const PATH = "/org/mpris/MediaPlayer2";
const BUS = ["--user", "--json=short", "--timeout=2", "call"];

const listArgs = [...BUS, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames"];
/** @param {string} name */
const trackArgs = (name) => [...BUS, name, PATH, "org.freedesktop.DBus.Properties", "GetAll", "s", PLAYER];
/** @param {string} name @param {Control} control */
const controlArgs = (name, control) => [...BUS, name, PATH, PLAYER, { toggle: "PlayPause", next: "Next", previous: "Previous" }[control]];

/** The players on the bus. @param {string} stdout @returns {string[]} */
const readList = (stdout) => JSON.parse(stdout).data[0].filter((/** @type {string} */ n) => n.startsWith(MPRIS + "."));

/** @param {string} name @param {string} stdout @returns {Track | null} */
function readTrack(name, stdout) {
    const all = JSON.parse(stdout).data[0];
    const status = all.PlaybackStatus && all.PlaybackStatus.data;
    const about = (all.Metadata && all.Metadata.data) || {};
    /** @param {string} key */
    const of = (key) => about[key] && about[key].data;
    const title = of("xesam:title");
    if ((status !== "Playing" && status !== "Paused") || !title) return null;
    const art = String(of("mpris:artUrl") || "");
    return {
        player: name,
        playing: status === "Playing",
        title,
        artist: (of("xesam:artist") || []).join(", "),
        art: art.startsWith("file://") ? { file: decodeURIComponent(art.slice(7)) } : /^https?:/.test(art) ? { url: art } : undefined,
        // Not every player tells where it is.
        progress: all.Position ? share(all.Position.data, of("mpris:length")) : undefined,
    };
}

/** The one to show: what plays, before what is paused. @param {(Track | null)[]} tracks */
const best = (tracks) => tracks.find((t) => t && t.playing) || tracks.find(Boolean) || null;

module.exports = { macArgs, readMac, listArgs, trackArgs, controlArgs, readList, readTrack, best };
