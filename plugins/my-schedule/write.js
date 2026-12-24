// Creating, changing and deleting events: the Mac's calendars take them.

const local = require("./local");
const draft = require("./draft");
const { MINUTE, clock, longDay, shortDay } = local;

/** Block Time's lengths, in minutes. @type {Record<string, number>} */
const LENGTHS = { "15 minutes": 15, "30 minutes": 30, "45 minutes": 45, "1 hour": 60, "1.5 hours": 90, "2 hours": 120, "3 hours": 180, "4 hours": 240 };
const ICON = { asset: "assets/calendar.png", tint: "purple" };

/** @param {LauncherContext} ctx @param {(access: CalendarAccess) => ViewData} noAccess */
module.exports = function write(ctx, noAccess) {
    const Calendar = ctx.GetService("Calendar");
    const Toast = ctx.GetService("Toast");
    const Alert = ctx.GetService("Alert");

    /** The calendars that take a new event. */
    const open = async () => (await Calendar.Calendars()).filter((c) => c.writable);
    /** What's wrong with the last submit, by field: the form shows it once. @type {Record<string, string>} */
    let errors = {};
    function said() {
        const now = errors;
        errors = {};
        return now;
    }

    /** Does `work` and says how it went; whether it did. @param {Promise<void>} work @param {string} done @param {string} not */
    async function tell(work, done, not) {
        try {
            await work;
            Toast.Show({ style: "success", title: done });
            return true;
        } catch (e) {
            Toast.Show({ style: "failure", title: not, message: e instanceof Error ? e.message : String(e) });
            return false;
        }
    }

    /** A form over the calendars, or why there is none. @param {(calendars: CalendarInfo[]) => ViewData} form @returns {Promise<ViewData>} */
    async function over(form) {
        const access = await Calendar.RequestAccess();
        if (access !== "granted") return noAccess(access);
        const calendars = await open();
        if (calendars.length) return form(calendars);
        return { kind: "list", emptyView: { icon: { asset: "assets/calendar.png" }, title: "No Calendar to Write To", description: "Every calendar here is read-only. Add one in the Calendar app." } };
    }

    ctx.AddView({
        id: "create",
        title: "Create Event",
        subtitle: "Calendar",
        keywords: ["new event", "add event", "new meeting", "appointment"],
        icon: ICON,
        render: () => over((calendars) => ({ kind: "form", title: "Create Event", fields: draft.fields(calendars, undefined, said(), Date.now()), actions: [{ id: "save", title: "Create Event" }] })),
        async onSubmit(values) {
            const made = draft.read(values, await open());
            errors = made.errors;
            if (Object.keys(errors).length) return { reload: true };
            return (await tell(Calendar.Save(made.draft), `Created “${made.draft.title}”, ${shortDay(Number(made.draft.start))}`, "Not created")) ? { pop: true } : undefined;
        },
    });

    ctx.AddView({
        id: "edit",
        title: "Edit Event",
        hidden: true,
        render: (props) => over((calendars) => ({ kind: "form", title: "Edit Event", fields: draft.fields(calendars, props.event, said(), Date.now()), actions: [{ id: "save", title: "Save Event" }] })),
        async onSubmit(values, props) {
            const made = draft.read(values, await open(), props.event);
            errors = made.errors;
            if (Object.keys(errors).length) return { reload: true };
            const which = props.event.repeats ? " (only this one)" : "";
            return (await tell(Calendar.Save(made.draft), `Saved “${values.title}”${which}`, "Not saved")) ? { pop: true } : undefined;
        },
    });

    ctx.AddView({
        id: "block",
        title: "Block Time",
        subtitle: "Calendar",
        keywords: ["focus time", "busy"],
        icon: ICON,
        render: () =>
            over((calendars) => {
                const shown = said();
                const half = 30 * MINUTE;
                const names = calendars.map(draft.named);
                return {
                    kind: "form",
                    title: "Block Time",
                    fields: [
                        { id: "title", title: "Title", type: "text", value: "Focus", error: shown.title },
                        { id: "start", title: "Starts", type: "datetime", value: local.iso(Math.ceil(Date.now() / half) * half), error: shown.start },
                        { id: "length", title: "Length", type: "dropdown", options: Object.keys(LENGTHS), value: "1 hour" },
                        { id: "calendar", title: "Calendar", type: "dropdown", options: names, value: names[0], storeValue: true, error: shown.calendar },
                    ],
                    actions: [{ id: "block", title: "Block Time" }],
                };
            }),
        async onSubmit(values) {
            const start = values.start ? new Date(String(values.start)).getTime() : NaN;
            const end = start + (LENGTHS[String(values.length)] || 60) * MINUTE;
            const made = draft.read({ title: values.title, calendar: values.calendar, start: values.start, end: isFinite(end) ? local.iso(end) : values.start }, await open());
            errors = made.errors;
            if (Object.keys(errors).length) return { reload: true };
            return (await tell(Calendar.Save(made.draft), `Blocked ${shortDay(start)}, ${clock(start)} – ${clock(end)}`, "Not blocked")) ? { pop: true } : undefined;
        },
    });

    /** Asks, then deletes `e`; whether it is gone. @param {CalendarEvent} e */
    async function remove(e) {
        const calendar = (await Calendar.Calendars()).find((c) => c.id === e.calendar);
        if (!calendar) return false;
        const go = await Alert.Confirm({
            title: `Delete “${e.title}”?`,
            message: `${longDay(e.start)}${e.allDay ? "" : `, ${clock(e.start)}`}, from ${calendar.title}.${e.repeats ? " Only this one goes; the others stay." : ""}${e.attendees > 1 ? " The calendar may tell the people invited." : ""}`,
            primaryAction: { title: "Delete", style: "destructive" },
        });
        return go && (await tell(Calendar.Delete(e.id), `Deleted “${e.title}”`, "Not deleted"));
    }
    return { remove };
};
