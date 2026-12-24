// Dictation: one command starts recording, the same command stops, writes down what was said with a
// Whisper on this computer and pastes it at the cursor, or makes a note or a question of it. No audio leaves the computer, and each
// recording is deleted once it is written down, or when that fails.

const plugin = require("@bloodtype/plugin");
const r = require("./recorder");
const s = require("./styles");

const ICON = { symbol: "mic" };
const KEEP = 10;

module.exports = plugin.defineLauncher((ctx) => {
    const Environment = ctx.GetService("Environment");
    const Process = ctx.GetService("Process");
    const Store = ctx.GetService("Store");
    const Preferences = ctx.GetService("Preferences");
    const Paste = ctx.GetService("Paste");
    const Clipboard = ctx.GetService("Clipboard");
    const Notify = ctx.GetService("Notify");
    const BloodType = ctx.GetService("BloodType");
    const HUD = ctx.GetService("HUD");
    const Toast = ctx.GetService("Toast");
    const Alert = ctx.GetService("Alert");
    const Apps = ctx.GetService("Apps");

    ctx.AddPreference({ id: "language", title: "Language", type: "dropdown", options: Object.keys(r.LANGUAGES), default: "Detect Language", description: "What you speak. Naming it is faster and surer than detecting it." });
    ctx.AddPreference({ id: "model", title: "Model file", type: "text", default: "", description: "A whisper.cpp model (ggml-….bin). Empty uses the one Set Up Dictation downloaded." });
    ctx.AddPreference({ id: "minutes", title: "Stop after", type: "dropdown", options: ["2 minutes", "5 minutes", "10 minutes", "20 minutes"], default: "5 minutes", description: "Recording ends by itself then." });
    ctx.AddPreference({ id: "clean", title: "Clean up with Quick AI", type: "checkbox", default: false, description: "Sends the text (never the audio), your vocabulary and the name of the app you dictate into to Quick AI's model, which rewrites it in the style from Dictation Styles. Off, nothing is sent." });
    ctx.AddPreference({ id: "auto", title: "Style by app", type: "checkbox", default: true, description: "With the clean-up on, a style made for the app you dictate into goes before the default one." });
    ctx.AddPreference({ id: "always", title: "Instructions", type: "text", default: "", description: "With the clean-up on, added to every style, such as “British spelling, numbers as digits”." });
    ctx.AddPreference({ id: "enter", title: "Press Return", type: "checkbox", default: false, description: "Presses Return after the text is pasted, which sends it in most chat apps." });
    ctx.AddPreference({ id: "keep", title: "Keep transcripts", type: "checkbox", default: true, description: `Remembers the last ${KEEP} for Dictation History.` });

    const { platform, supportPath } = Environment.Get();
    const audio = `${supportPath}/audio`;
    const models = `${supportPath}/models`;
    const why = (/** @type {unknown} */ e) => (e instanceof Error ? e.message : String(e));

    /** @param {string} script @param {string[]} args @param {number} [timeout] */
    const sh = (script, args, timeout) => Process.Run(r.SHELL, ["-c", script, "sh", ...args], { timeout: timeout || 30 });

    /** What is on this computer, and which of it Dictation uses. */
    async function look() {
        const [found, listed, own] = await Promise.all([
            sh(r.FIND, [...r.RECORDERS[platform], ...r.TRANSCRIBERS]),
            sh(r.LIST, [models]),
            sh(r.LOCATE, [String(Preferences.Get("model") || "")]),
        ]);
        const tools = found.stdout.split("\n");
        const files = listed.stdout.split("\n");
        const picked = [r.MODELS.find((m) => m.file === Store.Get("model")), ...r.MODELS].find((m) => m && files.includes(m.file));
        return {
            recorder: r.RECORDERS[platform].find((t) => tools.includes(t)),
            transcriber: r.TRANSCRIBERS.find((t) => tools.includes(t)),
            files,
            picked: picked && picked.file,
            model: own.stdout || (picked ? `${models}/${picked.file}` : ""),
            wrongPath: !!Preferences.Get("model") && !own.stdout,
        };
    }
    /** @param {Awaited<ReturnType<typeof look>>} on */
    const ready = (on) => !!on.recorder && !!on.transcriber && (on.transcriber !== "whisper-cli" || !!on.model) && !on.wrongPath;

    /** The limit task looks again at when the recording ends. */
    const watch = () => BloodType.Run("tasks.run", { id: `${ctx.id}.limit` });

    /** @returns {Promise<Nav | undefined>} */
    async function start() {
        const on = await look();
        if (!ready(on)) return { push: "setup" };
        const seconds = 60 * (parseInt(String(Preferences.Get("minutes")), 10) || 5);
        const ran = await sh(r.START, [audio, ...r.record(on.recorder, `${audio}/recording.wav`, seconds)]);
        if (ran.status !== 0) throw new Error(ran.stderr.trim() || "The recorder didn't start.");
        Store.Set("until", Date.now() + seconds * 1000);
        await watch();
        HUD.Show("Listening… Run Dictation again to stop");
        return undefined;
    }

    /** @returns {string[]} */
    const vocabulary = () => Store.Get("words") || [];
    /** @returns {import("./styles").Style[]} The styles the user made or changed. */
    const own = () => Store.Get("styles") || [];
    const standard = () => String(Store.Get("style") || "light");

    /**
     * Ends the recording and gives what was said, "" for nothing. The audio is gone afterwards, whatever happened.
     * @param {(text: string) => Promise<string> | string} [tidy] what is done with the words before they are used
     */
    async function finish(tidy = (text) => text) {
        Store.Delete("until");
        const take = `${audio}-${Date.now()}`;
        const file = `${take}/take.wav`;
        try {
            const made = await sh('umask 077; mkdir -p "$1"', [take]);
            if (made.status !== 0) throw new Error(made.stderr.trim());
            const stopped = await sh(r.STOP, [audio, file]);
            if (stopped.status !== 0) throw new Error("Nothing was recorded.");
            const on = await look();
            if (!ready(on)) throw new Error("Whisper or its model is missing. Open Set Up Dictation.");
            const language = r.LANGUAGES[String(Preferences.Get("language"))] || "auto";
            const { program, args } = r.transcribe(on.transcriber, file, take, language, on.model, s.hint(vocabulary()));
            const ran = await Process.Run(program, args, { timeout: 600 });
            if (ran.status !== 0) throw new Error(ran.stderr.trim().split("\n").pop() || "Whisper failed.");
            const text = r.spoken(ran.stdout);
            return text ? await tidy(text) : "";
        } finally {
            await sh(r.REMOVE, [take]);
        }
    }

    /** The transcript for the app it is typed into. @param {string} text */
    const forApp = async (text) => (Preferences.Get("clean") === true ? clean(text, await Apps.Frontmost().catch(() => undefined)) : text);

    /** The transcript in its style, by Quick AI; as it was when that fails. @param {string} text @param {RunningApp} [app] */
    async function clean(text, app) {
        if (Preferences.Get("clean") !== true) return text;
        const style = s.pick(s.all(own()), Preferences.Get("auto") === false ? undefined : app, standard());
        if (!style.prompt) return text;
        const tag = `transcript-${Math.floor(Math.random() * 0xffffffff).toString(16)}`;
        const prompt = s.prompt({ text, tag, style, words: vocabulary(), always: String(Preferences.Get("always") || "").trim(), app: app && app.name });
        try {
            const reply = await BloodType.Run("ai.ask", { prompt, bare: true });
            return reply.text.trim() || text;
        } catch {
            return text;
        }
    }

    /** @returns {{ at: number, text: string }[]} */
    const history = () => Store.Get("history") || [];
    /** @param {string} text */
    function remember(text) {
        if (Preferences.Get("keep") !== false) Store.Set("history", [{ at: Date.now(), text }, ...history()].slice(0, KEEP));
    }

    /** A second press while the recorder starts or ends does nothing. */
    let busy = false;

    /** @param {() => Promise<Nav | undefined>} work */
    async function once(work) {
        if (busy) return undefined;
        busy = true;
        try {
            return await work();
        } catch (e) {
            HUD.Show(`Dictation failed: ${why(e)}`);
            return undefined;
        } finally {
            busy = false;
        }
    }

    /**
     * What a dictation command does: starts listening, or stops and hands the words to `use`. The one
     * that stops says where they go.
     * @param {(text: string) => Promise<string> | string} tidy @param {(text: string) => Promise<unknown>} use
     */
    const dictate = (tidy, use) => () => once(async () => {
        if (!Store.Get("until")) return start();
        HUD.Show("Writing it down…");
        const text = await finish(tidy);
        if (!text) {
            HUD.Show("Heard nothing");
            return undefined;
        }
        remember(text);
        await use(text);
        return undefined;
    });

    /** @param {BloodType.Reply} reply */
    function sound(reply) {
        if (reply.reply === "error") throw new Error(reply.message);
    }

    ctx.AddCommand({
        id: "dictate",
        title: "Dictation",
        subtitle: "Start or Stop",
        icon: ICON,
        keywords: ["dictate", "speech to text", "voice", "transcribe", "whisper"],
        run: dictate(forApp, (text) => Paste.Text(text, { enter: Preferences.Get("enter") === true })),
    });

    ctx.AddCommand({
        id: "note",
        title: "Dictate to Note",
        subtitle: "Start or Stop",
        icon: { symbol: "notebook-pen" },
        keywords: ["voice memo", "speech", "new note"],
        run: dictate((text) => clean(text), async (text) => {
            sound(await BloodType.Run("notes.new", { text }));
            HUD.Show("Saved as a note");
        }),
    });

    // The words as they were said: Quick AI's model reads them itself.
    ctx.AddCommand({
        id: "ask",
        title: "Dictate to Quick AI",
        subtitle: "Start or Stop",
        icon: { symbol: "message-circle-question-mark" },
        keywords: ["voice", "ask ai", "speech", "prompt"],
        run: dictate((text) => text, async (text) => sound(await BloodType.Run("ai.open", { prompt: text, ask: true }))),
    });

    ctx.AddCommand({
        id: "cancel",
        title: "Cancel Dictation",
        icon: { symbol: "mic-off" },
        keywords: ["stop recording"],
        run: () => once(async () => {
            const was = Store.Get("until");
            Store.Delete("until");
            await sh(`${r.STOP}\nrm -rf "$1"`, [audio, `${audio}/gone.wav`]);
            HUD.Show(was ? "Recording deleted" : "Nothing was recording");
            return undefined;
        }),
    });

    // The recorder ends by itself at the limit; this writes it down. Nothing is pasted then, as the
    // cursor may be anywhere by now. On start it also clears audio a crash left behind.
    ctx.AddBackgroundTask({
        id: "limit",
        on: "start",
        async run(event) {
            const until = Store.Get("until");
            if (!until) {
                if (event.on === "start") await sh(`${r.SWEEP}; rm -rf "$1"-*`, [audio]);
                return { next: null };
            }
            if (Date.now() < until) return { next: until + 2000 };
            // Not awaited: Whisper may take longer than the minute a task gets.
            void once(async () => {
                const text = await finish(clean);
                if (text) {
                    remember(text);
                    await Clipboard.WriteText(text);
                }
                await Notify.Show("Dictation stopped at its limit", text ? "What you said is on the clipboard." : "Nothing was heard.").catch(() => undefined);
                return undefined;
            });
            return { next: null };
        },
    });

    ctx.AddView({
        id: "history",
        title: "Dictation History",
        icon: { symbol: "history" },
        keywords: ["transcripts"],
        render() {
            return {
                kind: "list",
                placeholder: "Search transcripts",
                items: history().map((h) => ({
                    id: String(h.at),
                    title: h.text.slice(0, 80),
                    keywords: [h.text],
                    icon: ICON,
                    accessories: [{ date: h.at }],
                    detail: h.text,
                    actions: [
                        { kind: "Paste", title: "Paste Transcript", content: h.text },
                        { kind: "Copy", title: "Copy Transcript", content: h.text, shortcut: "cmd+shift+c" },
                        { id: "delete", title: "Delete Transcript", shortcut: "ctrl+x", style: "destructive" },
                        { id: "clear", title: "Delete All Transcripts", style: "destructive" },
                    ],
                })),
                emptyView: { icon: ICON, title: "No Transcripts", description: Preferences.Get("keep") === false ? "Keeping them is off in Settings → Extensions → Dictation." : `The last ${KEEP} things you dictate show here.` },
            };
        },
        async onAction(action, id) {
            if (action === "delete") Store.Set("history", history().filter((h) => String(h.at) !== id));
            else if (await Alert.Confirm({ title: "Delete all transcripts?", primaryAction: { title: "Delete All", style: "destructive" } })) Store.Delete("history");
            return { reload: true };
        },
    });

    ctx.AddCommand({
        id: "word",
        title: "Add Word to Vocabulary",
        subtitle: "Dictation",
        icon: { symbol: "book-plus" },
        keywords: ["dictation", "name", "spelling", "term"],
        arguments: [{ name: "word", placeholder: "Word or Name", required: true }],
        run(props) {
            HUD.Show(keepWord(props.arguments.word) || "Added to the vocabulary");
            return undefined;
        },
    });

    /** Adds to the vocabulary; why not, if it can't. @param {unknown} text */
    function keepWord(text) {
        const { words, why: no } = s.add(vocabulary(), text);
        if (!no) Store.Set("words", words);
        return no;
    }

    ctx.AddView({
        id: "vocabulary",
        title: "Dictation Vocabulary",
        icon: { symbol: "book-a" },
        keywords: ["words", "names", "spelling", "terms"],
        render() {
            const words = vocabulary();
            /** @type {ActionSpec[]} */
            const add = [{ id: "new", title: "Add Words…", icon: { symbol: "plus" }, shortcut: "cmd+n" }];
            return {
                kind: "list",
                placeholder: "Search words",
                items: words.map((w) => ({ id: w, title: w, icon: { symbol: "whole-word" }, actions: [{ kind: "Copy", title: "Copy Word", content: w }, { id: "delete", title: "Remove Word", shortcut: "ctrl+x", style: "destructive" }] })),
                actions: add,
                emptyView: { icon: { symbol: "book-a" }, title: "No Words Yet", description: "Names and terms Whisper should know how to spell.", actions: add },
            };
        },
        onAction(action, id) {
            if (action === "new") return { push: "words" };
            if (action === "delete") Store.Set("words", vocabulary().filter((w) => w !== id));
            return { reload: true };
        },
    });

    let wrong = "";

    ctx.AddView({
        id: "words",
        title: "Add Words",
        hidden: true,
        render() {
            const error = wrong || undefined;
            wrong = "";
            return {
                kind: "form",
                title: "Add Words",
                fields: [{ id: "words", title: "Words", type: "textarea", placeholder: "Siobhán, Kubernetes, Blood Type", error, info: `One a line, or with commas. ${s.MOST_WORDS - vocabulary().length} more fit.` }],
                actions: [{ id: "save", title: "Add Words" }],
            };
        },
        onSubmit(values) {
            wrong = keepWord(values.words) || "";
            return wrong ? { reload: true } : { pop: true, reload: true };
        },
    });

    ctx.AddView({
        id: "styles",
        title: "Dictation Styles",
        icon: { symbol: "pen-line" },
        keywords: ["dictation", "clean up", "tone", "email", "message", "rewrite", "transcribe"],
        render() {
            const mine = own();
            const on = Preferences.Get("clean") === true;
            /** @param {import("./styles").Style} x @returns {ViewItem} */
            const row = (x) => {
                const made = !s.ready(x.id);
                /** @type {ActionSpec[]} */
                const actions = [{ id: "use", title: "Use by Default" }, { id: "edit", title: "Edit Style", shortcut: "cmd+e" }, { id: "new", title: "Create Style", shortcut: "cmd+n" }];
                if (made) actions.push({ id: "delete", title: "Delete Style", shortcut: "ctrl+x", style: "destructive" });
                else if (mine.some((o) => o.id === x.id)) actions.push({ id: "delete", title: "Reset Style" });
                return {
                    id: x.id,
                    title: x.name,
                    subtitle: x.prompt || "Only what Whisper heard",
                    icon: { symbol: x.symbol },
                    accessories: [...(x.apps.length ? [{ text: `${x.apps.length} ${x.apps.length === 1 ? "app" : "apps"}`, tooltip: x.apps.join(", ") }] : []), ...(x.id === standard() ? [{ tag: "Default" }] : [])],
                    actions,
                };
            };
            return {
                kind: "list",
                placeholder: "Search styles",
                header: on ? undefined : { title: "The Clean-Up Is Off", body: "Every dictation is just transcribed. Turn on **Clean up with Quick AI** in Settings → Extensions → Dictation to use styles." },
                items: s.all(mine).map(row),
            };
        },
        async onAction(action, id) {
            const x = s.all(own()).find((o) => o.id === id);
            if (action === "new") return { push: "style" };
            if (!x) return undefined;
            if (action === "edit") return { push: "style", props: { id } };
            if (action === "use") Store.Set("style", x.id);
            if (action === "delete") {
                if (!s.ready(x.id) && !(await Alert.Confirm({ title: `Delete the style “${x.name}”?`, primaryAction: { title: "Delete", style: "destructive" } }))) return undefined;
                Store.Set("styles", own().filter((o) => o.id !== x.id));
                if (!s.ready(x.id) && standard() === x.id) Store.Delete("style");
            }
            return { reload: true };
        },
    });

    /** @type {{ name?: string, prompt?: string }} */
    let missing = {};

    ctx.AddView({
        id: "style",
        title: "Dictation Style",
        hidden: true,
        async render(props) {
            const x = s.all(own()).find((o) => o.id === (props && props.id));
            const error = missing;
            missing = {};
            const running = await Apps.Running().catch(() => []);
            const plain = !!x && x.id === "none";
            return {
                kind: "form",
                title: x ? `Edit “${x.name}”` : "Create Style",
                fields: [
                    { id: "name", title: "Name", type: "text", placeholder: "Code Comments", value: x ? x.name : "", error: error.name },
                    ...(plain ? [] : [{ id: "prompt", title: "Instructions", type: /** @type {const} */ ("textarea"), placeholder: "Write it as a code comment: one line, no full stop.", value: x ? x.prompt : "", error: error.prompt, info: "What the clean-up does with your words: the kind of text, its voice, punctuation." }]),
                    { id: "apps", title: "Apps", type: "text", placeholder: "Optional, like Xcode, Zed", value: x ? x.apps.join(", ") : "", info: running.length ? `Used when you dictate into one of these. Open now: ${running.slice(0, 8).map((a) => a.name).join(", ")}` : "Used when you dictate into one of these." },
                ],
                actions: [{ id: "save", title: x ? "Save Style" : "Create Style" }],
            };
        },
        onSubmit(values, props) {
            const was = s.all(own()).find((o) => o.id === (props && props.id));
            const name = String(values.name || "").trim();
            const told = String(values.prompt || "").trim();
            if (!name) missing.name = "A style needs a name";
            if (!told && !(was && was.id === "none")) missing.prompt = "Say what the clean-up should do";
            if (missing.name || missing.prompt) return { reload: true };
            const style = { id: was ? was.id : `own-${Date.now()}`, name, symbol: was ? was.symbol : "pen-line", prompt: told, apps: s.list(values.apps) };
            const kept = own();
            Store.Set("styles", kept.some((o) => o.id === style.id) ? kept.map((o) => (o.id === style.id ? style : o)) : [...kept, style]);
            return { pop: true, reload: true };
        },
    });

    const mb = (/** @type {number} */ bytes) => `${Math.round(bytes / 1e6)} MB`;

    ctx.AddView({
        id: "setup",
        title: "Set Up Dictation",
        icon: { symbol: "mic-vocal" },
        keywords: ["dictation settings", "whisper model"],
        async render() {
            const on = await look();
            const mac = platform === "macos";
            /** @param {boolean} ok @returns {Image} */
            const mark = (ok) => ({ symbol: ok ? "circle-check" : "circle-alert", tint: ok ? "green" : "orange" });
            /** @param {string} command @returns {ActionSpec[]} */
            const install = (command) => [{ kind: "Copy", title: "Copy Install Command", content: command }, { id: "again", title: "Look Again", shortcut: "cmd+r" }];
            const recorder = mac ? "brew install ffmpeg" : "sudo dnf install pipewire-utils";
            const whisper = "brew install whisper-cpp";
            const needsModel = !on.transcriber || on.transcriber === "whisper-cli";
            /** @type {ViewItem[]} */
            const tools = [
                { id: "recorder", title: "Recorder", subtitle: on.recorder || recorder, icon: mark(!!on.recorder), actions: install(recorder) },
                { id: "whisper", title: "Whisper", subtitle: on.transcriber || whisper, icon: mark(!!on.transcriber), actions: install(whisper), tooltip: "whisper-cli (whisper.cpp), mlx_whisper or whisper" },
            ];
            if (on.wrongPath) tools.push({ id: "path", title: "Model File", subtitle: "The path in Settings leads nowhere", icon: mark(false), actions: [{ id: "again", title: "Look Again" }] });
            return {
                kind: "list",
                placeholder: "Search",
                header: {
                    title: ready(on) ? "Dictation Is Ready" : "Dictation Needs Setting Up",
                    body: ready(on) ? "Run **Dictation** to speak and again to stop. Give it a hotkey with ⌘K." : "It records and writes down your words on this computer.",
                    caption: mac ? "macOS asks once whether Blood Type may use the microphone." : undefined,
                },
                sections: [
                    { title: "Programs", items: tools },
                    {
                        title: needsModel ? "Models" : "Models for whisper-cli",
                        subtitle: needsModel ? "One is enough" : `Not needed: ${on.transcriber} fetches its own the first time`,
                        items: r.MODELS.map((m) => {
                            const here = on.files.includes(m.file);
                            const used = here && on.model.endsWith(`/${m.file}`);
                            return {
                                id: m.file,
                                title: m.title,
                                subtitle: m.note,
                                icon: here ? mark(true) : { symbol: "download" },
                                accessories: [...(used ? [{ tag: "In Use", color: "green" }] : []), { text: mb(m.size) }],
                                actions: here
                                    ? [{ id: "use", title: "Use Model" }, { id: "remove", title: "Delete Model", shortcut: "ctrl+x", style: /** @type {"destructive"} */ ("destructive") }]
                                    : [{ id: "download", title: "Download Model" }],
                            };
                        }),
                    },
                ],
            };
        },
        async onAction(action, id) {
            const m = r.MODELS.find((x) => x.file === id);
            if (!m) return { reload: true };
            if (action === "use") Store.Set("model", m.file);
            else if (action === "remove") {
                if (await Alert.Confirm({ title: `Delete the ${m.title} model?`, message: `Frees ${mb(m.size)}.`, primaryAction: { title: "Delete", style: "destructive" } })) await sh(r.REMOVE, [`${models}/${m.file}`]);
            } else if (action === "download") {
                const go = await Alert.Confirm({ title: `Download ${mb(m.size)}?`, message: `The ${m.title} model of whisper.cpp, from huggingface.co.`, primaryAction: { title: "Download" } });
                if (!go) return undefined;
                Toast.Show({ id: "download", style: "animated", title: `Downloading ${m.title}, ${mb(m.size)}…` });
                const failed = await sh(r.DOWNLOAD, [r.modelUrl(m.file), models, m.file, String(m.size), m.sha], 600).then((ran) => (ran.status === 0 ? "" : ran.stderr.trim() || "It stopped."), why);
                if (failed) {
                    Toast.Show({ id: "download", style: "failure", title: "Not finished", message: `${failed} Download again to go on.` });
                    return undefined;
                }
                Store.Set("model", m.file);
                Toast.Show({ id: "download", style: "success", title: `${m.title} is ready` });
            }
            return { reload: true };
        },
    });
});
