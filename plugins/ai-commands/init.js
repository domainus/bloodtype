// AI Commands: prompts that run on the selected text, after Raycast's AI Commands and Presets.
//
// Each is a root-search row, so it takes a hotkey and an alias. Quick AI answers headless and
// `bare` (`ai.ask`): the model gets no tools, as the text it reads is often someone else's.

const plugin = require("@bloodtype/plugin");
const { needs, build, nonce } = require("./prompt");
const { gather } = require("../shared/placeholders");
const BUILTIN = require("./builtin");

/** @typedef {import("./builtin").AiCommand} AiCommand */
/** @typedef {{ texts: Record<string, string>, args: Record<string, string> }} Values */

const ICON = { symbol: "sparkles" };
const DEFAULT_MODEL = "Quick AI's model";
/** Where each program that answers comes from. */
const SITES = { opencode: "https://opencode.ai", claude: "https://claude.com/product/claude-code", codex: "https://developers.openai.com/codex/cli", agy: "https://antigravity.google" };
const OUTPUTS = { show: "Show the answer", paste: "Replace the selection" };

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const BloodType = ctx.GetService("BloodType");
    const Selection = ctx.GetService("Selection");
    const Clipboard = ctx.GetService("Clipboard");
    const Paste = ctx.GetService("Paste");
    const Toast = ctx.GetService("Toast");
    const HUD = ctx.GetService("HUD");
    const Alert = ctx.GetService("Alert");

    /** @returns {AiCommand[]} */
    function own() {
        const all = Store.Get("commands");
        return Array.isArray(all) ? all : [];
    }
    const find = (/** @type {string} */ id) => [...own(), ...BUILTIN].find((c) => c.id === id);
    const why = (/** @type {unknown} */ e) => (e instanceof Error ? e.message : String(e));

    function publish() {
        ctx.AddItems({
            id: "commands",
            items: [...own(), ...BUILTIN].map((c) => {
                const args = needs(c.prompt).args;
                return {
                    id: c.id,
                    title: c.name,
                    subtitle: "AI Command",
                    icon: { symbol: c.icon },
                    keywords: ["ai", ...(c.keywords || [])],
                    argument: args.length === 1 ? args[0].name : undefined,
                };
            }),
            run: (id, text) => start(id, text),
        });
    }

    // Asking.

    /** One question at a time while a model is switched, so two can't mix up the one to go back to. */
    let turn = Promise.resolve();

    /**
     * `ai.ask` takes no model, so a command with its own picks it, sends the question (which goes to
     * the model picked at that moment) and picks the user's again straight away.
     * @param {string} prompt @param {string} model
     * @returns {Promise<string>}
     */
    async function ask(prompt, model) {
        const send = () => BloodType.Run("ai.ask", { prompt, bare: true });
        if (!model) return read(await send());
        /** @type {Promise<any>} */
        let answer;
        const switched = turn.then(async () => {
            const { models } = await BloodType.Run("ai.models");
            const before = models.find((m) => m.picked);
            if (before && before.id === model) {
                answer = send();
                return;
            }
            await BloodType.Run("ai.model", { model });
            answer = send();
            await BloodType.Run("ai.model", { model: before && !before.default ? before.id : "default" });
        });
        turn = switched.catch(() => undefined);
        await switched;
        return read(await answer);
    }

    /** @param {{ text: string }} reply */
    function read(reply) {
        const text = reply.text.trim();
        if (!text) throw new Error("The model gave no answer.");
        return text;
    }

    /** The page the user looks at; Blood Type asks them first. @param {Record<string, string>} how */
    async function readPage(how) {
        const format = how.format === "html" || how.format === "text" ? how.format : "markdown";
        const page = await ctx.GetService("Browser").Content({ format, ...(how.selector ? { selector: how.selector } : {}) });
        return `${page.title}\n${page.url}\n\n${page.text}`;
    }

    /** Runs a command on what is selected, asking for what is missing. @param {string} id @param {string} [typed] @returns {Promise<Nav | undefined>} */
    async function start(id, typed) {
        const c = find(id);
        if (!c) return undefined;
        const need = needs(c.prompt);
        const texts = await gather(need.texts, { Clipboard, Selection, BloodType });
        if (need.page) {
            try { texts["browser-tab"] = await readPage(need.page); } catch (e) { Toast.Show({ style: "failure", title: "Couldn't Read the Page", message: why(e) }); return undefined; }
        }
        /** @type {Record<string, string>} */
        const args = need.args.length === 1 && typed ? { [need.args[0].name]: typed } : {};
        const values = { texts, args };
        const missing = (need.selection && !(texts.selection || "").trim()) || need.args.some((a) => !args[a.name]);
        return missing ? { push: "fill", props: { id, values } } : run(c, values);
    }

    /** @param {AiCommand} c @param {Values} values @returns {Promise<Nav | undefined>} */
    async function run(c, values) {
        if (c.output !== "paste") return { push: "answer", props: { id: c.id, values, key: nonce() } };
        HUD.Show(`${c.name}…`);
        try {
            await Paste.Text(await ask(build(c, values, nonce()), c.model));
        } catch (e) {
            HUD.Show(`${c.name} failed: ${why(e)}`);
        }
        return undefined;
    }

    // Views.

    /** Answers by the key of the view that asked, so drawing it again asks nothing. @type {Map<string, Promise<string>>} */
    const answers = new Map();

    /** @param {any} props @param {AiCommand} c */
    function answerFor(props, c) {
        let answer = answers.get(props.key);
        if (!answer) {
            answer = ask(build(c, props.values, nonce()), c.model);
            answers.set(props.key, answer);
            // Enough for a few steps back.
            if (answers.size > 8) answers.delete(answers.keys().next().value);
        }
        return answer;
    }

    ctx.AddView({
        id: "answer",
        title: "AI Command",
        hidden: true,
        async render(props) {
            const c = find(props.id);
            if (!c) return { kind: "detail", markdown: "This command was deleted." };
            try {
                const text = await answerFor(props, c);
                /** @type {ActionSpec} */
                const paste = { kind: "Paste", title: props.values.texts.selection ? "Replace Selection" : "Paste Answer", content: text };
                /** @type {ActionSpec} */
                const copy = { kind: "Copy", title: "Copy Answer", content: text, shortcut: "cmd+shift+c" };
                return {
                    kind: "detail",
                    title: c.name,
                    markdown: text,
                    actions: [paste, copy, { id: "chat", title: "Continue in Chat", shortcut: "cmd+j" }, { id: "again", title: "Ask Again", shortcut: "cmd+r" }],
                };
            } catch (e) {
                return {
                    kind: "detail",
                    title: c.name,
                    markdown: `### Quick AI Didn't Answer\n\n${why(e)}\n\nAI commands use Quick AI, which answers through a program on your computer: OpenCode, Claude Code, Codex or Antigravity. Install one and sign in there, or choose another.`,
                    actions: [{ kind: "Push", view: "program", title: "Choose AI Program" }, { id: "again", title: "Ask Again", shortcut: "cmd+r" }],
                };
            }
        },
        async onAction(action, _item, props) {
            if (action === "again") {
                answers.delete(props.key);
                return { reload: true };
            }
            const c = find(props.id);
            const answer = await answers.get(props.key);
            if (!c || !answer) return undefined;
            // Left typed in, not sent: a chat has tools, so the user sends it themselves.
            const prompt = `${build(c, props.values, nonce())}\n\nYou answered:\n\n${answer}\n\nMy next question: `;
            await BloodType.Run("ai.open", { prompt, ask: false });
            return undefined;
        },
    });

    /** What's wrong with a form's last submit, by field. @type {Record<string, string>} */
    let errors = {};

    ctx.AddView({
        id: "fill",
        title: "AI Command",
        hidden: true,
        render(props) {
            const c = find(props.id);
            const shown = errors;
            errors = {};
            if (!c) return { kind: "detail", markdown: "This command was deleted." };
            const need = needs(c.prompt);
            /** @type {FormField[]} */
            const fields = [];
            need.args.forEach((a, i) => {
                const value = props.values.args[a.name] || a.fallback;
                /** @type {FormField} */
                const field = a.options.length ? { id: `arg${i}`, title: a.name, type: "dropdown", options: a.options, value: value || a.options[0] } : { id: `arg${i}`, title: a.name, type: "text", value };
                fields.push({ ...field, error: shown[`arg${i}`] });
            });
            if (need.selection && !(props.values.texts.selection || "").trim()) fields.push({ id: "text", title: "Text", type: "textarea", placeholder: "Nothing was selected: type or paste the text here", error: shown.text });
            return { kind: "form", title: c.name, fields, actions: [{ id: "run", title: "Run Command" }] };
        },
        onSubmit(form, props) {
            const c = find(props.id);
            if (!c) return { pop: true };
            /** @type {Record<string, string>} */
            const args = {};
            needs(c.prompt).args.forEach((a, i) => {
                args[a.name] = String(form[`arg${i}`] || "").trim();
                if (!args[a.name]) errors[`arg${i}`] = `Give a value for ${a.name}`;
            });
            const texts = "text" in form ? { ...props.values.texts, selection: String(form.text || "") } : props.values.texts;
            if ("text" in form && !texts.selection.trim()) errors.text = "Give the text to work on";
            if (Object.keys(errors).length) return { reload: true };
            return run(c, { texts, args });
        },
    });

    ctx.AddView({
        id: "search",
        title: "Search AI Commands",
        icon: ICON,
        keywords: ["ai commands", "prompts", "presets"],
        render() {
            /** @param {AiCommand} c @param {boolean} mine @returns {ViewItem} */
            const row = (c, mine) => ({
                id: c.id,
                title: c.name,
                icon: { symbol: c.icon },
                keywords: c.keywords || [],
                accessories: c.output === "paste" ? [{ tag: "Replaces", color: "blue", tooltip: "Pastes the answer over the selection" }] : [],
                detail: about(c),
                actions: [
                    { id: "run", title: "Run Command" },
                    ...(mine ? [/** @type {ActionSpec} */ ({ id: "edit", title: "Edit Command", shortcut: "cmd+e" })] : []),
                    { id: "duplicate", title: "Duplicate Command", shortcut: "cmd+d" },
                    ...(mine ? [{ section: "", actions: [/** @type {ActionSpec} */ ({ id: "delete", title: "Delete Command", shortcut: "ctrl+x", style: "destructive" })] }] : []),
                ],
            });
            return {
                kind: "list",
                placeholder: "Search AI commands",
                sections: [
                    { title: "Yours", items: own().map((c) => row(c, true)) },
                    { title: "Built In", items: BUILTIN.map((c) => row(c, false)) },
                ].filter((s) => s.items.length),
                actions: [{ id: "new", title: "Create AI Command", shortcut: "cmd+n" }],
            };
        },
        async onAction(action, id) {
            if (action === "new") return { push: "edit", props: {} };
            const c = id ? find(id) : undefined;
            if (!c) return undefined;
            if (action === "run") return start(c.id);
            if (action === "edit") return { push: "edit", props: { id: c.id } };
            if (action === "duplicate") return { push: "edit", props: { from: c.id } };
            const go = await Alert.Confirm({ title: `Delete “${c.name}”?`, message: "Its hotkey and alias stop working.", primaryAction: { title: "Delete", style: "destructive" } });
            if (!go) return undefined;
            Store.Set("commands", own().filter((x) => x.id !== c.id));
            publish();
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "program",
        title: "Choose AI Program",
        subtitle: "Quick AI",
        icon: ICON,
        keywords: ["opencode", "claude code", "codex", "antigravity", "agy", "provider", "engine", "model"],
        async render() {
            const { engines } = await BloodType.Run("ai.engines");
            return {
                kind: "list",
                placeholder: "Search programs",
                header: { title: "What Answers for Quick AI", body: "Each uses your own sign-in to it. MCP servers and Blood Type's tools need OpenCode." },
                items: engines.map((e) => ({
                    id: e.id,
                    title: e.name,
                    icon: { symbol: e.picked ? "circle-check" : "circle", tint: e.picked ? "green" : "secondaryText" },
                    accessories: [{ text: [e.picked && "In use", !e.installed && "Not installed"].filter(Boolean).join(" · ") }],
                    actions: [!e.installed ? { kind: "Open", title: `Get ${e.name}`, target: SITES[e.id] } : e.picked ? { id: "ask", title: "Ask Quick AI" } : { id: "use", title: `Ask with ${e.name}` }],
                })),
            };
        },
        async onAction(action, id) {
            if (action === "use" && id) await BloodType.Run("ai.engine", { engine: /** @type {BloodType.AiEngine} */ (id) });
            else if (action === "ask") return void (await BloodType.Run("ai.open"));
            return { reload: true };
        },
    });

    /** @param {AiCommand} c */
    function about(c) {
        const parts = [`### ${c.name}`, c.prompt.replace(/\{[^}]+\}/g, "`$&`")];
        if (c.instructions) parts.push(`**Instructions**\n\n${c.instructions}`);
        parts.push(`${OUTPUTS[c.output]} · ${c.model || DEFAULT_MODEL}`);
        return parts.join("\n\n");
    }

    ctx.AddView({
        id: "edit",
        title: "Create AI Command",
        icon: { symbol: "plus" },
        keywords: ["new ai command", "prompt", "preset"],
        // `props.id` edits that command, `props.from` starts from a copy of one.
        async render(props) {
            const { id, from } = props || {};
            const c = find(id || from);
            const shown = errors;
            errors = {};
            // Without a program that answers there is no list; the command can still be saved.
            const models = await BloodType.Run("ai.models").then((r) => r.models.map((m) => m.id), () => []);
            if (c && c.model && !models.includes(c.model)) models.unshift(c.model);
            return {
                kind: "form",
                title: id && c ? `Edit “${c.name}”` : "Create AI Command",
                drafts: !c,
                fields: [
                    { id: "name", title: "Name", type: "text", value: c ? (id ? c.name : `${c.name} Copy`) : "", error: shown.name },
                    { id: "prompt", title: "Prompt", type: "textarea", placeholder: "Reply to this message: {selection}", value: c ? c.prompt : "", error: shown.prompt, info: "{selection} · {clipboard} · {browser-tab} · {argument name=\"Tone\" options=\"Warm, Formal\"}" },
                    { id: "instructions", title: "Instructions", type: "textarea", placeholder: "Who the model is and the rules it keeps (optional)", value: c ? c.instructions : "" },
                    { id: "output", title: "Answer", type: "dropdown", options: Object.values(OUTPUTS), value: OUTPUTS[c ? c.output : "show"] },
                    { id: "model", title: "Model", type: "dropdown", options: [DEFAULT_MODEL, ...models], value: (c && c.model) || DEFAULT_MODEL },
                ],
                actions: [{ id: "save", title: id ? "Save Command" : "Create Command" }],
            };
        },
        onSubmit(form, props) {
            const { id, from } = props || {};
            const base = find(id || from);
            const name = String(form.name || "").trim();
            const prompt = String(form.prompt || "").trim();
            if (!name) errors.name = "A command needs a name";
            if (!prompt) errors.prompt = "A command needs a prompt";
            if (Object.keys(errors).length) return { reload: true };
            /** @type {AiCommand} */
            const c = {
                id: id || `own-${Date.now().toString(36)}`,
                name,
                prompt,
                icon: base ? base.icon : "sparkles",
                instructions: String(form.instructions || "").trim(),
                output: form.output === OUTPUTS.paste ? "paste" : "show",
                model: form.model === DEFAULT_MODEL ? "" : String(form.model || ""),
            };
            const all = own();
            const at = all.findIndex((x) => x.id === c.id);
            if (at < 0) all.push(c);
            else all[at] = c;
            Store.Set("commands", all);
            publish();
            Toast.Show(`Saved “${name}”`);
            return { pop: true };
        },
    });

    publish();
});
