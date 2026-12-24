// A LibreTranslate server (libretranslate.com, or one the user runs), spoken to through `curl`: a
// plugin's own requests go only to hosts named in its manifest, and this one is the user's. All of
// it, the key too, goes in on curl's input, as a command line can be read by other programs.

const { CODES, NAMES } = require("./languages");

/** A value in curl's config syntax. @param {string} s */
const quoted = (s) => `"${s.replace(/[\\"]/g, "\\$&").replace(/\n/g, "\\n").replace(/\r/g, "\\r").replace(/\t/g, "\\t")}"`;

/** @param {string} server @returns {string | undefined} */
function endpoint(server) {
    const s = server.trim().replace(/\/+$/, "");
    if (!/^https?:\/\/[^\s/]+/i.test(s)) return undefined;
    return s.endsWith("/translate") ? s : `${s}/translate`;
}

/**
 * How to run curl for one translation.
 * @param {string} url @param {string | undefined} key @param {string} text @param {string | undefined} from @param {string} to
 */
function request(url, key, text, from, to) {
    const body = JSON.stringify({ q: text, source: from ? CODES[from] : "auto", target: CODES[to], format: "text", ...(key ? { api_key: key } : {}) });
    const config = [`url = ${quoted(url)}`, `header = ${quoted("Content-Type: application/json")}`, `data-raw = ${quoted(body)}`].join("\n");
    // `-q` first: the user's own .curlrc stays out of it. No redirects: the key goes to this server only.
    return { args: ["-q", "-sS", "-g", "--proto", "=http,https", "--max-time", "30", "--config", "-"], stdin: `${config}\n` };
}

/** @param {string} body @param {string | undefined} from @param {string} to */
function read(body, from, to) {
    /** @type {any} */
    let j;
    try {
        j = JSON.parse(body);
    } catch {
        throw new Error("The server's answer isn't a translation. Check its address in Settings.");
    }
    if (typeof j.translatedText !== "string") throw new Error(typeof j.error === "string" ? `The server says: ${j.error}` : "The server gave no translation.");
    const code = j.detectedLanguage && j.detectedLanguage.language;
    return { from: from || NAMES.find((n) => CODES[n] === code) || code || "", to, text: j.translatedText.trim() };
}

module.exports = { endpoint, request, read };
