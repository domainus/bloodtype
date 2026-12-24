// Weather in a sum: "humidity in paris", "wind in oslo in mph". A query's words name a value, which
// goes to the calculator as a phrase.

/** @typedef {{ pattern: string, value: string, place?: string, hours?: number }} Ask */

const VALUES = "weather|(?:(?:high|low) )?temperature|humidity|wind|precipitation";
/** The place ends where a conversion or a sum goes on. Letters only: the calculator reads the rest as signs. */
const ASK = new RegExp(`(?:^|\\s)(${VALUES}) (here|today|now|in (\\d{1,2}) hours?|in ([\\p{L} ]{2,40}?))(?= (?:in|to|as) | ?[-+*/<>=]|$)`, "u");

/** What `text` asks of the weather, if anything. @param {string} text @returns {Ask | undefined} */
function asked(text) {
    const m = ASK.exec(text.toLowerCase().trim().replace(/\s+/g, " "));
    if (!m) return undefined;
    const [, value, where, hours, place] = m;
    if (hours) return value === "weather" && Number(hours) < 12 ? { pattern: `${value} ${where}`, value, hours: Number(hours) } : undefined;
    return { pattern: `${value} ${where}`, value, place };
}

/** "São Paulo" and "sao paulo" are one place. @param {string} name */
const plain = (name) => name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();

/** The place called exactly that: "weather in lon" is still being typed. @template {{ name: string }} P @param {P[]} found @param {string} name */
const called = (found, name) => found.find((p) => plain(p.name) === plain(name));

/** The answer as the calculator reads it. @param {Ask} ask @param {any} f a `Forecast` */
function body(ask, f) {
    const v = f.values;
    switch (ask.value) {
        case "temperature": return `${v.temperature} ${v.degree} to ${v.degree}`;
        case "high temperature": return `${v.high} ${v.degree} to ${v.degree}`;
        case "low temperature": return `${v.low} ${v.degree} to ${v.degree}`;
        case "humidity": return `${v.humidity}% to %`;
        case "wind": return `${v.wind} ${v.speed} to ${v.speed}`;
        case "precipitation": return `${v.rain} ${v.depth} to ${v.depth}`;
    }
    if (ask.hours === undefined) return JSON.stringify(`${f.temperature}, ${f.text}, ${f.days[0].low} to ${f.days[0].high}`);
    const h = f.hours[ask.hours];
    return JSON.stringify(`${h.temperature}, ${h.text}${h.rain >= 5 ? `, ${h.rain}% rain` : ""}`);
}

module.exports = { asked, called, body };
