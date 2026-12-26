// Which calendars My Schedule uses, and where they come from.

const PRIVACY = "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars";
const ICON = { asset: "assets/calendar.png" };

/**
 * @param {LauncherContext} ctx @param {boolean} mac
 */
module.exports = function calendars(ctx, mac) {
    const Calendar = ctx.GetService("Calendar");
    const Store = ctx.GetService("Store");
    const BloodType = ctx.GetService("BloodType");

    /** The ids of those the user left out. A new calendar shows. @returns {string[]} */
    const hidden = () => Store.Get("hidden") || [];

    /** The events of the chosen calendars. @param {number} from @param {number} to */
    async function events(from, to) {
        const out = hidden();
        return (await Calendar.Events(from, to)).filter((e) => !out.includes(e.calendar));
    }
    /** The chosen calendars. */
    async function chosen() {
        const out = hidden();
        return (await Calendar.Calendars()).filter((c) => !out.includes(c.id));
    }

    /** Has the background tasks work out again what they wait for. */
    const refresh = () => Promise.all(["banner", "agenda"].map((id) => BloodType.Run("tasks.run", { id: `${ctx.id}.${id}` }).catch(() => undefined)));

    /** The empty view for calendars Blood Type can't read. @param {CalendarAccess} access @returns {ViewData} */
    function noAccess(access) {
        if (access === "unsupported") {
            return {
                kind: "list",
                emptyView: {
                    icon: ICON,
                    title: "Choose Your Calendars",
                    description: "Connect iCloud, or name folders with .ics files and links to calendars in Settings → Extensions → My Schedule.",
                    actions: [{ id: "icloud", title: "Connect iCloud" }, { id: "settings", title: "Open Settings" }],
                },
            };
        }
        return {
            kind: "list",
            emptyView: {
                icon: ICON,
                title: "Can't Read Your Calendars",
                description: "Allow calendar access in System Settings → Privacy & Security → Calendars.",
                actions: [{ kind: "Open", title: "Open Privacy Settings", target: PRIVACY }],
            },
        };
    }
    const connect = () => BloodType.Run("run", { action: "plugin:icloud.connect" });
    const openSettings = () => BloodType.Run("settings.open", { tab: "extensions" });

    // The Mac's calendars are those of its Calendar app; elsewhere there is no store all apps share.
    if (!mac) {
        ctx.AddPreference({
            id: "files",
            title: "Calendar files (.ics)",
            type: "text",
            description: "Folders with .ics files, or links to calendars (a private address from Google, Outlook or Nextcloud), with commas between them. They are only read.",
            default: "",
        });
    }

    ctx.AddView({
        id: "calendars",
        title: "Choose Calendars",
        subtitle: "Calendar",
        keywords: ["enabled calendars", "hide calendar", "show calendar"],
        icon: { ...ICON, tint: "purple" },
        async render() {
            const access = await Calendar.RequestAccess();
            if (access !== "granted") return noAccess(access);
            const out = hidden();
            const list = await Calendar.Calendars();
            return {
                kind: "form",
                title: "Choose Calendars",
                fields: list.map((c, i) => ({
                    id: c.id,
                    type: "checkbox",
                    title: i && list[i - 1].source === c.source ? "" : c.source,
                    placeholder: c.title,
                    value: !out.includes(c.id),
                })),
                actions: [{ id: "save", title: "Use These Calendars" }],
            };
        },
        async onSubmit(values) {
            // One that isn't here now (an account signed out) stays as it was.
            Store.Set("hidden", [...hidden().filter((id) => !(id in values)), ...Object.keys(values).filter((id) => values[id] === false)]);
            await refresh();
            return { pop: true };
        },
        async onAction(action) {
            if (action === "settings") await openSettings();
            if (action === "icloud") await connect();
        },
    });

    /** Links and iCloud aren't watched: they are asked again now and then. */
    const linked = () => !mac;

    return { events, chosen, refresh, noAccess, openSettings, linked };
};
