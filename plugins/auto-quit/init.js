// Auto Quit: asks picked apps to quit once they haven't been in front for a while, after Raycast's
// (https://manual.raycast.com/auto-quit). Never by force: an app with unsaved work asks about it.
//
// Nothing runs until an app is picked. Then macOS reports each app that comes to the front, and a look
// once a minute finds the ones that are due. One that plays or records sound is left alone. Linux reports
// neither, so there it only says so.

const plugin = require("@bloodtype/plugin");
const idle = require("./idle");

/** @typedef {import("./idle").Rule} Rule */

const TIMES = [5, 10, 15, 30, 60, 120, 240, 480];
const USUAL = 30;
const NEVER = ["com.apple.finder", "app.bloodtype.BloodType"];
// What runs in one ends with it.
const TERMINALS = /^(com\.apple\.Terminal|com\.googlecode\.iterm2|com\.mitchellh\.ghostty|net\.kovidgoyal\.kitty|com\.github\.wez\.wezterm|org\.alacritty|io\.alacritty|dev\.warp\.Warp.*|co\.zeit\.hyper|org\.tabby|com\.raphaelamorim\.rio)$/;
// No permission question, unlike System Events.
const FRONT = 'ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier';

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Apps = ctx.GetService("Apps");
    const Process = ctx.GetService("Process");
    const BloodType = ctx.GetService("BloodType");
    const Alert = ctx.GetService("Alert");
    const Toast = ctx.GetService("Toast");
    const Log = ctx.GetService("Log");
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    /** @returns {Rule[]} */
    const rules = () => Store.Get("rules") || [];
    // Kept in memory: after a restart every app gets its whole time again.
    let watch = idle.begin(Date.now());

    /** The picked apps that run, by key. */
    async function running() {
        const all = await Apps.Running();
        /** @type {Map<string, number>} */
        const pids = new Map();
        for (const r of rules()) {
            const app = all.find((a) => (a.path && r.path ? a.path === r.path : a.name === r.name));
            if (app) pids.set(r.key, app.pid);
        }
        return pids;
    }

    async function check() {
        const pids = await running();
        const [next, due] = idle.look(watch, rules(), new Set(pids.keys()), Date.now());
        watch = next;
        if (!due.length) return;
        // Asked again right before: an app brought forward this moment, or before Blood Type started, stays.
        const r = await Process.Run("osascript", ["-l", "JavaScript", "-e", FRONT], { timeout: 10 });
        const front = Number(r.stdout.trim());
        // Before macOS 14.2 nobody can say, and then sound keeps no app open.
        const sounding = await Apps.UsingSound().catch(() => /** @type {string[]} */ ([]));
        if (r.status !== 0 || !front) throw new Error(`Can't tell which app is in front, so nothing was quit. ${r.stderr.trim()}`);
        for (const rule of due) {
            const pid = pids.get(rule.key);
            if (pid === undefined) continue;
            // `look` counts it again from now, so it is asked once more after its whole time.
            if (idle.uses(rule.key, sounding)) continue;
            if (pid === front) watch = idle.front(watch, rule.key, Date.now());
            else await Apps.Quit(pid).then(() => Log.Info(`Asked ${rule.name} to quit`), (e) => Log.Warn(e.message));
        }
    }

    /** Listens and looks only while there are apps to quit. */
    let listening = false;
    function listen() {
        const wanted = mac && rules().length > 0;
        if (wanted === listening) return;
        listening = wanted;
        if (!wanted) {
            ctx.RemoveBackgroundTask({ id: "front" });
            ctx.RemoveBackgroundTask({ id: "check" });
            return;
        }
        watch = idle.begin(Date.now());
        ctx.AddBackgroundTask({
            id: "front",
            on: { app: "activated" },
            run(e) {
                const rule = rules().find((r) => (e.bundleId ? r.key === e.bundleId : r.name === e.name));
                watch = idle.front(watch, rule ? rule.key : null, Date.now());
            },
        });
        ctx.AddBackgroundTask({ id: "check", on: { every: "1m" }, run: check });
    }

    /** @param {string} key @param {number} minutes */
    function change(key, minutes) {
        Store.Set("rules", rules().map((r) => (r.key === key ? { ...r, minutes } : r)));
    }

    /** @param {string} title @param {number} [but] @returns {ActionSpec} */
    const times = (title, but) => ({ kind: "Submenu", title, shortcut: "cmd+t", actions: TIMES.filter((m) => m !== but).map((m) => ({ id: `time-${m}`, title: idle.span(m) })) });

    ctx.AddView({
        id: "apps",
        title: "Auto Quit",
        icon: { symbol: "power" },
        keywords: ["quit", "idle", "inactive", "memory", "apps", "close"],
        async render() {
            if (!mac) return { kind: "list", items: [], emptyView: { icon: { symbol: "power" }, title: "Not on Linux Yet", description: "Blood Type can't tell there which apps run, or when one comes to the front." } };
            const pids = await running(), now = Date.now();
            /** @param {Rule} r */
            const state = (r) => {
                if (!pids.has(r.key)) return "Not running";
                if (watch.front === r.key) return "In front";
                const left = Math.ceil((r.minutes * idle.MINUTE - (now - (watch.seen[r.key] ?? now))) / idle.MINUTE);
                return left > 0 ? `Quits in ${left} min` : "Quits soon";
            };
            return {
                kind: "list",
                placeholder: "Search apps that quit by themselves",
                items: rules().map((r) => ({
                    id: r.key, title: r.name, subtitle: `After ${idle.span(r.minutes)}`, icon: { app: r.path || r.key }, accessories: [{ text: state(r) }],
                    actions: [
                        times("Change Time…", r.minutes),
                        { kind: "Push", view: "add", title: "Add App", shortcut: "cmd+n" },
                        { section: "", actions: [{ id: "remove", title: "Remove App", shortcut: "ctrl+x", style: "destructive" }] },
                    ],
                })),
                emptyView: { icon: { symbol: "power" }, title: "No Apps Yet", description: "Pick apps to quit once you haven't used them for a while.", actions: [{ kind: "Push", view: "add", title: "Add App" }] },
            };
        },
        onAction(action, key) {
            if (action === "remove") Store.Set("rules", rules().filter((r) => r.key !== key));
            else if (key) change(key, Number(action.slice("time-".length)));
            listen();
            return { reload: true };
        },
    });

    // On every app in root search.
    ctx.AddAppAction({ id: "app", title: "Auto Quit…", icon: { symbol: "power" }, command: "app" });
    ctx.AddView({
        id: "app",
        title: "Auto Quit",
        hidden: true,
        render(props) {
            const { key, name } = picked(props), rule = rules().find((r) => r.key === key);
            const why = !mac ? "Blood Type can't tell on Linux when an app comes to the front." : NEVER.includes(key) ? `${name} is never quit by itself.` : "";
            if (why) return { kind: "list", items: [], emptyView: { icon: { symbol: "power" }, title: "Not This One", description: why } };
            return {
                kind: "list",
                placeholder: `Quit ${name} when it hasn't been in front for…`,
                selectedItemId: `time-${rule ? rule.minutes : USUAL}`,
                items: [
                    ...TIMES.map((m) => ({ id: `time-${m}`, title: idle.span(m), icon: { symbol: "clock" }, accessories: rule && rule.minutes === m ? [{ icon: { symbol: "check" } }] : [], actions: [{ id: `time-${m}`, title: `Quit After ${idle.span(m)}` }] })),
                    ...(rule ? [{ id: "off", title: "Never", icon: { symbol: "ban" }, actions: [{ id: "off", title: "Turn Off Auto Quit" }] }] : []),
                ],
            };
        },
        async onAction(action, _item, props) {
            const app = picked(props);
            if (action === "off") {
                Store.Set("rules", rules().filter((r) => r.key !== app.key));
                listen();
                Toast.Show(`${app.name} stays open`);
                return { pop: true };
            }
            return (await add(app, Number(action.slice("time-".length)))) ? { pop: true } : undefined;
        },
    });

    /** The app an app's row hands over. @param {{ app: AppRef }} props */
    const picked = (props) => ({ key: props.app.action.slice("app:".length), name: props.app.name, path: props.app.path });

    /** Saves the rule, once the user has agreed where quitting can end work. @param {{ key: string, name: string, path?: string }} app @param {number} minutes */
    async function add(app, minutes) {
        if (TERMINALS.test(app.key) && !(await Alert.Confirm({ title: `Quit ${app.name} by itself?`, message: "Quitting a terminal can end what runs in it.", primaryAction: { title: "Add Anyway", style: "destructive" } }))) return false;
        Store.Set("rules", [...rules().filter((r) => r.key !== app.key), { name: app.name, key: app.key, path: app.path || "", minutes }].sort((a, b) => a.name.localeCompare(b.name)));
        listen();
        Toast.Show(`${app.name} quits after ${idle.span(minutes).toLowerCase()} out of use`);
        return true;
    }

    ctx.AddView({
        id: "add",
        title: "Add App to Auto Quit",
        hidden: true,
        async render() {
            const { items } = await BloodType.Run("actions", { prefix: "app:" }), taken = new Set(rules().map((r) => r.key));
            return {
                kind: "list",
                placeholder: "Search apps",
                sections: [{
                    title: "An app stays open while it plays or records sound. One that only syncs counts as unused",
                    items: items.map((i) => ({ key: i.action.slice("app:".length), name: i.title, path: i.path })).filter((a) => !taken.has(a.key) && !NEVER.includes(a.key)).sort((a, b) => a.name.localeCompare(b.name)).map((a) => ({
                        id: a.key, title: a.name, icon: { app: a.path || a.key },
                        actions: [{ id: `time-${USUAL}`, title: `Quit After ${idle.span(USUAL)}` }, times("Quit After…", USUAL)],
                    })),
                }],
            };
        },
        async onAction(action, key) {
            const { items } = await BloodType.Run("actions", { prefix: "app:" }), app = items.find((i) => i.action === `app:${key}`);
            if (!app || !key) return { reload: true };
            return (await add({ key, name: app.title, path: app.path }, Number(action.slice("time-".length)))) ? { pop: true } : undefined;
        },
    });

    listen();
});
