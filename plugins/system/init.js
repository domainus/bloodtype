// System: lock, sleep, restart, empty the Trash and the rest as root-search commands, each run
// through the host's named `System` actions (this plugin can run nothing else). The ones that
// end the session or delete for good open a confirmation first: Enter confirms, Esc goes back.
// Each is a command, so it can have an alias and a hotkey (⌘K).

const plugin = require("@rycast/plugin");
const { COMMANDS } = require("./actions");

module.exports = plugin.defineLauncher((ctx) => {
    const System = ctx.GetService("System");
    const Toast = ctx.GetService("Toast");
    const Preferences = ctx.GetService("Preferences");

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
            icon: c.icon,
            keywords: c.keywords,
            run() {
                if (c.confirm && Preferences.Get("confirm") !== false) return { push: "confirm", props: { id: c.id } };
                return run(c);
            },
        });
    }

    ctx.AddView({
        id: "confirm",
        title: "Confirm",
        hidden: true,
        render(props) {
            const c = COMMANDS.find((x) => x.id === props.id);
            if (!c || !c.confirm) return { kind: "detail", markdown: "Nothing to confirm." };
            return {
                kind: "detail",
                title: c.confirm.title,
                markdown: `# ${c.icon}  ${c.confirm.title}\n\n${c.confirm.body}\n\nPress Enter to ${c.confirm.button.toLowerCase()}, or Esc to go back.`,
                actions: [
                    { id: "go", title: c.confirm.button, style: /** @type {const} */ ("destructive") },
                    { id: "cancel", title: "Cancel" },
                ],
            };
        },
        onAction(action, _item, props) {
            const c = COMMANDS.find((x) => x.id === props.id);
            if (action !== "go" || !c) return { pop: true };
            return run(c);
        },
    });
});
