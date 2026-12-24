// Automations: prompts Quick AI answers on a schedule, after Raycast's Automations.
//
// One background task keeps them all: it runs what is due and returns the soonest time as its
// `next`, which the host keeps across restarts and sleep. A time missed while the computer was off
// runs once, late. By default the model gets no tools (`bare`).

const plugin = require("@bloodtype/plugin");
const local = require("./local");
const { DAYS, EVERY, time, next, stamp, describe } = require("./schedule");

/** @typedef {import("./schedule").Schedule} Schedule */
/** @typedef {{ id: string, name: string, prompt: string, schedule: Schedule, tools: boolean, paused: boolean, next: number | null, running?: number }} Automation */
/** @typedef {{ id: string, automation: string, name: string, at: number, when: string, text: string, failed: boolean }} Result */

const ICON = { symbol: "calendar-clock" };
const KEEP = 20;
const KINDS = { once: "Once", every: "At an interval", daily: "Every day", weekdays: "On weekdays", weekly: "Every week" };

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const BloodType = ctx.GetService("BloodType");
    const Notify = ctx.GetService("Notify");
    const Toast = ctx.GetService("Toast");
    const Alert = ctx.GetService("Alert");

    /** @returns {Automation[]} */
    const load = () => Store.Get("automations") || [];
    /** @returns {Result[]} */
    const results = () => Store.Get("results") || [];
    const why = (/** @type {unknown} */ e) => (e instanceof Error ? e.message : String(e));

    /** Before anything that reads or writes a time of day: the clock now and for the week ahead. */
    const clock = () => local.load((query) => BloodType.Run("calc", { query }), Date.now(), Date.now() + 8 * 24 * 3600e3);
    /** @param {Automation} a */
    const due = (a) => (a.schedule.kind === "once" ? a.schedule.label : stamp(a.next));

    /** Changes one automation as it is stored now: a run may have ended meanwhile. @param {string} id @param {Partial<Automation>} change */
    function patch(id, change) {
        Store.Set("automations", load().map((a) => (a.id === id ? { ...a, ...change } : a)));
    }

    /** The task works out its next run again. */
    const reschedule = () => BloodType.Run("tasks.run", { id: `${ctx.id}.schedule` });

    /** What runs now. The store's `running` outlives a quit; this doesn't, which tells the two apart. @type {Set<string>} */
    const running = new Set();

    /** @param {Automation} a @param {string} text @param {boolean} failed @returns {Result} */
    function keep(a, text, failed) {
        /** @type {Result} */
        const r = { id: `${Date.now().toString(36)}-${a.id}`, automation: a.id, name: a.name, at: Date.now(), when: stamp(Date.now()), text, failed };
        Store.Set("results", [r, ...results()].slice(0, KEEP));
        return r;
    }

    /** Asks, keeps the answer and says so. Never rejects. @param {Automation} a */
    async function run(a) {
        if (running.has(a.id)) return;
        running.add(a.id);
        patch(a.id, { running: Date.now() });
        /** @type {Result} */
        let r;
        try {
            const { text } = await BloodType.Run("ai.ask", { prompt: a.prompt, bare: !a.tools });
            r = keep(a, text.trim() || "The model gave no answer.", !text.trim());
        } catch (e) {
            r = keep(a, why(e), true);
        }
        running.delete(a.id);
        patch(a.id, { running: 0 });
        const line = r.text.replace(/[#*`>]/g, "").trim().split("\n")[0].slice(0, 140);
        await Notify.Show(r.failed ? `${a.name} failed` : a.name, line).catch(() => undefined);
    }

    ctx.AddBackgroundTask({
        id: "schedule",
        on: "start",
        async run() {
            await clock();
            const now = Date.now();
            for (const a of load()) {
                if (a.running && !running.has(a.id)) {
                    patch(a.id, { running: 0 });
                    keep(a, "Blood Type quit before the answer came.", true);
                }
                if (a.paused || a.next === null || a.next > now) continue;
                const after = next(a.schedule, now);
                patch(a.id, { next: after, paused: after === null });
                // Not awaited: an answer may take longer than the minute a task gets.
                void run(a);
            }
            const times = load().filter((a) => !a.paused && a.next !== null).map((a) => a.next);
            return { next: times.length ? Math.min(...times) : null };
        },
    });

    /** @param {Automation} a */
    const last = (a) => results().find((r) => r.automation === a.id);

    /** @param {Result} r @returns {ViewItem} */
    const resultRow = (r) => ({
        id: `result:${r.id}`,
        title: r.name,
        subtitle: r.text.replace(/[#*`>]/g, "").trim().split("\n")[0].slice(0, 80),
        icon: { symbol: r.failed ? "circle-alert" : "file-text", tint: r.failed ? "red" : undefined },
        accessories: [{ date: r.at }],
        actions: [
            { kind: "Push", title: "Show Result", view: "result", props: { id: r.id } },
            { kind: "Copy", title: "Copy Result", content: r.text, shortcut: "cmd+shift+c" },
        ],
    });

    /** @param {Automation} a @returns {ViewItem} */
    function row(a) {
        const r = last(a);
        /** @type {Accessory[]} */
        const accessories = [];
        if (a.tools) accessories.push({ icon: { symbol: "wrench", tint: "orange" }, tooltip: "May use tools" });
        if (r) accessories.push({ date: r.at, icon: { symbol: "history" }, color: r.failed ? "red" : undefined, tooltip: `Last run ${r.when}` });
        if (running.has(a.id)) accessories.push({ tag: "Running", color: "green" });
        else if (a.paused) accessories.push({ tag: a.schedule.kind === "once" && a.next === null ? "Done" : "Paused" });
        else accessories.push({ tag: `Next ${due(a)}`, color: "blue" });
        return {
            id: a.id,
            title: a.name,
            subtitle: describe(a.schedule),
            icon: ICON,
            dimmed: a.paused,
            accessories,
            actions: [
                ...(r ? [/** @type {ActionSpec} */ ({ kind: "Push", title: "Show Last Result", view: "result", props: { id: r.id } })] : []),
                { id: "run", title: "Run Now", shortcut: "cmd+r" },
                { id: "pause", title: a.paused ? "Resume Automation" : "Pause Automation", shortcut: "cmd+shift+p" },
                { kind: "Push", title: "Edit Automation", view: "edit", props: { id: a.id }, shortcut: "cmd+e" },
                { section: "", actions: [{ id: "delete", title: "Delete Automation", shortcut: "ctrl+x", style: "destructive" }] },
            ],
        };
    }

    ctx.AddView({
        id: "manage",
        title: "Manage Automations",
        icon: ICON,
        keywords: ["automations", "schedule", "scheduled prompts", "cron"],
        async render() {
            await clock();
            return {
                kind: "list",
                placeholder: "Search automations and results",
                sections: [
                    {
                        title: "Automations",
                        items: load().map(row),
                    },
                    { title: "Results", subtitle: `Last ${KEEP}`, items: results().map(resultRow) },
                ].filter((s) => s.items.length),
                actions: [
                    { kind: "Push", title: "Create Automation", view: "edit", props: {}, shortcut: "cmd+n" },
                    { id: "refresh", title: "Refresh", shortcut: "cmd+shift+r" },
                ],
                emptyView: {
                    icon: ICON,
                    title: "No Automations Yet",
                    description: "An automation asks Quick AI a prompt on a schedule and keeps the answer.",
                    actions: [{ kind: "Push", title: "Create Automation", view: "edit", props: {} }],
                },
            };
        },
        async onAction(action, id) {
            const a = load().find((x) => x.id === id);
            if (action === "refresh" || !a) return { reload: true };
            if (action === "run") {
                void run(a);
                Toast.Show({ title: "Asking Quick AI…", message: "A notification will tell you" });
            } else if (action === "pause") {
                await clock();
                const at = next(a.schedule, Date.now());
                if (a.paused && at === null) {
                    Toast.Show({ style: "failure", title: "Its time has passed", message: "Edit it to give a new one" });
                    return undefined;
                }
                patch(a.id, a.paused ? { paused: false, next: at } : { paused: true });
                await reschedule();
            } else if (action === "delete") {
                const go = await Alert.Confirm({ title: `Delete “${a.name}”?`, message: "Its results stay in the list.", primaryAction: { title: "Delete", style: "destructive" } });
                if (!go) return undefined;
                Store.Set("automations", load().filter((x) => x.id !== a.id));
                await reschedule();
            }
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "result",
        title: "Result",
        hidden: true,
        render(props) {
            const r = results().find((x) => x.id === props.id);
            if (!r) return { kind: "detail", markdown: "This result is gone: only the last few are kept." };
            return {
                kind: "detail",
                title: `${r.name} · ${r.when}`,
                markdown: r.failed ? `### It Failed\n\n${r.text}` : r.text,
                actions: [
                    { kind: "Copy", title: "Copy Result", content: r.text },
                    { kind: "Paste", title: "Paste Result", content: r.text, shortcut: "cmd+shift+v" },
                ],
            };
        },
    });

    /** What's wrong with the form's last submit, by field. @type {Record<string, string>} */
    let errors = {};
    /** The kind picked in the open form, which decides its other fields. @type {string | undefined} */
    let picked;

    ctx.AddView({
        id: "edit",
        title: "Create Automation",
        icon: { symbol: "calendar-plus" },
        keywords: ["new automation", "schedule prompt"],
        async render(props) {
            const a = load().find((x) => x.id === (props && props.id));
            const shown = errors;
            errors = {};
            const s = a && a.schedule;
            if (s && s.kind === "once") await local.load((query) => BloodType.Run("calc", { query }), s.when, s.when);
            const kind = picked || (s ? KINDS[s.kind] : KINDS.daily);
            picked = undefined;
            /** @type {FormField[]} */
            const when = [];
            if (kind === KINDS.once) when.push({ id: "when", title: "When", type: "datetime", value: s && s.kind === "once" ? local.iso(s.when) : undefined, error: shown.when, info: "Like tomorrow 9:00" });
            else if (kind === KINDS.every) when.push({ id: "every", title: "Every", type: "dropdown", options: Object.keys(EVERY), value: (s && s.kind === "every" && Object.keys(EVERY).find((k) => EVERY[k] === s.ms)) || "1 hour" });
            else {
                if (kind === KINDS.weekly) when.push({ id: "day", title: "Day", type: "dropdown", options: [...DAYS.slice(1), DAYS[0]], value: DAYS[s && s.kind === "weekly" ? s.day : 1] });
                when.push({ id: "at", title: "Time", type: "text", value: s && "at" in s ? s.at : "09:00", error: shown.at });
            }
            return {
                kind: "form",
                title: a ? `Edit “${a.name}”` : "Create Automation",
                fields: [
                    { id: "name", title: "Name", type: "text", placeholder: "Word of the Day", value: a ? a.name : "", error: shown.name },
                    { id: "prompt", title: "Prompt", type: "textarea", placeholder: "Teach me one uncommon English word, with an example.", value: a ? a.prompt : "", error: shown.prompt },
                    { id: "kind", title: "Runs", type: "dropdown", options: Object.values(KINDS), value: kind },
                    ...when,
                    { id: "tools", title: "Tools", type: "checkbox", placeholder: "May use tools", value: a ? a.tools : false },
                    { id: "warning", type: "description", text: "With tools, Quick AI can run actions in Blood Type and call your MCP servers while nobody watches. What OpenCode would ask you about is refused." },
                ],
                actions: [{ id: "save", title: a ? "Save Automation" : "Create Automation" }],
            };
        },
        onChange(field, values) {
            if (field !== "kind") return undefined;
            picked = String(values.kind);
            return { reload: true };
        },
        async onSubmit(values, props) {
            const name = String(values.name || "").trim();
            const prompt = String(values.prompt || "").trim();
            const now = Date.now();
            if (!name) errors.name = "An automation needs a name";
            if (!prompt) errors.prompt = "An automation needs a prompt";
            /** @type {Schedule} */
            let schedule;
            if (values.kind === KINDS.once) {
                const at = values.when ? new Date(String(values.when)).getTime() : NaN;
                if (!(at > now)) errors.when = "Give a time to come";
                else await local.load((query) => BloodType.Run("calc", { query }), at, at);
                schedule = { kind: "once", when: at, label: at > now ? stamp(at) : "" };
            } else if (values.kind === KINDS.every) schedule = { kind: "every", ms: EVERY[String(values.every)] || EVERY["1 hour"] };
            else {
                const at = time(String(values.at || ""));
                if (!at) errors.at = "A time of day, like 09:00";
                if (values.kind === KINDS.weekly) schedule = { kind: "weekly", at, day: Math.max(0, DAYS.indexOf(String(values.day))) };
                else schedule = { kind: values.kind === KINDS.weekdays ? "weekdays" : "daily", at };
            }
            if (Object.keys(errors).length) {
                picked = String(values.kind);
                return { reload: true };
            }
            if (schedule.kind !== "once") await clock();
            const id = props && props.id;
            /** @type {Partial<Automation>} */
            const change = { name, prompt, schedule, tools: values.tools === true, paused: false, next: next(schedule, now) };
            if (load().some((a) => a.id === id)) patch(id, change);
            else Store.Set("automations", [...load(), { id: now.toString(36), ...change }]);
            Toast.Show(`“${name}” runs next ${schedule.kind === "once" ? schedule.label : stamp(change.next)}`);
            await reschedule();
            return { pop: true };
        },
    });
});
