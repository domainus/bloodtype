// Demo plugin (delete plugins/demo-* to drop the demos): a messaging inbox. `rowSize: "large"` and
// each row's `messages` draw it; `onCompose` sends, and `Views.Refresh` shows what happens after.
const plugin = require("@bloodtype/plugin");

const MINUTE = 60000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** @param {string} name @param {Color} tint @returns {ImageSpec} */
const face = (name, tint) => ({ glyph: name.split(" ").map((w) => w[0]).slice(0, 2).join(""), mask: "circle", tint });

module.exports = plugin.defineLauncher((ctx) => {
    const Views = ctx.GetService("Views");
    const now = Date.now();
    /** @type {{ id: string, name: string, tint: Color, unread: number, messages: ChatMessage[] }[]} */
    const chats = [
        {
            id: "maya", name: "Maya Lindqvist", tint: "#5e8bff", unread: 2, messages: [
                { id: "1", text: "Are we still on for the lake this weekend?", date: now - DAY - 3 * HOUR },
                { id: "2", text: "Yes! I booked the cabin with the big porch", mine: true, date: now - DAY - 3 * HOUR + 4 * MINUTE, status: "read", reactions: [{ emoji: "❤️" }, { emoji: "🎉" }] },
                { id: "3", text: "It's the one here: https://example.com/cabins/north-shore.", mine: true, date: now - DAY - 3 * HOUR + 5 * MINUTE, status: "read" },
                { id: "4", text: "Perfect. I'll bring the kayak, and Tom has a spare paddle if yours is still broken.", date: now - 22 * MINUTE },
                { id: "5", text: "Can you grab ice on the way?", date: now - 21 * MINUTE },
                { id: "6", text: "Sure, two bags", mine: true, date: now - 12 * MINUTE, status: "delivered", quote: { sender: "Maya", text: "Can you grab ice on the way?" } },
                { id: "7", text: "👍", date: now - 3 * MINUTE },
                { id: "8", text: "See you Friday 🚣", date: now - 2 * MINUTE },
            ],
        },
        {
            id: "climbing", name: "Climbing Group", tint: "#e8833a", unread: 0, messages: [
                { id: "1", text: "Gym opens at 8 tomorrow", sender: "Jonas Weber", date: now - 5 * HOUR },
                { id: "2", text: "I can drive, three seats free", sender: "Jonas Weber", date: now - 5 * HOUR + MINUTE },
                { id: "3", text: "One for me please", sender: "Priya Nair", date: now - 4.8 * HOUR, reactions: [{ emoji: "👍", count: 2, mine: true }] },
                { id: "4", text: "Here is the route list", sender: "Priya Nair", date: now - 4.7 * HOUR, files: [{ name: "routes-december.pdf" }], edited: true },
                { id: "5", text: "I'm in too", mine: true, date: now - 4.6 * HOUR, status: "failed" },
            ],
        },
        { id: "dad", name: "Dad", tint: "#3aa76d", unread: 0, messages: [{ id: "1", text: "Call me when you get a chance", date: now - 3 * DAY }] },
        { id: "new", name: "Sam Okafor", tint: "#a06ee0", unread: 0, messages: [] },
    ];

    ctx.AddView({
        id: "inbox",
        title: "Demo: Messages",
        icon: { symbol: "message-circle" },
        keywords: ["demo", "chat", "bubbles"],
        render: () => ({
            kind: "list",
            rowSize: "large",
            placeholder: "Search",
            composer: { placeholder: "Message" },
            items: chats.map((c) => {
                const last = c.messages[c.messages.length - 1];
                return {
                    id: c.id,
                    title: c.name,
                    subtitle: last ? (last.mine ? "You: " : "") + last.text : "",
                    icon: face(c.name, c.tint),
                    accessories: [...(last ? [{ date: last.date }] : []), ...(c.unread ? [{ tag: String(c.unread), color: /** @type {Color} */ ("blue") }] : [])],
                    messages: c.messages,
                };
            }),
        }),
        onCompose(text, id) {
            const chat = chats.find((c) => c.id === id);
            if (!chat) throw new Error("Pick a conversation first");
            /** @type {ChatMessage} */
            const sent = { id: String(Date.now()), text, mine: true, date: Date.now(), status: "sending" };
            chat.messages.push(sent);
            chat.unread = 0;
            setTimeout(() => { sent.status = "delivered"; Views.Refresh("inbox"); }, 700);
            return { reload: true };
        },
    });
});
