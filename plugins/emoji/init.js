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
    ];

    ctx.AddView({
        id: "search",
        title: "Search Emoji & Symbols",
        icon: { symbol: "smile" },
        keywords: ["emoji", "symbols", "unicode", "characters"],
        render() {
            const seen = recent();
            const rest = entries.filter((e) => !seen.includes(e.id));
            const ordered = seen.map((id) => byId[id]).concat(rest);
            return {
                kind: "grid",
                columns: 8,
                placeholder: "Search emoji and symbols",
                items: ordered.map((e) => ({ id: e.id, title: sentence(e.name), icon: glyphOf(e), keywords: e.keywords, actions: ACTIONS })),
            };
        },
        onAction(action, id) {
            const e = id ? byId[id] : undefined;
            if (!e) return undefined;
            if (action === "paste") return paste(e);
            if (action === "copy") return copy(e);
            if (action === "copy-name") return Clipboard.WriteText(e.name).then(() => ({ close: true }));
            return undefined;
        },
    });
});
