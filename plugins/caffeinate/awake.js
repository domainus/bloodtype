// What keeps the computer awake, and how a stretch of it reads. Pure: init.js runs it.

const { MINUTE, span } = require("../shared/lengths");

/** One stretch: `until` is null for one without an end, `app` the one it lasts as long as.
 * @typedef {{ until: number | null, app?: { pid: number, name: string } }} Stretch */

// The lock lasts as long as the program under it, and that one ends with its input: when Blood Type
// closes it, quits or crashes. The line it prints first says that the lock is held.
const HOLD = "echo on; exec cat";

// Plasma honours systemd's locks for the display and for sleep. GNOME's display looks at its own only.
const LINUX = `set -- systemd-inhibit "--what=$1" --mode=block "--who=Blood Type" "--why=Caffeinate is on" sh -c '${HOLD}'
case "$XDG_CURRENT_DESKTOP" in *GNOME*)
    command -v gnome-session-inhibit >/dev/null && set -- gnome-session-inhibit --inhibit "$GNOME" --app-id app.bloodtype.BloodType --reason "Caffeinate is on" "$@" ;;
esac
exec "$@"`;

/** The program that holds the lock. @param {boolean} mac @param {boolean} display Whether the display stays on too. @returns {[string, string[], ProcessOptions?]} */
function lock(mac, display) {
    if (mac) return ["/usr/bin/caffeinate", [display ? "-di" : "-i", "/bin/sh", "-c", HOLD]];
    return ["sh", ["-c", LINUX, "sh", display ? "idle:sleep" : "sleep"], { env: { GNOME: display ? "idle:suspend" : "suspend" } }];
}

/** `14:30`. @param {number} at */
function clock(at) {
    const d = new Date(at);
    return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** `Until 14:30 · 24 min left`. @param {Stretch} s @param {number} now */
function status(s, now) {
    if (s.app) return `While ${s.app.name} runs`;
    return s.until === null ? "Until you turn it off" : `Until ${clock(s.until)} · ${span(s.until - now)} left`;
}

/** When to look again: at the end, and once a minute for the time left or the app. @param {Stretch} s @param {number} now @returns {number | null} */
function next(s, now) {
    if (s.app) return now + MINUTE;
    if (s.until === null) return null;
    return now + ((s.until - now) % MINUTE || MINUTE) + 50;
}

module.exports = { lock, clock, status, next };
