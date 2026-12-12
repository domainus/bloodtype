// How an entry reads in the list and the preview pane.

let counter = 0;

/** A unique id for a new entry. */
function newId() {
    counter += 1;
    return `${Date.now().toString(36)}-${counter}`;
}

/** The first non-blank line, cut to fit a row. @param {string} text */
function title(text) {
    const line = text.split("\n").find((l) => l.trim()) || text;
    const t = line.trim().replace(/\s+/g, " ");
    return t.length > 120 ? `${t.slice(0, 119)}…` : t;
}

/** A glyph for what the text looks like; a hex colour shows itself as a swatch.
 * @param {string} text @returns {Image} */
function icon(text) {
    const t = text.trim();
    if (/^https?:\/\/\S+$/.test(t)) return "🔗";
    const hex = /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.exec(t);
    if (hex) {
        const h = hex[1].length === 3 ? [...hex[1]].map((c) => c + c).join("") : hex[1];
        return { color: `#${h}`, mask: "roundedRectangle" };
    }
    if (/^rgba?\(/i.test(t)) return "🎨";
    if (/^\S+@\S+\.\S+$/.test(t)) return "✉️";
    if (/^[-+]?\d[\d,. ]*$/.test(t)) return "🔢";
    if (t.includes("\n") && /[{};=<>]/.test(t)) return "📝";
    return "📄";
}

/** Words the search field matches beyond the title (the text's first few dozen). @param {string} text */
function words(text) {
    return text.slice(0, 2000).split(/\s+/).filter((w) => w.length > 1).slice(0, 40);
}

/** "now", "5m", "3h", "2d", or a date. @param {number} at @param {number} now */
function ago(at, now) {
    const s = Math.max(0, Math.round((now - at) / 1000));
    if (s < 60) return "now";
    if (s < 3600) return `${Math.floor(s / 60)}m`;
    if (s < 86400) return `${Math.floor(s / 3600)}h`;
    if (s < 7 * 86400) return `${Math.floor(s / 86400)}d`;
    return new Date(at).toLocaleDateString();
}

/** The preview pane: the text verbatim, then what it is. @param {string} text @param {number} at @param {number} now @param {boolean} pinned */
function detail(text, at, now, pinned) {
    const shown = text.length > 4000 ? `${text.slice(0, 4000)}\n…` : text;
    // A line starting with ``` would end the fence early.
    const body = shown.replace(/\n```/g, "\n ```");
    const lines = text.split("\n").length;
    const when = ago(at, now);
    const facts = [
        when === "now" ? "Copied just now" : `Copied ${when} ago`,
        `${text.length} characters`,
        lines > 1 ? `${lines} lines` : "",
        pinned ? "Pinned" : "",
    ].filter(Boolean);
    return `\`\`\`\n${body}\n\`\`\`\n\n${facts.join(" · ")}`;
}

module.exports = { newId, title, icon, words, ago, detail };
