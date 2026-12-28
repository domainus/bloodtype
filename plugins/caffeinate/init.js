// Caffeinate: keeps the computer awake, after Raycast's Coffee and Vicinae's Caffeine. macOS's own
// `caffeinate` holds it, or systemd's lock on Linux (`awake.js`).
//
// What was asked for is in the store, so it goes on after Blood Type restarts; the lock itself ends with it.

const plugin = require("@bloodtype/plugin");
const { minutes, span, MINUTE } = require("../shared/lengths");
const { lock, clock, status, next } = require("./awake");

/** @typedef {import("./awake").Stretch} Stretch */

const KEYWORDS = ["caffeine", "coffee", "awake", "keep awake", "stay awake", "insomnia", "sleep", "inhibit"];
const LENGTHS = [15, 30, 60, 120, 240, 480];
const MORE = 30;

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Process = ctx.GetService("Process");
    const Apps = ctx.GetService("Apps");
    const BloodType = ctx.GetService("BloodType");
    const MenuBar = ctx.GetService("MenuBar");
    const Preferences = ctx.GetService("Preferences");
    const HUD = ctx.GetService("HUD");
    const Toast = ctx.GetService("Toast");
    const Log = ctx.GetService("Log");
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    ctx.AddPreference({ id: "display", title: "Keep the display on too", type: "checkbox", default: true, description: "Off, the display may turn off and lock while the computer stays awake." });
    ctx.AddPreference({ id: "menuBar", title: mac ? "Show a cup in the menu bar" : "Show a cup in the system tray", type: "checkbox", default: true, description: "Only while Caffeinate is on." });

    /** @returns {Stretch | undefined} */
    const stretch = () => Store.Get("stretch") || undefined;

    // ---- the lock

    /** The program that holds the lock now. @type {{ id: string, display: boolean } | undefined} */
    let held;

    async function release() {
        if (!held) return;
        const { id } = held;
        held = undefined;
        await Process.Close(id).catch(() => undefined);
    }

    /** @param {boolean} display */
    async function hold(display) {
        if (held && held.display === display) return;
        const id = await Process.Open(...lock(mac, display));
        // Its first line comes once the lock is there. One that fails ends without a word.
        if (!(await Process.Read(id))) throw new Error(mac ? "macOS didn't allow it" : "systemd-inhibit wasn't allowed to");
        await release();
        held = { id, display };
        watch(id);
    }

    /** Notices when something else ends the lock. @param {string} id */
    async function watch(id) {
        while (await Process.Read(id).catch(() => null));
        if (!held || held.id !== id) return;
        held = undefined;
        Log.Warn("The lock that kept the computer awake was ended from outside");
        Store.Delete("stretch");
        await refresh();
    }

    /** @param {number} pid */
    const runs = async (pid) => (await Process.Run("kill", ["-0", String(pid)])).status === 0;

    /** @param {Stretch} s */
    const over = async (s) => (s.app ? !(await runs(s.app.pid)) : s.until !== null && s.until <= Date.now());

    /** Makes the lock, the rows and the cup what the store says. */
    async function settle() {
        const s = stretch();
        if (s && (await over(s))) Store.Delete("stretch");
        const now = stretch();
        try {
            if (now) await hold(Preferences.Get("display") !== false);
            else await release();
        } catch (e) {
            // Never say that it stays awake when it doesn't.
            if (!held) Store.Delete("stretch");
            throw e;
        } finally {
            await show(held && now);
        }
        return now;
    }

    /** One at a time: a timer and the user may both ask. @type {Promise<unknown>} */
    let last = Promise.resolve();
    /** @returns {Promise<Stretch | undefined>} */
    function refresh() {
        const mine = last.then(settle);
        last = mine.catch(() => undefined);
        return mine;
    }

    ctx.AddBackgroundTask({
        id: "clock",
        on: ["start", "wake", "preferences"],
        async run() {
            const s = await refresh();
            return { next: s ? next(s, Date.now()) : null };
        },
    });

    // ---- what the user sees

    /** @param {Stretch | undefined} s */
    async function show(s) {
        const state = s && status(s, Date.now());
        ctx.AddItems({
            id: "now",
            items: state ? [{ id: "off", title: "Decaffeinate", subtitle: state, icon: { symbol: "coffee", tint: "orange" }, keywords: [...KEYWORDS, "caffeinate", "stop", "off"] }] : [],
            run: () => off(),
        });
        const wanted = state && Preferences.Get("menuBar") !== false;
        // A desktop without a tray still stays awake.
        await (wanted ? MenuBar.Show(cup(s, state)) : MenuBar.Hide("cup")).catch((e) => Log.Warn(e.message));
    }

    /** @param {Stretch} s @param {string} state @returns {MenuBarItem} */
    const cup = (s, state) => ({
        id: "cup",
        icon: { asset: "assets/coffee.png" },
        tooltip: `Caffeinate: ${state}`,
        rows: [
            { type: "header", title: state },
            ...(s.until === null ? [] : [{ title: `${MORE} More Minutes`, command: "more" }]),
            { title: "Decaffeinate", command: "off" },
        ],
    });

    /** Starts a stretch, in place of the one before. @param {Stretch} s @returns {Promise<Nav | undefined>} */
    async function on(s) {
        const before = stretch();
        Store.Set("stretch", s);
        try {
            await refresh();
        } catch (e) {
            if (before) Store.Set("stretch", before);
            else Store.Delete("stretch");
            Toast.Show(`Can't keep the computer awake: ${/** @type {Error} */ (e).message}`);
            return undefined;
        }
        again();
        HUD.Show(`Awake ${status(s, Date.now()).replace(/^[UW]/, (c) => c.toLowerCase())}`);
        return { close: true };
    }

    /** @returns {Promise<Nav>} */
    async function off() {
        const was = stretch();
        Store.Delete("stretch");
        await refresh();
        again();
        HUD.Show(was ? "The computer may sleep again" : "Caffeinate is off already");
        return { close: true };
    }

    /** The clock works out its next time. */
    function again() {
        BloodType.Run("tasks.run", { id: `${ctx.id}.clock` }).catch((e) => Log.Warn(e.message));
    }

    /** @param {number} n */
    const lasting = (n) => on({ until: Date.now() + n * MINUTE });

    ctx.AddWidget({
        id: "awake",
        title: "Caffeinate",
        description: "Whether the computer is kept awake, for how long, and a click to change it.",
        icon: { symbol: "coffee" },
        every: "1m",
        async render() {
            const s = held && stretch();
            const image = { symbol: "coffee", tint: s ? "orange" : "secondaryText" };
            if (!s) return { value: "Off", subtitle: "May sleep as usual", image, actions: [{ id: "on", title: "Caffeinate" }, { kind: "Push", title: "Caffeinate For…", view: "lengths", icon: { symbol: "timer" } }] };
            return {
                value: s.until === null ? "Awake" : `${span(s.until - Date.now())} left`,
                subtitle: s.until === null ? status(s, Date.now()) : `Awake until ${clock(s.until)}`,
                image,
                expires: s.until === null ? undefined : s.until,
                actions: [{ id: "off", title: "Decaffeinate" }, ...(s.until === null ? [] : [{ id: "more", title: `${MORE} More Minutes`, icon: { symbol: "plus" } }])],
            };
        },
        async onAction(action) {
            const s = stretch();
            if (action === "off") await off();
            else await on({ until: action === "more" && s && s.until !== null ? s.until + MORE * MINUTE : null });
        },
    });

    // ---- the commands

    ctx.AddCommand({ id: "on", title: "Caffeinate", subtitle: "Keep the computer awake until you turn it off", icon: { symbol: "coffee" }, keywords: KEYWORDS, run: () => on({ until: null }) });
    ctx.AddCommand({ id: "toggle", title: "Toggle Caffeinate", subtitle: "Caffeinate", icon: { symbol: "coffee" }, keywords: KEYWORDS, run: () => (stretch() ? off() : on({ until: null })) });
    ctx.AddCommand({ id: "off", title: "Decaffeinate", hidden: true, run: off });
    ctx.AddCommand({
        id: "more",
        title: "Stay Awake Longer",
        hidden: true,
        async run() {
            const s = stretch();
            return s && s.until !== null ? void (await on({ until: s.until + MORE * MINUTE })) : undefined;
        },
    });

    ctx.AddCommand({
        id: "for",
        title: "Caffeinate For…",
        subtitle: "Caffeinate",
        icon: { symbol: "timer" },
        keywords: [...KEYWORDS, "until", "timer"],
        arguments: [{ name: "length", placeholder: "45m, 2h, until 17:30" }],
        run(props) {
            const typed = (props.arguments.length || "").trim();
            if (!typed) return { push: "lengths" };
            const n = minutes(typed, new Date());
            if (n) return lasting(n);
            Toast.Show("Type a length up to a day, like 45m, 2h or until 17:30");
            return undefined;
        },
    });

    ctx.AddView({
        id: "lengths",
        title: "Caffeinate For…",
        hidden: true,
        render: () => ({
            kind: "list",
            placeholder: "Keep the computer awake for…",
            items: LENGTHS.map((n) => ({ id: String(n), title: span(n * MINUTE), icon: { symbol: "timer" }, actions: [{ id: "for", title: "Caffeinate" }] })),
        }),
        onAction: (_action, id) => (id ? lasting(Number(id)) : undefined),
    });

    ctx.AddView({
        id: "while",
        title: "Caffeinate While App Runs",
        subtitle: "Caffeinate",
        icon: { symbol: "app-window" },
        keywords: [...KEYWORDS, "app", "process"],
        async render() {
            const apps = await Apps.Running();
            return {
                kind: "list",
                placeholder: "Stay awake until this app quits…",
                items: apps.sort((a, b) => a.name.localeCompare(b.name)).map((a) => ({
                    id: String(a.pid), title: a.name, icon: a.path || a.bundleId ? { app: a.path || a.bundleId || "" } : { symbol: "app-window" },
                    actions: [{ id: "while", title: "Caffeinate While It Runs" }],
                })),
                emptyView: { icon: { symbol: "app-window" }, title: "No Apps Running" },
            };
        },
        async onAction(_action, id) {
            const app = (await Apps.Running()).find((a) => String(a.pid) === id);
            return app ? on({ until: null, app: { pid: app.pid, name: app.name } }) : { reload: true };
        },
    });
});
