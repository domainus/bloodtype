// What the background tasks decide, from the events and the time alone: what the menu bar shows, which
// meeting to join or ask about, and when to look again.

const { MINUTE, DAY, clock, duration, midnight, minutesUntil } = require("./local");
const meeting = require("./meeting");

/** The event's meeting link: its URL, location and notes in that order. @param {CalendarEvent} e */
const linkOf = (e) => meeting.detect([e.url, e.location, e.notes], e.account);

/** What counts as happening: timed, not declined (Tinycast's `UpcomingWindow.agenda`). @param {CalendarEvent} e */
const counts = (e) => !e.allDay && e.status !== "declined";

/** "Show events in the menu bar": how many minutes before it starts an event shows. @type {Record<string, number>} */
const SHOWS = {
    "When it starts": 0,
    "2 minutes before": 2,
    "5 minutes before": 5,
    "10 minutes before": 10,
    "15 minutes before": 15,
    "30 minutes before": 30,
    "1 hour before": 60,
    "Upcoming events": 24 * 60,
    Always: 24 * 60,
};
/** "Hide the current event": how many minutes after it starts. @type {Record<string, number>} */
const HIDES = { "When it ends": Infinity, "2 minutes after it starts": 2, "5 minutes after it starts": 5, "10 minutes after it starts": 10, "15 minutes after it starts": 15 };

/** This long before it starts, the next event takes the place of the one that runs. */
const HANDOVER = 5 * MINUTE;
const LONGEST_TITLE = 28;
const MOST_ROWS = 15;

/** @param {string} text */
const short = (text) => (text.length > LONGEST_TITLE ? `${text.slice(0, LONGEST_TITLE - 1).trimEnd()}…` : text);
/** @param {CalendarEvent} e */
const named = (e) => e.title || "(No Title)";

/** @typedef {{ show: string, linksOnly: boolean, hide: string }} Settings */

/**
 * The event the menu bar shows at `now`, and the next moment that may change.
 * @param {CalendarEvent[]} events in start order @param {Settings} settings @param {number} now @param {string[]} dismissed
 * @returns {{ event?: CalendarEvent, next: number }}
 */
function current(events, settings, now, dismissed) {
    const lead = SHOWS[settings.show] * MINUTE;
    const stay = (HIDES[settings.hide] ?? Infinity) * MINUTE;
    const shown = events
        .filter((e) => counts(e) && !dismissed.includes(e.id) && (!settings.linksOnly || linkOf(e)))
        .map((event) => ({ event, from: event.start - lead, to: Math.min(event.end, event.start + stay) }))
        .filter((s) => s.to > now);
    const running = shown.filter((s) => s.event.start <= now).pop();
    const coming = shown.find((s) => s.event.start > now && s.from <= now);
    const event = (coming && (!running || coming.event.start - now <= HANDOVER) ? coming : running)?.event;

    const edges = shown.flatMap((s) => [s.from, s.to, s.event.start, s.event.start - HANDOVER]);
    // The day turns.
    edges.push(midnight(now, 1));
    if (event && event.start > now) {
        // The countdown counts minutes in the last hour, and tells the time before.
        const left = minutesUntil(event.start, now);
        edges.push(left > 60 ? event.start - 60 * MINUTE : event.start - (left - 1) * MINUTE);
    }
    return { event, next: Math.min(...edges.filter((t) => t > now)) };
}

/** What stands beside the icon. @param {CalendarEvent} e @param {number} now */
function title(e, now) {
    if (e.start <= now) return `${short(named(e))} · now`;
    const left = minutesUntil(e.start, now);
    const day = e.start >= midnight(now, 1) ? "tomorrow " : "";
    return `${short(named(e))} · ${left <= 60 ? `in ${duration(left)}` : `${day}${clock(e.start)}`}`;
}

/** @param {CalendarEvent} e @param {boolean} mac @returns {MenuBarRow} */
function row(e, mac) {
    const text = `${e.allDay ? "All day" : `${clock(e.start)} – ${clock(e.end)}`}   ${short(named(e))}`;
    const link = linkOf(e);
    if (link) return { title: text, command: "join-event", context: { link } };
    return mac ? { title: text, command: "open-event", context: { itemId: e.itemId } } : { title: text, command: "schedule" };
}

/**
 * The menu bar's item, or none, and when to work it out again.
 * @param {CalendarEvent[]} events today's and tomorrow's, in start order @param {Settings} settings
 * @param {number} now @param {string[]} dismissed @param {boolean} mac
 * @returns {{ item?: MenuBarItem, next: number | null }}
 */
function plan(events, settings, now, dismissed, mac) {
    if (SHOWS[settings.show] === undefined) return { next: null };
    const { event, next } = current(events, settings, now, dismissed);
    if (!event && settings.show !== "Always") return { next };

    /** @type {MenuBarRow[]} */
    const rows = [];
    if (event) {
        const link = linkOf(event);
        if (link) rows.push({ title: `Join ${meeting.TITLES[link.provider]}`, command: "join-event", context: { link } });
        rows.push({ title: `Dismiss “${short(named(event))}”`, command: "dismiss-event", context: { id: event.id } }, { type: "separator" });
    }
    const tomorrow = midnight(now, 1);
    const left = events.filter((e) => e.end > now && e.status !== "declined").slice(0, MOST_ROWS);
    for (const [name, list] of /** @type {[string, CalendarEvent[]][]} */ ([["Today", left.filter((e) => e.start < tomorrow)], ["Tomorrow", left.filter((e) => e.start >= tomorrow)]])) {
        if (list.length) rows.push({ type: "header", title: name }, ...list.map((e) => row(e, mac)), { type: "separator" });
    }
    if (!left.length) rows.push({ title: "Nothing else today or tomorrow" }, { type: "separator" });
    rows.push({ title: "Open My Schedule", command: "schedule" });
    if (mac) rows.push({ title: "Open Calendar", command: "open-event" });
    return {
        item: {
            id: "agenda",
            icon: { asset: "assets/calendar.png" },
            title: event ? title(event, now) : "",
            tooltip: event ? `${named(event)}, ${clock(event.start)} – ${clock(event.end)}` : "My Schedule",
            rows,
        },
        next,
    };
}

/**
 * The next meeting to join or ask about, and when. Only what the user is going to is joined unasked.
 * @param {CalendarEvent[]} events in start order @param {{ lead?: number, auto: boolean }} settings `lead`: minutes, none to never ask
 * @param {number} now @param {Set<string>} done
 * @returns {{ event: CalendarEvent, at: number, joins: boolean } | undefined}
 */
function due(events, settings, now, done) {
    const all = events.filter((e) => counts(e) && !done.has(e.id) && linkOf(e)).flatMap((event) => {
        // "none" with guests is a calendar file that doesn't say who its owner is.
        const going = event.status === "accepted" || event.status === "organizer" || (event.status === "none" && !event.attendees);
        const joins = settings.auto && going;
        if (!joins && settings.lead === undefined) return [];
        return [{ event, at: event.start - (joins ? 0 : settings.lead || 0) * MINUTE, joins }];
    });
    // One missed by more than a minute (asleep, or Blood Type just started) is over with.
    return all.filter((d) => d.at >= now - MINUTE).sort((a, b) => a.at - b.at)[0];
}

module.exports = { linkOf, counts, plan, due, SHOWS, HIDES, DAY };
