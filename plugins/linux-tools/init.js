// Set Up Linux Tools: which of the programs other features call are here, and one key to install the
// rest. `tools.sh` finds and installs them; it also makes the index of file names where the system
// keeps none, and the task below makes it anew while Blood Type runs. On macOS there is nothing to do.

const plugin = require("@bloodtype/plugin");

/** What each is for. The names are `tools.sh`'s. */
const TOOLS = [
    { id: "kdotool", title: "Window Control", note: "Focus, pasting into terminals, bringing apps forward", plasma: true },
    { id: "plocate", title: "File Search", note: "Finds files by name" },
    { id: "wl-clipboard", title: "Clipboard", note: "Copying from Blood Type" },
    { id: "tesseract", title: "Text in Pictures", note: "Finds copied pictures by the words in them" },
    { id: "zbar", title: "QR Codes", note: "Copies the text of a QR code" },
];

/** How `tools.sh` would install one. @type {Record<string, string>} */
const WAYS = { home: "Into your home folder", brew: "With Homebrew", dnf: "With dnf", apt: "With apt", pacman: "With pacman", none: "Not packaged for this system" };

/** @typedef {{ found: boolean, way: string }} Tool */

/** What `tools.sh status` printed. @param {string} out @returns {{ tools: Record<string, Tool>, indexed: number | undefined }} */
function readStatus(out) {
    /** @type {Record<string, Tool>} */
    const tools = {};
    let indexed;
    for (const line of out.split("\n")) {
        const [name, value, way] = line.split("\t");
        if (name === "index") indexed = Number(value) * 1000;
        else if (way) tools[name] = { found: value === "yes", way };
    }
    return { tools, indexed };
}

/** The last thing a program said, which is why it stopped. @param {string} text */
function lastLine(text) {
    return text.trim().split("\n").pop() || "It stopped without saying why";
}

module.exports = plugin.defineLauncher((ctx) => {
    const environment = ctx.GetService("Environment").Get();
    if (environment.platform !== "linux") return;
    const Process = ctx.GetService("Process");
    const Toast = ctx.GetService("Toast");
    const Log = ctx.GetService("Log");

    /** @param {string[]} args @param {number} [timeout] @returns {Promise<string>} */
    async function tools(args, timeout = 30) {
        const r = await Process.Run("/bin/sh", [`${environment.pluginPath}/tools.sh`, ...args], { timeout });
        if (r.status !== 0) throw new Error(lastLine(r.stderr));
        return r.stdout;
    }

    const status = async () => readStatus(await tools(["status"]));
    /** @param {Record<string, Tool>} all */
    const missing = (all) => TOOLS.filter((t) => all[t.id] && !all[t.id].found && all[t.id].way !== "none").map((t) => t.id);

    /** @param {string[]} names */
    async function install(names) {
        const what = names.join(", ");
        Toast.Show({ id: "install", style: "animated", title: `Installing ${what}…` });
        try {
            await tools(["install", ...names], 600);
            Toast.Show({ id: "install", style: "success", title: `Installed ${what}` });
        } catch (e) {
            Toast.Show({ id: "install", style: "failure", title: "Not Installed", message: e.message });
        }
    }

    ctx.AddBackgroundTask({
        id: "index",
        on: [{ every: "2h" }],
        async run(event) {
            // Only where Blood Type made one: elsewhere the system keeps its own.
            if (event.on !== "manual" && (await status()).indexed === undefined) return;
            await tools(["index"], 600).catch((e) => Log.Warn(e.message));
        },
    });

    ctx.AddView({
        id: "setup",
        title: "Set Up Linux Tools",
        icon: { symbol: "wrench" },
        keywords: ["install", "kdotool", "plocate", "missing", "dependencies", "helpers"],
        async render() {
            const { tools: all, indexed } = await status();
            const wanted = missing(all);
            /** @type {ActionSpec[]} */
            const every = wanted.length > 1 ? [{ id: "all", title: `Install All ${wanted.length} Missing`, shortcut: "cmd+shift+i" }] : [];
            /** @type {ActionSpec} */
            const again = { id: "again", title: "Look Again", shortcut: "cmd+r" };
            return {
                kind: "list",
                placeholder: "Search",
                header: {
                    title: wanted.length ? "Some Features Need Another Program" : "Everything Is Set Up",
                    body: wanted.length ? "Press Enter on one to install it." : "Blood Type has the programs it can use here.",
                    caption: indexed === undefined ? undefined : `Files indexed ${new Date(indexed).toLocaleString()}`,
                },
                items: TOOLS.filter((t) => all[t.id]).map((t) => {
                    const { found, way } = all[t.id];
                    /** @type {ActionSpec[]} */
                    const own = found
                        ? t.id === "plocate" && indexed !== undefined ? [{ id: "index", title: "Index Files Now" }] : []
                        : way === "none" ? [] : [{ id: "install", title: `Install ${t.id}` }];
                    return {
                        id: t.id,
                        title: t.title,
                        subtitle: t.plasma ? `${t.note} (KDE Plasma)` : t.note,
                        icon: { symbol: found ? "circle-check" : "circle-alert", tint: found ? "green" : "orange" },
                        accessories: [{ text: found ? t.id : WAYS[way] || way }],
                        actions: [...own, ...every, again],
                    };
                }),
            };
        },
        async onAction(action, id) {
            if (action === "install" && id) await install([id]);
            else if (action === "all") await install(missing((await status()).tools));
            else if (action === "index") {
                Toast.Show({ id: "install", style: "animated", title: "Indexing your files…" });
                const failed = await tools(["index"], 600).then(() => "", (e) => e.message);
                Toast.Show(failed ? { id: "install", style: "failure", title: "Not Indexed", message: failed } : { id: "install", style: "success", title: "Files Indexed" });
            }
            return { reload: true };
        },
    });
});
