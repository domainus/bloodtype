// Which running apps "Quit All Apps" may quit.

/** Never quit: Finder is always running on a Mac, and Blood Type is what runs the command. */
const KEEP = ["finder", "blood type", "bloodtype"];

/** The names typed in "Leave these apps open": commas between them, any case. @param {unknown} text */
const listed = (text) => String(text || "").split(",").map((n) => n.trim().toLowerCase().replace(/\.app$/, "")).filter((n) => !!n);

/** The apps to quit: all but Finder, Blood Type, those `kept` (names or bundle ids, in lower case) and `except` (a pid).
 * @param {RunningApp[]} apps @param {number} [except] @param {string[]} [kept] */
function quittable(apps, except, kept = []) {
    return apps.filter((a) => !kept.includes(a.name.toLowerCase()) && !kept.includes((a.bundleId || "").toLowerCase()) && a.pid !== except && a.bundleId !== "com.apple.finder" && !KEEP.includes(a.name.toLowerCase()));
}

/** "Mail, Notes and 3 more". @param {RunningApp[]} apps */
function named(apps) {
    const names = apps.map((a) => a.name);
    if (names.length > 4) return `${names.slice(0, 3).join(", ")} and ${names.length - 3} more`;
    return names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}` : names[0] || "";
}

/** The percentage typed for Set Volume ("40", "40%"), or null. @param {string} text */
function percent(text) {
    const m = /^\s*(\d{1,3})\s*%?\s*$/.exec(text);
    return m && Number(m[1]) <= 100 ? Number(m[1]) : null;
}

module.exports = { quittable, listed, named, percent };
