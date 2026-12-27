// The user's own window commands and layouts: their screens, their root-search rows (which take
// hotkeys and aliases like any row), and running a layout.

const custom = require("./custom");
const history = require("./history");

/** @typedef {import("./custom").Custom} Custom */
/** @typedef {import("./custom").Layout} Layout */
/** @typedef {import("./custom").Slot} Slot */

// A cold start of a large app (an Electron one) can take several seconds to show a window.
const WAIT_MS = 15000;
const LOOK_MS = 300;
const QUICKLINKS = "item:quicklinks/links/";
// How long an app that has shown a window gets to restore its others.
const MORE_MS = 3000;

/** What happens to the windows a layout doesn't place, as the forms word it. @type {Record<string, import("./custom").Others>} */
const OTHERS = { "Leave Them": "leave", "Minimize Them": "minimize", "Close Them": "close" };
/** @param {import("./custom").Others=} others */
const wordOf = (others) => Object.keys(OTHERS).find((k) => OTHERS[k] === (others || "leave")) || "Leave Them";
/** @param {import("./custom").Others=} others @returns {FormField} */
const othersField = (others) => ({ id: "others", type: "dropdown", title: "Other Windows", options: Object.keys(OTHERS), value: wordOf(others), info: "The windows the layout doesn't place. Before it closes any, it asks." });

/** @param {number} ms */
const sleep = (ms) => new Promise((done) => setTimeout(() => done(undefined), ms));
const newId = () => Date.now().toString(36);

/**
 * @param {LauncherContext} ctx
 * @param {{ allowed: () => Promise<boolean>, runCustom: (c: Custom) => Promise<void>, builtIns: { id: string, title: string, icon: Image }[] }} host
 */
function add(ctx, host) {
    const Store = ctx.GetService("Store");
    const Windows = ctx.GetService("Windows");
    const Apps = ctx.GetService("Apps");
    const BloodType = ctx.GetService("BloodType");
    const Alert = ctx.GetService("Alert");
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const Open = ctx.GetService("Open");

    /** @returns {Custom[]} */
    const commands = () => Store.Get("commands") || [];
    /** @returns {Layout[]} */
    const layouts = () => Store.Get("layouts") || [];

    function publish() {
        ctx.AddItems({
            id: "custom",
            items: commands().map((c) => ({ id: c.id, title: c.name, subtitle: custom.describe(c), icon: { symbol: "app-window" }, keywords: ["window", "resize"] })),
            run(id) {
                const c = commands().find((x) => x.id === id);
                return c && host.runCustom(c);
            },
        });
        ctx.AddItems({
            id: "layouts",
            items: layouts().map((l) => ({ id: l.id, title: l.name, subtitle: "Window Layout", icon: { symbol: "layout-dashboard" }, keywords: ["layout", "windows", "workspace", ...l.windows.map((w) => w.app)] })),
            run: (id) => start(id),
        });
    }

    /** @param {"commands" | "layouts"} key @param {Custom | Layout} one Added, or put in place of the one with its id. */
    function save(key, one) {
        /** @type {(Custom | Layout)[]} */
        const all = Store.Get(key) || [];
        const at = all.findIndex((x) => x.id === one.id);
        if (at < 0) all.push(one);
        else all[at] = one;
        Store.Set(key, all);
        publish();
    }

    publish();

    // ---- running a layout

    let runs = 0;

    /** Starts it and closes the launcher, which would otherwise stay in the way while apps open. @param {string} id @returns {Nav} */
    function start(id) {
        const l = layouts().find((x) => x.id === id);
        if (l) apply(l).catch((e) => HUD.Show(`${l.name}: ${e}`));
        return { close: true };
    }

    /** @param {Layout} layout */
    async function apply(layout) {
        if (!(await host.allowed())) return undefined;
        // A newer layout takes over from one still waiting for its apps.
        const run = ++runs;
        const [{ items }, before, open] = await Promise.all([BloodType.Run("actions", { prefix: "app:" }), Windows.List(true), Apps.Running()]);

        /** `fresh`: how many windows of what it was told to open are still to come. @type {{ slots: Slot[], opened: boolean, installed: boolean, fresh: number, first?: number }[]} */
        const apps = [];
        for (const slot of layout.windows) {
            const known = apps.find((a) => custom.sameApp(slot, { name: a.slots[0].app, path: a.slots[0].path }));
            if (known) known.slots.push(slot);
            else apps.push({ slots: [slot], opened: false, installed: true, fresh: 0 });
        }
        /** @param {Slot} slot @param {RunningApp[]} running @param {WindowInfo[]} windows */
        const windowsOf = (slot, running, windows) => {
            const pids = running.filter((r) => custom.sameApp(slot, r)).map((r) => r.pid);
            return windows.filter((w) => pids.includes(w.pid));
        };
        /** @type {string[]} */
        const refused = [];
        for (const a of apps) {
            for (const slot of a.slots) {
                if (!slot.open) continue;
                try {
                    await tell(slot.open, slot.path || slot.app);
                    a.opened = true;
                    a.fresh++;
                } catch (e) {
                    refused.push(slot.open);
                }
            }
            if (a.opened || windowsOf(a.slots[0], open, before).length) continue;
            const item = items.find((i) => custom.sameApp(a.slots[0], { name: i.title, path: i.path || undefined }));
            a.installed = !!item;
            if (!item) continue;
            await BloodType.Run("run", { action: item.action });
            a.opened = true;
        }

        const screens = await Windows.Screens();
        /** @type {string[]} */
        const missing = [];
        const isNew = (/** @type {WindowInfo} */ w) => !before.some((b) => history.nameOf(b) === history.nameOf(w));
        /** Every window that was some slot's, moved or not. @type {Set<string>} */
        const ours = new Set();
        /** @type {{ slot: Slot, window: WindowInfo }[]} */
        const placed = [];
        let waiting = apps.filter((a) => a.installed);
        for (const until = Date.now() + WAIT_MS; ; await sleep(LOOK_MS)) {
            const [running, windows] = await Promise.all([Apps.Running(), Windows.List(true)]);
            if (run !== runs) return undefined;
            const late = Date.now() >= until;
            /** @type {typeof waiting} */
            const next = [];
            for (const a of waiting) {
                const theirs = windowsOf(a.slots[0], running, windows);
                const found = custom.match(a.slots, theirs, isNew);
                // An app that restores several windows shows them one by one: wait for as many as it had.
                if (found.some(Boolean)) a.first = a.first || Date.now();
                const settled = a.first !== undefined && Date.now() - a.first >= MORE_MS;
                if (a.opened && !late && !settled && (found.includes(undefined) || theirs.filter(isNew).length < a.fresh)) {
                    next.push(a);
                    continue;
                }
                for (let i = 0; i < a.slots.length; i++) {
                    const window = found[i], slot = a.slots[i];
                    if (window) ours.add(history.nameOf(window));
                    const p = window && custom.placement(slot, window.frame, screens);
                    if (!window || !p) {
                        missing.push(slot.app);
                        continue;
                    }
                    try {
                        await Windows.Move(window, p.frame, { resize: p.resize, within: p.within });
                        placed.push({ slot, window });
                    } catch (e) {
                        missing.push(slot.app);
                    }
                }
            }
            waiting = next;
            if (!waiting.length) break;
        }
        // Back to front, so the layout's first window ends up on top.
        for (const p of placed.sort((a, b) => layout.windows.indexOf(b.slot) - layout.windows.indexOf(a.slot))) {
            if (run !== runs) return undefined;
            await Windows.Focus(p.window).catch(() => undefined);
        }
        await clear(layout, ours);
        const gone = apps.filter((a) => !a.installed).map((a) => a.slots[0].app);
        const said = [
            gone.length ? `${gone.join(", ")} not installed` : "",
            refused.length ? `couldn't open ${refused.join(", ")}` : "",
            missing.length ? `no window to move for ${[...new Set(missing)].join(", ")}` : "",
        ].filter(Boolean);
        if (said.length) await HUD.Show(`${layout.name}: ${said.join("; ")}`);
        return undefined;
    }

    /** Opens a slot's file, folder or link in its app, or runs the quicklink of that name.
     * @param {string} what @param {string} app */
    async function tell(what, app) {
        if (custom.kindOf(what) !== "quicklink") return Open.With(what, app);
        const { items } = await BloodType.Run("actions", { prefix: QUICKLINKS });
        const link = items.find((i) => i.title.toLowerCase() === what.toLowerCase());
        if (!link) throw new Error(`no quicklink is called ${what}`);
        return BloodType.Run("run", { action: link.action });
    }

    /** Deals with the windows the layout doesn't place. @param {Layout} layout @param {Set<string>} ours By `history.nameOf`. */
    async function clear(layout, ours) {
        if (!layout.others || layout.others === "leave") return;
        const [windows, status] = await Promise.all([Windows.List(true), BloodType.Run("status")]);
        const rest = windows.filter((w) => custom.arrangeable(w, status.pid) && !ours.has(history.nameOf(w)));
        if (!rest.length) return;
        const closes = layout.others === "close";
        if (closes && !(await Alert.Confirm({ title: `Close ${rest.length === 1 ? "the other window" : `${rest.length} other windows`}?`, message: `${custom.summary(rest)}. An app may ask about unsaved changes.`, primaryAction: { title: "Close", style: "destructive" } }))) return;
        // One that won't go shouldn't keep the others.
        for (const w of rest) await (closes ? Windows.Close(w) : Windows.Minimize(w)).catch(() => undefined);
    }

    // ---- screens

    /** @type {Record<string, string>} */
    let errors = {};
    /** The last submit's errors, once: they clear when the user changes the field. */
    function shown() {
        const e = errors;
        errors = {};
        return e;
    }

    /** @param {Partial<import("./custom").Spec>} s @param {Record<string, string>} wrong @param {string[]} displays @returns {FormField[]} */
    const placeFields = (s, wrong, displays) => [
        { id: "width", type: "text", title: "Width", placeholder: "50% or 800", value: s.width || "", error: wrong.width, info: "Percent of the display, or points. Empty keeps the window's own." },
        { id: "height", type: "text", title: "Height", placeholder: "100% or 600", value: s.height || "", error: wrong.height },
        { id: "position", type: "dropdown", title: "Position", options: Object.keys(custom.POSITIONS), value: s.position || "Center" },
        { id: "x", type: "text", title: "Offset X", placeholder: "0", value: s.x || "", error: wrong.x, info: "From that position. Negative moves left or up." },
        { id: "y", type: "text", title: "Offset Y", placeholder: "0", value: s.y || "", error: wrong.y },
        { id: "display", type: "dropdown", title: "Display", options: displays, value: s.display || displays[0] },
    ];

    /** @type {ActionSpec[]} */
    const CREATE = [
        { kind: "Push", view: "new-layout", title: "Create Window Layout", shortcut: "cmd+n" },
        { kind: "Push", view: "save-layout", title: "Save Current Layout", shortcut: "cmd+s" },
        { kind: "Push", view: "edit-command", title: "Create Window Command", shortcut: "cmd+shift+n" },
        { kind: "Push", view: "built-in", title: "Duplicate Built-In Command…", shortcut: "cmd+shift+d" },
    ];

    ctx.AddView({
        id: "manage",
        title: "Search Window Layouts",
        icon: { symbol: "layout-dashboard" },
        keywords: ["window", "layout", "custom", "commands", "manage"],
        render() {
            /** @param {string} what @param {ActionSpec[]} first @returns {(ActionSpec | ActionSection)[]} */
            const actions = (what, first) => [
                ...first,
                { id: "duplicate", title: `Duplicate ${what}`, shortcut: "cmd+d" },
                { section: "", actions: [{ id: "delete", title: `Delete ${what}`, shortcut: "ctrl+x", style: "destructive" }] },
            ];
            const mine = commands(), saved = layouts();
            return {
                kind: "list",
                placeholder: "Search layouts and window commands",
                sections: [
                    { title: "Layouts", items: saved.map((l) => ({
                        id: `layouts/${l.id}`, title: l.name, subtitle: custom.summary(l.windows), icon: { symbol: "layout-dashboard" }, keywords: l.windows.map((w) => w.app),
                        actions: actions("Layout", [
                            { id: "run", title: "Run Layout" },
                            { kind: "Push", view: "layout", props: { id: l.id }, title: "Edit Layout", shortcut: "cmd+e" },
                            { kind: "Push", view: "new-layout", props: { id: l.id }, title: "Layout Settings…", shortcut: "cmd+r" },
                        ]),
                    })) },
                    { title: "Window Commands", items: mine.map((c) => ({
                        id: `commands/${c.id}`, title: c.name, subtitle: custom.describe(c), icon: { symbol: "app-window" },
                        actions: actions("Command", [
                            { id: "run", title: "Run on Window in Front" },
                            { kind: "Push", view: "edit-command", props: { id: c.id }, title: "Edit Command", shortcut: "cmd+e" },
                        ]),
                    })) },
                ].filter((s) => s.items.length),
                actions: CREATE,
                emptyView: { icon: { symbol: "layout-dashboard" }, title: "No Layouts Yet", description: "Arrange your windows, then save them as a layout.", actions: [CREATE[1], CREATE[0], CREATE[2]] },
            };
        },
        async onAction(action, item) {
            const [key, id] = String(item).split("/");
            const all = key === "layouts" ? layouts() : commands();
            const one = all.find((x) => x.id === id);
            if (!one) return undefined;
            if (action === "run") {
                if ("windows" in one) return start(id);
                await host.runCustom(one);
                return { close: true };
            }
            if (action === "duplicate") save(/** @type {"layouts" | "commands"} */ (key), { ...one, id: newId(), name: `${one.name} Copy` });
            if (action === "delete") {
                if (!(await Alert.Confirm({ title: `Delete “${one.name}”?`, primaryAction: { title: "Delete", style: "destructive" } }))) return undefined;
                Store.Set(key, all.filter((x) => x.id !== id));
                publish();
            }
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "built-in",
        title: "Duplicate Built-In Command",
        hidden: true,
        render: () => ({
            kind: "list",
            placeholder: "Start a window command from",
            items: host.builtIns.map((c) => ({ id: c.id, title: c.title, icon: c.icon, actions: [{ kind: "Push", view: "edit-command", props: { from: c.id, name: c.title }, title: "Duplicate Command" }] })),
        }),
    });

    ctx.AddView({
        id: "edit-command",
        title: "Create Window Command",
        icon: { symbol: "app-window" },
        keywords: ["custom", "window", "size", "resize"],
        render(props) {
            const c = props && commands().find((x) => x.id === props.id);
            const from = props && props.from ? { ...custom.fromBuiltIn(props.from), name: `${props.name} Copy` } : undefined;
            const wrong = shown();
            return {
                kind: "form",
                title: c ? `Edit “${c.name}”` : "Create Window Command",
                fields: [{ id: "name", type: "text", title: "Name", placeholder: "Video Call", value: c ? c.name : from ? from.name : "", error: wrong.name }, ...placeFields(c || from || {}, wrong, custom.DISPLAYS)],
                actions: [{ id: "save", title: c ? "Save Command" : "Create Command" }],
            };
        },
        onSubmit(values, props) {
            const name = String(values.name || "").trim();
            errors = custom.problems(values);
            if (!name) errors.name = "A command needs a name";
            if (Object.keys(errors).length) return { reload: true };
            save("commands", { id: (props && props.id) || newId(), name, ...custom.read(values) });
            Toast.Show(`Saved “${name}”`);
            return { pop: true };
        },
    });

    // Names a layout: a new one, or with `props.id` one there is.
    ctx.AddView({
        id: "new-layout",
        title: "Create Window Layout",
        icon: { symbol: "layout-dashboard" },
        keywords: ["layout", "workspace", "windows"],
        render(props) {
            const l = props && layouts().find((x) => x.id === props.id);
            return {
                kind: "form",
                title: l ? "Layout Settings" : "Create Window Layout",
                fields: [{ id: "name", type: "text", title: "Name", placeholder: "Writing", value: l ? l.name : "", error: shown().name, info: l ? undefined : "Next, add its windows." }, othersField(l ? l.others : undefined)],
                actions: [{ id: "save", title: l ? "Save Layout" : "Create Layout" }],
            };
        },
        onSubmit(values, props) {
            const name = String(values.name || "").trim();
            if (!name) {
                errors = { name: "A layout needs a name" };
                return { reload: true };
            }
            const l = props && layouts().find((x) => x.id === props.id);
            const id = l ? l.id : newId();
            save("layouts", { id, name, windows: l ? l.windows : [], others: OTHERS[String(values.others)] });
            return l ? { pop: true } : { push: "layout", props: { id } };
        },
    });

    /** What Save Current Layout found, kept while its form shows. @type {Slot[]} */
    let captured = [];

    ctx.AddView({
        id: "save-layout",
        title: "Save Current Layout",
        icon: { symbol: "save" },
        keywords: ["layout", "workspace", "windows", "arrangement"],
        async render() {
            const wrong = shown();
            if (!wrong.name) {
                if (!(await host.allowed())) return { kind: "detail", title: "Save Current Layout", markdown: "Turn Blood Type on in System Settings → Privacy & Security → System & App Protection Override (Accessibility before macOS 27.3), then try again." };
                const [windows, screens, running, status] = await Promise.all([Windows.List(true), Windows.Screens(), Apps.Running(), BloodType.Run("status")]);
                captured = custom.capture(windows, screens, running, status.pid);
            }
            if (!captured.length) return { kind: "detail", title: "Save Current Layout", markdown: "# No Windows to Save\n\nMinimized and fullscreen windows are left out." };
            return {
                kind: "form",
                title: "Save Current Layout",
                fields: [
                    { id: "name", type: "text", title: "Name", placeholder: "Writing", error: wrong.name },
                    { id: "found", type: "description", title: "Windows", text: `${custom.summary(captured)}. Search Window Layouts can change or remove any of them.` },
                    othersField(),
                ],
                actions: [{ id: "save", title: "Save Layout" }],
            };
        },
        onSubmit(values) {
            const name = String(values.name || "").trim();
            if (!name) {
                errors = { name: "A layout needs a name" };
                return { reload: true };
            }
            save("layouts", { id: newId(), name, windows: captured, others: OTHERS[String(values.others)] });
            Toast.Show(`Saved “${name}”. Search Window Layouts changes it.`);
            return { pop: true };
        },
    });

    ctx.AddView({
        id: "layout",
        title: "Edit Layout",
        hidden: true,
        render({ id }) {
            const l = layouts().find((x) => x.id === id);
            if (!l) return { kind: "detail", markdown: "This layout is gone." };
            /** @type {ActionSpec} */
            const more = { kind: "Push", view: "slot", props: { id }, title: "Add Window", shortcut: "cmd+n" };
            return {
                kind: "list",
                placeholder: `Windows in ${l.name}`,
                items: l.windows.map((w, i) => ({
                    id: String(i), title: w.app, subtitle: w.title, icon: { app: w.path || w.app, fallback: { symbol: "app-window" } }, accessories: [{ text: custom.describe(w) }],
                    actions: [
                        { kind: "Push", view: "slot", props: { id, at: i }, title: "Edit Window" },
                        { id: "up", title: "Move Up", shortcut: "cmd+shift+up" },
                        { id: "down", title: "Move Down", shortcut: "cmd+shift+down" },
                        { section: "", actions: [{ id: "remove", title: "Remove Window", shortcut: "ctrl+x", style: "destructive" }] },
                    ],
                })),
                actions: [more, { id: "run", title: "Run Layout", shortcut: "cmd+enter" }, { kind: "Push", view: "new-layout", props: { id }, title: "Layout Settings…", shortcut: "cmd+r" }],
                emptyView: { icon: { symbol: "app-window" }, title: "No Windows Yet", description: "Add an app and where its window goes.", actions: [more] },
            };
        },
        onAction(action, item, { id }) {
            if (action === "run") return start(id);
            const l = layouts().find((x) => x.id === id), i = Number(item);
            if (!l || !l.windows[i]) return undefined;
            const [w] = l.windows.splice(i, 1);
            if (action !== "remove") l.windows.splice(Math.max(0, action === "up" ? i - 1 : i + 1), 0, w);
            save("layouts", l);
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "slot",
        title: "Layout Window",
        hidden: true,
        async render({ id, at }) {
            const l = layouts().find((x) => x.id === id);
            const w = l && at !== undefined ? l.windows[at] : undefined;
            const { items } = await BloodType.Run("actions", { prefix: "app:" });
            const names = [...new Set([...(w ? [w.app] : []), ...items.map((i) => i.title)])].sort((a, b) => a.localeCompare(b));
            const wrong = shown();
            return {
                kind: "form",
                title: w ? `Edit ${w.app}` : "Add Window",
                fields: [
                    { id: "app", type: "dropdown", title: "App", options: names, value: w ? w.app : names[0] },
                    { id: "title", type: "text", title: "Window Title", value: w ? w.title : "", info: "Picks among an app's windows. Without a match, its next window is used." },
                    { id: "open", type: "text", title: "Open", placeholder: "~/Notes or https://…", value: w ? w.open || "" : "", error: wrong.open, info: "A file, folder or link the app opens first, or the name of one of your quicklinks." },
                    ...placeFields(w || { width: "50%", height: "100%", position: "Left", display: custom.MAIN }, wrong, custom.DISPLAYS.slice(1)),
                ],
                actions: [{ id: "save", title: w ? "Save Window" : "Add Window" }],
            };
        },
        async onSubmit(values, { id, at }) {
            errors = custom.problems(values);
            const open = String(values.open || "").trim();
            if (open && custom.kindOf(open) === "quicklink") {
                const { items: links } = await BloodType.Run("actions", { prefix: QUICKLINKS });
                if (!links.some((i) => i.title.toLowerCase() === open.toLowerCase())) errors.open = "A path that starts with / or ~, a link, or a quicklink's name";
            }
            if (Object.keys(errors).length) return { reload: true };
            const app = String(values.app);
            const { items } = await BloodType.Run("actions", { prefix: "app:" });
            const l = layouts().find((x) => x.id === id);
            if (!l) return { pop: true };
            const old = at !== undefined ? l.windows[at] : undefined;
            const item = items.find((i) => i.title === app);
            const path = old && old.app === app ? old.path : (item && item.path) || undefined;
            const slot = { app, path, title: String(values.title || "").trim(), open: open || undefined, ...custom.read(values) };
            if (old) l.windows[at] = slot;
            else l.windows.push(slot);
            save("layouts", l);
            return { pop: true };
        },
    });
}

module.exports = { add };
