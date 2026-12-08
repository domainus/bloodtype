// Snippet placeholders: {date}, {time}, {datetime}, {day} and {clipboard}.

const PATTERN = /\{(date|time|datetime|day|clipboard)\}/g;

/** Whether the text has any placeholder. @param {string} text */
function has(text) {
    return /\{(date|time|datetime|day|clipboard)\}/.test(text);
}

/** @param {string} text */
function usesClipboard(text) {
    return text.includes("{clipboard}");
}

/**
 * The text with its placeholders filled in.
 * @param {string} text
 * @param {Date} now
 * @param {Promise<string> | undefined} clipboard the clipboard's text, read only when used
 * @returns {Promise<string>}
 */
function fill(text, now, clipboard) {
    return Promise.resolve(clipboard).then((clip) =>
        text.replace(PATTERN, (_m, name) => {
            if (name === "date") return now.toLocaleDateString();
            if (name === "time") return now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
            if (name === "datetime") return `${now.toLocaleDateString()} ${now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
            if (name === "day") return now.toLocaleDateString([], { weekday: "long" });
            return clip || "";
        }),
    );
}

/** The preview pane for a snippet. @param {{ text: string, keyword: string }} s */
function preview(s) {
    const body = s.text.replace(/\n```/g, "\n ```");
    const facts = [s.keyword ? `Type ${s.keyword} anywhere to expand it` : "No keyword", `${s.text.length} characters`];
    if (has(s.text)) facts.push("Has placeholders");
    return `\`\`\`\n${body}\n\`\`\`\n\n${facts.join(" · ")}`;
}

module.exports = { has, usesClipboard, fill, preview };
