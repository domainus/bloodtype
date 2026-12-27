// Clipboard History: keeps what you copy (text with its formatting, links, colours, pictures, files)
// and lets you search, preview, name, pin and paste it back as what it was. The host's clipboard watcher calls the background
// task with each new copy; password managers' copies (nspasteboard.org's ConcealedType) and the
// host's own momentary writes (text expansion) never arrive.
//
// Behaviour follows Raycast's Clipboard History (pins on top, newest first, a size limit,
// Enter pastes). The list is data the host filters: no JS per keystroke.

const plugin = require("@bloodtype/plugin");
const fmt = require("./format");
const { copied, add, trim, keptFiles, without, isDisabled, bytesOf, ageOf } = require("./history");
const { output, htmlFile } = require("./output");
const forms = require("./forms");
const sequence = require("./sequence");

/** What "Delete Entries" offers, in minutes. */
const SPANS = [{ title: "Last 5 Minutes", value: "5" }, { title: "Last 15 Minutes", value: "15" }, { title: "Last 30 Minutes", value: "30" }, { title: "Last Hour", value: "60" }, { title: "Last 24 Hours", value: "1440" }];
/** @type {Record<string, number>} */
const TIMEOUTS = { "30 Seconds": 30e3, "1 Minute": 60e3, "3 Minutes": 180e3 };

/** @typedef {import("./history").Entry} Entry */

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Toast = ctx.GetService("Toast");
    const Preferences = ctx.GetService("Preferences");
    const Clipboard = ctx.GetService("Clipboard");
    const Images = ctx.GetService("Images");
    const HUD = ctx.GetService("HUD");
    const give = output(ctx);

    ctx.AddPreference({
        id: "keep",
        title: "Keep",
        type: "dropdown",
        description: "How many unpinned entries to keep. Pinned ones are always kept.",
        // Measured with 2000 long texts: 8 ms to save a copy, 0.12 s to build the list. More would show.
        options: ["50", "100", "200", "500", "1000", "2000"],
        default: "200",
    });
    ctx.AddPreference({
        id: "age",
        title: "Keep For",
        type: "dropdown",
        description: "Older unpinned entries are deleted.",
        options: ["Forever", "1 Day", "1 Week", "1 Month", "3 Months", "6 Months", "1 Year"],
        default: "Forever",
    });
    ctx.AddPreference({
        id: "plain",
        title: "Prefer pasting as plain text",
        type: "checkbox",
        description: "Text pastes without its formatting; Paste as… still offers it.",
        default: false,
    });
    ctx.AddPreference({
        id: "timeout",
        title: "Paste Sequentially Starts Over After",
        type: "dropdown",
        description: "How long it waits for the next paste. A new copy starts over too.",
        options: Object.keys(TIMEOUTS),
        default: "1 Minute",
    });
    ctx.AddPreference({
        id: "line",
        title: "Paste Sequentially adds a line break after text",
        type: "checkbox",
        default: true,
    });
    ctx.AddPreference({
        id: "pictures",
        title: "Space for Pictures",
        type: "dropdown",
        description: "The oldest unpinned pictures go when the rest take more. Off keeps no pictures.",
        options: ["Off", "50 MB", "100 MB", "250 MB", "500 MB", "1 GB"],
        default: "250 MB",
    });
    ctx.AddPreference({
        id: "read",
        title: "Find pictures by the text in them",
        type: "checkbox",
        description: "Read on this computer. On Linux it needs tesseract.",
        default: true,
    });
    ctx.AddPreference({
        id: "disabled",
        title: "Disabled Applications",
        type: "text",
        description: "Apps whose copies aren't kept, separated by commas: Terminal, Notes",
        default: "",
    });

    /** @returns {Entry[]} */
    function load() {
        const e = Store.Get("entries");
        return Array.isArray(e) ? e : [];
    }

    /** Saves the entries that stay, and deletes the files of those that don't.
     * @param {Entry[]} entries @param {string[]} [unused] files no entry took */
    async function save(entries, unused = []) {
        const had = keptFiles(load());
        const age = ageOf(Preferences.Get("age"));
        const kept = trim(entries, Number(Preferences.Get("keep")) || 200, bytesOf(Preferences.Get("pictures")), age ? Date.now() - age : 0);
        Store.Set("entries", kept);
        const used = new Set(keptFiles(kept));
        const drop = [...had, ...keptFiles(entries), ...unused].filter((p) => !used.has(p));
        if (drop.length) await Clipboard.KeepImages([...used], drop);
    }

    /** Where Paste Sequentially is. @type {import("./sequence").State} */
    let pasting = sequence.IDLE;
    const timeout = () => TIMEOUTS[String(Preferences.Get("timeout"))] || TIMEOUTS["1 Minute"];
    const usual = () => (Preferences.Get("plain") === true ? "plain" : "rich");
    /** @param {Entry} e */
    const called = (e) => e.name || (e.files ? fmt.filesTitle(e.files) : e.image && !e.text ? "Image" : fmt.title(e.text));
    /** The same, short enough for a HUD. @param {Entry} e */
    const short = (e) => { const t = called(e); return `“${t.length > 32 ? `${t.slice(0, 31)}…` : t}”`; };

    ctx.AddBackgroundTask({
        id: "capture",
        on: ["start", { clipboard: "all" }],
        async run(event) {
            // What was saved while Blood Type stopped halfway belongs to no entry.
            if (event.on === "start") return Clipboard.KeepImages(keptFiles(load()));
            const what = copied(event);
            const unused = event.rich && !(what && what.rich) ? event.rich.files : [];
            if (!what) return unused.length ? save(load(), unused) : undefined;
            if (isDisabled(String(Preferences.Get("disabled") || ""), event.name)) return save(load(), [...unused, ...keptFiles([what])]);
            const entries = load();
            const now = Date.now();
            // What Paste Sequentially put on the clipboard is no new copy.
            if (sequence.isEcho(pasting, what, entries, now)) return save(entries, [...unused, ...keptFiles([what])]);
            pasting = sequence.step(pasting, { kind: "copied", what }, entries, now, timeout()).state;
            return save(add(entries, what, event.name, now), unused);
        },
    });

    ctx.AddBackgroundTask({
        id: "forget",
        on: ["start", { every: "1h" }, "preferences"],
        run: () => (ageOf(Preferences.Get("age")) ? save(load()) : undefined),
    });

    ctx.AddCommand({
        id: "paste-next",
        title: "Paste Sequentially",
        subtitle: "Clipboard History",
        icon: { symbol: "clipboard-paste" },
        keywords: ["clipboard", "paste next", "paste in order", "sequence", "queue"],
        async run() {
            const before = pasting;
            const entries = load();
            const now = Date.now();
            const { state, paste } = sequence.step(pasting, { kind: "run" }, entries, now, timeout());
            // Taken before the paste is done, so a second press meanwhile takes the next one.
            pasting = state;
            if (!paste) return HUD.Show(entries.length ? "No more copies · Run it again to start over" : "Nothing copied yet");
            try {
                if ((await give.paste(paste, usual(), Preferences.Get("line") !== false)) === false) {
                    // Only copied, and the host said so: the same one is next.
                    if (pasting === state) pasting = before;
                    return undefined;
                }
            } catch (why) {
                if (pasting === state) pasting = before;
                return HUD.Show(`Couldn't paste ${short(paste)}: ${why}`);
            }
            const after = sequence.next(state, entries, now, timeout());
            return HUD.Show(`Pasted ${short(paste)} · ${after ? `Next: ${short(after)}` : "That was the last one"}`);
        },
    });

    ctx.AddCommand({
        id: "reset-sequence",
        title: "Reset Paste Sequence",
        subtitle: "Clipboard History",
        icon: { symbol: "rotate-ccw" },
        keywords: ["clipboard", "paste sequentially", "start over"],
        run() {
            pasting = sequence.step(pasting, { kind: "reset" }, [], Date.now(), 0).state;
            HUD.Show("Paste sequence reset");
        },
    });

    /** Deletes the last `minutes`' entries, and says how many. @param {string} minutes */
    async function forget(minutes) {
        const entries = load();
        const kept = without(entries, Number(minutes) * 60e3, Date.now());
        await save(kept);
        const n = entries.length - kept.length;
        return n ? `Deleted ${n} ${n === 1 ? "entry" : "entries"}` : "Nothing to delete";
    }

    ctx.AddCommand({
        id: "delete-recent",
        title: "Delete Clipboard Entries",
        subtitle: "Clipboard History",
        icon: { symbol: "trash-2" },
        keywords: ["clear", "forget", "privacy"],
        arguments: [{ name: "from", placeholder: "From", type: "dropdown", required: true, data: SPANS }],
        async run(props) {
            const span = SPANS.find((s) => s.value === props.arguments.from) || SPANS[0];
            HUD.Show(await forget(span.value));
        },
    });

    forms(ctx, load, save);

    // On its own, because reading can take a while and copies must not wait for it: copies made
    // meanwhile run it once more.
    ctx.AddBackgroundTask({
        id: "read-pictures",
        on: ["start", { clipboard: "all" }],
        async run() {
            const until = Date.now() + 25000;
            while (Preferences.Get("read") !== false && Date.now() < until) {
                const next = load().find((e) => e.image && !e.read);
                if (!next) return undefined;
                let text = "";
                try {
                    text = await Images.Text(next.image.path);
                } catch (e) {
                    // Once it is installed, the pictures are read after all.
                    if (String(e).includes("tesseract")) return undefined;
                }
                // The history may have changed while it was read.
                const entries = load();
                const entry = entries.find((e) => e.id === next.id);
                if (entry) Object.assign(entry, { text: text.trim().slice(0, 20000), read: true });
                Store.Set("entries", entries);
            }
            return undefined;
        },
    });

    /** @param {Entry} e @param {string} kind @returns {(ActionSpec | ActionSection)[]} */
    function actions(e, kind) {
        /** @type {ActionSpec[]} */
        const entry = [
            { id: "pin", title: e.pinned ? "Unpin" : "Pin", shortcut: "cmd+shift+p" },
            { kind: "Push", view: "rename", props: { id: e.id }, title: "Rename…", shortcut: "cmd+e" },
        ];
        /** @type {ActionSpec[]} */
        const first = [];
        if (kind === "image" || kind === "file") {
            const path = e.image ? e.image.path : e.files[0];
            const one = e.image || e.files.length === 1;
            first.push({ id: "paste", title: "Paste" }, { id: "copy", title: "Copy to Clipboard", shortcut: "cmd+c" });
            if (e.text) first.push({ kind: "Paste", title: e.image ? "Paste Text in Picture" : "Paste as Plain Text", content: e.text, shortcut: "cmd+shift+enter" });
            if (e.image) first.push({ id: "copy-code", title: "Copy Text from QR Code" });
            if (one) entry.push({ kind: "Open", target: path, shortcut: "cmd+o" }, { kind: "ToggleQuickLook" });
            entry.push({ kind: "ShowInFinder", target: path });
        } else {
            if (e.rich) {
                first.push(
                    { id: `paste-${usual()}`, title: "Paste" },
                    { id: "copy", title: "Copy to Clipboard", shortcut: "cmd+c" },
                    { id: "paste-plain", title: "Paste as Plain Text", shortcut: "cmd+shift+enter" },
                    { kind: "Submenu", title: "Paste as…", actions: [
                        { id: "paste-rich", title: "Rich Text" },
                        { id: "paste-plain", title: "Plain Text" },
                        ...(htmlFile(e) ? [{ id: "paste-markdown", title: "Markdown" }] : []),
                    ] },
                );
            } else first.push({ kind: "Paste", content: e.text }, { kind: "Copy", content: e.text, shortcut: "cmd+c" });
            entry.push({ kind: "Push", view: "edit", props: { id: e.id }, title: "Edit Content…" });
            if (kind === "email") entry.push({ kind: "OpenInBrowser", title: "Write Email", target: `mailto:${e.text.trim().replace(/^mailto:/i, "")}`, shortcut: "cmd+o" });
            if (kind === "link") entry.push({ kind: "OpenInBrowser", title: "Open Link", target: e.text.trim(), shortcut: "cmd+o" });
            entry.push({ kind: "CreateSnippet", content: e.text, shortcut: "cmd+s" });
            // A copied link can become a quicklink.
            if (kind === "link") entry.push({ kind: "CreateQuicklink", target: e.text.trim() });
        }
        return [
            ...first,
            { section: "Entry", actions: entry },
            { section: "", actions: [{ id: "delete", title: "Delete Entry", shortcut: "ctrl+x", style: "destructive" }] },
        ];
    }

    /** What the list shows for each kind. @param {Entry} e @param {string} kind @returns {Partial<ViewItem>} */
    function looks(e, kind) {
        if (kind === "image") {
            const { path, width, height } = e.image;
            return {
                title: e.text ? fmt.title(e.text) : `Image (${width} × ${height})`,
                icon: "🖼️",
                keywords: ["image", "picture", ...fmt.words(e.text, 200)],
                detail: e.text ? `${fmt.picture(path, e.image)}\n\n${fmt.detail(e.text)}` : fmt.picture(path, e.image),
                quickLook: path,
            };
        }
        if (kind === "file") {
            const one = e.files.length === 1 ? e.files[0] : undefined;
            const shows = one && /\.(png|jpe?g|gif|webp)$/i.test(one);
            return {
                title: fmt.filesTitle(e.files),
                icon: { fileIcon: e.files[0], fallback: "📁" },
                keywords: ["file", ...fmt.words(e.text)],
                detail: shows ? `${fmt.picture(one)}\n\n${fmt.detail(e.text)}` : fmt.detail(e.text),
                quickLook: one,
            };
        }
        return { title: fmt.title(e.text), icon: fmt.icon(e.text), keywords: fmt.words(e.text), detail: fmt.detail(e.text) };
    }

    ctx.AddView({
        id: "history",
        title: "Clipboard History",
        icon: { symbol: "clipboard-list" },
        keywords: ["clipboard", "paste", "copy", "history"],
        hotkey: "cmd+shift+v",
        render(_props, _query, filter) {
            const now = Date.now();
            /** @type {ViewItem[]} */
            const pinned = [];
            /** @type {ViewItem[]} */
            const recent = [];
            const entries = load();
            const after = pasting.kind === "going" && now - pasting.at <= timeout() ? sequence.next(pasting, entries, now, timeout()) : undefined;
            for (const e of entries) {
                const kind = fmt.kind(e);
                if (filter && filter !== "all" && filter !== kind) continue;
                const look = looks(e, kind);
                (e.pinned ? pinned : recent).push({
                    id: e.id,
                    title: "",
                    ...look,
                    ...(e.name ? { title: e.name, keywords: [...fmt.words(look.title || ""), ...(look.keywords || [])] } : {}),
                    icon: e.pinned ? "📌" : look.icon,
                    accessories: [...(e === after ? [{ tag: "Next", color: "green", tooltip: "Paste Sequentially pastes this one next" }] : []), { date: e.at }],
                    metadata: fmt.facts(e, now),
                    actions: actions(e, kind),
                });
            }
            return {
                kind: "list",
                placeholder: "Search your clipboard",
                dropdown: {
                    tooltip: "Kind",
                    items: [
                        { title: "All Kinds", value: "all" },
                        { title: "Text", value: "text" },
                        { title: "Links", value: "link" },
                        { title: "Emails", value: "email" },
                        { title: "Colors", value: "color" },
                        { title: "Images", value: "image" },
                        { title: "Files", value: "file" },
                    ],
                },
                sections: [
                    { title: "Pinned", subtitle: String(pinned.length), items: pinned },
                    { title: "Recent", subtitle: String(recent.length), items: recent },
                ].filter((s) => s.items.length > 0),
                emptyView: entries.length
                    ? { icon: { symbol: "clipboard-list" }, title: "Nothing of This Kind" }
                    : { icon: { symbol: "clipboard-list" }, title: "Nothing Copied Yet", description: "What you copy shows up here." },
                actions: [{ kind: "Submenu", title: "Delete Entries…", shortcut: "cmd+shift+x", actions: SPANS.map((s) => ({ id: `last-${s.value}`, title: s.title, style: /** @type {const} */ ("destructive") })) }, { id: "clear", title: "Clear Unpinned Entries", shortcut: "cmd+shift+backspace", style: "destructive" }],
            };
        },
        async onAction(action, id) {
            const entries = load();
            const e = entries.find((x) => x.id === id);
            if (action === "clear") {
                await save(entries.filter((x) => x.pinned));
                Toast.Show("Cleared clipboard history");
                return { reload: true };
            }
            if (action.startsWith("last-")) {
                Toast.Show(await forget(action.slice(5)));
                return { reload: true };
            }
            if (!e) return undefined;
            if (action === "pin") {
                e.pinned = !e.pinned;
                await save(entries);
                Toast.Show(e.pinned ? "Pinned" : "Unpinned");
                return { reload: true };
            }
            if (action === "delete") {
                await save(entries.filter((x) => x !== e));
                return { reload: true };
            }
            try {
                if (action === "paste") await give.paste(e, "rich");
                if (action.startsWith("paste-")) await give.paste(e, /** @type {import("./output").Form} */ (action.slice(6)));
                if (action === "copy") {
                    await give.copy(e, "rich");
                    Toast.Show("Copied to clipboard");
                    return { close: true };
                }
                if (action === "copy-code") {
                    const codes = await Images.Codes(e.image.path);
                    if (!codes.length) {
                        Toast.Show("There is no QR code in this picture");
                        return undefined;
                    }
                    await Clipboard.WriteText(codes.join("\n"));
                    Toast.Show(`Copied “${fmt.title(codes[0])}”`);
                    return { close: true };
                }
            } catch (why) {
                Toast.Show({ title: action.startsWith("paste") ? "Couldn't paste it" : "Couldn't copy it", message: String(why), style: "failure" });
            }
            return undefined;
        },
    });
});
