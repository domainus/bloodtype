// Script Commands: every script in the folders the user chose, as a root-search row that can have a
// hotkey and an alias. Behaves as Raycast's (https://manual.raycast.com/script-commands): the same
// metadata, modes and arguments.
//
// The folders are read when the plugin loads, every few minutes, when a screen here opens, and once
// more right before a script runs, so a script outside them never does.

const plugin = require("@bloodtype/plugin");
const script = require("./script");
const output = require("./output");
const create = require("./create");

/** @typedef {import("./script").Script} Script */

const TIMEOUT = 600;
// A background task gets a minute, so a refresh gets less.
const REFRESH_TIMEOUT = 50;
// As Raycast: only the first ten inline scripts refresh by themselves.
const REFRESHED = 10;

module.exports = plugin.defineLauncher((ctx) => {
    const Process = ctx.GetService("Process");
    const Store = ctx.GetService("Store");
    const BloodType = ctx.GetService("BloodType");
    const Alert = ctx.GetService("Alert");
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const Open = ctx.GetService("Open");
    const Log = ctx.GetService("Log");
    const environment = ctx.GetService("Environment").Get();
    const own = `${environment.supportPath}/scripts`;

    /** @returns {string[]} The plugin's own folder first. */
    const folders = () => [own, ...(Store.Get("folders") || [])];

    /** A folder's name in the app; its path where two would share one. @param {string} f */
    function label(f) {
        if (f === own) return "My Scripts";
        const name = script.nameOf(f);
        return folders().filter((x) => script.nameOf(x) === name).length > 1 || name === "My Scripts" ? f : name;
    }

    /** What the last scan found. The scripts are kept in the store, so they are there at the next start. */
    let found = { scripts: /** @type {Script[]} */ (Store.Get("scripts") || []), broken: /** @type {import("./script").Broken[]} */ ([]), missing: /** @type {string[]} */ ([]) };
    /** An inline script's line and when it last ran, by path. @type {Map<string, { line: string, at: number }>} */
    const lines = new Map();

    async function scan() {
        const all = folders();
        const r = await Process.Run("/bin/sh", ["-c", script.SCAN, "sh", ...all]);
        const before = JSON.stringify(found.scripts);
        found = script.parseScan(r.stdout, all);
        if (JSON.stringify(found.scripts) !== before) {
            Store.Set("scripts", found.scripts);
            publish();
            refreshSoon();
        }
    }

    // ---- root search

    /** @param {string} text @param {string} folder @returns {Image} */
    function picture(text, folder) {
        if (/^https:\/\//.test(text)) return { url: text };
        if (/^[/~]/.test(text)) return { file: text };
        return /\.(png|jpe?g|gif|webp|ico)$/i.test(text) ? { file: `${folder}/${text}` } : text;
    }
    /** @param {Script} s @returns {Image} */
    function icon(s) {
        if (!s.icon) return { symbol: "square-terminal" };
        const light = picture(s.icon, script.folderOf(s.path));
        const spec = typeof light === "string" ? { glyph: light } : { ...light, fallback: { symbol: "square-terminal" } };
        return s.iconDark ? { ...spec, dark: picture(s.iconDark, script.folderOf(s.path)) } : spec;
    }

    function publish() {
        ctx.AddItems({
            id: "scripts",
            items: found.scripts.map((s) => {
                const line = lines.get(s.path);
                return {
                    id: s.path, title: s.title, subtitle: (s.mode === "inline" && line && line.line) || s.pack, icon: icon(s), keywords: ["script", s.pack],
                    argument: s.args.length === 1 && s.args[0].type === "text" ? s.args[0].placeholder : undefined,
                };
            }),
            run(path, typed) {
                const s = found.scripts.find((x) => x.path === path);
                if (!s) return undefined;
                if (s.args.length && typed === undefined) return { push: "arguments", props: { path } };
                return start(s.path, typed === undefined ? [] : [typed], false);
            },
        });
    }

    // ---- running

    /** @param {Script} s @param {string[]} typed @param {number} timeout */
    function execute(s, typed, timeout) {
        const [program, ...rest] = s.command;
        const args = s.args.map((a, i) => (a.encode ? encodeURIComponent(typed[i] || "") : typed[i] || ""));
        // An app started by the Dock has no locale, and then many programs print no more than ASCII.
        const env = environment.platform === "macos" ? { LANG: "en_US.UTF-8" } : {};
        return Process.Run(program, [...rest, ...args], { cwd: s.cwd, env, timeout });
    }

    /** Full output waiting for, or showing in, its view. @type {Map<string, { script: Script, typed: string[], result: Promise<ProcessResult> }>} */
    const runs = new Map();
    let last = 0;

    /** Tells how a script ended: at the launcher's foot while a view of this plugin holds it open, else over the screen.
     * @param {boolean} inView @param {string} title @param {boolean} ok */
    function tell(inView, title, ok) {
        if (inView) Toast.Show({ id: "run", title, style: ok ? "success" : "failure" });
        else HUD.Show(title);
    }

    /** @param {string} path @param {string[]} typed @param {boolean} inView @returns {Promise<Nav | undefined>} */
    async function start(path, typed, inView) {
        await scan();
        const s = found.scripts.find((x) => x.path === path);
        if (!s) {
            tell(inView, "That script isn't in your script folders any more", false);
            return undefined;
        }
        if (s.confirm && !(await Alert.Confirm({ title: `Run “${s.title}”?`, message: s.description || undefined, primaryAction: { title: "Run" } }))) return undefined;
        if (s.mode === "fullOutput") {
            const id = String(++last);
            const result = execute(s, typed, TIMEOUT);
            // The view reports a failure; until it asks, nobody is listening.
            result.catch(() => undefined);
            runs.set(id, { script: s, typed, result });
            return { push: "output", props: { id } };
        }
        if (s.mode === "silent") {
            finish(s, typed, false);
            return { close: true };
        }
        Toast.Show({ id: "run", title: `Running ${s.title}…`, style: "animated" });
        await finish(s, typed, inView);
        return inView ? { reload: true } : undefined;
    }

    /** Runs a script that shows one line, and shows it. @param {Script} s @param {string[]} typed @param {boolean} inView */
    async function finish(s, typed, inView) {
        try {
            const r = await execute(s, typed, TIMEOUT);
            if (r.status !== 0) return tell(inView, s.mode === "silent" ? `${s.title} failed to run` : output.failure(r), false);
            const line = s.mode === "inline" ? output.firstLine(r.stdout) : output.lastLine(r.stdout);
            if (s.mode === "inline") {
                lines.set(s.path, { line, at: Date.now() });
                publish();
            }
            if (line || s.mode !== "silent") tell(inView, line || `${s.title} finished`, true);
        } catch (e) {
            tell(inView, `${s.title}: ${e.message}`, false);
        }
        return undefined;
    }

    // ---- in the background

    ctx.AddBackgroundTask({ id: "rescan", on: ["start", { every: "5m" }], run: scan });

    const refreshed = () => found.scripts.filter((s) => s.mode === "inline" && !s.confirm && !s.args.length).slice(0, REFRESHED);

    /** Inline scripts' lines, each at its own pace. The task is there only while such a script is. */
    let refreshing = false;
    function refreshSoon() {
        const wanted = refreshed().length > 0;
        if (wanted && refreshing) BloodType.Run("tasks.run", { id: `${ctx.id}.inline` }).catch((e) => Log.Warn(e.message));
        if (wanted && !refreshing) ctx.AddBackgroundTask({ id: "inline", on: "start", run: refresh });
        if (!wanted && refreshing) ctx.RemoveBackgroundTask({ id: "inline" });
        refreshing = wanted;
    }
    async function refresh() {
        /** @param {Script} s */
        const due = (s) => {
            const l = lines.get(s.path);
            return l ? l.at + s.refresh * 1000 : 0;
        };
        await Promise.all(refreshed().filter((s) => due(s) <= Date.now()).map(async (s) => {
            const old = lines.get(s.path);
            let line = old ? old.line : "";
            try {
                const r = await execute(s, [], REFRESH_TIMEOUT);
                line = r.status === 0 ? output.firstLine(r.stdout) : output.failure(r);
            } catch (e) {
                Log.Warn(`${s.title}: ${e.message}`);
            }
            lines.set(s.path, { line, at: Date.now() });
        }));
        publish();
        const next = refreshed().map(due);
        return { next: next.length ? Math.min(...next) : null };
    }

    publish();
    refreshSoon();

    // ---- screens

    /** Opens a script in the editor for text files. @param {string} path */
    const edit = (path) => (environment.platform === "macos" ? Process.Run("open", ["-t", path]) : Open.Path(path));

    /** @type {ActionSpec[]} */
    const MORE = [
        { kind: "Push", view: "create", title: "Create Script Command", shortcut: "cmd+n" },
        { kind: "Push", view: "folders", title: "Script Folders", shortcut: "cmd+shift+n" },
        { id: "reload", title: "Reload Scripts", shortcut: "cmd+r" },
    ];
    /** @param {string} path @returns {ActionSpec[]} */
    const fileActions = (path) => [
        { id: "edit", title: "Edit Script", shortcut: "cmd+e" },
        { kind: "ShowInFinder", target: path },
        { kind: "Copy", title: "Copy Path", content: path, shortcut: "cmd+shift+c" },
    ];

    ctx.AddView({
        id: "search",
        title: "Search Script Commands",
        icon: { symbol: "square-terminal" },
        keywords: ["scripts", "shell", "reload"],
        async render() {
            await scan();
            return {
                kind: "list",
                placeholder: "Search scripts",
                sections: [
                    { items: found.scripts.map((s) => ({
                        id: s.path, title: s.title, subtitle: s.description || s.pack, icon: icon(s), keywords: [s.pack, script.nameOf(s.path)], quickLook: s.path,
                        accessories: [{ text: script.nameOf(s.path), tooltip: s.path }],
                        actions: [{ id: "run", title: "Run Script" }, ...fileActions(s.path)],
                    })) },
                    { title: "Not Loaded", items: found.broken.map((b) => ({
                        id: b.path, title: script.nameOf(b.path), subtitle: b.problem, icon: { symbol: "triangle-alert", tint: "orange" }, quickLook: b.path,
                        actions: fileActions(b.path),
                    })) },
                ].filter((x) => x.items.length),
                actions: MORE,
                emptyView: { icon: { symbol: "square-terminal" }, title: "No Scripts Yet", description: "Create one, or add a folder of Raycast script commands.", actions: MORE.slice(0, 2) },
            };
        },
        async onAction(action, path) {
            if (action === "edit" && path) await edit(path);
            if (action === "reload") {
                await scan();
                Toast.Show(`${found.scripts.length} script${found.scripts.length === 1 ? "" : "s"} loaded`);
                return { reload: true };
            }
            const s = action === "run" && found.scripts.find((x) => x.path === path);
            if (!s) return undefined;
            return s.args.length ? { push: "arguments", props: { path } } : start(s.path, [], true);
        },
    });

    /** @type {Record<string, string>} */
    let errors = {};
    function shown() {
        const e = errors;
        errors = {};
        return e;
    }

    ctx.AddView({
        id: "arguments",
        title: "Run Script",
        hidden: true,
        render({ path }) {
            const s = found.scripts.find((x) => x.path === path);
            if (!s) return { kind: "detail", markdown: "This script is gone." };
            const wrong = shown();
            return {
                kind: "form",
                title: s.title,
                fields: s.args.map((a, i) => ({
                    id: `a${i}`, title: a.placeholder, type: a.type, error: wrong[`a${i}`], placeholder: a.optional ? "Optional" : undefined,
                    ...(a.type === "dropdown" ? { options: a.data.map((d) => d.title), value: a.data[0].title } : {}),
                })),
                actions: [{ id: "run", title: "Run Script" }],
            };
        },
        onSubmit(values, { path }) {
            const s = found.scripts.find((x) => x.path === path);
            if (!s) return { pop: true };
            const typed = s.args.map((a, i) => {
                const v = String(values[`a${i}`] ?? "");
                if (!v && !a.optional) errors[`a${i}`] = "Needs a value";
                const choice = a.data.find((d) => d.title === v);
                return choice ? choice.value : v;
            });
            if (Object.keys(errors).length) return { reload: true };
            return start(path, typed, true);
        },
    });

    ctx.AddView({
        id: "output",
        title: "Script Output",
        hidden: true,
        async render({ id }) {
            const run = runs.get(id);
            if (!run) return { kind: "detail", markdown: "This output is gone. Run the script again." };
            // Only the runs on the back stack are looked at again.
            for (const k of [...runs.keys()].slice(0, -5)) runs.delete(k);
            let markdown, text = "";
            try {
                const r = await run.result;
                markdown = output.markdown(r);
                text = output.plain(r.stdout).trimEnd();
            } catch (e) {
                markdown = `**${e.message}**`;
            }
            return {
                kind: "detail",
                title: run.script.title,
                markdown,
                actions: [
                    { kind: "Copy", title: "Copy Output", content: text },
                    { id: "again", title: "Run Again", shortcut: "cmd+r" },
                    { id: "edit", title: "Edit Script", shortcut: "cmd+e" },
                ],
            };
        },
        async onAction(action, _item, { id }) {
            const run = runs.get(id);
            if (!run) return { pop: true };
            if (action === "edit") {
                await edit(run.script.path);
                return undefined;
            }
            await scan();
            const s = found.scripts.find((x) => x.path === run.script.path);
            if (!s) return { pop: true };
            if (s.confirm && !(await Alert.Confirm({ title: `Run “${s.title}”?`, primaryAction: { title: "Run" } }))) return undefined;
            run.result = execute(s, run.typed, TIMEOUT);
            run.result.catch(() => undefined);
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "create",
        title: "Create Script Command",
        icon: { symbol: "file-plus" },
        keywords: ["new script", "shell", "template"],
        render() {
            const wrong = shown(), all = folders();
            return {
                kind: "form",
                title: "Create Script Command",
                fields: [
                    { id: "title", type: "text", title: "Title", placeholder: "Say Hello", error: wrong.title },
                    { id: "language", type: "dropdown", title: "Language", options: create.languages(environment.platform), value: "Bash", storeValue: true },
                    { id: "mode", type: "dropdown", title: "Output", options: Object.keys(create.MODES), value: "Full Output", info: "Full Output opens a view. Compact and Silent show the last line. Inline shows the first line in root search and refreshes it." },
                    { id: "argument", type: "text", title: "Argument", placeholder: "Optional, like Name", info: "Asks for this text and hands it to the script." },
                    { id: "description", type: "text", title: "Description", placeholder: "Optional" },
                    { id: "pack", type: "text", title: "Package", placeholder: "Optional", info: "Shown beside the title in root search." },
                    { id: "confirm", type: "checkbox", title: "Safety", placeholder: "Ask before running" },
                    ...(all.length > 1 ? [/** @type {FormField} */ ({ id: "folder", type: "dropdown", title: "Folder", options: all.map(label), value: label(own), storeValue: true })] : []),
                    { id: "edit", type: "checkbox", title: "Then", placeholder: "Open it in a text editor", value: true, storeValue: true },
                ],
                actions: [{ id: "create", title: "Create Script" }],
            };
        },
        async onSubmit(values) {
            /** @param {string} id */
            const text = (id) => String(values[id] ?? "").trim();
            const title = text("title"), language = text("language");
            if (!title) {
                errors = { title: "A script needs a title" };
                return { reload: true };
            }
            const path = `${folders().find((f) => label(f) === text("folder")) || own}/${create.fileName(title, language)}`;
            const made = await Process.Run("/bin/sh", ["-c", create.WRITE, "sh", path], {
                stdin: create.source({ title, language, mode: text("mode"), pack: text("pack"), description: text("description"), argument: text("argument"), confirm: values.confirm === true }),
            });
            if (made.status !== 0) {
                errors = { title: /exist/i.test(made.stderr) ? `${script.nameOf(path)} is already in that folder` : output.lastLine(made.stderr) || "Couldn't write the file" };
                return { reload: true };
            }
            await scan();
            Toast.Show(`Created ${script.nameOf(path)}`);
            if (values.edit === true) await edit(path);
            return { pop: true };
        },
    });

    ctx.AddView({
        id: "folders",
        title: "Script Folders",
        icon: { symbol: "folder-cog" },
        keywords: ["script directory", "import scripts"],
        async render() {
            await scan();
            return {
                kind: "list",
                placeholder: "Search folders",
                items: folders().map((f) => {
                    const n = found.scripts.filter((s) => script.inside(s.path, f)).length;
                    return {
                        id: f, title: label(f), subtitle: f === own ? "Where new scripts go" : f, icon: { symbol: "folder" }, tooltip: f,
                        accessories: [f !== own && found.missing.includes(f) ? { tag: "Not Found", color: "orange" } : { text: `${n} script${n === 1 ? "" : "s"}` }],
                        actions: [{ id: "open", title: "Open Folder" }, ...(f === own ? [] : [/** @type {ActionSpec} */ ({ id: "remove", title: "Remove Folder", shortcut: "ctrl+x", style: "destructive" })])],
                    };
                }),
                actions: [{ kind: "Push", view: "add-folder", title: "Add Script Folder", shortcut: "cmd+n" }],
            };
        },
        async onAction(action, folder) {
            if (action === "open") {
                if (folder === own) await Process.Run("mkdir", ["-p", own]);
                await Open.Path(String(folder));
                return { close: true };
            }
            // Only forgets the folder: its files stay.
            Store.Set("folders", folders().slice(1).filter((f) => f !== folder));
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "add-folder",
        title: "Add Script Folder",
        icon: { symbol: "folder-plus" },
        keywords: ["script directory", "import scripts", "raycast"],
        render() {
            return {
                kind: "form",
                title: "Add Script Folder",
                fields: [
                    { id: "folders", type: "folder", title: "Folder", multiple: true, error: shown().folders },
                    { id: "about", type: "description", text: "Every script in it with Raycast or Blood Type metadata becomes a command, up to three folders deep. Add only folders you trust." },
                ],
                actions: [{ id: "add", title: "Add Folder" }],
            };
        },
        async onSubmit(values) {
            const picked = (Array.isArray(values.folders) ? values.folders : []).map((f) => f.replace(/(.)\/+$/, "$1"));
            if (!picked.length) errors.folders = "Pick a folder";
            // Reading everything every few minutes would be slow, and nobody means it.
            if (picked.some((f) => /^(\/|\/(Users|home|var\/home)(\/[^/]+)?)$/.test(f))) errors.folders = "Pick a folder kept for scripts, not a whole home folder";
            if (errors.folders) return { reload: true };
            Store.Set("folders", [...new Set([...folders().slice(1), ...picked])].filter((f) => f !== own));
            await scan();
            const n = found.scripts.filter((s) => picked.some((f) => script.inside(s.path, f))).length;
            Toast.Show(`${n} script${n === 1 ? "" : "s"} added`);
            return { pop: true };
        },
    });

    ctx.AddCommand({
        id: "reload",
        title: "Reload Script Commands",
        icon: { symbol: "refresh-cw" },
        keywords: ["scripts", "rescan"],
        async run() {
            await scan();
            HUD.Show(`${found.scripts.length} script${found.scripts.length === 1 ? "" : "s"} loaded`);
        },
    });
});
