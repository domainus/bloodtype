// Switch Windows: every open window by title and app, after Raycast's command of that name. ↵ goes to
// the picked one; the rest of its actions minimize, close, or hide and quit its app.

/** A window's row id. Its number stays the same while it lives; its place in the list doesn't.
 * @param {WindowInfo} w */
function rowId(w) {
    return `${w.pid}:${w.id === undefined ? `#${w.index}` : w.id}`;
}

/** @param {WindowInfo} w @param {RunningApp | undefined} app @returns {ViewItem} */
function row(w, app) {
    /** @type {Accessory[]} */
    const accessories = [];
    if (w.minimized) accessories.push({ tag: "Minimized" });
    if (w.fullscreen) accessories.push({ tag: "Fullscreen" });
    return {
        id: rowId(w),
        title: w.title || w.app,
        subtitle: w.title ? w.app : "",
        keywords: [w.app],
        icon: { app: (app && (app.bundleId || app.path)) || w.app, fallback: { symbol: "app-window" } },
        accessories,
        actions: [
            { id: "focus", title: "Switch to Window" },
            {
                section: "Window",
                actions: [
                    ...(w.minimized ? [] : [{ id: "minimize", title: "Minimize Window", shortcut: "cmd+m" }]),
                    { id: "fullscreen", title: w.fullscreen ? "Exit Fullscreen" : "Enter Fullscreen", shortcut: "cmd+shift+enter" },
                    { id: "close", title: "Close Window", shortcut: "ctrl+x" },
                ],
            },
            {
                section: w.app,
                actions: [
                    { id: "hide", title: `Hide ${w.app}`, shortcut: "cmd+shift+h" },
                    { id: "quit", title: `Quit ${w.app}`, shortcut: "cmd+shift+q", style: "destructive" },
                ],
            },
        ],
    };
}

/** @param {LauncherContext} ctx */
function addSwitchWindows(ctx) {
    const Windows = ctx.GetService("Windows");
    const Apps = ctx.GetService("Apps");
    const Toast = ctx.GetService("Toast");

    /** The windows listed, by row id. @type {Map<string, WindowInfo>} */
    let open = new Map();

    /** @type {Record<string, (w: WindowInfo) => Promise<void>>} */
    const does = {
        focus: (w) => Windows.Focus(w),
        minimize: (w) => Windows.Minimize(w),
        close: (w) => Windows.Close(w),
        fullscreen: (w) => Windows.SetFullscreen(w, !w.fullscreen),
        hide: (w) => Apps.Hide(w.pid),
        quit: (w) => Apps.Quit(w.pid),
    };

    ctx.AddView({
        id: "switch-windows",
        title: "Switch Windows",
        keywords: ["window", "switcher", "alt tab", "focus window"],
        icon: { symbol: "app-window" },
        async render() {
            const placeholder = "Search open windows…";
            try {
                const [windows, apps] = await Promise.all([Windows.List(true), Apps.Running()]);
                const byPid = new Map(apps.map((a) => /** @type {[number, RunningApp]} */ ([a.pid, a])));
                open = new Map(windows.map((w) => /** @type {[string, WindowInfo]} */ ([rowId(w), w])));
                return {
                    kind: "list",
                    placeholder,
                    items: [...open.values()].map((w) => row(w, byPid.get(w.pid))),
                    emptyView: { icon: { symbol: "app-window" }, title: "No Open Windows" },
                };
            } catch (e) {
                return { kind: "list", placeholder, items: [], emptyView: { icon: { symbol: "alert-triangle" }, title: "Can't List Windows", description: String(e) } };
            }
        },
        async onAction(action, id) {
            const w = id ? open.get(id) : undefined;
            if (!w || !does[action]) return undefined;
            try {
                await does[action](w);
            } catch (e) {
                Toast.Show({ title: `Couldn't ${action === "focus" ? "switch to" : action === "fullscreen" ? "change" : action} “${action === "hide" || action === "quit" ? w.app : w.title || w.app}”`, message: String(e), style: "failure" });
                return undefined;
            }
            if (action === "focus" || action === "fullscreen") return { close: true, popToRoot: true, clearSearchBar: true };
            // The window goes a moment after the app is asked.
            await new Promise((done) => setTimeout(() => done(undefined), 300));
            return { reload: true };
        },
    });
}

module.exports = { addSwitchWindows, rowId, row };
