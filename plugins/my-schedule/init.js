// My Schedule: today's and tomorrow's events from every calendar, after Raycast's "My Schedule" and Tinycast's (`Tinycast/Features/Calendar/`, see docs/features/calendar.md).
// Events that are over stay in the list, faded, as Raycast keeps them; the view opens on the next
// one. ↵ joins its meeting.
//
// Everything here is built from pieces any plugin has, so each part can be had elsewhere too:
// - the `Calendar` service reads and writes events, and a background task (on start, calendar changes
//   and wake) works out when the "meeting starts soon" banner is due and returns it as its `next` run;
// - `Banner.Show` is that prompt, an alert in the middle of the screen while the launcher is closed;
// - "check the camera, then join" is `BloodType.Run("run", { action: "cmd:camera.open", then })`:
//   Open Camera, with this plugin's hidden `join` command as its ↵;
// - `MenuBar.Show` puts the agenda in the menu bar.
const plugin = require("@bloodtype/plugin");
const { DAY, MINUTE, clock, duration, longDay, midnight, minutesUntil, shortDay } = require("./local");
const agenda = require("./agenda");
const availability = require("./availability");
const background = require("./background");
const calendars = require("./calendars");
const meeting = require("./meeting");
const write = require("./write");

const { counts, linkOf } = agenda;
const WORDS = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
const RESPONSE = { accepted: "Going", tentative: "Maybe", pending: "Not answered", declined: "Not going", organizer: "Your event", none: "No invitees" };
/** @type {Record<string, [number, number]>} */
const HOURS = { "8:00 – 16:00": [8, 16], "9:00 – 17:00": [9, 17], "9:00 – 18:00": [9, 18], "10:00 – 18:00": [10, 18] };

/** @param {number} n */
const count = (n) => (n < WORDS.length ? WORDS[n] : String(n));
/** @param {number} n @param {string} one */
const plural = (n, one) => `${count(n)} ${one}${n === 1 ? "" : "s"}`;

/** The user's answer. A calendar file may not say which guest they are. @param {CalendarEvent} e */
const answerOf = (e) => (e.status === "none" && e.attendees ? "Answer unknown" : RESPONSE[e.status]);

/** The event the view opens on: the first that hasn't ended, running or next. */
function nextOf(events, now) {
    return events.find((e) => counts(e) && e.end > now);
}

module.exports = plugin.defineLauncher((ctx) => {
    const Calendar = ctx.GetService("Calendar");
    const Open = ctx.GetService("Open");
    const BloodType = ctx.GetService("BloodType");
    const Preferences = ctx.GetService("Preferences");
    const Toast = ctx.GetService("Toast");
    const Clipboard = ctx.GetService("Clipboard");
    const HUD = ctx.GetService("HUD");
    // Elsewhere calendars are files, which are only read (`calendars.js`).
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    const { events: eventsOf, chosen, refresh, noAccess, openSettings, linked } = calendars(ctx, mac);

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
        const browser = String(Preferences.Get("meetBrowser") || "").trim();
        if (link.provider === "googleMeet" && browser) {
            try {
                return await Open.With(meeting.webUrl(link), browser);
            } catch (e) {
                Toast.Show({ style: "failure", title: `Opened in the default browser: ${e.message}` });
            }
        }
        await Open.Url(meeting.webUrl(link));
    }

    const inCalendar = (e) => Open.Url(`ical://ekevent/${encodeURIComponent(e.itemId)}?method=show&options=more`);

    /**
     * Joins `link`. With the camera check on, Open Camera comes first, its ↵ reading "Join …" and
     * running the hidden `join` command: two commands chained, nothing special.
     */
    async function joinLink(link, checkCamera) {
        if (!checkCamera) return openLink(link);
        await BloodType.Run("run", {
            action: "cmd:camera.open",
            then: { title: `Join ${meeting.TITLES[link.provider]}`, action: "plugin:my-schedule.join", context: { link } },
        });
    }
    async function join(e, checkCamera) {
        const link = linkOf(e);
        return link ? joinLink(link, checkCamera) : inCalendar(e);
    }

    const cameraFirst = () => Preferences.Get("checkCamera") === true;

    background(ctx, { mac, events: eventsOf, linked, refresh, join, joinLink, cameraFirst });

    ctx.AddPreference({
        id: "checkCamera",
        title: "Check camera before joining",
        type: "checkbox",
        description: "Open the camera first; ↵ then joins the meeting.",
        default: false,
    });

    ctx.AddPreference({
        id: "meetBrowser",
        title: "Browser for Google Meet",
        type: "text",
        description: "The app that opens Google Meet links, such as Google Chrome. Empty: your default browser.",
        default: "",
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
    function row(e, now, next, byId) {
        const cal = byId.get(e.calendar);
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
        // No public API answers an invitation, on the Mac or through Calendar's scripting.
        if (mac && e.status === "pending") actions.push({ id: "open", title: "Answer in Calendar", icon: { asset: "assets/pending.png" }, shortcut: "ctrl+a" });
        else if (mac) actions.push({ id: "open", title: "Open in Calendar", icon: { asset: "assets/calendar.png" }, shortcut: "cmd+o" });
        actions.push(
            { kind: "Push", title: "Show Details", view: "event", props: { event: e }, shortcut: "cmd+i" },
        );
        if (link) actions.push({ kind: "Copy", title: "Copy Meeting Link", content: meeting.webUrl(link), shortcut: "cmd+shift+c" });
        if (e.attendees > 1) actions.push({ id: "email", title: "Email Attendees", shortcut: "cmd+shift+e" });
        if (mac && cal && cal.writable) {
            /** @type {ActionSpec[]} */
            const change = [{ id: "delete", title: "Delete Event", shortcut: "ctrl+x", style: "destructive" }];
            // Someone else's event is theirs to change.
            if (e.status === "none" || e.status === "organizer") change.unshift({ kind: "Push", title: "Edit Event", view: "edit", props: { event: e }, shortcut: "cmd+e" });
            actions.push({ section: "", actions: change });
        }
        return {
            id: e.id,
            title: e.title || "(No Title)",
            keywords: cal ? [cal.title] : [],
            lead: e.allDay ? "**All day**" : `**${clock(e.start)}** – ${clock(e.end)}`,
            icon: { asset: `assets/${e.status}.png`, tint: cal ? cal.color : "secondaryText" },
            tooltip: `${answerOf(e)}${cal ? " · " + cal.title : ""}`,
            dimmed: over,
            accessories,
            actions,
        };
    }

    /** @type {ActionSpec[]} */
    const writes = [
        { kind: "Push", title: "Create Event", view: "create", shortcut: "cmd+n" },
        { kind: "Push", title: "Block Time", view: "block", shortcut: "cmd+shift+b" },
    ];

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
            const now = Date.now();
            const tomorrow = midnight(now, 1);
            const [list, events] = await Promise.all([chosen(), eventsOf(midnight(now), midnight(now, 2))]);
            const byId = new Map(list.map((c) => [c.id, c]));
            const shown = events.filter((e) => !filter || filter === "all" || e.calendar === filter);
            const next = nextOf(shown, now);
            const todays = shown.filter((e) => e.start < tomorrow);
            const ahead = todays.filter((e) => counts(e) && e.start > now).length;

            const hour = new Date(now).getHours();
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
                    { items: todays.map((e) => row(e, now, next, byId)) },
                    { title: "Tomorrow", subtitle: shortDay(tomorrow), items: shown.filter((e) => e.start >= tomorrow).map((e) => row(e, now, next, byId)) },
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
                    ...(mac ? writes : []),
                    { id: "availability", title: "Copy Availability", shortcut: "cmd+shift+a" },
                    { kind: "Push", title: "Choose Calendars", view: "calendars" },
                ],
                emptyView: { icon: { asset: "assets/calendar.png" }, title: "Nothing Scheduled", description: "No events today or tomorrow.", actions: mac ? writes : [] },
            };
        },
        async onAction(action, id, props) {
            if (action === "settings") return void (await openSettings());
            const access = await Calendar.Access();
            if (access !== "granted") return undefined;
            if (action === "availability") return copyAvailability();
            const now = Date.now();
            const events = await eventsOf(midnight(now), midnight(now, 3));
            const e = events.find((x) => x.id === id);
            if (!e) {
                await Toast.Show({ title: "This event is no longer available", style: "failure" });
                return undefined;
            }
            if (action === "join") await join(e, false);
            else if (action === "join-camera") await join(e, true);
            else if (action === "open") await inCalendar(e);
            else if (action === "email") await emailAttendees(e);
            else if (action === "delete" && writer && (await writer.remove(e))) return { reload: true };
            return undefined;
        },
    });

    /** @returns {Promise<Nav | undefined>} */
    async function copyAvailability() {
        const access = await Calendar.RequestAccess();
        if (access !== "granted") return { push: "schedule" };
        const now = Date.now();
        const hours = HOURS[String(Preferences.Get("hours"))] || HOURS["9:00 – 17:00"];
        // Five weekdays are at most nine days away.
        const events = await eventsOf(now, now + 10 * DAY);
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

    ctx.AddPreference({ id: "hours", title: "Working hours", type: "dropdown", options: Object.keys(HOURS), default: "9:00 – 17:00", description: "What Copy Availability looks at, on weekdays." });
    ctx.AddCommand({ id: "availability", title: "Copy Availability", subtitle: "Calendar", icon: { asset: "assets/calendar.png", tint: "purple" }, keywords: ["free time", "when am i free"], run: copyAvailability });
    const writer = mac ? write(ctx, noAccess) : undefined;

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
            metadata.push({ title: "Your Response", text: answerOf(e), icon: { asset: `assets/${e.status}.png`, tint: cal ? cal.color : "secondaryText" } });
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
            if ((await Calendar.Access()) !== "granted") return { subtitle: mac ? "Open My Schedule to allow your calendars" : "Open My Schedule to choose your calendar files", actions: [schedule] };
            const now = Date.now();
            const tomorrow = midnight(now, 1);
            const e = nextOf(await eventsOf(now, midnight(now, 2)), now);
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
            const e = (await eventsOf(now - DAY, now + 3 * DAY)).find((x) => x.id === id);
            if (!e) return void (await Toast.Show({ title: "This event is no longer available", style: "failure" }));
            await join(e, cameraFirst());
            // The camera, when it comes first, shows in the launcher.
            return cameraFirst() ? undefined : { close: true };
        },
    });
});
