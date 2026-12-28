// Where screenshots are, which match a query, and the index of the text in them. Pure: the
// programs to run and how to read what they print. The query's `name:`, `text:` and `date:` and
// their meaning follow Raycast's Search Screenshots.

// The sandbox's own clock is in UTC, so every time here is the wall's: what a clock on the wall
// showed, held as if it were UTC and read with the `UTC` methods. `stat` and `date` say it.

/** @typedef {{ path: string, name: string, at: number }} Shot `at` is wall time, in milliseconds. */
/** @typedef {{ program: string, args: string[] }} Command */
/** The text found in each picture: its time, and its different words, lowercased. @typedef {Record<string, [number, string]>} Index */

/** The most screenshots listed. */
const MOST = 1000;
/** The most text kept of one picture, in characters. */
const MOST_TEXT = 1500;

/** @param {string} path @param {string} home */
function expand(path, home) {
    const full = path === "~" || path.startsWith("~/") ? home + path.slice(1) : path;
    return full.length > 1 ? full.replace(/\/+$/, "") : full;
}

/** @param {unknown} text @param {string} home */
function folders(text, home) {
    return String(text || "").split(/[,\n]/).map((t) => expand(t.trim(), home)).filter((f) => f.startsWith("/"));
}

/** Asks for the wall's time and the home folder, then what says where screenshots go. The scripts are fixed. @param {boolean} mac @returns {Command} */
function asksPlaces(mac) {
    const script = mac
        ? 'date +%Y-%m-%dT%H:%M:%S; printf "%s\\n" "$HOME"; /usr/bin/defaults read com.apple.screencapture location 2>/dev/null; true'
        : 'date +%Y-%m-%dT%H:%M:%S; printf "%s\\n" "$HOME"; xdg-user-dir PICTURES 2>/dev/null || echo "$HOME/Pictures"; grep -iE "saveLocation" "${XDG_CONFIG_HOME:-$HOME/.config}/spectaclerc" 2>/dev/null; true';
    return { program: "/bin/sh", args: ["-c", script] };
}

/** The wall's time, the home folder and the folders to look in. @param {string} out @param {boolean} mac @returns {{ now: number, home: string, folders: string[] }} */
function readPlaces(out, mac) {
    const [clock, home, second, ...rest] = out.split("\n");
    const now = Date.parse(`${clock}Z`);
    if (mac) return { now, home, folders: [expand((second || "").trim(), home) || `${home}/Desktop`] };
    const pictures = second || `${home}/Pictures`;
    const found = [`${pictures}/Screenshots`, pictures];
    for (const line of rest) {
        // Spectacle's `imageSaveLocation[$e]=file://$HOME/Pictures/Shots`.
        const m = /^[a-z]*saveLocation(?:\[[^\]]*\])?=(.+)$/i.exec(line.trim());
        if (!m || /^(video|recording)/i.test(line.trim())) continue;
        let path = m[1].replace(/^file:\/\//, "").replace("$HOME", home);
        try { path = decodeURIComponent(path); } catch { /* A bare `%`: as written. */ }
        if (path.startsWith("/")) found.unshift(expand(path, home));
    }
    return { now, home, folders: [...new Set(found)] };
}

const NAMED = ["Screenshot*", "Screen Shot*", "CleanShot*", "Spectacle*", "Bildschirmfoto*", "Capture d*écran*"];
const PICTURES = ["*.png", "*.jpg", "*.jpeg", "*.webp", "*.heic", "*.gif"];

/** `find`'s test for any of `patterns`. @param {string[]} patterns */
function anyOf(patterns) {
    return ["(", ...patterns.flatMap((p, i) => (i ? ["-o", "-iname", p] : ["-iname", p])), ")"];
}

/** The questions whose lines are screenshots' paths. macOS marks each one it takes, whatever its
 * name; the names catch what Spotlight hasn't seen yet. @param {string[]} where @param {string[]} extra the user's own folders @param {boolean} mac @returns {Command[]} */
function lists(where, extra, mac) {
    const all = [...where, ...extra];
    const named = { program: mac ? "/usr/bin/find" : "find", args: [...all, "-maxdepth", mac ? "1" : "2", "-type", "f", ...anyOf(NAMED), ...anyOf(PICTURES)] };
    // Everything in a folder of their own is one, whatever its name.
    const own = all.filter((f) => !mac && /\/screenshots$/i.test(f));
    if (mac) return [{ program: "/usr/bin/mdfind", args: [...all.flatMap((f) => ["-onlyin", f]), 'kMDItemIsScreenCapture == 1 && kMDItemContentTypeTree == "public.image"'] }, named];
    return own.length ? [named, { program: "find", args: [...own, "-maxdepth", "2", "-type", "f", ...anyOf(PICTURES)] }] : [named];
}

/** Asks when each was taken. @param {string[]} paths @param {boolean} mac @returns {Command} */
function times(paths, mac) {
    return mac ? { program: "/usr/bin/stat", args: ["-f", "%SB%t%N", "-t", "%Y-%m-%d %H:%M:%S", "--", ...paths] } : { program: "stat", args: ["--printf", "%y\\t%n\\n", "--", ...paths] };
}

/** Newest first. @param {string} out @returns {Shot[]} */
function readTimes(out) {
    const all = [];
    for (const line of out.split("\n")) {
        const m = /^(\d{4}-\d\d-\d\d) (\d\d:\d\d:\d\d)[^\t]*\t(\/.+)$/.exec(line);
        if (m) all.push({ path: m[3], name: m[3].slice(m[3].lastIndexOf("/") + 1), at: Date.parse(`${m[1]}T${m[2]}Z`) });
    }
    return all.sort((a, b) => b.at - a.at || (a.path < b.path ? 1 : -1)).slice(0, MOST);
}

const MONTHS = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/** The days `text` names, as a start and an end, or undefined. @param {string} text @param {Date} now @returns {[number, number] | undefined} */
function days(text, now) {
    const t = text.trim().toLowerCase();
    const day = (/** @type {number} */ n, count = 1) => /** @type {[number, number]} */ ([Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + n), Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + n + count)]);
    const month = (/** @type {number} */ y, /** @type {number} */ m) => /** @type {[number, number]} */ ([Date.UTC(y, m, 1), Date.UTC(y, m + 1, 1)]);
    // Weeks start on Monday, as ISO 8601 has it.
    const monday = -((now.getUTCDay() + 6) % 7);
    if (t === "today") return day(0);
    if (t === "yesterday") return day(-1);
    if (t === "this week") return day(monday, 7);
    if (t === "last week") return day(monday - 7, 7);
    if (t === "this month") return month(now.getUTCFullYear(), now.getUTCMonth());
    if (t === "last month") return month(now.getUTCFullYear(), now.getUTCMonth() - 1);
    let m = /^(?:last )?(\d{1,3}) days?( ago)?$/.exec(t);
    if (m) return m[2] ? day(-Number(m[1])) : day(1 - Number(m[1]), Number(m[1]));
    m = /^(\d{4})-(\d\d)(?:-(\d\d))?$/.exec(t);
    if (m) return m[3] ? [Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])), Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]) + 1)] : month(Number(m[1]), Number(m[2]) - 1);
    m = /^([a-z]{3,9})\.?(?: (\d{1,2}))?(?:,? (\d{4}))?$/.exec(t);
    const at = m ? MONTHS.findIndex((x) => x === m[1] || x.slice(0, 3) === m[1]) : -1;
    if (at < 0) return undefined;
    // A month or a day not come yet is last year's.
    const later = at > now.getUTCMonth() || (at === now.getUTCMonth() && Number(m[2] || 0) > now.getUTCDate());
    const year = m[3] ? Number(m[3]) : now.getUTCFullYear() - (later ? 1 : 0);
    return m[2] ? [Date.UTC(year, at, Number(m[2])), Date.UTC(year, at, Number(m[2]) + 1)] : month(year, at);
}

/** `name:… text:… date:…` and what is outside them. @param {string} query */
function parts(query) {
    /** @type {{ any: string, name: string, text: string, date: string }} */
    const out = { any: "", name: "", text: "", date: "" };
    let into = /** @type {keyof typeof out} */ ("any");
    for (const piece of query.split(/(?:^|\s)(name|text|date):/i)) {
        if (/^(name|text|date)$/i.test(piece) && into === "any") { into = /** @type {keyof typeof out} */ (piece.toLowerCase()); continue; }
        out[into] = `${out[into]} ${piece}`.trim();
        into = "any";
    }
    return out;
}

/** @param {string} text */
function split(text) {
    return text.toLowerCase().split(/\s+/).filter(Boolean);
}

/** The screenshots a query finds. @param {Shot[]} shots @param {string} query @param {Index} index @param {Date} now */
function search(shots, query, index, now) {
    const p = parts(query);
    const within = p.date ? days(p.date, now) || [0, 0] : undefined;
    const maybe = p.any ? days(p.any, now) : undefined;
    const [any, name, text] = [split(p.any), split(p.name), split(p.text)];
    return shots.filter((s) => {
        if (within && !(s.at >= within[0] && s.at < within[1])) return false;
        const called = s.name.toLowerCase();
        const holds = index[s.path] ? index[s.path][1] : "";
        if (!name.every((w) => called.includes(w)) || !text.every((w) => holds.includes(w))) return false;
        return (maybe && s.at >= maybe[0] && s.at < maybe[1]) || any.every((w) => called.includes(w) || holds.includes(w));
    });
}

/** What the index keeps of a picture's text: each word once. @param {string} text */
function compact(text) {
    const words = [...new Set(split(text))].join(" ");
    return words.length > MOST_TEXT ? words.slice(0, MOST_TEXT) : words;
}

/** The ones not read yet (or changed since), newest first. @param {Shot[]} shots @param {Index} index */
function unread(shots, index) {
    return shots.filter((s) => !index[s.path] || index[s.path][0] !== s.at);
}

/** The index without pictures that are gone. @param {Index} index @param {Shot[]} shots @returns {Index} */
function pruned(index, shots) {
    /** @type {Index} */
    const kept = {};
    for (const s of shots) if (index[s.path]) kept[s.path] = index[s.path];
    return kept;
}

/** The heading a screenshot goes under. @param {number} at @param {Date} now */
function heading(at, now) {
    for (const [title, name] of [["Today", "today"], ["Yesterday", "yesterday"], ["This Week", "this week"], ["Last Week", "last week"]]) {
        const d = days(name, now);
        if (at >= d[0] && at < d[1]) return title;
    }
    const d = new Date(at);
    const month = MONTHS[d.getUTCMonth()];
    return `${month[0].toUpperCase()}${month.slice(1)} ${d.getUTCFullYear()}`;
}

/** "Dec 24, 08:31". @param {number} at */
function when(at) {
    const d = new Date(at);
    const two = (/** @type {number} */ n) => String(n).padStart(2, "0");
    const month = MONTHS[d.getUTCMonth()];
    return `${month[0].toUpperCase()}${month.slice(1, 3)} ${d.getUTCDate()}, ${two(d.getUTCHours())}:${two(d.getUTCMinutes())}`;
}

module.exports = { MOST, folders, asksPlaces, readPlaces, lists, times, readTimes, days, parts, search, compact, unread, pruned, heading, when };
