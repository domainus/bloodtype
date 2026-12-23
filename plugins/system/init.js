// System: lock, sleep, restart, empty the Trash and the rest as root-search commands, each run
// through the host's named `System` actions (this plugin can run nothing else). The ones that
// end the session or delete for good ask first (`Alert.Confirm`, its button red): Enter confirms,
// Esc cancels.
// Each is a command, so it can have an alias and a hotkey (⌘K).

const plugin = require("@bloodtype/plugin");
const { COMMANDS } = require("./actions");

module.exports = plugin.defineLauncher((ctx) => {
    const System = ctx.GetService("System");
    const Toast = ctx.GetService("Toast");
    const Preferences = ctx.GetService("Preferences");
    const Alert = ctx.GetService("Alert");

    ctx.AddPreference({
        id: "confirm",
        title: "Confirm before restart, shut down, log out and Empty Trash",
        type: "checkbox",
        default: true,
    });

    /** @param {import("./actions").SystemCommand} c */
    function run(c) {
        return System.Run(c.id).then(
            (note) => {
                if (note) Toast.Show(note);
                return { close: true };
            },
            (/** @type {unknown} */ e) => {
                Toast.Show(`${c.title} failed: ${e}`);
                return undefined;
            },
        );
    }

    for (const c of COMMANDS) {
        ctx.AddCommand({
            id: c.id,
            title: c.title,
            subtitle: "System",
            icon: { symbol: c.icon },
            keywords: c.keywords,
            async run() {
                if (c.confirm && Preferences.Get("confirm") !== false) {
                    const go = await Alert.Confirm({
                        title: c.confirm.title,
                        message: c.confirm.body,
                        primaryAction: { title: c.confirm.button, style: "destructive" },
                    });
                    if (!go) return undefined;
                }
                return run(c);
            },
        });
    }
});
