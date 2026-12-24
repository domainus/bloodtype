// When the user is free, as text to paste into a message.

const local = require("./local");

const MINUTE = 60e3;
const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/**
 * The free stretches of at least half an hour in working hours, for the next `days` weekdays.
 * @param {{ start: number, end: number }[]} busy in start order; they may overlap
 * @param {number} now @param {[number, number]} hours the first and last hour of work @param {number} days
 * @returns {{ start: number, end: number }[][]} by day; a day with none is empty
 */
function free(busy, now, hours, days) {
    const out = [];
    const d = local.date(now);
    for (let i = 0; out.length < days; i++) {
        const [open, close] = hours.map((h) => local.moment(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate() + i, h));
        const weekday = local.date(open).getUTCDay();
        // A day of work that is over is no answer.
        if (weekday === 0 || weekday === 6 || close <= now) continue;
        const quarter = 15 * MINUTE;
        let at = Math.max(open, Math.ceil(now / quarter) * quarter);
        const slots = [];
        for (const e of [...busy, { start: close, end: close }]) {
            const end = Math.min(e.start, close);
            if (end - at >= 30 * MINUTE) slots.push({ start: at, end });
            at = Math.max(at, e.end);
        }
        out.push(slots);
    }
    return out;
}

/** "UTC−07:00": the reader may be elsewhere. @param {number} ms */
function zone(ms) {
    return `UTC${local.iso(ms).slice(19).replace("-", "−")}`;
}

/** @param {{ start: number, end: number }[][]} days @param {(ms: number) => string} clock */
function text(days, clock) {
    const lines = days.filter((slots) => slots.length).map((slots) => {
        const d = local.date(slots[0].start);
        return `• ${DAYS[d.getUTCDay()]}, ${MONTHS[d.getUTCMonth()]} ${d.getUTCDate()}: ${slots.map((s) => `${clock(s.start)} – ${clock(s.end)}`).join(", ")}`;
    });
    return lines.length ? `I'm free at these times (${zone(days.flat()[0].start)}):\n${lines.join("\n")}` : "";
}

/** A new message to `emails`. @param {string[]} emails @param {string} subject */
function mailto(emails, subject) {
    const to = emails.map((e) => encodeURIComponent(e).replace(/%40/g, "@")).join(",");
    return `mailto:${to}?subject=${encodeURIComponent(subject)}`;
}

module.exports = { free, text, mailto };
