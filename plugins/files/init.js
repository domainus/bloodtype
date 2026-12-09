// Files: the Search Files command, and file search's settings. Root search's own file rows come
// from the host (`apps/desktop/src/files/`), which reads these preferences, so typing there
// never runs JS. Both ask `Files.Search`: Spotlight's index, queried the way Nanolight's
// `src/files.zig` does (github.com/justrach/nanolight), then ranked by Rycast's matcher.
//
// A stopgap: a Tinycast-style index of our own is the likely replacement (docs/roadmap.md).

const plugin = require("@rycast/plugin");

/** How many rows the Search Files screen lists. */
const LIMIT = 50;

module.exports = plugin.defineLauncher((ctx) => {
    const Files = ctx.GetService("Files");
    const Open = ctx.GetService("Open");
    const Clipboard = ctx.GetService("Clipboard");
    const Toast = ctx.GetService("Toast");

    ctx.AddPreference({
        id: "rootSearch",
        title: "Show files in root search",
        type: "checkbox",
        description: "Lists up to five matching files under the other results as you type.",
        default: true,
    });
    ctx.AddPreference({
        id: "folders",
        title: "Search in",
        type: "text",
        description: "Folders to search, separated by commas. `~` is your home folder.",
        default: "~",
    });
    ctx.AddPreference({
        id: "skip",
        title: "Skip",
        type: "text",
        description: "Folder names or paths to leave out, separated by commas. ~/Library, node_modules, .git, caches and build output are always skipped.",
        default: "",
    });

    const ACTIONS = [
        { id: "open", title: "Open" },
        { id: "reveal", title: "Show in Finder", shortcut: "cmd+enter" },
        { id: "copy-path", title: "Copy Path", shortcut: "cmd+shift+c" },
        { id: "copy-name", title: "Copy Name", shortcut: "cmd+alt+c" },
    ];

    /** @param {FileHit[]} hits @returns {ViewData} */
    function list(hits) {
        return {
            kind: "list",
            placeholder: "Search files and folders by name, or type a path",
            searchable: true,
            items: hits.map((h) => ({
                id: h.path,
                title: h.name,
                subtitle: h.where,
                // The file's own icon (what Finder shows), the glyph until it loads.
                icon: { fileIcon: h.path, fallback: h.folder ? "📁" : "📄" },
                actions: ACTIONS,
            })),
        };
    }

    /** @param {string} query */
    function search(query) {
        if (!query.trim()) return list([]);
        return Files.Search(query, LIMIT).then(list);
    }

    ctx.AddView({
        id: "search",
        title: "Search Files",
        icon: "🔎",
        keywords: ["find", "files", "folders", "documents", "spotlight"],
        render(_props, query) {
            return search(query || "");
        },
        onSearch(query) {
            return search(query);
        },
        onAction(action, path) {
            if (!path) return undefined;
            if (action === "open") {
                return Open.Path(path).then(
                    () => ({ close: true }),
                    (e) => Toast.Show(`Couldn't open it: ${e}`),
                );
            }
            if (action === "reveal") return Files.Reveal(path).then(() => ({ close: true }));
            const text = action === "copy-name" ? path.slice(path.lastIndexOf("/") + 1) : path;
            return Clipboard.WriteText(text).then(() => {
                Toast.Show("Copied");
            });
        },
    });
});
