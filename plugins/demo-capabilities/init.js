// Demo plugin (delete plugins/demo-* to drop the demos): the plugin capabilities added in
// contract 0.4. Each command shows one piece:
// - Demo Weather: three typed arguments (text, dropdown, password) filled beside the search bar.
//   Type "demoweather oslo" to fill the first one from root search. Shows what `run` received.
// - Demo Chain with Context: runs Demo Weather through `BloodType.Run("run", …)` with arguments and
//   a `context` payload, so its props say `launchType: "plugin"`.
// - Demo Toasts: an animated toast, then a failure toast with Retry (⌘T) and Details buttons.
// - Demo Delete Everything: a confirm alert with a red button.
// - Demo HUD: closes the launcher and floats a message at the bottom of the screen.
// - Demo Environment: appearance, theme, version, the support folder, the frontmost app and the
//   files selected in Finder.
const plugin = require("@bloodtype/plugin");

/** A fenced JSON block, for showing values in a detail view. */
const json = (v) => "```json\n" + JSON.stringify(v, null, 2) + "\n```";

/** Resolves after `ms` milliseconds. */
const wait = (ms) => new Promise((done) => setTimeout(() => done(undefined), ms));

module.exports = plugin.defineLauncher((ctx) => {
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const Alert = ctx.GetService("Alert");
    const Environment = ctx.GetService("Environment");
    const Apps = ctx.GetService("Apps");
    const Selection = ctx.GetService("Selection");
    const BloodType = ctx.GetService("BloodType");

    // Shows whatever it is pushed with.
    ctx.AddView({
        id: "show",
        title: "Demo Capabilities",
        hidden: true,
        render(props) {
            return { kind: "detail", markdown: `# ${props.title}\n\n${props.markdown}` };
        },
    });

    ctx.AddCommand({
        id: "weather",
        title: "Demo Weather",
        subtitle: "Command arguments",
        icon: "☀",
        keywords: ["demoweather"],
        arguments: [
            { name: "city", placeholder: "City", required: true },
            {
                name: "unit",
                placeholder: "Unit",
                type: "dropdown",
                data: [
                    { title: "Celsius", value: "c" },
                    { title: "Fahrenheit", value: "f" },
                ],
            },
            { name: "token", placeholder: "API Token", type: "password" },
        ],
        run(props) {
            const { city, unit, token } = props.arguments;
            const degrees = unit === "f" ? "68 °F" : "20 °C";
            const shown = { ...props, arguments: { ...props.arguments, token: token ? "•".repeat(token.length) : "" } };
            return {
                push: "show",
                props: {
                    title: `${degrees} in ${city}`,
                    markdown: `Pretend weather. This is what \`run\` received:\n\n${json(shown)}`,
                },
            };
        },
    });

    ctx.AddCommand({
        id: "chain",
        title: "Demo Chain with Context",
        subtitle: "Launch another command with data",
        icon: "⛓",
        async run() {
            await BloodType.Run("run", {
                action: "plugin:demo-capabilities.weather",
                arguments: { city: "Oslo", unit: "f" },
                context: { from: "Demo Chain with Context", at: new Date().toISOString() },
            });
            return {};
        },
    });

    ctx.AddCommand({
        id: "toasts",
        title: "Demo Toasts",
        subtitle: "Styles and buttons",
        icon: "🍞",
        async run() {
            const attempt = async (n) => {
                Toast.Show({ id: "sync", style: "animated", title: "Syncing…", message: `attempt ${n}` });
                await wait(1500);
                if (n >= 2) {
                    Toast.Show({ id: "sync", style: "success", title: "Synced", message: "on the second try" });
                    return;
                }
                const pressed = await Toast.Show({
                    id: "sync",
                    style: "failure",
                    title: "Sync failed",
                    message: "the server said no",
                    primaryAction: { id: "retry", title: "Retry" },
                    secondaryAction: { id: "details", title: "Details", shortcut: "cmd+d" },
                });
                if (pressed === "retry") return attempt(n + 1);
                if (pressed === "details") Toast.Show({ style: "failure", title: "HTTP 503", message: "Service Unavailable" });
            };
            attempt(1);
            // Stay open so the toasts can be seen.
            return { push: "show", props: { title: "Toasts", markdown: "Watch the foot of the launcher: an animated toast, then a failure with **Retry** (⌘T) and **Details** (⌘D). Retry once to see it succeed." } };
        },
    });

    ctx.AddCommand({
        id: "delete",
        title: "Demo Delete Everything",
        subtitle: "Confirm alert",
        icon: "🗑",
        async run() {
            const go = await Alert.Confirm({
                title: "Delete everything?",
                message: "Pretend files are pretend-deleted. This can't be undone.",
                primaryAction: { title: "Delete", style: "destructive" },
                dismissAction: { title: "Keep" },
            });
            Toast.Show(go ? { style: "success", title: "Deleted (pretend)" } : { title: "Kept everything" });
            return { push: "show", props: { title: go ? "Deleted" : "Kept", markdown: `\`Alert.Confirm\` resolved with \`${go}\`.` } };
        },
    });

    ctx.AddCommand({
        id: "hud",
        title: "Demo HUD",
        subtitle: "A message after the launcher closes",
        icon: "💬",
        run() {
            HUD.Show("Copied to Clipboard (pretend)");
        },
    });

    ctx.AddCommand({
        id: "environment",
        title: "Demo Environment",
        subtitle: "Appearance, frontmost app, Finder selection",
        icon: "🧭",
        async run(props) {
            const env = Environment.Get();
            const front = await Apps.Frontmost();
            const files = await Selection.Files().then(
                (paths) => paths,
                (e) => `(${e})`,
            );
            return {
                push: "show",
                props: {
                    title: "Environment",
                    markdown: [
                        "`Environment.Get()`",
                        json(env),
                        "`Apps.Frontmost()`",
                        json(front ?? null),
                        "`Selection.Files()`",
                        json(files),
                        "This command's `props`",
                        json(props),
                    ].join("\n\n"),
                },
            };
        },
    });

    // Markdown as a detail draws it: headings, emphasis, a link, tasks, bullets and a table.
    ctx.AddView({
        id: "markdown",
        title: "Demo Markdown",
        icon: "📝",
        render() {
            return {
                kind: "detail",
                markdown: [
                    "# Project Atlas launch plan",
                    "Ship the **public beta** on *March 3* with the new onboarding flow. See the [roadmap](https://example.com/roadmap) for details.",
                    "## Milestones",
                    "- [x] Finish the onboarding redesign\n- [x] Run the security review\n- [ ] Publish the beta announcement",
                    "## Next steps",
                    "- Lee sends the SSO timeline by Friday.\n- Ana shares the audit log spec.\n- Follow-up call on Dec 11.",
                    "## Owners",
                    "| Area | Owner | State |\n| --- | --- | --- |\n| Design | Sam | Done |\n| Backend | Lee | In progress |\n| Docs | Ana | Not started |",
                ].join("\n\n"),
            };
        },
    });
});
