// Files: the Search Files command, and file search's settings. Root search's own file rows come
// from the host (`apps/desktop/src/files/`), which reads these preferences, so typing there
// never runs JS. Both ask `Files.Search`: Spotlight's index, queried the way Nanolight's
// `src/files.zig` does (github.com/justrach/nanolight), then ranked by Blood Type's matcher.
//
// A stopgap: a Tinycast-style index of our own is the likely replacement (docs/roadmap.md).

const plugin = require("@bloodtype/plugin");

/** How many rows the Search Files screen lists. */
const LIMIT = 50;

module.exports = plugin.defineLauncher((ctx) => {
    const Files = ctx.GetService("Files");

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

    // Every action is a built-in one: the host opens, shows, copies and trashes, with this
    // plugin's permissions.
    /** @param {FileHit} h @returns {(ActionSpec | ActionSection)[]} */
    function actions(h) {
        return [
            { kind: "Open", target: h.path, title: h.folder ? "Open Folder" : "Open File" },
            { kind: "ShowInFinder", target: h.path, shortcut: "cmd+enter" },
            { kind: "OpenWith", target: h.path },
            { kind: "ToggleQuickLook" },
            {
                section: "Copy",
                actions: [
                    { kind: "Copy", title: "Copy Path", content: h.path, shortcut: "cmd+shift+c" },
                    { kind: "Copy", title: "Copy Name", content: h.name, shortcut: "cmd+alt+c" },
                ],
            },
            { section: "", actions: [{ kind: "Trash", target: h.path }] },
        ];
    }

    /** A picture shows itself, small and rounded (Finder's and Raycast's file rows); anything
     * else has the file's own icon (what Finder shows), the glyph until it loads.
     * @param {FileHit} h @returns {ImageSpec} */
    function icon(h) {
        const plain = { fileIcon: h.path, fallback: h.folder ? "📁" : "📄" };
        if (!h.folder && /\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(h.name)) {
            return { file: h.path, mask: "roundedRectangle", fallback: plain };
        }
        return plain;
    }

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
                icon: icon(h),
                quickLook: h.path,
                actions: actions(h),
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
        icon: { symbol: "file-search" },
        keywords: ["find", "files", "folders", "documents", "spotlight"],
        render(_props, query) {
            return search(query || "");
        },
        onSearch(query) {
            return search(query);
        },
    });
});
