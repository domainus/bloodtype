// Gives an entry back: pasted or copied as it was, as plain text or as Markdown.

const { toMarkdown } = require("./markdown");

/** @typedef {import("./history").Entry} Entry */
/** @typedef {"rich" | "plain" | "markdown"} Form */

/** @param {Entry} e */
const htmlFile = (e) => (e.rich ? e.rich.files.find((f) => f.endsWith(".html")) : undefined);

/** HTML or RTF with a line break at its end. @param {string} text @param {boolean} rtf */
function withBreak(text, rtf) {
    if (rtf) return text.replace(/\}[\s\0]*$/, "\\line }");
    const end = /<!--EndFragment-->|<\/body>|<\/html>/i.exec(text);
    return end ? `${text.slice(0, end.index)}<br>${text.slice(end.index)}` : `${text}<br>`;
}

/** @param {LauncherContext} ctx */
function output(ctx) {
    const Clipboard = ctx.GetService("Clipboard");
    const Paste = ctx.GetService("Paste");

    /** @param {Entry} e @param {Form} form @param {boolean} line @returns {Promise<{ text: string, rich?: RichText }>} */
    async function shaped(e, form, line) {
        const text = line ? `${e.text}\n` : e.text;
        const html = htmlFile(e);
        if (form === "markdown" && html) return { text: toMarkdown(await Clipboard.ReadKept(html)) || e.text };
        if (form !== "rich" || !e.rich) return { text };
        if (!line) return { text, rich: { files: e.rich.files } };
        /** @type {RichText} */
        const rich = {};
        for (const f of e.rich.files) {
            const rtf = f.endsWith(".rtf");
            rich[rtf ? "rtf" : "html"] = withBreak(await Clipboard.ReadKept(f), rtf);
        }
        return { text, rich };
    }

    return {
        /** Pastes it into the app in front; `line` adds a line break after text. @param {Entry} e @param {Form} form @param {boolean} [line] */
        async paste(e, form, line = false) {
            if (e.image) return Paste.Image(e.image.path);
            if (e.files) return Paste.Files(e.files);
            const { text, rich } = await shaped(e, form, line);
            return rich ? Paste.Text(text, { rich }) : Paste.Text(text);
        },
        /** @param {Entry} e @param {Form} form */
        async copy(e, form) {
            if (e.image) return Clipboard.WriteImage(e.image.path);
            if (e.files) return Clipboard.WriteFiles(e.files);
            const { text, rich } = await shaped(e, form, false);
            return rich ? Clipboard.WriteText(text, rich) : Clipboard.WriteText(text);
        },
    };
}

module.exports = { output, htmlFile, withBreak };
