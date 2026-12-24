// When an automation runs next. All times of day are the user's local time, so a change to or from
// daylight saving time keeps the clock time.

const local = require("./local");

const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const HOUR = 3600e3;
/** The intervals offered, by their titles. */
const EVERY = { "15 minutes": HOUR / 4, "30 minutes": HOUR / 2, "1 hour": HOUR, "2 hours": 2 * HOUR, "4 hours": 4 * HOUR, "8 hours": 8 * HOUR, "12 hours": 12 * HOUR };

/**
 * `at` is `"HH:MM"`, `label` is `when` in words; `day` counts from Sunday, as `Date.getDay` does.
 * @typedef {{ kind: "once", when: number, label: string } | { kind: "every", ms: number } | { kind: "daily" | "weekdays", at: string } | { kind: "weekly", at: string, day: number }} Schedule
 */

/** "9:05", "09:05" or "9" as "09:05"; undefined when it is no time of day. @param {string} text */
function time(text) {
    const m = /^\s*(\d{1,2})(?:[:.](\d{2}))?\s*(am|pm)?\s*$/i.exec(text);
    if (!m) return undefined;
    let h = Number(m[1]);
    const half = m[3] && m[3].toLowerCase();
    if (half && (h < 1 || h > 12)) return undefined;
    if (half) h = (h % 12) + (half === "pm" ? 12 : 0);
    const min = Number(m[2] || 0);
    return h < 24 && min < 60 ? `${String(h).padStart(2, "0")}:${String(min).padStart(2, "0")}` : undefined;
}

/**
 * The first time after `now` that `s` is due, or null when it never is again.
 * @param {Schedule} s @param {number} now
 * @returns {number | null}
 */
function next(s, now) {
    if (s.kind === "once") return s.when > now ? s.when : null;
    if (s.kind === "every") return now + s.ms;
    const [h, m] = s.at.split(":").map(Number);
    const today = local.date(now);
    for (let i = 0; i <= 7; i++) {
        const at = local.moment(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate() + i, h, m);
        const day = local.date(at).getUTCDay();
        if (at <= now) continue;
        if (s.kind === "weekdays" && (day === 0 || day === 6)) continue;
        if (s.kind === "weekly" && day !== s.day) continue;
        return at;
    }
    return null;
}

/** "Dec 24, 09:00" @param {number} ms */
function stamp(ms) {
    const d = local.date(ms);
    const month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][d.getUTCMonth()];
    return `${month} ${d.getUTCDate()}, ${String(d.getUTCHours()).padStart(2, "0")}:${String(d.getUTCMinutes()).padStart(2, "0")}`;
}

/** The schedule in words. @param {Schedule} s */
function describe(s) {
    switch (s.kind) {
        case "once": return `Once, ${s.label}`;
        case "every": return `Every ${(Object.entries(EVERY).find(([, ms]) => ms === s.ms) || [`${s.ms / 60e3} minutes`])[0].replace(/^1 /, "")}`;
        case "daily": return `Every day at ${s.at}`;
        case "weekdays": return `Weekdays at ${s.at}`;
        case "weekly": return `${DAYS[s.day]}s at ${s.at}`;
    }
}

module.exports = { DAYS, EVERY, time, next, stamp, describe };
