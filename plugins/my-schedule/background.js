// What runs with the launcher closed: the prompt before a meeting (or joining it unasked), and the
// menu bar's agenda. Neither polls: each works out when it is next due and returns that as its `next`
// run, and starts over when the calendar or a setting changes and when the computer wakes.

const agenda = require("./agenda");
const meeting = require("./meeting");
const { MINUTE, DAY, duration, midnight, minutesUntil } = require("./local");

/** The prompt's lead, from the "Ask to join" preference. @type {Record<string, number>} */
const LEADS = { "When it starts": 0, "1 minute before": 1, "2 minutes before": 2, "5 minutes before": 5 };
/** @type {TaskTrigger[]} */
const ON = ["start", "calendar", "wake", "preferences"];
/** How often calendars behind a link are asked again. */
const AGAIN = 30 * MINUTE;

/**
 * @param {LauncherContext} ctx
 * @param {{ mac: boolean, events: (from: number, to: number) => Promise<CalendarEvent[]>, linked: () => boolean, refresh: () => Promise<unknown>, join: (e: CalendarEvent, camera: boolean) => Promise<unknown>, joinLink: (link: any, camera: boolean) => Promise<unknown>, cameraFirst: () => boolean }} app
 */
module.exports = function background(ctx, app) {
    const Calendar = ctx.GetService("Calendar");
    const Banner = ctx.GetService("Banner");
    const HUD = ctx.GetService("HUD");
    const MenuBar = ctx.GetService("MenuBar");
    const Open = ctx.GetService("Open");
    const Preferences = ctx.GetService("Preferences");
    const Store = ctx.GetService("Store");

    ctx.AddPreference({
        id: "ask",
        title: "Ask to join",
        type: "dropdown",
        description: "Ask in the middle of the screen when a meeting with a link is about to start.",
        options: ["Never", ...Object.keys(LEADS)],
        default: "1 minute before",
    });
    ctx.AddPreference({
        id: "autoJoin",
        title: "Join without asking",
        type: "checkbox",
        description: "Join the meetings you are going to as they start. The others still ask.",
        default: false,
    });
    ctx.AddPreference({
        id: "menuBar",
        title: app.mac ? "Show events in the menu bar" : "Show events in the system tray",
        type: "dropdown",
        description: `When the current or next event shows there, with a menu to join it. “Always” keeps the icon${app.mac ? "" : ". The tray shows only an icon; rest the pointer on it for the event"}.`,
        options: ["Never", ...Object.keys(agenda.SHOWS)],
        default: "Never",
    });
    ctx.AddPreference({ id: "menuBarLinks", title: "Only events with a link there", type: "checkbox", description: "Leave out events you can't join.", default: true });
    ctx.AddPreference({ id: "menuBarHide", title: "Hide the current event there", type: "dropdown", options: Object.keys(agenda.HIDES), default: "When it ends" });

    /** Each occurrence is joined or asked about once a launch. @type {Set<string>} */
    const done = new Set();
    /** The next run, sooner where calendars have to be asked again. @param {number | null} next @param {number} now */
    const sooner = (next, now) => (next !== null && app.linked() ? Math.min(next, now + AGAIN) : next);

    /** Shows the prompt; a press of Join joins. Not awaited: it may stay up for minutes. @param {CalendarEvent} e */
    function ask(e) {
        const link = agenda.linkOf(e);
        const now = Date.now();
        const when = e.start > now ? `Starts in ${duration(minutesUntil(e.start, now))}` : "Starting now";
        // Worded and drawn as Raycast's prompt: the day's tile, the title, then the question.
        Banner.Show({
            id: "meeting",
            title: e.title,
            message: `${when}. Do you want to join the ${meeting.LOOKS[link ? link.provider : "generic"].title} event?`,
            date: e.start,
            actions: [{ id: "join", title: "Join Event" }],
            // Gone five minutes after it starts.
            timeout: Math.max(30, (e.start + 5 * MINUTE - now) / 1000),
        }).then((pressed) => (pressed === "join" ? app.join(e, app.cameraFirst()) : undefined));
    }

    ctx.AddBackgroundTask({
        id: "banner",
        on: ON,
        async run(event) {
            const settings = { lead: LEADS[String(Preferences.Get("ask"))], auto: Preferences.Get("autoJoin") === true };
            if ((settings.lead === undefined && !settings.auto) || (await Calendar.Access()) !== "granted") return { next: null };
            const now = Date.now();
            const events = await app.events(now - 5 * MINUTE, now + DAY);
            let due = agenda.due(events, settings, now, done);
            // Only a run that was due acts: a start or a change just works out when.
            while (event.on === "next" && due && due.at <= now) {
                done.add(due.event.id);
                if (due.joins) {
                    HUD.Show(`Joining “${due.event.title}”`);
                    await app.join(due.event, app.cameraFirst()).catch((/** @type {Error} */ e) => HUD.Show(e.message));
                } else ask(due.event);
                due = agenda.due(events, settings, now, done);
            }
            // Nothing in the next day: look again in a few hours (the day turns).
            return { next: sooner(due ? Math.max(due.at, now) : now + 6 * 60 * MINUTE, now) };
        },
    });

    ctx.AddBackgroundTask({
        id: "agenda",
        on: ON,
        async run() {
            const show = String(Preferences.Get("menuBar"));
            if (show === "Never" || (await Calendar.Access()) !== "granted") {
                await MenuBar.Hide("agenda");
                return { next: null };
            }
            const now = Date.now();
            const settings = { show, linksOnly: Preferences.Get("menuBarLinks") !== false, hide: String(Preferences.Get("menuBarHide")) };
            const { item, next } = agenda.plan(await app.events(midnight(now), midnight(now, 2)), settings, now, Store.Get("dismissed") || [], app.mac);
            if (item) await MenuBar.Show(item);
            else await MenuBar.Hide("agenda");
            return { next: sooner(next, now) };
        },
    });

    // The menu's rows.
    ctx.AddCommand({ id: "join-event", title: "Join Event", hidden: true, run: async (props) => void (props.context?.link && (await app.joinLink(props.context.link, app.cameraFirst()))) });
    ctx.AddCommand({
        id: "open-event",
        title: "Open in Calendar",
        hidden: true,
        run: (props) => (props.context?.itemId ? Open.Url(`ical://ekevent/${encodeURIComponent(props.context.itemId)}?method=show&options=more`) : Open.Path("/System/Applications/Calendar.app")),
    });
    ctx.AddCommand({
        id: "dismiss-event",
        title: "Dismiss Event",
        hidden: true,
        async run(props) {
            if (!props.context?.id) return;
            Store.Set("dismissed", [...(Store.Get("dismissed") || []), props.context.id].slice(-20));
            await app.refresh();
        },
    });
};
