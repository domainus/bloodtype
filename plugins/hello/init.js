// Rycast's sample plugin: one plain command, plus a small tour of the plugin contract that the
// headless scenes and the demo use: a list view that pushes a detail view, a form, an action
// that writes the clipboard, and a fallback for any query. Copy what you need.

const plugin = require("@rycast/plugin");
const greet = require("./greet");

const GREETINGS = [
    { id: "en", title: "Hello", subtitle: "English", icon: "🇬🇧" },
    { id: "es", title: "Hola", subtitle: "Spanish", icon: "🇪🇸" },
    { id: "fr", title: "Bonjour", subtitle: "French", icon: "🇫🇷" },
    { id: "de", title: "Hallo", subtitle: "German", icon: "🇩🇪" },
    { id: "ja", title: "こんにちは", subtitle: "Japanese", icon: "🇯🇵" },
    { id: "pt", title: "Olá", subtitle: "Portuguese", icon: "🇧🇷" },
];

module.exports = plugin.defineLauncher((ctx) => {
    const Log = ctx.GetService("Log");
    const Toast = ctx.GetService("Toast");
    const Clipboard = ctx.GetService("Clipboard");

    ctx.AddCommand({
        id: "say-hello",
        title: "Say Hello",
        subtitle: "Hello plugin",
        icon: "👋",
        keywords: ["greet", "wave"],
        run() {
            Log.Info(greet.message("Rycast"));
            Toast.Show(greet.message("Rycast"));
        },
    });

    ctx.AddView({
        id: "greetings",
        title: "Greetings",
        subtitle: "Hello plugin",
        icon: "💬",
        keywords: ["languages", "hello"],
        render() {
            return {
                kind: "list",
                placeholder: "Filter greetings",
                items: GREETINGS.map((g) => ({
                    id: g.id,
                    title: g.title,
                    subtitle: g.subtitle,
                    icon: g.icon,
                    accessory: g.id.toUpperCase(),
                    actions: [
                        { id: "open", title: "Show Details" },
                        { id: "copy", title: "Copy Greeting", shortcut: "⌘C" },
                    ],
                })),
                actions: [{ id: "compose", title: "Write a Greeting…" }],
            };
        },
        onAction(actionId, itemId) {
            const g = GREETINGS.find((x) => x.id === itemId);
            if (actionId === "open" && g) return { push: "greeting", props: { id: g.id } };
            if (actionId === "copy" && g) {
                return Clipboard.WriteText(g.title).then(() => {
                    Toast.Show(`Copied “${g.title}”`);
                    return { close: true };
                });
            }
            if (actionId === "compose") return { push: "compose" };
            return undefined;
        },
    });

    ctx.AddView({
        id: "greeting",
        title: "Greeting",
        hidden: true,
        render(props) {
            const g = GREETINGS.find((x) => x.id === props.id) || GREETINGS[0];
            return {
                kind: "detail",
                title: g.title,
                markdown: `# ${g.icon} ${g.title}\n\nHow people say hello in ${g.subtitle}.`,
                metadata: [
                    ["Language", g.subtitle],
                    ["Code", g.id],
                ],
                actions: [{ id: "copy", title: "Copy Greeting" }],
            };
        },
        onAction(actionId, _itemId, props) {
            const g = GREETINGS.find((x) => x.id === props.id);
            if (actionId === "copy" && g) return Clipboard.WriteText(g.title).then(() => ({ close: true }));
            return undefined;
        },
    });

    ctx.AddView({
        id: "compose",
        title: "Write a Greeting",
        hidden: true,
        render() {
            return {
                kind: "form",
                fields: [
                    { id: "name", title: "Name", type: "text", placeholder: "Who to greet" },
                    { id: "tone", title: "Tone", type: "dropdown", options: ["Friendly", "Formal"], value: "Friendly" },
                ],
                actions: [{ id: "submit", title: "Greet" }],
            };
        },
        onSubmit(values) {
            const name = values.name || "friend";
            Toast.Show(values.tone === "Formal" ? `Good day, ${name}.` : `Hey ${name}! 👋`);
            return { pop: true };
        },
    });

    ctx.AddFallback({
        id: "greet",
        title: "Say hello to “{query}”",
        icon: "👋",
        run(query) {
            Toast.Show(greet.message(query));
            return { push: "compose" };
        },
    });
});
