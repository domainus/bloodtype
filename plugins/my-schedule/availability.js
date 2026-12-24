// When the user is free, as text to paste into a message.

const local = require("./local");

const { MINUTE } = local;

/**
 * The free stretches of at least half an hour in working hours, for the next `days` weekdays.
 * @param {{ start: number, end: number }[]} busy in start order; they may overlap
 * @param {number} now @param {[number, number]} hours the first and last hour of work @param {number} days
 * @returns {{ start: number, end: number }[][]} by day; a day with none is empty
 */
function free(busy, now, hours, days) {
    const out = [];
    const d = new Date(now);
    for (let i = 0; out.length < days; i++) {
        const [open, close] = hours.map((h) => local.moment(d.getFullYear(), d.getMonth(), d.getDate() + i, h));
        const weekday = new Date(open).getDay();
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
        return `• ${local.shortDay(slots[0].start)}: ${slots.map((s) => `${clock(s.start)} – ${clock(s.end)}`).join(", ")}`;
    });
    return lines.length ? `I'm free at these times (${zone(days.flat()[0].start)}):\n${lines.join("\n")}` : "";
}

/** A new message to `emails`. @param {string[]} emails @param {string} subject */
function mailto(emails, subject) {
    const to = emails.map((e) => encodeURIComponent(e).replace(/%40/g, "@")).join(",");
    return `mailto:${to}?subject=${encodeURIComponent(subject)}`;
}

module.exports = { free, text, mailto };
