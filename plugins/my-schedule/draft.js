// Between an event and the form that makes or changes one.

const local = require("./local");
const { MINUTE } = local;

/** The reminder choices, in minutes before the start. @type {Record<string, number | null>} */
const REMINDERS = { None: null, "When it starts": 0, "5 minutes before": 5, "10 minutes before": 10, "15 minutes before": 15, "30 minutes before": 30, "1 hour before": 60, "1 day before": 24 * 60 };
/** An event doesn't say what reminders it has. */
const KEEP = "As it is";

/** The calendars as a form lists them: two of one name are told apart by a number. @param {CalendarInfo[]} calendars @returns {string[]} */
function names(calendars) {
    const all = calendars.map((c) => `${c.title} · ${c.source}`);
    return all.map((name, i) => {
        const before = all.slice(0, i).filter((n) => n === name).length;
        return before ? `${name} (${before + 1})` : name;
    });
}

/** The last moment that is still the event's: an all-day one may end at the next midnight. @param {CalendarEvent} e */
const lastOf = (e) => (e.allDay ? Math.max(e.start, e.end - 1) : e.end);

/** @param {string | null | undefined} text */
const moment = (text) => (text ? new Date(String(text)).getTime() : NaN);
/** Two times the form can't tell apart. @param {number} a @param {number} b */
const same = (a, b) => Math.floor(a / MINUTE) === Math.floor(b / MINUTE);

/** `meet.example.org/x` as a link. @param {string} text */
const linked = (text) => (!text || /^[a-z][a-z0-9+.-]*:/i.test(text) ? text : `https://${text}`);

/**
 * The form's fields.
 * @param {CalendarInfo[]} calendars those that can be written to @param {CalendarEvent | undefined} e the event to change
 * @param {Record<string, string>} errors @param {number} now @returns {FormField[]}
 */
function fields(calendars, e, errors, now) {
    const half = 30 * MINUTE;
    const start = e ? e.start : Math.ceil(now / half) * half;
    const listed = names(calendars);
    const own = e ? calendars.findIndex((c) => c.id === e.calendar) : -1;
    /** @type {FormField[]} */
    const all = [
        { id: "title", title: "Title", type: "text", placeholder: "Lunch with Sam", value: e ? e.title : "", error: errors.title, autoFocus: true },
        { id: "allDay", title: "All Day", type: "checkbox", placeholder: "It takes whole days", value: !!(e && e.allDay) },
        { id: "start", title: "Starts", type: "datetime", value: local.iso(start), error: errors.start },
        { id: "end", title: "Ends", type: "datetime", value: local.iso(e ? lastOf(e) : start + 2 * half), error: errors.end },
        { id: "calendar", title: "Calendar", type: "dropdown", options: listed, value: listed[Math.max(own, 0)], storeValue: !e, error: errors.calendar },
        { id: "location", title: "Location", type: "text", value: (e && e.location) || "" },
        { id: "url", title: "Link", type: "text", placeholder: "https://", value: (e && e.url) || "" },
        { id: "reminder", title: "Reminder", type: "dropdown", options: [...(e ? [KEEP] : []), ...Object.keys(REMINDERS)], value: e ? KEEP : "None", storeValue: !e },
        { id: "notes", title: "Notes", type: "textarea", value: (e && e.notes) || "" },
        { id: "invite", type: "description", text: "To invite people, open the event in Calendar once it is saved." },
    ];
    return all;
}

/**
 * What to save, or what is wrong by field. Of an event that is there, only what the user changed.
 * @param {Record<string, any>} values @param {CalendarInfo[]} calendars @param {CalendarEvent} [e]
 * @returns {{ errors: Record<string, string>, draft: CalendarDraft }}
 */
function read(values, calendars, e) {
    /** @type {Record<string, string>} */
    const errors = {};
    const text = (/** @type {string} */ id) => String(values[id] || "").trim();
    const allDay = values.allDay === true;
    const calendar = calendars[names(calendars).indexOf(values.calendar)];
    const [from, to] = [moment(values.start), moment(values.end)];
    if (!text("title")) errors.title = "It needs a title";
    if (!isFinite(from)) errors.start = "Give a day and time";
    if (!isFinite(to)) errors.end = "Give a day and time";
    else if (allDay ? local.midnight(to) < local.midnight(from) : to <= from) errors.end = "It ends after it starts";
    if (!calendar) errors.calendar = "Pick a calendar";
    if (Object.keys(errors).length || !calendar) return { errors, draft: {} };

    /** @type {CalendarDraft} */
    const draft = e ? { id: e.id } : {};
    if (!e || text("title") !== e.title) draft.title = text("title");
    if (!e || calendar.id !== e.calendar) draft.calendar = calendar.id;
    if (!e || allDay !== e.allDay) draft.allDay = allDay;
    if (!e || draft.allDay !== undefined || !same(from, e.start) || !same(to, lastOf(e))) {
        draft.start = allDay ? local.midnight(from) : from;
        draft.end = to;
    }
    for (const [id, now] of /** @type {["location" | "url" | "notes", string][]} */ ([["location", text("location")], ["url", linked(text("url"))], ["notes", text("notes")]])) {
        if (now !== ((e && e[id]) || "").trim()) draft[id] = now || null;
    }
    if (values.reminder in REMINDERS && (e || REMINDERS[values.reminder] !== null)) draft.reminder = REMINDERS[values.reminder];
    return { errors, draft };
}

module.exports = { fields, read, names, REMINDERS, KEEP };
