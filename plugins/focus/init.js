// Focus: a session with a goal and a length that keeps chosen apps and websites away, after Raycast's
// (https://manual.raycast.com/focus). `session.js` is its state machine and `rules.js` what it blocks;
// here its effects are done. The state is in the store, so a session outlives a restart.
//
// Only while a session runs: macOS reports each app that comes to the front, and with a browser there
// its front tab's address is read every few seconds. Linux reports no apps, so the window in front is
// asked for as often; websites can't be blocked there without root or a browser extension.

const plugin = require("@bloodtype/plugin");
const session = require("./session");
const rules = require("./rules");
const { computer, BROWSERS, isBrowser } = require("./computer");
const screens = require("./screens");

/** @typedef {import("./session").State} State */

const LOOK_MS = 3000;
const PASS_MINUTES = 5;
const KEEP = 50;

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Apps = ctx.GetService("Apps");
    const BloodType = ctx.GetService("BloodType");
    const Banner = ctx.GetService("Banner");
    const Notify = ctx.GetService("Notify");
    const Preferences = ctx.GetService("Preferences");
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const Log = ctx.GetService("Log");
    const environment = ctx.GetService("Environment").Get();
    const mac = environment.platform === "macos";
    const system = computer(ctx.GetService("Process"), environment.platform);

    ctx.AddPreference({
        id: "blocked",
        title: "When a blocked app opens",
        type: "dropdown",
        options: ["Hide it", "Quit it"],
        default: "Hide it",
        description: "Quitting asks the app, as its own Quit does, so it can still ask about unsaved work. A session that allows only some apps always hides the others.",
    });

    /** @returns {State} */
    const state = () => Store.Get("state") || session.IDLE;
    /** @returns {import("./rules").Category[]} */
    const categories = () => Store.Get("categories") || [];

    /** Why something can't be blocked right now, for the session's screen. */
    let trouble = "";

    /** `14:30`. @param {number} at */
    function clock(at) {
        const d = new Date(at);
        return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
    }

    /** `24 min left · until 14:30`. @param {State} s */
    function status(s) {
        if (s.phase === "idle") return "No session";
        const left = session.left(s, Date.now());
        if (s.phase === "paused") return ["Paused", s.until ? `until ${clock(s.until)}` : "", left === null ? "" : `${session.span(left)} left`].filter(Boolean).join(" · ");
        return left === null || s.ends === null ? `Since ${clock(s.session.started)}` : `${session.span(left)} left · until ${clock(s.ends)}`;
    }

    // ---- the machine and its effects

    /** Steps the session and does what comes of it. @param {import("./session").Event} event @returns {State} */
    function send(event) {
        const before = state();
        const [s, effects] = session.step(before, event, Date.now());
        if (JSON.stringify(s) !== JSON.stringify(before)) Store.Set("state", s);
        listen(s);
        publish(s);
        for (const e of effects) {
            if (e.do === "enforce") enforce().catch((x) => fault(x));
            if (e.do === "back") notify("Break Over", "Your focus session goes on.");
            if (e.do === "over") {
                Store.Set("history", [e.record, ...(Store.Get("history") || [])].slice(0, KEEP));
                Banner.Hide("blocked").catch(() => undefined);
                trouble = "";
                if (e.record.finished) notify("Focus Session Complete", [e.record.goal, session.span(e.record.focused)].filter(Boolean).join(" · "));
            }
        }
        // Its next time has changed. The task itself says so by what it returns.
        if (event.on !== "tick") BloodType.Run("tasks.run", { id: `${ctx.id}.clock` }).catch((e) => Log.Warn(e.message));
        return s;
    }

    /** @param {string} title @param {string} body */
    function notify(title, body) {
        Notify.Show(title, body).catch(() => Toast.Show(`${title}: ${body}`));
    }

    /** @param {Error} e */
    function fault(e) {
        if (e.message !== trouble) Log.Warn(e.message);
        trouble = e.message;
    }

    ctx.AddBackgroundTask({
        id: "clock",
        on: "start",
        run(event) {
            // Up again after the battery ran out asleep: nothing said the computer woke.
            const was = state();
            const s = send({ on: event.on === "start" && was.phase === "paused" && was.by === "sleep" ? "wake" : "tick" });
            if (event.on === "start" && s.phase === "running") enforce().catch(fault);
            const next = session.next(s), left = session.left(s, Date.now());
            // Once a minute while a session runs down, for the time left in root search.
            const minute = s.phase === "running" && left !== null ? Date.now() + (left % session.MINUTE || session.MINUTE) + 50 : null;
            const times = [next, minute].filter((t) => t !== null);
            return { next: times.length ? Math.min(...times) : null };
        },
    });

    /** Hears of apps and sleep only while there is a session. */
    let listening = "idle";
    /** @param {State} s */
    function listen(s) {
        if (s.phase === listening) return;
        if (mac && s.phase === "running") ctx.AddBackgroundTask({ id: "apps", on: [{ app: "activated" }, { app: "launched" }], run: (e) => void opened(e) });
        else if (mac) ctx.RemoveBackgroundTask({ id: "apps" });
        if (listening === "idle") ctx.AddBackgroundTask({ id: "sleep", on: ["sleep", "wake"], run: (e) => void send({ on: e.on === "sleep" ? "sleep" : "wake" }) });
        else if (s.phase === "idle") ctx.RemoveBackgroundTask({ id: "sleep" });
        listening = s.phase;
        if (s.phase !== "running") look = 0;
    }

    // ---- blocking

    /** What is in force now, or `undefined` while nothing is. */
    function force() {
        const s = state();
        if (s.phase !== "running" || (s.ends !== null && s.ends <= Date.now())) return undefined;
        const setup = s.session.setup, list = rules.listed(setup, categories());
        /** @param {string} what */
        const passes = (what) => s.passes.some((p) => p.what === what && p.until > Date.now());
        return { setup, list, passes, until: s.ends === null ? "" : clock(s.ends) };
    }

    /** @param {{ name: string, key?: string }} app */
    function keepsAway(app) {
        const f = force();
        return !!f && rules.blocksApp(f.setup.mode, f.list, app, isBrowser(app)) && !f.passes(`app:${app.name}`);
    }

    /** Only what was named is quit: allowing a few apps would else quit every other one used. @param {number} pid */
    const away = (pid) => (Preferences.Get("blocked") === "Quit it" && force()?.setup.mode === "block" ? Apps.Quit(pid) : system.hide(pid));

    /** The number of the loop at work: a newer one, or 0, ends it. */
    let look = 0, looks = 0;

    /** An app came to the front or started. @param {TaskEvent} e */
    async function opened(e) {
        const app = { name: e.name || "", key: e.bundleId };
        try {
            if (e.kind === "activated") look = 0;
            if (keepsAway(app)) {
                // Only an app with a place in the Dock: allowing a few apps mustn't hide the system's helpers.
                const running = (await Apps.Running()).find((r) => rules.sameApp({ name: r.name }, { name: app.name }));
                if (running && keepsAway(app)) await turnAway(app, running.pid);
            } else if (e.kind === "activated" && app.key) await watch(app.key);
        } catch (x) {
            fault(x);
        }
    }

    /** @param {{ name: string, key?: string }} app @param {number} pid */
    async function turnAway(app, pid) {
        await away(pid);
        offer(app.name, `app:${app.name}`, async () => {
            const { items } = await BloodType.Run("actions", { prefix: "app:" });
            const item = items.find((i) => rules.sameApp({ name: i.title, key: i.action.slice(4) }, app));
            if (item) await BloodType.Run("run", { action: item.action });
        });
    }

    /** Says what is blocked, with a way past it for a while. @param {string} name @param {string} what @param {() => Promise<void>} reopen */
    function offer(name, what, reopen) {
        const f = force();
        if (!f) return;
        // Not awaited: it stays up for a while, and the next app mustn't wait for it.
        Banner.Show({
            id: "blocked", title: `${name} is blocked${f.until ? ` until ${f.until}` : ""}`, message: f.setup.goal || "You are in a focus session.",
            icon: { symbol: "shield" }, actions: [{ id: "pass", title: `Allow for ${PASS_MINUTES} Minutes` }], timeout: 10,
        }).then((pressed) => {
            if (pressed !== "pass" || state().phase !== "running") return undefined;
            send({ on: "pass", what, minutes: PASS_MINUTES });
            return reopen();
        }).catch((e) => Log.Warn(e.message));
    }

    /** Looks at what is open already: a session began, went on, changed, or let something through until now. */
    async function enforce() {
        const f = force();
        if (!f) return;
        // Allowing a few apps would put every other one away at once: those wait until they come forward.
        if (mac && f.setup.mode === "block") {
            for (const r of await Apps.Running()) if (keepsAway({ name: r.name })) await away(r.pid).catch(fault);
        }
        look = 0;
        if (!mac) return void watch("");
        const app = await system.front();
        if (keepsAway(app)) await opened({ on: "app", kind: "activated", name: app.name, bundleId: app.key });
        else if (app.key) await watch(app.key);
    }

    /** Follows what is in front until something else comes there: a browser's tab, or on Linux the window.
     * @param {string} browser Its bundle id; ignored on Linux. */
    async function watch(browser) {
        const f = force();
        if (!f || (mac ? !(browser in BROWSERS) || !f.list.sites.length : !f.list.apps.length && f.setup.mode === "block")) return;
        const mine = (look = ++looks);
        while (look === mine && force()) {
            try {
                if (mac) await lookAtTab(browser, () => look === mine);
                else {
                    const app = await system.front();
                    if (look === mine && keepsAway(app)) await turnAway(app, app.pid);
                }
                trouble = "";
            } catch (e) {
                const refused = /-1743|not auth/i.test(e.message);
                if (!refused && !/kdotool/.test(e.message)) fault(e);
                else {
                    // Without the permission or the tool every look would fail alike: say so once and stop.
                    const why = refused ? "Blood Type may not see your browser's tabs. Allow it in System Settings → Privacy & Security → Automation." : e.message;
                    if (why !== trouble) notify(refused ? "Websites Aren't Blocked" : "Apps Aren't Blocked", why);
                    return fault(new Error(why));
                }
            }
            await new Promise((done) => setTimeout(() => done(undefined), LOOK_MS));
        }
    }

    /** @param {string} browser @param {() => boolean} current */
    async function lookAtTab(browser, current) {
        const url = await system.address(browser), f = force();
        const site = f && current() ? rules.blocksSite(f.setup.mode, f.list.sites, url) : undefined;
        if (!f || !site || f.passes(`site:${site}`)) return;
        const shown = Object.entries({ site, until: f.until, goal: f.setup.goal, from: url }).map(([k, v]) => `${k}=${encodeURIComponent(v)}`).join("&");
        await system.send(browser, `file://${encodeURI(environment.pluginPath)}/blocked.html#${shown}`);
        offer(site, `site:${site}`, () => system.send(browser, url));
    }

    // ---- root search

    /** @param {string} id @returns {Nav | undefined} */
    function act(id) {
        const s = state();
        if (id === "session" || id === "pause") return { push: id };
        if (id === "resume") send({ on: "resume" });
        if (id === "extend") send({ on: "extend", minutes: 15 });
        if (id === "complete") return complete();
        HUD.Show(status(state()));
        return s.phase === "idle" ? undefined : { close: true };
    }

    function complete() {
        const time = session.focused(state(), Date.now());
        send({ on: "complete" });
        HUD.Show(`Focused for ${session.span(time)}`);
        return { close: true };
    }

    /** @param {State} s */
    function publish(s) {
        /** @type {ItemSpec[]} */
        const items = [];
        if (s.phase !== "idle") {
            const limited = session.left(s, Date.now()) !== null;
            const keywords = ["focus", "session"];
            items.push({ id: "session", title: s.session.setup.goal ? `Focus: ${s.session.setup.goal}` : "Focus Session", subtitle: status(s), icon: { symbol: "target", tint: s.phase === "running" ? "red" : "secondaryText" }, keywords });
            if (s.phase === "running") items.push({ id: "pause", title: "Pause Focus Session", icon: { symbol: "pause" }, keywords });
            else items.push({ id: "resume", title: "Resume Focus Session", icon: { symbol: "play" }, keywords });
            if (limited) items.push({ id: "extend", title: "Extend Focus Session", subtitle: "15 minutes", icon: { symbol: "timer-reset" }, keywords });
            items.push({ id: "complete", title: "Complete Focus Session", icon: { symbol: "check" }, keywords: [...keywords, "stop", "end"] });
        }
        ctx.AddItems({ id: "session", items, run: act });
    }

    ctx.AddCommand({
        id: "toggle",
        title: "Toggle Focus Session",
        subtitle: "With your last setup",
        icon: { symbol: "target" },
        keywords: ["focus", "start", "stop"],
        run() {
            if (state().phase !== "idle") return complete();
            const last = Store.Get("last");
            const minutes = last ? session.minutes(last.length, new Date()) : undefined;
            if (minutes === undefined) return { push: "start" };
            HUD.Show(status(send({ on: "start", setup: last.setup, minutes })));
            return { close: true };
        },
    });

    screens.add(ctx, { state, send, status, complete, clock, categories, trouble: () => trouble });

    // Newer versions of Blood Type draw widgets above root search.
    const widgets = /** @type {any} */ (ctx);
    if (widgets.AddWidget) {
        widgets.AddWidget({
            id: "focus", title: "Focus", description: "The time left in your focus session, and buttons to start, pause and finish it.", icon: { symbol: "target" }, every: "1m",
            render() {
                const s = state(), left = session.left(s, Date.now());
                if (s.phase === "idle") return { title: "Focus", value: "No session", subtitle: "", actions: [{ id: "start", title: "Start Focus Session" }] };
                const time = session.focused(s, Date.now());
                return {
                    title: s.session.setup.goal || "Focus", value: left === null ? session.span(time) : session.span(left), subtitle: s.phase === "paused" ? "Paused" : status(s).split(" · ").pop(),
                    ...(left === null ? {} : { progress: time / Math.max(1, time + left) }),
                    actions: [s.phase === "running" ? { id: "pause", title: "Pause", icon: { symbol: "pause" } } : { id: "resume", title: "Resume", icon: { symbol: "play" } }, { id: "complete", title: "Complete", icon: { symbol: "check" } }],
                };
            },
            /** @param {string} id */
            onAction(id) {
                if (id === "start") return { push: "start" };
                if (id === "complete") send({ on: "complete" });
                else send(id === "pause" ? { on: "pause", minutes: null } : { on: "resume" });
                return { reload: true };
            },
        });
    }

    listen(state());
    publish(state());
});
