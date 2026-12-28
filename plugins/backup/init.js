// Backup: everything Blood Type keeps for the user as one file, after Raycast's Import & Export.
//
// Restoring can't touch the files of a running app: it holds them in memory and would save over
// them. So a checked backup waits in the data folder, and the app moves it into place at its next
// start (`app/restore.blood`). What was there before is backed up first.

const plugin = require("@bloodtype/plugin");
const a = require("./archive");
const { work } = require("./work");

/** Backups kept from before a restore. */
const BEFORE = 3;
/** @typedef {import("./archive").Made} Made */

/** @param {number} n @param {string} one */
const count = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
/** @param {unknown} e */
const why = (e) => String(/** @type {any} */ (e).message || e);

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const Alert = ctx.GetService("Alert");
    const Files = ctx.GetService("Files");
    const Log = ctx.GetService("Log");
    const Preferences = ctx.GetService("Preferences");
    const BloodType = ctx.GetService("BloodType");
    const env = ctx.GetService("Environment").Get();
    const at = { support: env.supportPath, data: env.supportPath.replace(/\/plugins\/[^/]+\/support\/?$/, ""), config: env.pluginsPath.replace(/\/plugins\/?$/, "") };
    const disk = work(ctx, at);

    ctx.AddPreference({ id: "schedule", title: "Back up automatically", type: "dropdown", options: ["Off", "Daily", "Weekly"], description: "Happens while Blood Type is running. A missed backup is made the next time it starts.", default: "Off" });
    ctx.AddPreference({ id: "folder", title: "Backup folder", type: "text", description: "A synced folder keeps a copy off this computer.", default: "~/Blood Type Backups" });
    ctx.AddPreference({ id: "keep", title: "Scheduled backups to keep", type: "dropdown", options: ["3", "5", "10", "30"], default: "5" });
    ctx.AddPreference({ id: "clipboard", title: "Include clipboard history in scheduled backups", type: "checkbox", description: "Backups aren't encrypted: whoever has the file can read it.", default: false });

    /** The backups made here. @returns {Made[]} */
    function made() {
        const all = Store.Get("made");
        return Array.isArray(all) ? all : [];
    }

    let busy = false;
    /** One thing at a time. @template T @param {() => Promise<T>} f @returns {Promise<T>} */
    async function alone(f) {
        if (busy) throw new Error("Another backup is still being made");
        busy = true;
        try { return await f(); } finally { busy = false; }
    }

    /** Makes a backup, remembers it, and deletes the ones of its kind that are too many.
     * @param {string} folder @param {string} name @param {boolean} clipboard @param {Made["kind"]} kind @param {number} keep */
    async function backUp(folder, name, clipboard, kind, keep) {
        const r = await disk.pack(folder, name, clipboard);
        const all = [...made(), { path: r.path, at: Date.now(), kind }];
        const old = a.extra(all, kind, keep);
        await disk.remove(old.map((m) => m.path));
        Store.Set("made", all.filter((m) => !old.includes(m)));
        return r;
    }

    /** @type {Record<string, string>} */
    let errors = {};
    function takeErrors() {
        const shown = errors;
        errors = {};
        return shown;
    }
    /** @param {unknown} v */
    const first = (v) => (Array.isArray(v) ? v[0] : undefined);

    ctx.AddView({
        id: "export",
        title: "Export Settings & Data",
        icon: { symbol: "archive" },
        keywords: ["backup", "back up", "save", "transfer", "move", "migrate"],
        render() {
            const shown = takeErrors();
            return {
                kind: "form",
                title: "Export Settings & Data",
                fields: [
                    { id: "folder", title: "Save In", type: "folder", storeValue: true, error: shown.folder },
                    { id: "clipboard", title: "", type: "checkbox", placeholder: "Include clipboard history", value: false },
                    { id: "about", type: "description", text: "One file with your settings, hotkeys, snippets, quicklinks, chats, themes and own plugins. It isn't encrypted. Passwords and sign-ins stay in the system's keychain and aren't in it." },
                ],
                actions: [{ id: "export", title: "Export" }],
            };
        },
        async onSubmit(values) {
            const folder = first(values.folder);
            if (!folder) { errors.folder = "Pick a folder"; return { reload: true }; }
            Toast.Show({ id: "backup", style: "animated", title: "Exporting…" });
            try {
                const r = await alone(() => backUp(folder, "Blood Type", values.clipboard === true, "exported", 1000));
                void Toast.Show({ id: "backup", style: "success", title: `Exported ${count(r.files, "file")}`, primaryAction: { id: "show", title: "Show Backup" } }).then((p) => p && Files.Reveal(r.path));
                return { pop: true };
            } catch (e) {
                Toast.Hide("backup");
                errors.folder = why(e);
                return { reload: true };
            }
        },
    });

    /** Checks a backup, asks, keeps what is here now, and leaves the backup for the next start.
     * @param {string} path @returns {Promise<boolean>} whether it waits now */
    async function restore(path) {
        return alone(() => disk.unpack(path, async (out, holds) => {
            const day = new Date(holds.about.made);
            const when = Number.isNaN(day.getTime()) ? "" : ` from ${day.toISOString().slice(0, 10)}`;
            const own = holds.plugins.length;
            const go = await Alert.Confirm({
                title: `Restore this backup${when}?`,
                message: `Its ${count(holds.config.length + holds.data.length, "file")} replace yours; anything it doesn't have stays. What you have now is backed up first. Restore only a file you trust.${own ? ` It brings ${count(own, "plugin")} (${holds.plugins.slice(0, 3).join(", ")}${own > 3 ? "…" : ""}); your own plugins will ask for their permissions again.` : ""}`,
                primaryAction: { title: "Restore", style: "destructive" },
            });
            if (!go) return false;
            await backUp(`${at.support}/before`, "Before Restore", true, "before", BEFORE);
            await disk.stage(out, holds);
            Store.Set("pending", { name: path.slice(path.lastIndexOf("/") + 1), at: Date.now() });
            return true;
        }));
    }

    /** The app has to start again; quitting is the user's to say. */
    async function finish() {
        const quit = await Alert.Confirm({
            title: "Quit Blood Type to finish?",
            message: "The backup is put in place the next time Blood Type starts. What you change until then may be replaced.",
            primaryAction: { title: "Quit Blood Type" },
            dismissAction: { title: "Later" },
        });
        if (quit) await BloodType.Run("run", { action: "cmd:shell.quit" });
    }

    ctx.AddView({
        id: "import",
        title: "Import Settings & Data",
        icon: { symbol: "archive-restore" },
        keywords: ["restore", "backup", "transfer", "migrate"],
        render() {
            const shown = takeErrors();
            return {
                kind: "form",
                title: "Import Settings & Data",
                fields: [
                    { id: "file", title: "Backup", type: "file", error: shown.file },
                    { id: "about", type: "description", text: "A file made by Export Settings & Data, on this computer or another. You are asked before anything is replaced." },
                ],
                actions: [{ id: "import", title: "Import" }],
            };
        },
        async onSubmit(values) {
            const path = first(values.file);
            if (!path) { errors.file = "Pick a backup"; return { reload: true }; }
            try {
                if (!(await restore(path))) return undefined;
            } catch (e) {
                errors.file = `Can't restore this file: ${why(e)}`;
                return { reload: true };
            }
            await finish();
            return { popToRoot: true };
        },
    });

    const KINDS = { scheduled: "Scheduled", exported: "Exported", before: "Before a Restore" };

    ctx.AddView({
        id: "backups",
        title: "Search Backups",
        icon: { symbol: "history" },
        keywords: ["restore", "automatic backup", "import", "export"],
        /** @returns {Promise<ViewData>} */
        async render() {
            const all = made().sort((x, y) => y.at - x.at);
            const there = await disk.there(all.map((m) => m.path));
            const pending = Store.Get("pending");
            const waits = pending && (await disk.staged()) === "waiting";
            const failed = Store.Get("failed");
            /** @type {ViewItem[]} */
            const notes = [];
            if (waits) {
                notes.push({
                    id: "pending",
                    title: "A Restore Waits for the Next Start",
                    subtitle: pending.name,
                    icon: { symbol: "clock", tint: "orange" },
                    actions: [{ id: "quit", title: "Quit Blood Type to Finish" }, { id: "cancel", title: "Cancel Restore", shortcut: "ctrl+x", style: "destructive" }],
                });
            }
            if (failed) notes.push({ id: "failed", title: "The Last Scheduled Backup Failed", subtitle: failed, icon: { symbol: "circle-alert", tint: "red" }, actions: [{ id: "now", title: "Try Again" }] });
            return {
                kind: "list",
                placeholder: "Search backups made on this computer",
                sections: [
                    { items: notes },
                    {
                        title: "Backups",
                        items: all.filter((m) => there.includes(m.path)).map((m) => /** @type {ViewItem} */ ({
                            id: m.path,
                            title: m.path.slice(m.path.lastIndexOf("/") + 1).replace(/\.tar\.gz$/, ""),
                            subtitle: KINDS[m.kind],
                            icon: { symbol: "archive" },
                            accessories: [{ date: m.at }],
                            actions: [
                                { id: "restore", title: "Restore Backup…" },
                                { kind: "ShowInFinder", target: m.path },
                                { kind: "Copy", title: "Copy Path", content: m.path, shortcut: "cmd+shift+c" },
                                { section: "", actions: [{ kind: "Trash", target: m.path }] },
                            ],
                        })),
                    },
                ].filter((s) => s.items.length),
                actions: [
                    { kind: "Push", view: "export", title: "Export Settings & Data…", shortcut: "cmd+n" },
                    { kind: "Push", view: "import", title: "Import Settings & Data…" },
                ],
                emptyView: { icon: { symbol: "archive" }, title: "No Backups Yet", description: "Export one now, or have them made by themselves in Settings → Extensions.", actions: [{ kind: "Push", view: "export", title: "Export Settings & Data" }] },
            };
        },
        async onAction(action, id) {
            if (action === "quit") { await finish(); return undefined; }
            if (action === "cancel") { await disk.unstage(); Store.Delete("pending"); Toast.Show("The restore is cancelled"); return { reload: true }; }
            if (action === "now") { await scheduled(true); return { reload: true }; }
            if (action !== "restore" || !id) return undefined;
            try {
                if (await restore(id)) await finish();
            } catch (e) {
                Toast.Show({ style: "failure", title: "Can't restore this backup", message: why(e) });
            }
            return { reload: true };
        },
    });

    /** Makes the scheduled backup when it is due. @param {boolean} [now] @returns {Promise<void>} */
    async function scheduled(now) {
        const last = Math.max(0, ...made().filter((m) => m.kind === "scheduled").map((m) => m.at));
        const due = a.due(Preferences.Get("schedule"), last);
        if (due === undefined) { if (Store.Get("failed")) Store.Delete("failed"); return; }
        if (busy || (!now && Date.now() < due)) return;
        try {
            const folder = await disk.expand(String(Preferences.Get("folder") || "~/Blood Type Backups"));
            if (!folder.startsWith("/")) throw new Error("The backup folder isn't a path (/… or ~/…)");
            await alone(() => backUp(folder, "Blood Type Scheduled", Preferences.Get("clipboard") === true, "scheduled", Number(Preferences.Get("keep")) || 5));
            Store.Delete("failed");
        } catch (e) {
            // A drive that isn't there now may be in an hour: no reason for the task to be switched off.
            Log.Warn(`The scheduled backup failed: ${why(e)}`);
            Store.Set("failed", why(e));
        }
    }

    ctx.AddBackgroundTask({
        id: "schedule",
        // An hourly look at the clock; nothing else runs until a backup is due.
        on: ["start", { every: "1h" }],
        async run() {
            const pending = Store.Get("pending");
            if (pending) {
                const became = await disk.staged();
                if (became !== "waiting") {
                    Store.Delete("pending");
                    if (became === "done") HUD.Show("Your backup is restored");
                    else Toast.Show({ style: "failure", title: "The backup couldn't be put in place", message: "What you had is under Search Backups." });
                }
            }
            await scheduled();
        },
    });
});
