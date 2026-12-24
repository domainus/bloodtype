// System Settings: its pages as root-search commands, each opened by its `x-apple.systempreferences:`
// link. Each is a command, so it can have an alias and a hotkey (⌘K).
// One app's notification settings are the app's own: ⌘K on it (`apps.notifications`).

const plugin = require("@bloodtype/plugin");
const { PAGES, link } = require("./pages");

module.exports = plugin.defineLauncher((ctx) => {
    const Environment = ctx.GetService("Environment");
    const Open = ctx.GetService("Open");
    const Toast = ctx.GetService("Toast");

    // No other system has these pages.
    if (Environment.Get().platform !== "macos") return;

    for (const page of PAGES) {
        // The app lists the pages and privacy lists itself, as this Mac names them (libs/os/settings_pages.blood).
        if (!page.anchor || page.anchor.startsWith("Privacy_")) continue;
        ctx.AddCommand({
            id: page.id,
            title: page.title,
            subtitle: page.under ? `System Settings › ${page.under}` : "System Settings",
            icon: { symbol: page.icon },
            keywords: ["settings", ...(page.keywords || [])],
            run() {
                return Open.Url(link(page)).then(
                    () => ({ close: true }),
                    (/** @type {unknown} */ e) => {
                        Toast.Show(`Couldn't open ${page.title}: ${e}`);
                        return undefined;
                    },
                );
            },
        });
    }
});
