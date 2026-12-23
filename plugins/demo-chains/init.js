// Demo plugin (delete plugins/demo-* to drop the demos): command chaining.
// Explain: the selected text (or the text typed after the keyword) goes to Quick AI in a new chat.
// Fix Grammar: selection -> a headless Quick AI question -> the answer pasted back in place.
const plugin = require("@bloodtype/plugin");

module.exports = plugin.defineLauncher((ctx) => {
    const Selection = ctx.GetService("Selection");
    const BloodType = ctx.GetService("BloodType");
    const Paste = ctx.GetService("Paste");
    const Notify = ctx.GetService("Notify");
    const Toast = ctx.GetService("Toast");

    ctx.AddCommand({
        id: "explain",
        title: "Demo Explain Selection",
        keywords: ["explain"],
        icon: "✦",
        arguments: [{ name: "text", placeholder: "Text" }],
        hotkey: "alt+shift+e",
        run: async ({ arguments: { text: typed } }) => {
            const text = typed || (await Selection.Get()).trim();
            if (!text) {
                Toast.Show("Select some text first");
                return;
            }
            await BloodType.Run("ai.open", { prompt: `Explain this:\n\n${text}`, ask: true });
        },
    });

    ctx.AddCommand({
        id: "fix",
        title: "Demo Fix Grammar in Place",
        icon: "✎",
        arguments: [{ name: "text", placeholder: "Text" }],
        run: async ({ arguments: { text: typed } }) => {
            const text = typed || (await Selection.Get()).trim();
            if (!text) return Notify.Show("Fix Grammar", "Select some text first");
            const { text: fixed } = await BloodType.Run("ai.ask", {
                prompt: `Fix the spelling and grammar. Answer with the fixed text only:\n\n${text}`,
            });
            await Paste.Text(fixed);
            await Notify.Show("Fixed", fixed);
        },
    });
});
