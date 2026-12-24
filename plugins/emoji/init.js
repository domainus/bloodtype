// Emoji & Symbols: every emoji (and a few hundred symbols) as root-search rows the host ranks,
// plus a grid to browse them. Enter pastes into the app you came from; ⌘C copies.
//
// Behaviour follows Raycast's "Search Emoji & Symbols" (recently used first, a skin tone
// preference) and Tinycast's rule that nothing runs per keystroke: the rows are handed to the
// host once, as data, and the host's own matcher ranks them.

const plugin = require("@bloodtype/plugin");
const data = require("./data");

/** How many recently used glyphs the grid shows first. */
const RECENT_MAX = 16;
const TONES = { Default: "", Light: "\u{1F3FB}", "Medium-Light": "\u{1F3FC}", Medium: "\u{1F3FD}", "Medium-Dark": "\u{1F3FE}", Dark: "\u{1F3FF}" };

/**
 * @typedef {{ id: string, glyph: string, name: string, keywords: string[], group: string, toneable: boolean }} Entry
 */

/** Unicode names are lower case ("red heart"); the foot names the pick as a sentence. @param {string} name */
function sentence(name) {
    return name.charAt(0).toUpperCase() + name.slice(1);
}

/** @returns {Entry[]} */
function parse() {
    /** @type {Entry[]} */
    const out = [];
    let i = 0;
    for (const line of data.EMOJI.split("\n")) {
        if (!line) continue;
        const [glyph, name, kw, group, tone] = line.split("\t");
        out.push({ id: `e${i++}`, glyph, name, keywords: kw ? kw.split(" ") : [], group: data.GROUPS[Number(group)], toneable: tone === "1" });
    }
    i = 0;
    for (const line of data.SYMBOLS.split("\n")) {
        if (!line) continue;
        const [glyph, name, kw, kind] = line.split("\t");
        out.push({ id: `s${i++}`, glyph, name, keywords: kw ? kw.split(" ") : [], group: kind, toneable: false });
    }
    return out;
}

module.exports = plugin.defineLauncher((ctx) => {
    const Store = ctx.GetService("Store");
    const Paste = ctx.GetService("Paste");
    const Clipboard = ctx.GetService("Clipboard");
    const Toast = ctx.GetService("Toast");
    const Preferences = ctx.GetService("Preferences");

    const entries = parse();
    /** @type {Record<string, Entry>} */
    const byId = {};
    for (const e of entries) byId[e.id] = e;

    ctx.AddPreference({
        id: "tone",
        title: "Skin tone",
        type: "dropdown",
        description: "Used for emoji that come in skin tones.",
        options: Object.keys(TONES),
        default: "Default",
    });

    /**
     * The glyph to insert, with the chosen skin tone after its first code point.
     * @param {Entry} e
     */
    function glyphOf(e) {
        const pref = Preferences.Get("tone");
        const tone = TONES[typeof pref === "string" ? pref : "Default"] || "";
        if (!tone || !e.toneable) return e.glyph;
        const bare = e.glyph.replace(/️/g, "");
        const first = String.fromCodePoint(/** @type {number} */ (bare.codePointAt(0)));
        return first + tone + bare.slice(first.length);
    }

    /** @returns {string[]} */
    function recent() {
        const r = Store.Get("recent");
        return Array.isArray(r) ? r.filter((id) => byId[id]) : [];
    }

    /** The pinned emoji's ids, the first pinned first. @returns {string[]} */
    function pinned() {
        const p = Store.Get("pinned");
        return Array.isArray(p) ? p.filter((id) => byId[id]) : [];
    }

    /** The user's own words for an emoji, by its id. @returns {Record<string, string[]>} */
    function own() {
        const o = Store.Get("keywords");
        return o && typeof o === "object" ? o : {};
    }

    /** @param {Entry} e */
    function used(e) {
        Store.Set("recent", [e.id, ...recent().filter((id) => id !== e.id)].slice(0, RECENT_MAX));
    }

    /** @param {Entry} e */
    function paste(e) {
        used(e);
        return Paste.Text(glyphOf(e));
    }

    /** @param {Entry} e */
    function copy(e) {
        used(e);
        return Clipboard.WriteText(glyphOf(e)).then(() => {
            Toast.Show(`Copied ${glyphOf(e)} ${e.name}`);
            return { close: true };
        });
    }

    // Emoji stay out of root search: they are found only inside "Search Emoji & Symbols",
    // so two thousand rows never crowd apps and commands.

    const ACTIONS = [
        { id: "paste", title: "Paste" },
        { id: "copy", title: "Copy to Clipboard", shortcut: "cmd+c" },
        { id: "copy-name", title: "Copy Name", shortcut: "cmd+shift+c" },
        { id: "keywords", title: "Edit Keywords…", shortcut: "cmd+e" },
    ];
    const FREE = [...ACTIONS, { id: "pin", title: "Pin", shortcut: "cmd+." }];
    const PINNED = [
        ...ACTIONS,
        { id: "pin", title: "Unpin", shortcut: "cmd+." },
        { id: "earlier", title: "Move Pin Left", shortcut: "cmd+alt+left" },
        { id: "later", title: "Move Pin Right", shortcut: "cmd+alt+right" },
    ];

    ctx.AddView({
        id: "search",
        title: "Search Emoji & Symbols",
        icon: { symbol: "smile" },
        keywords: ["emoji", "symbols", "unicode", "characters"],
        render() {
            const pins = pinned();
            const seen = recent().filter((id) => !pins.includes(id));
            const above = new Set([...pins, ...seen]);
            const mine = own();
            const cell = (/** @type {Entry} */ e) => ({ id: e.id, title: sentence(e.name), icon: glyphOf(e), keywords: mine[e.id] ? [...mine[e.id], ...e.keywords] : e.keywords, actions: pins.includes(e.id) ? PINNED : FREE });
            const others = seen.map((id) => byId[id]).concat(entries.filter((e) => !above.has(e.id))).map(cell);
            /** @type {ViewData} */
            const grid = { kind: "grid", columns: 8, placeholder: "Search emoji and symbols" };
            return pins.length ? { ...grid, sections: [{ title: "Pinned", items: pins.map((id) => cell(byId[id])) }, { title: "Emoji & Symbols", items: others }] } : { ...grid, items: others };
        },
        onAction(action, id) {
            const e = id ? byId[id] : undefined;
            if (!e) return undefined;
            if (action === "paste") return paste(e);
            if (action === "copy") return copy(e);
            if (action === "copy-name") return Clipboard.WriteText(e.name).then(() => ({ close: true }));
            if (action === "keywords") return { push: "keywords", props: { id: e.id } };
            const pins = pinned();
            const at = pins.indexOf(e.id);
            if (action === "pin") {
                Store.Set("pinned", at < 0 ? [...pins, e.id] : pins.filter((p) => p !== e.id));
                Toast.Show(at < 0 ? `Pinned ${glyphOf(e)}` : `Unpinned ${glyphOf(e)}`);
                return { reload: true };
            }
            const to = action === "earlier" ? at - 1 : at + 1;
            if (at < 0 || to < 0 || to >= pins.length) return undefined;
            [pins[at], pins[to]] = [pins[to], pins[at]];
            Store.Set("pinned", pins);
            return { reload: true };
        },
    });

    ctx.AddView({
        id: "keywords",
        title: "Edit Keywords",
        icon: { symbol: "smile" },
        hidden: true,
        render(props) {
            const e = byId[props.id];
            if (!e) return { kind: "detail", markdown: "This emoji is gone." };
            return {
                kind: "form",
                title: `Keywords for ${glyphOf(e)}`,
                fields: [{ id: "words", title: "Keywords", type: "text", placeholder: "party, release", value: (own()[e.id] || []).join(", "), info: `Separated by commas. Search already finds it by: ${[e.name, ...e.keywords].slice(0, 8).join(", ")}` }],
                actions: [{ id: "save", title: "Save Keywords" }],
            };
        },
        onSubmit(values, props) {
            const words = [...new Set(String(values.words || "").split(",").map((w) => w.trim()).filter(Boolean))].slice(0, 20);
            const { [props.id]: _, ...rest } = own();
            Store.Set("keywords", words.length ? { ...rest, [props.id]: words } : rest);
            return { pop: true };
        },
    });
});
