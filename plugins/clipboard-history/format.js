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

const LINK = /^https?:\/\/\S+$/;
const HEX = /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i;
const COLOR = /^(rgb|hsl)a?\([\d\s,.%/deg-]+\)$/i;
const EMAIL = /^(mailto:)?[^\s@<>()"',;:]+@[^\s@<>()"',;:]+\.[^\s@<>()"',;:]+$/i;

/** What an entry is. Told from what it holds, so entries saved before there were kinds have one too.
 * @param {import("./history").Entry} e @returns {"text" | "link" | "email" | "color" | "image" | "file"} */
function kind(e) {
    if (e.image) return "image";
    if (e.files) return "file";
    const t = e.text.length > 4000 ? "" : e.text.trim();
    if (LINK.test(t)) return "link";
    if (EMAIL.test(t)) return "email";
    return HEX.test(t) || COLOR.test(t) ? "color" : "text";
}

/** A glyph for what the text looks like; a hex colour shows itself as a swatch.
 * @param {string} text @returns {Image} */
function icon(text) {
    const t = text.trim();
    if (LINK.test(t)) return "🔗";
    const hex = HEX.exec(t);
    if (hex) {
        const h = hex[1].length === 3 ? [...hex[1]].map((c) => c + c).join("") : hex[1];
        return { color: `#${h}`, mask: "roundedRectangle" };
    }
    if (COLOR.test(t)) return "🎨";
    if (EMAIL.test(t)) return "✉️";
    if (/^[-+]?\d[\d,. ]*$/.test(t)) return "🔢";
    if (t.includes("\n") && /[{};=<>]/.test(t)) return "📝";
    return "📄";
}

/** Words the search field matches beyond the title: the text's first few dozen. @param {string} text @param {number} [most] */
function words(text, most = 40) {
    return text.slice(0, most * 50).split(/\s+/).filter((w) => w.length > 1).slice(0, most);
}

/** @param {string} path */
function baseName(path) {
    return path.replace(/\/+$/, "").split("/").pop() || path;
}

/** "report.pdf", or "report.pdf and 2 more". @param {string[]} files */
function filesTitle(files) {
    return files.length > 1 ? `${baseName(files[0])} and ${files.length - 1} more` : baseName(files[0]);
}

/** "840 KB", "2.1 MB". @param {number} bytes */
function size(bytes) {
    if (bytes < 1e6) return `${Math.max(1, Math.round(bytes / 1e3))} KB`;
    return `${(bytes / 1e6).toFixed(bytes < 1e7 ? 1 : 0)} MB`;
}

/** A picture in the preview pane, fitted into it. @param {string} path @param {{ width: number, height: number }} [is] */
function picture(path, is) {
    const by = is ? Math.min(1, 400 / is.width, 300 / is.height) : 1;
    return `![Picture](file:${path}?w=${is ? Math.max(1, Math.round(is.width * by)) : 400}&h=${is ? Math.max(1, Math.round(is.height * by)) : 300})`;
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

/** The preview pane: the text verbatim. @param {string} text */
function detail(text) {
    const shown = text.length > 4000 ? `${text.slice(0, 4000)}\n…` : text;
    // A line starting with ``` would end the fence early.
    const body = shown.replace(/\n```/g, "\n ```");
    return `\`\`\`\n${body}\n\`\`\``;
}

/** What the entry is, as quiet lines under the preview (Raycast's Information).
 * @param {import("./history").Entry} e @param {number} now @returns {MetadataItem[]} */
function facts(e, now) {
    const when = ago(e.at, now);
    /** @type {MetadataItem[]} */
    const out = [{ title: "Copied", text: when === "now" ? "Just now" : /^\d+[mhd]$/.test(when) ? `${when} ago` : when }];
    if (e.app) out.push({ title: "From", text: e.app });
    if (e.image) {
        out.push({ title: "Dimensions", text: `${e.image.width} × ${e.image.height}` }, { title: "Size", text: size(e.image.bytes) });
    } else if (e.files) {
        out.push({ title: "Files", text: String(e.files.length) });
    } else {
        out.push({ title: "Characters", text: e.text.length.toLocaleString() });
        const lines = e.text.split("\n").length;
        if (lines > 1) out.push({ title: "Lines", text: String(lines) });
        if (e.rich) out.push({ title: "Formatting", text: e.rich.files.map((f) => (f.endsWith(".rtf") ? "RTF" : "HTML")).join(", ") });
    }
    if (e.pinned) out.push({ title: "Pinned", text: "Yes", icon: "📌" });
    return out;
}

module.exports = { newId, title, kind, icon, words, filesTitle, picture, detail, facts };
