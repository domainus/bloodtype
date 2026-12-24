// Translate: typed text, the selection or the clipboard, after Raycast's Translate.
//
// Quick AI translates (`ai.ask`, `bare`: the model gets no tools), or a LibreTranslate server set in
// Settings. Each translation costs a request, so it runs on ↵, not while the user types.

const plugin = require("@bloodtype/plugin");
const { NAMES, split, prompt, read } = require("./languages");
const libre = require("./libre");

const ICON = { symbol: "languages" };
const DETECT = "Detect Language";
const QUICK_AI = "Quick AI";

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const BloodType = ctx.GetService("BloodType");
    const Selection = ctx.GetService("Selection");
    const Clipboard = ctx.GetService("Clipboard");
    const Preferences = ctx.GetService("Preferences");
    const Process = ctx.GetService("Process");
    const Toast = ctx.GetService("Toast");

    ctx.AddPreference({ id: "with", title: "Translate with", type: "dropdown", options: [QUICK_AI, "LibreTranslate"], default: QUICK_AI, description: "Quick AI needs OpenCode. LibreTranslate needs a server." });
    ctx.AddPreference({ id: "server", title: "LibreTranslate server", type: "text", description: "Its address, such as http://localhost:5000 or https://libretranslate.com.", default: "" });
    ctx.AddPreference({ id: "key", title: "LibreTranslate key", type: "secret", description: "Only when the server asks for one." });

    /** Undefined leaves the source to be detected. @returns {string | undefined} */
    const source = () => (NAMES.includes(Store.Get("from")) ? Store.Get("from") : undefined);
    /** @returns {string} */
    const target = () => (NAMES.includes(Store.Get("to")) ? Store.Get("to") : "English");
    /** What text already in the target language goes to: the last language translated from. */
    const back = () => {
        const last = Store.Get("last");
        return NAMES.includes(last) && last !== target() ? last : target() === "English" ? "Spanish" : "English";
    };
    const why = (/** @type {unknown} */ e) => (e instanceof Error ? e.message : String(e));

    /** @typedef {{ text: string, from?: string, to: string, back: string, key: string }} Job */
    /** @typedef {{ from: string, to: string, text: string }} Done */

    /** @param {Job} job @returns {Promise<Done>} */
    async function translate(job) {
        if (Preferences.Get("with") === QUICK_AI) {
            const nonce = Math.floor(Math.random() * 0xffffffff).toString(16);
            const reply = await BloodType.Run("ai.ask", { prompt: prompt(job.text, job.from, job.to, job.back, nonce), bare: true });
            if (!reply.text.trim()) throw new Error("The model gave no answer.");
            return read(reply.text, job.from, job.to);
        }
        const url = libre.endpoint(String(Preferences.Get("server") || ""));
        if (!url) throw new Error("Give the address of a LibreTranslate server in Settings → Extensions → Translate.");
        const { args, stdin } = libre.request(url, await Preferences.GetSecret("key"), job.text, job.from, job.to);
        const ran = await Process.Run("curl", args, { stdin, timeout: 40 });
        if (ran.status !== 0) throw new Error(ran.stderr.trim() || "The server didn't answer.");
        return libre.read(ran.stdout, job.from, job.to);
    }

    /** Opens the translation of `text`. @param {string} text @param {{ from?: string, to?: string }} [over] @returns {Nav | undefined} */
    function show(text, over) {
        if (!text.trim()) {
            Toast.Show("There is no text to translate");
            return undefined;
        }
        /** @type {Job} */
        const job = { text, from: source(), to: target(), back: back(), key: `${Date.now()}-${Math.random()}`, ...over };
        return { push: "translation", props: job };
    }

    /** By the key of the view that asked, so drawing it again asks nothing. @type {Map<string, Promise<Done>>} */
    const done = new Map();

    /** @param {Job} job */
    function translated(job) {
        let t = done.get(job.key);
        if (!t) {
            t = translate(job).then((d) => {
                if (NAMES.includes(d.from) && d.from !== target()) Store.Set("last", d.from);
                return d;
            });
            done.set(job.key, t);
            if (done.size > 8) done.delete(done.keys().next().value);
        }
        return t;
    }

    ctx.AddView({
        id: "translation",
        title: "Translation",
        hidden: true,
        /** @param {Job} job */
        async render(job) {
            try {
                const d = await translated(job);
                return {
                    kind: "detail",
                    title: `${d.from || "Detected"} → ${d.to}`,
                    markdown: d.text,
                    metadata: [
                        { title: "From", text: `${d.from || "Unknown"}${job.from ? "" : " (detected)"}` },
                        { title: "To", text: d.to === job.to ? d.to : `${d.to} (it was already ${job.to})` },
                        { type: "separator" },
                        { title: "Original", text: job.text.length > 300 ? `${job.text.slice(0, 300)}…` : job.text },
                    ],
                    actions: [
                        { kind: "Copy", title: "Copy Translation", content: d.text },
                        { kind: "Paste", title: "Paste Translation", content: d.text, shortcut: "cmd+enter" },
                        { kind: "Copy", title: "Copy Original", content: job.text, shortcut: "cmd+shift+enter" },
                        { section: "Languages", actions: [{ id: "swap", title: "Swap Languages", shortcut: "cmd+s" }, { id: "to", title: "Translate into Another Language…", shortcut: "cmd+shift+l" }] },
                        { section: "", actions: [{ id: "chat", title: "Continue in Chat", shortcut: "cmd+j" }, { id: "again", title: "Translate Again", shortcut: "cmd+r" }] },
                    ],
                };
            } catch (e) {
                const help = Preferences.Get("with") === QUICK_AI ? "\n\nTranslate uses Quick AI, which answers through OpenCode. Install OpenCode and sign in to a model there, or set a LibreTranslate server in Settings → Extensions → Translate." : "";
                return { kind: "detail", title: "No Translation", markdown: `### It Didn't Work\n\n${why(e)}${help}`, actions: [{ id: "again", title: "Try Again" }] };
            }
        },
        async onAction(action, _item, /** @type {Job} */ job) {
            if (action === "again") {
                done.delete(job.key);
                return { reload: true };
            }
            if (action === "to") return { push: "languages", props: { side: "to", text: job.text } };
            const d = await translated(job);
            // Back the other way: from the language it is in now to the one it came from.
            if (action === "swap") return show(d.text, { from: NAMES.includes(d.to) ? d.to : undefined, to: NAMES.includes(d.from) ? d.from : job.back });
            // Left typed in, not sent: a chat has tools, so the user sends it themselves.
            await BloodType.Run("ai.open", { ask: false, prompt: `This text:\n\n${job.text}\n\nwas translated into ${d.to} as:\n\n${d.text}\n\nMy question: ` });
            return undefined;
        },
    });

    /** What is typed in the open Translate view, which its actions work on. */
    let typed = "";

    /** @param {string} query @returns {ViewData} */
    function start(query) {
        typed = query;
        const { text, to } = split(query);
        const from = source();
        /** @type {ActionSection} */
        const languages = {
            section: "Languages",
            actions: [
                { id: "swap", title: "Swap Languages", shortcut: "cmd+s" },
                { kind: "Push", title: "Change Source Language…", view: "languages", props: { side: "from" }, shortcut: "cmd+shift+p" },
                { kind: "Push", title: "Change Target Language…", view: "languages", props: { side: "to" }, shortcut: "cmd+shift+l" },
            ],
        };
        /** @type {ViewItem[]} */
        const items = [];
        if (text) items.push({ id: "typed", title: text, subtitle: `into ${to || target()}`, icon: ICON, actions: [{ id: "typed", title: "Translate" }, languages] });
        items.push(
            { id: "selection", title: "Translate Selection", icon: { symbol: "text-select" }, actions: [{ id: "selection", title: "Translate Selection" }, languages] },
            { id: "clipboard", title: "Translate Clipboard", icon: { symbol: "clipboard" }, actions: [{ id: "clipboard", title: "Translate Clipboard" }, languages] },
        );
        return {
            kind: "list",
            placeholder: "Type text to translate",
            searchable: true,
            sections: [
                { items },
                {
                    title: "Languages",
                    items: [
                        { id: "from", title: "From", subtitle: from || DETECT, icon: { symbol: "log-in" }, actions: [{ kind: "Push", title: "Change Source Language", view: "languages", props: { side: "from" } }, languages] },
                        { id: "to", title: "Into", subtitle: target(), icon: { symbol: "log-out" }, actions: [{ kind: "Push", title: "Change Target Language", view: "languages", props: { side: "to" } }, languages] },
                    ],
                },
            ],
        };
    }

    const selected = () => Selection.Get().catch(() => "").then((t) => show(t));
    const copied = () => Clipboard.ReadText().catch(() => "").then((t) => show(t));

    ctx.AddView({
        id: "translate",
        title: "Translate",
        icon: ICON,
        keywords: ["translator", "language", "languages"],
        render: (_props, query) => start(query || ""),
        onSearch: (query) => start(query),
        onAction(action) {
            if (action === "selection") return selected();
            if (action === "clipboard") return copied();
            if (action === "swap") {
                const from = source() || back();
                Store.Set("from", target());
                Store.Set("to", from);
                return { reload: true };
            }
            const { text, to } = split(typed);
            return show(text, to ? { to } : {});
        },
    });

    ctx.AddView({
        id: "languages",
        title: "Languages",
        hidden: true,
        // `props.side` is the one being picked; with `props.text`, picking translates that.
        render(props) {
            const now = props.side === "from" ? source() || DETECT : target();
            const names = props.side === "from" ? [DETECT, ...NAMES] : NAMES;
            return {
                kind: "list",
                placeholder: props.side === "from" ? "Translate from…" : "Translate into…",
                selectedItemId: now,
                items: names.map((n) => ({ id: n, title: n, icon: n === DETECT ? { symbol: "scan-search" } : ICON, accessories: n === now ? [{ icon: { symbol: "check" } }] : [], actions: [{ id: "pick", title: "Use Language" }] })),
            };
        },
        onAction(_action, id, props) {
            Store.Set(props.side, id === DETECT ? "" : id);
            return props.text ? show(props.text, { to: id }) : { pop: true };
        },
    });

    ctx.AddCommand({
        id: "text",
        title: "Translate Text",
        icon: ICON,
        keywords: ["translate", "tr"],
        arguments: [{ name: "text", placeholder: "hello in german", required: true }],
        run(props) {
            const { text, to } = split(props.arguments.text);
            return show(text, to ? { to } : {});
        },
    });
    ctx.AddCommand({ id: "selection", title: "Translate Selection", icon: ICON, keywords: ["translate selected text"], run: selected });
    ctx.AddCommand({ id: "clipboard", title: "Translate Clipboard", icon: ICON, run: copied });
});
