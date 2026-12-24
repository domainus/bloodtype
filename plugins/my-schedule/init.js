// My Schedule: today's and tomorrow's events from every calendar on this Mac, after Raycast's
// "My Schedule" and Tinycast's (`Tinycast/Features/Calendar/`, see docs/features/calendar.md).
// Events that are over stay in the list, faded, as Raycast keeps them; the view opens on the next
// one. ↵ joins its meeting.
//
// Everything here is built from pieces any plugin has, so each part can be had elsewhere too:
// - the `Calendar` service reads events, and a background task (on start, calendar changes and
//   wake) works out when the "meeting starts soon" banner is due and returns it as its `next` run;
// - `Banner.Show` is that prompt, an alert in the middle of the screen while the launcher is closed;
// - "check the camera, then join" is `BloodType.Run("run", { action: "cmd:camera.open", then })`:
//   Open Camera, with this plugin's hidden `join` command as its ↵.
const plugin = require("@bloodtype/plugin");
const local = require("./local");
const meeting = require("./meeting");
const availability = require("./availability");
const calendarApp = require("./calendar-app");

const MINUTE = 60e3;
const DAY = 24 * 60 * MINUTE;
const WORDS = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const RESPONSE = { accepted: "Going", tentative: "Maybe", pending: "Not answered", declined: "Not going", organizer: "Your event", none: "No invitees" };
// The banner's lead, from the "Ask to join" preference.
const LEADS = { "When it starts": 0, "1 minute before": 1, "2 minutes before": 2, "5 minutes before": 5 };
/** @type {Record<string, [number, number]>} */
const HOURS = { "8:00 – 16:00": [8, 16], "9:00 – 17:00": [9, 17], "9:00 – 18:00": [9, 18], "10:00 – 18:00": [10, 18] };
/** Block Time's lengths, in minutes. */
const LENGTHS = { "15 minutes": 15, "30 minutes": 30, "45 minutes": 45, "1 hour": 60, "1.5 hours": 90, "2 hours": 120, "3 hours": 180, "4 hours": 240 };
const PRIVACY = "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars";

/** @param {number} n */
const count = (n) => (n < WORDS.length ? WORDS[n] : String(n));
/** @param {number} n @param {string} one */
const plural = (n, one) => `${count(n)} ${one}${n === 1 ? "" : "s"}`;

/** "2:00 PM" (with `ampm`) or "2:00". */
function clock(ms, ampm = true) {
    const d = local.date(ms);
    const h = d.getUTCHours();
    const t = `${((h + 11) % 12) + 1}:${String(d.getUTCMinutes()).padStart(2, "0")}`;
    return ampm ? `${t} ${h < 12 ? "AM" : "PM"}` : t;
}

/** Midnight at the start of `ms`'s day, local time. */
function midnight(ms) {
    const d = local.date(ms);
    return local.moment(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate());
}

/** "Monday, December 14" */
function longDay(ms) {
    const d = local.date(ms);
    return `${DAYS[d.getUTCDay()]}, ${MONTHS[d.getUTCMonth()]} ${d.getUTCDate()}`;
}

/** "Tue, Dec 15" */
function shortDay(ms) {
    const d = local.date(ms);
    return `${DAYS[d.getUTCDay()].slice(0, 3)}, ${MONTHS[d.getUTCMonth()].slice(0, 3)} ${d.getUTCDate()}`;
}

/** Minutes until `ms`, rounded up: "in 1 min" at 20 seconds out (Tinycast's countdown). */
function minutesUntil(ms, now) {
    return Math.max(1, Math.ceil((ms - now) / MINUTE));
}

/** @param {number} m */
function duration(m) {
    if (m < 60) return `${m} min`;
    const h = Math.floor(m / 60);
    return m % 60 ? `${h} hr ${m % 60} min` : `${h} hr`;
}

/** The event's meeting link: its URL, location and notes in that order. */
const linkOf = (e) => meeting.detect([e.url, e.location, e.notes], e.account);

/** What counts as happening: timed, not declined (Tinycast's `UpcomingWindow.agenda`). */
const counts = (e) => !e.allDay && e.status !== "declined";

/** The event the view opens on: the first that hasn't ended, running or next. */
function nextOf(events, now) {
    return events.find((e) => counts(e) && e.end > now);
}

module.exports = plugin.defineLauncher((ctx) => {
    const Calendar = ctx.GetService("Calendar");
    const Banner = ctx.GetService("Banner");
    const Open = ctx.GetService("Open");
    const BloodType = ctx.GetService("BloodType");
    const Preferences = ctx.GetService("Preferences");
    const Toast = ctx.GetService("Toast");
    const Clipboard = ctx.GetService("Clipboard");
    const Process = ctx.GetService("Process");
    const HUD = ctx.GetService("HUD");
    const Alert = ctx.GetService("Alert");
    // Only the Mac has calendars here yet, so what works on them shows only there.
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    /** Before anything that reads or writes a time of day: the local clock, for the days shown here. */
    const readClock = () => local.load((query) => BloodType.Run("calc", { query }), Date.now() - DAY, Date.now() + 11 * DAY);

    /** Opens `link` in its desktop app when it has one, else in the browser. */
    async function openLink(link) {
        const app = meeting.appUrl(link);
        if (app) {
            try {
                return await Open.Url(app);
            } catch {
                // No app claims the scheme: the web link joins too.
            }
        }
        await Open.Url(meeting.webUrl(link));
    }

    /**
     * Joins `e`'s meeting. With the camera check on, Open Camera comes first, its ↵ reading
     * "Join …" and running the hidden `join` command: two commands chained, nothing special.
     */
    async function join(e, checkCamera) {
        const link = linkOf(e);
        if (!link) return Open.Url(`ical://ekevent/${encodeURIComponent(e.itemId)}?method=show&options=more`);
        if (!checkCamera) return openLink(link);
        await BloodType.Run("run", {
            action: "cmd:camera.open",
            then: { title: `Join ${meeting.TITLES[link.provider]}`, action: "plugin:my-schedule.join", context: { link } },
        });
    }

    const cameraFirst = () => Preferences.Get("checkCamera") === true;

    ctx.AddPreference({
        id: "ask",
        title: "Ask to join",
        type: "dropdown",
        description: "Ask in the middle of the screen when a meeting with a link is about to start.",
        options: ["Never", ...Object.keys(LEADS)],
        default: "1 minute before",
    });
    ctx.AddPreference({
        id: "checkCamera",
        title: "Check camera before joining",
        type: "checkbox",
        description: "Open the camera first; ↵ then joins the meeting.",
        default: false,
    });

    // Join's second half, run as the camera's ↵ (`then`) or by anything else with a link.
    ctx.AddCommand({
        id: "join",
        title: "Join Meeting",
        hidden: true,
        async run(props) {
            const link = props.context && props.context.link;
            if (link) await openLink(link);
        },
    });

    /** One row of the schedule. */
    function row(e, now, next, calendars) {
        const cal = calendars.get(e.calendar);
        const link = linkOf(e);
        const over = e.end <= now;
        const running = !over && e.start <= now && !e.allDay;
        /** @type {Accessory[]} */
        const accessories = [];
        if (running) accessories.push({ tag: `Now · until ${clock(e.end)}`, color: "green" });
        else if (e === next && e.start - now <= 60 * MINUTE) accessories.push({ tag: `in ${duration(minutesUntil(e.start, now))}`, color: "purple" });
        if (e.attendees > 0) accessories.push({ text: String(e.attendees), icon: { asset: "assets/person.png", tint: "secondaryText" }, tooltip: plural(e.attendees, "person") + " invited" });
        if (link) accessories.push({ icon: { asset: link.provider === "generic" ? "assets/link.png" : "assets/video.png", tint: meeting.COLORS[link.provider] }, tooltip: meeting.TITLES[link.provider] });
        else if (e.location) accessories.push({ icon: { asset: "assets/pin.png", tint: "secondaryText" }, tooltip: e.location });

        /** @type {(ActionSpec | ActionSection)[]} */
        const actions = [];
        if (link) {
            const name = meeting.TITLES[link.provider];
            const first = cameraFirst();
            actions.push({ id: first ? "join-camera" : "join", title: `Join ${name}`, icon: { asset: "assets/video.png" } });
            actions.push({ id: first ? "join" : "join-camera", title: first ? `Join ${name} Without Camera Check` : `Check Camera, Then Join`, shortcut: "cmd+shift+enter" });
        }
        actions.push(
            { id: "open", title: "Open in Calendar", icon: { asset: "assets/calendar.png" }, shortcut: "cmd+o" },
            { kind: "Push", title: "Show Details", view: "event", props: { event: e }, shortcut: "cmd+i" },
        );
        if (link) actions.push({ kind: "Copy", title: "Copy Meeting Link", content: meeting.webUrl(link), shortcut: "cmd+shift+c" });
        if (e.attendees > 1) actions.push({ id: "email", title: "Email Attendees", shortcut: "cmd+shift+e" });
        actions.push({ section: "", actions: [{ id: "delete", title: "Delete Event", shortcut: "ctrl+x", style: "destructive" }] });
        return {
            id: e.id,
            title: e.title || "(No Title)",
            keywords: cal ? [cal.title] : [],
            lead: e.allDay ? "**All day**" : `**${clock(e.start)}** – ${clock(e.end)}`,
            icon: { asset: `assets/${e.status}.png`, tint: cal ? cal.color : "secondaryText" },
            tooltip: `${RESPONSE[e.status]}${cal ? " · " + cal.title : ""}`,
            dimmed: over,
            accessories,
            actions,
        };
    }

    /**
     * The empty view for a calendar Blood Type can't read.
     * @returns {ViewData}
     */
    function noAccess(access) {
        if (access === "unsupported") {
            return { kind: "list", emptyView: { icon: { asset: "assets/calendar.png" }, title: "No Calendars Here Yet", description: "My Schedule reads the Mac's calendars; this platform's come later." } };
        }
        return {
            kind: "list",
            emptyView: {
                icon: { asset: "assets/calendar.png" },
                title: "Can't Read Your Calendars",
                description: "Allow calendar access in System Settings → Privacy & Security → Calendars.",
                actions: [{ kind: "Open", title: "Open Privacy Settings", target: PRIVACY }],
            },
        };
    }

    ctx.AddView({
        id: "schedule",
        title: "My Schedule",
        subtitle: "Calendar",
        keywords: ["calendar", "meetings", "events", "agenda", "today"],
        icon: { asset: "assets/calendar.png", tint: "purple" },
        /** @returns {Promise<ViewData>} */
        async render(props, query, filter) {
            // Opening the view is the gesture that may ask for access (never a background task).
            const access = await Calendar.RequestAccess();
            if (access !== "granted") return noAccess(access);
            await readClock();
            const now = Date.now();
            const today = midnight(now);
            const tomorrow = midnight(today + DAY + 2 * 3600e3);
            const after = midnight(tomorrow + DAY + 2 * 3600e3);
            const [list, events] = await Promise.all([Calendar.Calendars(), Calendar.Events(today, after)]);
            const calendars = new Map(list.map((c) => [c.id, c]));
            const shown = events.filter((e) => !filter || filter === "all" || e.calendar === filter);
            const next = nextOf(shown, now);
            const todays = shown.filter((e) => e.start < tomorrow);
            const ahead = todays.filter((e) => counts(e) && e.start > now).length;

            const hour = local.date(now).getUTCHours();
            const greeting = hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";
            const planned = todays.filter(counts).length;
            const body = planned === 0 ? "Nothing is planned for today." : `You have **${plural(planned, "event")}** today${ahead ? ` and **${count(ahead)}** still to come.` : ", and they're all done."}`;
            let aside;
            if (next && next.start <= now) aside = { label: "Now", body: `**${next.title}** runs until ${clock(next.end)}.` };
            else if (next && next.start < tomorrow) aside = { label: "Next Up", body: `**${next.title}** starts in **${duration(minutesUntil(next.start, now))}**, at ${clock(next.start)}.` };
            else if (next) aside = { label: "Next Up", body: `**${next.title}**, tomorrow at ${clock(next.start)}.` };

            const sources = [...new Set(list.map((c) => c.source))];
            return {
                kind: "list",
                placeholder: "Filter by title…",
                header: { title: greeting, body, caption: `**Today** · ${longDay(now)}`, aside },
                sections: [
                    { items: todays.map((e) => row(e, now, next, calendars)) },
                    { title: "Tomorrow", subtitle: shortDay(tomorrow), items: shown.filter((e) => e.start >= tomorrow).map((e) => row(e, now, next, calendars)) },
                ].filter((s) => s.items.length),
                selectedItemId: next ? next.id : undefined,
                dropdown: {
                    tooltip: "Calendar",
                    storeValue: true,
                    items: [{ title: "All Calendars", value: "all", icon: { asset: "assets/calendar.png" } }],
                    sections: sources.map((source) => ({
                        title: source,
                        items: list.filter((c) => c.source === source).map((c) => ({ title: c.title, value: c.id, icon: { asset: "assets/calendar.png", tint: c.color } })),
                    })),
                },
                actions: [
                    { kind: "Push", title: "Block Time", view: "block", shortcut: "cmd+shift+b" },
                    { id: "availability", title: "Copy Availability", shortcut: "cmd+shift+a" },
                ],
                emptyView: { icon: { asset: "assets/calendar.png" }, title: "Nothing Scheduled", description: "No events today or tomorrow.", actions: [{ kind: "Push", title: "Block Time", view: "block" }] },
            };
        },
        async onAction(action, id, props) {
            const access = await Calendar.Access();
            if (access !== "granted") return undefined;
            if (action === "availability") return copyAvailability();
            await readClock();
            const now = Date.now();
            const events = await Calendar.Events(midnight(now), midnight(now) + 3 * DAY);
            const e = events.find((x) => x.id === id);
            if (!e) {
                await Toast.Show({ title: "This event is no longer available", style: "failure" });
                return undefined;
            }
            if (action === "join") await join(e, false);
            else if (action === "join-camera") await join(e, true);
            else if (action === "open") await Open.Url(`ical://ekevent/${encodeURIComponent(e.itemId)}?method=show&options=more`);
            else if (action === "email") await emailAttendees(e);
            else if (action === "delete" && (await deleteEvent(e))) return { reload: true };
            return undefined;
        },
    });

    /** @returns {Promise<Nav | undefined>} */
    async function copyAvailability() {
        const access = await Calendar.RequestAccess();
        if (access !== "granted") return { push: "schedule" };
        await readClock();
        const now = Date.now();
        const hours = HOURS[String(Preferences.Get("hours"))] || HOURS["9:00 – 17:00"];
        // Five weekdays are at most nine days away.
        const events = await Calendar.Events(now, now + 10 * DAY);
        const text = availability.text(availability.free(events.filter(counts), now, hours, 5), clock);
        if (text) await Clipboard.WriteText(text);
        HUD.Show(text ? "Availability copied" : "No free time in the next five workdays");
        return undefined;
    }

    /** @param {CalendarEvent} e */
    async function emailAttendees(e) {
        const people = await Calendar.Attendees(e.id);
        const emails = people.filter((p) => !p.me && p.email).map((p) => p.email);
        if (emails.length) await Open.Url(availability.mailto(emails, e.title));
        else Toast.Show("The calendar has no addresses for this event");
    }

    /** Asks, then deletes `e`; whether it is gone. @param {CalendarEvent} e */
    async function deleteEvent(e) {
        const calendar = (await Calendar.Calendars()).find((c) => c.id === e.calendar);
        if (!calendar) return false;
        const go = await Alert.Confirm({
            title: `Delete “${e.title}”?`,
            message: `${longDay(e.start)}${e.allDay ? "" : `, ${clock(e.start)}`}, from ${calendar.title}.${e.attendees > 1 ? " The calendar may tell the people invited." : ""}`,
            primaryAction: { title: "Delete", style: "destructive" },
        });
        if (!go) return false;
        const wrong = calendarApp.problem(await Process.Run("osascript", calendarApp.args(calendarApp.DELETE, calendar, e), { timeout: 60 }));
        Toast.Show(wrong ? { style: "failure", title: "Not deleted", message: wrong } : { style: "success", title: `Deleted “${e.title}”` });
        return !wrong;
    }

    if (mac) {
        ctx.AddPreference({ id: "hours", title: "Working hours", type: "dropdown", options: Object.keys(HOURS), default: "9:00 – 17:00", description: "What Copy Availability looks at, on weekdays." });
        ctx.AddCommand({ id: "availability", title: "Copy Availability", subtitle: "Calendar", icon: { asset: "assets/calendar.png", tint: "purple" }, keywords: ["free time", "when am i free"], run: copyAvailability });

        /** What's wrong with the form's last submit, by field. @type {Record<string, string>} */
        let errors = {};
        const named = (/** @type {CalendarInfo} */ c) => `${c.title} · ${c.source}`;
        /** The calendars that take a new event. */
        const open = async () => (await Calendar.Calendars()).filter((c) => c.writable);

        ctx.AddView({
            id: "block",
            title: "Block Time",
            subtitle: "Calendar",
            keywords: ["focus time", "new event", "busy"],
            icon: { asset: "assets/calendar.png", tint: "purple" },
            async render() {
                const access = await Calendar.RequestAccess();
                if (access !== "granted") return noAccess(access);
                await readClock();
                const shown = errors;
                errors = {};
                const calendars = (await open()).map(named);
                if (!calendars.length) return { kind: "list", emptyView: { icon: { asset: "assets/calendar.png" }, title: "No Calendar to Write To", description: "Every calendar here is read-only. Add one in the Calendar app." } };
                const half = 30 * MINUTE;
                return {
                    kind: "form",
                    title: "Block Time",
                    fields: [
                        { id: "title", title: "Title", type: "text", value: "Focus", error: shown.title },
                        { id: "start", title: "Starts", type: "datetime", value: local.iso(Math.ceil(Date.now() / half) * half), error: shown.start },
                        { id: "length", title: "Length", type: "dropdown", options: Object.keys(LENGTHS), value: "1 hour" },
                        { id: "calendar", title: "Calendar", type: "dropdown", options: calendars, value: calendars[0], storeValue: true, error: shown.calendar },
                    ],
                    actions: [{ id: "block", title: "Block Time" }],
                };
            },
            async onSubmit(values) {
                const title = String(values.title || "").trim();
                const start = values.start ? new Date(String(values.start)).getTime() : NaN;
                const calendar = (await open()).find((c) => named(c) === values.calendar);
                if (!title) errors.title = "It needs a title";
                if (!isFinite(start)) errors.start = "Give a day and time";
                if (!calendar) errors.calendar = "Pick a calendar";
                if (Object.keys(errors).length) return { reload: true };
                const end = start + (LENGTHS[String(values.length)] || 60) * MINUTE;
                const wrong = calendarApp.problem(await Process.Run("osascript", calendarApp.args(calendarApp.BLOCK, calendar, { title, start, end }), { timeout: 60 }));
                if (wrong) {
                    Toast.Show({ style: "failure", title: "Not blocked", message: wrong });
                    return undefined;
                }
                Toast.Show({ style: "success", title: `Blocked ${shortDay(start)}, ${clock(start)} – ${clock(end)}` });
                return { pop: true };
            },
        });
    }

    ctx.AddView({
        id: "event",
        title: "Event Details",
        hidden: true,
        async render(props) {
            /** @type {CalendarEvent} */
            const e = props.event;
            const [list, people] = await Promise.all([Calendar.Calendars(), Calendar.Attendees(e.id).catch(() => [])]);
            const cal = list.find((c) => c.id === e.calendar);
            const link = linkOf(e);
            const when = e.allDay ? `**${longDay(e.start)}** · All day` : `**${longDay(e.start)}** · ${clock(e.start)} – ${clock(e.end)} (${duration(Math.round((e.end - e.start) / MINUTE))})`;
            const notes = (e.notes || "").replace(/<br\s*\/?>/gi, "\n").replace(/<\/p>/gi, "\n\n").replace(/<[^>]+>/g, "").trim();
            const organizer = people.find((p) => p.organizer);
            /** @type {MetadataItem[]} */
            const metadata = [];
            if (cal) metadata.push({ title: "Calendar", text: cal.title, icon: { asset: "assets/calendar.png", tint: cal.color } });
            metadata.push({ title: "Your Response", text: RESPONSE[e.status], icon: { asset: `assets/${e.status}.png`, tint: cal ? cal.color : "secondaryText" } });
            metadata.push({ type: "separator" });
            if (link) metadata.push({ type: "link", title: "Video Call", text: meeting.TITLES[link.provider], url: meeting.webUrl(link) });
            if (e.location && !(link && e.location.includes(link.url))) metadata.push({ title: "Location", text: e.location });
            if (organizer) metadata.push({ title: "Organizer", text: organizer.name });
            const guests = people.filter((p) => !p.organizer);
            const tint = { accepted: "green", tentative: "orange", declined: "red", pending: "secondaryText" };
            if (guests.length) metadata.push({ type: "tags", title: "Attendees", tags: guests.map((p) => ({ text: p.me ? `${p.name} (you)` : p.name, color: tint[p.status] || "secondaryText" })) });
            return {
                kind: "detail",
                title: e.title,
                markdown: [`## ${e.title}`, when, notes].filter(Boolean).join("\n\n"),
                metadata,
                actions: link
                    ? [
                          { id: "join", title: `Join ${meeting.TITLES[link.provider]}` },
                          { kind: "Copy", title: "Copy Meeting Link", content: meeting.webUrl(link), shortcut: "cmd+shift+c" },
                      ]
                    : [],
            };
        },
        async onAction(action, id, props) {
            if (action === "join") await join(props.event, cameraFirst());
        },
    });

    // The "meeting starts soon" banner, as a background task: it looks for the next meeting with
    // a link as the plugin loads, whenever the calendar changes and when the Mac wakes, and asks
    // the host to run it again (`next`) when that meeting's banner is due. Each occurrence asks at
    // most once per launch, as Tinycast's auto join fires at most once per meeting.
    const asked = new Set();

    /** The next meeting to ask about, and when, given the lead. */
    async function upcoming(lead, now) {
        const events = await Calendar.Events(now - lead * MINUTE, now + DAY);
        return events.find((e) => counts(e) && !asked.has(e.id) && e.start - lead * MINUTE >= now - MINUTE && linkOf(e));
    }

    /** Shows the banner; a press of Join joins. Not awaited: the banner may stay up for minutes. */
    function ask(e) {
        asked.add(e.id);
        const link = linkOf(e);
        const now = Date.now();
        const when = e.start > now ? `Starts in ${duration(minutesUntil(e.start, now))}` : "Starting now";
        // Worded and drawn as Raycast's prompt: the day's tile, the title, then the question.
        Banner.Show({
            id: "meeting",
            title: e.title,
            message: `${when}. Do you want to join the ${meeting.TITLES[link.provider]} event?`,
            date: e.start,
            actions: [{ id: "join", title: "Join Event" }],
            // Gone five minutes after it starts.
            timeout: Math.max(30, (e.start + 5 * MINUTE - now) / 1000),
        }).then((pressed) => (pressed === "join" ? join(e, cameraFirst()) : undefined));
    }

    ctx.AddBackgroundTask({
        id: "banner",
        on: ["start", "calendar", "wake"],
        async run(event) {
            const lead = LEADS[String(Preferences.Get("ask"))];
            if (lead === undefined || (await Calendar.Access()) !== "granted") return { next: null };
            const now = Date.now();
            let due = await upcoming(lead, now);
            if (event.on === "next" && due && due.start - lead * MINUTE <= now + MINUTE) {
                ask(due);
                due = await upcoming(lead, now);
            }
            // Nothing in the next day: look again in a few hours (the day turns).
            return { next: due ? due.start - lead * MINUTE : now + 6 * 3600e3 };
        },
    });

    // Only the Mac's calendars can be read yet.
    if (!ctx.AddWidget || ctx.GetService("Environment").Get().platform !== "macos") return;
    ctx.AddWidget({
        id: "next",
        title: "Next Event",
        description: "The event that runs now or comes next, today or tomorrow. ↵ joins its meeting.",
        icon: { asset: "assets/calendar.png", tint: "purple" },
        every: "1m",
        async render() {
            /** @type {ActionSpec} */
            const schedule = { kind: "Push", title: "Open My Schedule", view: "schedule" };
            // Never asks: the view does, when the user opens it.
            if ((await Calendar.Access()) !== "granted") return { subtitle: "Open My Schedule to allow your calendars", actions: [schedule] };
            const now = Date.now();
            const tomorrow = midnight(midnight(now) + DAY + 2 * 3600e3);
            const e = nextOf(await Calendar.Events(now, midnight(tomorrow + DAY + 2 * 3600e3)), now);
            if (!e) return { subtitle: "Nothing else today or tomorrow", actions: [schedule] };
            const link = linkOf(e);
            const running = e.start <= now;
            return {
                title: running ? "Now" : e.start >= tomorrow ? "Tomorrow" : "Next Event",
                value: e.title || "(No Title)",
                subtitle: `${clock(e.start)} – ${clock(e.end)}`,
                lines: e.location && !link ? [e.location] : [],
                date: running ? undefined : e.start,
                expires: e.end,
                actions: link ? [{ id: e.id, title: `Join ${meeting.TITLES[link.provider]}`, icon: { asset: "assets/video.png", tint: meeting.COLORS[link.provider] } }, schedule] : [schedule],
            };
        },
        async onAction(id) {
            const now = Date.now();
            const e = (await Calendar.Events(now - DAY, now + 3 * DAY)).find((x) => x.id === id);
            if (!e) return void (await Toast.Show({ title: "This event is no longer available", style: "failure" }));
            await join(e, cameraFirst());
            // The camera, when it comes first, shows in the launcher.
            return cameraFirst() ? undefined : { close: true };
        },
    });
});
