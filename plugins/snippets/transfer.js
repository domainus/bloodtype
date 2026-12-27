// The Import Snippets and Export Snippets forms. Reading the files is exchange.js's.

const exchange = require("./exchange");

/** The most files taken from one folder. */
const MOST = 500;
/** Writes its input to `$1/$2 <today>.json`, beside any file already there, and says where. A fixed script. */
const WRITE = 'd=$(date +%Y-%m-%d); f="$1/$2 $d.json"; i=2; while [ -e "$f" ]; do f="$1/$2 $d $i.json"; i=$((i+1)); done; cat > "$f" && printf %s "$f"';

/** macOS keeps its Text Replacements among the settings every app reads. A fixed script. */
const REPLACEMENTS = 'exec /usr/bin/plutil -extract NSUserDictionaryReplacementItems json -o - "$HOME/Library/Preferences/.GlobalPreferences.plist"';

/** @param {number} n @param {string} one */
const count = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;

/**
 * @param {LauncherContext} ctx
 * @param {() => import("./init").Snippet[]} load
 * @param {(all: import("./init").Snippet[]) => void} save
 */
function add(ctx, load, save) {
    const Process = ctx.GetService("Process");
    const Toast = ctx.GetService("Toast");
    const Alert = ctx.GetService("Alert");
    const Files = ctx.GetService("Files");

    /** @type {Record<string, string>} */
    let errors = {};

    /** @param {unknown} v @returns {string[]} */
    const paths = (v) => (Array.isArray(v) ? v : []);

    /** @param {string} folder */
    async function filesIn(folder) {
        const names = ["*.json", "*.yml", "*.yaml", "*.txt", "*.md"].flatMap((n, i) => (i ? ["-o", "-iname", n] : ["-iname", n]));
        const r = await Process.Run("find", [folder, "-maxdepth", "3", "-type", "f", "(", ...names, ")"]);
        return r.stdout.split("\n").filter(Boolean).sort().slice(0, MOST);
    }

    ctx.AddView({
        id: "import",
        title: "Import Snippets",
        icon: { symbol: "file-down" },
        keywords: ["raycast", "espanso", "json", "yaml", "restore"],
        render() {
            const shown = errors;
            errors = {};
            return {
                kind: "form",
                title: "Import Snippets",
                fields: [
                    { id: "files", title: "Files", type: "file", multiple: true, error: shown.files, info: "Raycast's JSON, Espanso's YAML, or a text file for each snippet." },
                    { id: "folder", title: "Folder", type: "folder", info: "Or every such file in a folder." },
                ],
                actions: [{ id: "import", title: "Import Snippets" }],
            };
        },
        async onSubmit(values) {
            const all = paths(values.files).slice();
            for (const f of paths(values.folder)) all.push(...(await filesIn(f)));
            /** @type {import("./exchange").Given[]} */
            const found = [];
            let left = 0;
            for (const path of all) {
                const name = path.slice(path.lastIndexOf("/") + 1);
                const r = await Process.Run("cat", ["--", path]);
                if (r.status !== 0) { errors.files = `Can't read ${name}`; return { reload: true }; }
                try {
                    const read = exchange.fromFile(path, r.stdout);
                    found.push(...read.found);
                    left += read.left;
                } catch (e) {
                    // One odd file in a folder is no reason to stop.
                    if (all.length === 1) { errors.files = `Can't import ${name}: ${/** @type {Error} */ (e).message}`; return { reload: true }; }
                    left += 1;
                }
            }
            if (!found.length) { errors.files = all.length ? "There are no snippets in there" : "Pick a file or a folder"; return { reload: true }; }
            await bring(found, left);
            return { pop: true };
        },
    });

    /** Adds what was read, asks about keywords that are taken, and says what came of it.
     * @param {import("./exchange").Given[]} found @param {number} left */
    async function bring(found, left) {
        const plan = exchange.plan(load(), found);
        if (plan.taken.length) {
            const some = plan.taken.slice(0, 3).map((s) => s.keyword).join(", ");
            const go = await Alert.Confirm({
                title: plan.taken.length === 1 ? "A keyword is already taken" : `${plan.taken.length} keywords are already taken`,
                message: `${some}${plan.taken.length > 3 ? "…" : ""}: import ${plan.taken.length === 1 ? "that snippet" : "those snippets"} without a keyword?`,
                primaryAction: { title: "Import Without Keyword" },
                dismissAction: { title: "Skip" },
            });
            if (go) plan.add.push(...plan.taken.map((s) => ({ ...s, keyword: "" })));
            else left += plan.taken.length;
        }
        const at = Date.now();
        if (plan.add.length) save(load().concat(plan.add.map((s, i) => ({ id: `${at.toString(36)}-i${i}`, ...s, at }))));
        const notes = [plan.same ? `${count(plan.same, "duplicate")} skipped` : "", left ? `${left} not imported` : ""].filter(Boolean);
        Toast.Show({ style: "success", title: `Imported ${count(plan.add.length, "snippet")}`, message: notes.join(", ") });
    }

    if (ctx.GetService("Environment").Get().platform === "macos") {
        ctx.AddCommand({
            id: "import-replacements",
            title: "Import Text Replacements",
            subtitle: "Snippets",
            icon: { symbol: "file-down" },
            keywords: ["macos", "keyboard", "autocorrect", "snippets", "expansion"],
            async run() {
                const r = await Process.Run("/bin/sh", ["-c", REPLACEMENTS]);
                const read = r.status === 0 ? exchange.fromReplacements(r.stdout) : { found: [], left: 0 };
                if (read.found.length) await bring(read.found, read.left);
                else Toast.Show({ title: "No Text Replacements", message: "macOS keeps them in System Settings, Keyboard." });
            },
        });
    }

    ctx.AddView({
        id: "export",
        title: "Export Snippets",
        icon: { symbol: "file-up" },
        keywords: ["json", "backup", "share", "raycast"],
        render() {
            const shown = errors;
            errors = {};
            return {
                kind: "form",
                title: "Export Snippets",
                fields: [{ id: "folder", title: "Save In", type: "folder", storeValue: true, error: shown.folder, info: `${count(load().length, "snippet")} in one JSON file, in Raycast's format.` }],
                actions: [{ id: "export", title: "Export Snippets" }],
            };
        },
        async onSubmit(values) {
            const [folder] = paths(values.folder);
            const all = load();
            if (!folder) errors.folder = "Pick a folder";
            else if (!all.length) errors.folder = "There are no snippets to export";
            if (errors.folder) return { reload: true };
            const r = await Process.Run("/bin/sh", ["-c", WRITE, "sh", folder, "Snippets"], { stdin: exchange.toJson(all) });
            if (r.status !== 0) { errors.folder = "Can't write in that folder"; return { reload: true }; }
            void Toast.Show({ style: "success", title: `Exported ${count(all.length, "snippet")}`, primaryAction: { id: "show", title: "Show File" } }).then((p) => p && Files.Reveal(r.stdout));
            return { pop: true };
        },
    });
}

module.exports = { add };
