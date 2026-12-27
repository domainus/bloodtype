// Lengths of time as people type and read them, for Focus and Caffeinate.

const MINUTE = 60000;
// Raycast's limit for a focus session.
const LONGEST = 24 * 60 * MINUTE;

/** A length as typed: `25`, `1h 30m`, `1.5 hours`, `until 16:30`, `until 4:30pm`; nothing is no limit.
 * @param {string} text @param {Date} now @returns {number | null | undefined} Minutes, null without a limit, `undefined` when it doesn't read. */
function minutes(text, now) {
    const t = text.trim().toLowerCase();
    if (!t || t === "no limit") return null;
    /** @param {number} n */
    const good = (n) => (n > 0 && n * MINUTE <= LONGEST ? n : undefined);
    const at = /^(?:until|till|to)\s+(\d{1,2})(?::(\d\d))?\s*(am|pm)?$/.exec(t);
    if (at) {
        let h = Number(at[1]);
        const m = Number(at[2] || 0);
        if (h > 23 || m > 59 || (at[3] && (h < 1 || h > 12))) return undefined;
        if (at[3]) h = (h % 12) + (at[3] === "pm" ? 12 : 0);
        const end = new Date(now.getTime());
        end.setHours(h, m, 0, 0);
        if (end.getTime() <= now.getTime()) end.setDate(end.getDate() + 1);
        return good((end.getTime() - now.getTime()) / MINUTE);
    }
    const plain = /^(\d+(?:\.\d+)?)$/.exec(t);
    if (plain) return good(Number(plain[1]));
    const m = /^(?:(\d+(?:\.\d+)?)\s*h(?:(?:ou)?rs?)?)?\s*(?:(\d+(?:\.\d+)?)\s*(?:m(?:in(?:ute)?s?)?)?)?$/.exec(t);
    return m && (m[1] || m[2]) ? good(Number(m[1] || 0) * 60 + Number(m[2] || 0)) : undefined;
}

/** `25 min`, `1 h 5 min`; the minute under way counts. @param {number} time */
function span(time) {
    const all = Math.max(1, Math.ceil(time / MINUTE)), h = Math.floor(all / 60), m = all % 60;
    return [h ? `${h} h` : "", m || !h ? `${m} min` : ""].filter(Boolean).join(" ");
}

module.exports = { MINUTE, LONGEST, minutes, span };
