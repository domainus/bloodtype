// Focus's screens: starting and changing a session, the session itself, categories and history.

const session = require("./session");
const rules = require("./rules");

const MODES = { "Block these": "block", "Allow only these": "allow" };
const LINUX = "On Linux, Focus blocks apps only: websites would need root or a browser extension. It needs kdotool on KDE Plasma (run Set Up Linux Tools), or xdotool on X11.";

/**
 * @param {LauncherContext} ctx
 * @param {{ state: () => import("./session").State, send: (e: import("./session").Event) => import("./session").State, status: (s: import("./session").State) => string,
 *   complete: () => Nav, clock: (at: number) => string, categories: () => import("./rules").Category[], trouble: () => string }} focus
 */
function add(ctx, focus) {
    const Store = ctx.GetService("Store");
    const Toast = ctx.GetService("Toast");
    const Alert = ctx.GetService("Alert");
    const BloodType = ctx.GetService("BloodType");
    const mac = ctx.GetService("Environment").Get().platform === "macos";

    /** @type {Record<string, string>} */
    let errors = {};
    /** The last submit's errors, once. */
    function shown() {
        const e = errors;
        errors = {};
        return e;
    }
    const allCategories = () => [...rules.CATEGORIES, ...focus.categories()];
    const installed = async () => (await BloodType.Run("actions", { prefix: "app:" })).items;

    // Typed, not picked: tags for every app installed would fill the form several times over.
    /** @param {import("./session").App[]} chosen @param {string | undefined} error @returns {FormField} */
    const appsField = (chosen, error) => ({ id: "apps", type: "text", title: "Apps", placeholder: "Mail, Steam", value: chosen.map((a) => a.name).join(", "), error, info: "Names, with commas between them." });
    /** @param {unknown} text @param {import("./session").App[]} before Known ones, for those no longer installed. */
    async function readApps(text, before) {
        const items = await installed(), wrong = [];
        /** @type {import("./session").App[]} */
        const apps = [];
        for (const name of String(text ?? "").split(",").map((n) => n.trim()).filter(Boolean)) {
            const same = (/** @type {string} */ n) => n.toLowerCase() === name.toLowerCase();
            const item = items.find((i) => same(i.title)), app = item ? { name: item.title, key: item.action.slice("app:".length) } : before.find((a) => same(a.name));
            if (!app) wrong.push(name);
            else if (!apps.some((a) => a.name === app.name)) apps.push(app);
        }
        if (wrong.length) errors.apps = `No app called ${wrong.join(", ")}`;
        return apps;
    }
    /** @param {string[]} chosen @param {string | undefined} error @returns {FormField} */
    const sitesField = (chosen, error) => ({ id: "sites", type: "text", title: "Websites", placeholder: "reddit.com, youtube.com/shorts", value: chosen.join(", "), error });
    /** @param {unknown} text */
    function readSites(text) {
        const read = rules.sites(String(text ?? ""));
        if (read.wrong.length) errors.sites = `Not a website: ${read.wrong.join(", ")}`;
        return read.sites;
    }

    // One form starts a session or, during one, changes it.
    ctx.AddView({
        id: "start",
        title: "Start Focus Session",
        icon: { symbol: "target" },
        keywords: ["focus", "block", "distractions", "concentrate", "edit"],
        render(props) {
            const s = focus.state(), wrong = shown(), last = Store.Get("last");
            const running = s.phase !== "idle", again = (props && props.goal) || "";
            /** @type {import("./session").Setup} */
            const from = s.phase !== "idle" ? s.session.setup : last ? { ...last.setup, goal: again } : { goal: again, mode: "block", categories: ["social"], apps: [], sites: [] };
            const all = allCategories();
            return {
                kind: "form",
                title: running ? "Edit Focus Session" : "Start Focus Session",
                fields: [
                    { id: "goal", type: "text", title: "Goal", placeholder: "Write the report", value: from.goal },
                    ...(running ? [] : [/** @type {FormField} */ ({ id: "length", type: "text", title: "Length", placeholder: "No limit", value: last ? last.length : "25 min", error: wrong.length, info: "25 min, 1h 30m or until 16:30. Empty is no limit." })]),
                    { id: "mode", type: "dropdown", title: "Mode", options: Object.keys(MODES), value: from.mode === "allow" ? "Allow only these" : "Block these" },
                    { id: "categories", type: "tags", title: "Categories", options: all.map((c) => c.name), value: all.filter((c) => from.categories.includes(c.id)).map((c) => c.name), error: wrong.categories },
                    appsField(from.apps, wrong.apps),
                    ...(mac ? [sitesField(from.sites, wrong.sites)] : []),
                    { id: "about", type: "description", text: mac ? "For websites, macOS asks once whether Blood Type may control your browser. Firefox can't be asked for its tabs." : LINUX },
                ],
                actions: [{ id: "start", title: running ? "Save Session" : "Start Session" }],
            };
        },
        async onSubmit(values) {
            const running = focus.state().phase !== "idle";
            const length = String(values.length ?? ""), minutes = running ? null : session.minutes(length, new Date());
            const picked = Array.isArray(values.categories) ? values.categories : [];
            const last = Store.Get("last");
            /** @type {import("./session").Setup} */
            const setup = {
                goal: String(values.goal ?? "").trim(),
                mode: values.mode === "Allow only these" ? "allow" : "block",
                categories: allCategories().filter((c) => picked.includes(c.name)).map((c) => c.id),
                apps: await readApps(values.apps, last ? last.setup.apps : []),
                sites: readSites(values.sites),
            };
            if (minutes === undefined) errors.length = "Up to 24 hours: 25 min, 1h 30m or until 16:30";
            if (setup.mode === "allow" && !setup.categories.length && !setup.apps.length && !setup.sites.length) errors.categories = "Pick what to allow";
            if (Object.keys(errors).length || minutes === undefined) return { reload: true };
            Store.Set("last", { setup, length: running ? (last ? last.length : "") : length });
            const s = focus.send(running ? { on: "edit", setup } : { on: "start", setup, minutes });
            Toast.Show(focus.status(s));
            return running ? { pop: true } : { popToRoot: true, clearSearchBar: true };
        },
    });

    ctx.AddView({
        id: "session",
        title: "Focus Session",
        hidden: true,
        render() {
            const s = focus.state();
            if (s.phase === "idle") return { kind: "detail", title: "Focus Session", markdown: "# No Session\n\nStart one, or press ⏎.", actions: [{ kind: "Push", view: "start", title: "Start Focus Session" }] };
            const { setup, started } = s.session, chosen = allCategories().filter((c) => setup.categories.includes(c.id));
            const limited = session.left(s, Date.now()) !== null, trouble = focus.trouble();
            /** @type {MetadataItem[]} */
            const metadata = [
                { title: "Started", text: focus.clock(started) },
                { title: "Focused", text: session.span(session.focused(s, Date.now())) },
                { title: "Mode", text: setup.mode === "block" ? "Blocks" : "Allows only" },
            ];
            if (chosen.length) metadata.push({ type: "tags", title: "Categories", tags: chosen.map((c) => ({ text: c.name })) });
            if (setup.apps.length) metadata.push({ type: "tags", title: "Apps", tags: setup.apps.map((a) => ({ text: a.name })) });
            if (mac && setup.sites.length) metadata.push({ type: "tags", title: "Websites", tags: setup.sites.map((x) => ({ text: x })) });
            return {
                kind: "detail",
                title: "Focus Session",
                markdown: `# ${setup.goal || "Focus Session"}\n\n${focus.status(s)}${trouble ? `\n\n**${trouble}**` : ""}${mac ? "" : `\n\n${LINUX}`}`,
                metadata,
                actions: [
                    ...(s.phase === "running" ? [/** @type {ActionSpec} */ ({ kind: "Push", view: "pause", title: "Pause Session…", shortcut: "cmd+p" })] : [{ id: "resume", title: "Resume Session" }]),
                    { id: "complete", title: "Complete Session", shortcut: "cmd+enter" },
                    ...(limited ? [/** @type {ActionSpec} */ ({ kind: "Submenu", title: "Extend…", shortcut: "cmd+e", actions: [5, 15, 30, 60].map((m) => ({ id: `extend-${m}`, title: `${m} Minutes` })) })] : []),
                    { kind: "Push", view: "start", title: "Edit Session" },
                    { id: "refresh", title: "Refresh", shortcut: "cmd+r" },
                ],
            };
        },
        onAction(action) {
            if (action === "complete") return focus.complete();
            if (action === "resume") focus.send({ on: "resume" });
            if (action.startsWith("extend-")) focus.send({ on: "extend", minutes: Number(action.slice("extend-".length)) });
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "pause",
        title: "Pause Focus Session",
        hidden: true,
        render() {
            return {
                kind: "list",
                placeholder: "How long a break?",
                items: [5, 10, 15, 30, 60, 0].map((m) => ({ id: String(m), title: m ? `${m} Minutes` : "Until I Resume", icon: { symbol: m ? "coffee" : "pause" }, actions: [{ id: "pause", title: "Pause Session" }] })),
            };
        },
        onAction(_action, item) {
            Toast.Show(focus.status(focus.send({ on: "pause", minutes: Number(item) || null })));
            return { popToRoot: true, clearSearchBar: true };
        },
    });

    // ---- categories

    ctx.AddView({
        id: "categories",
        title: "Search Focus Categories",
        icon: { symbol: "shapes" },
        keywords: ["focus", "block", "groups"],
        render() {
            /** @param {import("./rules").Category} c @param {boolean} own @returns {ViewItem} */
            const row = (c, own) => ({
                id: c.id, title: c.name, icon: { symbol: c.icon }, keywords: [...c.apps.map((a) => a.name), ...c.sites],
                accessories: [{ text: [c.apps.length ? `${c.apps.length} app${c.apps.length === 1 ? "" : "s"}` : "", c.sites.length ? `${c.sites.length} site${c.sites.length === 1 ? "" : "s"}` : ""].filter(Boolean).join(" · ") }],
                detail: [c.apps.length ? `**Apps**\n\n${c.apps.map((a) => a.name).join(", ")}` : "", c.sites.length ? `**Websites**\n\n${c.sites.join(", ")}` : ""].filter(Boolean).join("\n\n"),
                actions: [
                    ...(own ? [/** @type {ActionSpec} */ ({ kind: "Push", view: "category", props: { id: c.id }, title: "Edit Category" })] : []),
                    { kind: "Push", view: "category", props: { copy: c.id }, title: "Duplicate Category", shortcut: "cmd+d" },
                    ...(own ? [{ section: "", actions: [/** @type {ActionSpec} */ ({ id: "delete", title: "Delete Category", shortcut: "ctrl+x", style: "destructive" })] }] : []),
                ],
            });
            return {
                kind: "list",
                placeholder: "Search categories",
                sections: [
                    { title: "Yours", items: focus.categories().map((c) => row(c, true)) },
                    { title: "Built In", items: rules.CATEGORIES.map((c) => row(c, false)) },
                ].filter((x) => x.items.length),
                actions: [{ kind: "Push", view: "category", title: "Create Focus Category", shortcut: "cmd+n" }],
            };
        },
        async onAction(_action, id) {
            const c = focus.categories().find((x) => x.id === id);
            if (!c || !(await Alert.Confirm({ title: `Delete “${c.name}”?`, primaryAction: { title: "Delete", style: "destructive" } }))) return undefined;
            Store.Set("categories", focus.categories().filter((x) => x.id !== id));
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "category",
        title: "Create Focus Category",
        icon: { symbol: "plus" },
        keywords: ["focus", "block", "group"],
        render(props) {
            const wrong = shown(), old = allCategories().find((c) => props && (c.id === props.id || c.id === props.copy));
            const edits = !!(props && props.id && old);
            return {
                kind: "form",
                title: edits ? "Edit Focus Category" : "Create Focus Category",
                fields: [
                    { id: "name", type: "text", title: "Name", placeholder: "Work", value: old ? (edits ? old.name : `${old.name} Copy`) : "", error: wrong.name },
                    appsField(old ? old.apps : [], wrong.apps),
                    sitesField(old ? old.sites : [], wrong.sites),
                ],
                actions: [{ id: "save", title: edits ? "Save Category" : "Create Category" }],
            };
        },
        async onSubmit(values, props) {
            const name = String(values.name ?? "").trim(), id = props && props.id;
            const old = allCategories().find((c) => props && (c.id === props.id || c.id === props.copy));
            const sites = readSites(values.sites), apps = await readApps(values.apps, old ? old.apps : []);
            if (!name) errors.name = "A category needs a name";
            else if (allCategories().some((c) => c.id !== id && c.name.toLowerCase() === name.toLowerCase())) errors.name = `There is a category called ${name} already`;
            if (!Object.keys(errors).length && !sites.length && !apps.length) errors.apps = "Add an app or a website";
            if (Object.keys(errors).length) return { reload: true };
            const one = { id: id || `own-${Date.now().toString(36)}`, name, icon: "shapes", apps, sites };
            const own = focus.categories();
            Store.Set("categories", id ? own.map((c) => (c.id === id ? one : c)) : [...own, one]);
            Toast.Show(`Saved “${name}”`);
            return { pop: true };
        },
    });

    // ---- history

    ctx.AddView({
        id: "history",
        title: "Focus History",
        icon: { symbol: "history" },
        keywords: ["focus", "sessions", "past"],
        render() {
            /** @type {import("./session").Record[]} */
            const all = Store.Get("history") || [];
            return {
                kind: "list",
                placeholder: "Search past sessions",
                items: all.map((r, i) => ({
                    id: String(i), title: r.goal || "Focus Session", subtitle: session.span(r.focused), icon: r.finished ? { symbol: "circle-check", tint: "green" } : { symbol: "circle-stop", tint: "secondaryText" },
                    tooltip: r.finished ? "Ran to its end" : "Ended early", accessories: [{ date: r.ended }],
                    actions: [
                        { kind: "Push", view: "start", props: { goal: r.goal }, title: "Focus on This Again" },
                        { section: "", actions: [{ id: "clear", title: "Clear History", shortcut: "ctrl+shift+x", style: "destructive" }] },
                    ],
                })),
                emptyView: { icon: { symbol: "history" }, title: "No Sessions Yet", description: "Sessions show here once they are over.", actions: [{ kind: "Push", view: "start", title: "Start Focus Session" }] },
            };
        },
        async onAction() {
            if (!(await Alert.Confirm({ title: "Clear focus history?", primaryAction: { title: "Clear", style: "destructive" } }))) return undefined;
            Store.Delete("history");
            return { reload: true };
        },
    });
}

module.exports = { add };
