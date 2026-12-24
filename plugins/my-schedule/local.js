// The computer's local time. A plugin's `Date` knows only UTC, but the calculator knows the home time
// zone, so it is asked how far apart the two are. (Automations has the same file: a plugin can't
// require another's.)

const HOUR = 3600e3;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** Local time less UTC at a moment, in milliseconds. @type {(ms: number) => number} */
let offset = () => 0;

/** The offset an answer such as "Thu 24 Dec 2026, 08:35" for the moment `ms` tells. @param {string} answer @param {number} ms */
function told(answer, ms) {
    const m = /(\d{1,2}) ([A-Z][a-z]{2}) (\d{4})(?:, (\d{1,2}):(\d{2}))?/.exec(answer || "");
    if (!m) throw new Error("The calculator didn't say the local time.");
    return Date.UTC(Number(m[3]), MONTHS.indexOf(m[2]), Number(m[1]), Number(m[4] || 0), Number(m[5] || 0)) - ms;
}

/**
 * Learns the offsets from `from` to `to`, at most one change of the clocks apart. Call it before the
 * others, each time: the user may have travelled.
 * @param {(query: string) => Promise<{ answer?: string }>} calc
 * @param {number} from @param {number} to
 */
async function load(calc, from, to) {
    const at = async (/** @type {number} */ ms) => {
        const minute = Math.floor(ms / 60e3) * 60e3;
        const query = `at(wall(date(1970, 1, 1), zone("UTC")) + ${minute / 1000} s, local_zone)`;
        // Just after launch the calculator is still loading.
        for (let tries = 0; ; tries++) {
            try {
                return told((await calc(query)).answer, minute);
            } catch (e) {
                if (tries === 20) throw e;
                await new Promise((resolve) => setTimeout(() => resolve(undefined), 250));
            }
        }
    };
    const [first, last] = await Promise.all([at(from), at(to)]);
    let before = from;
    let after = to;
    // Clocks change on a quarter of an hour.
    while (first !== last && after - before > HOUR / 4) {
        const mid = (before + after) / 2;
        if ((await at(mid)) === first) before = mid;
        else after = mid;
    }
    const change = Math.round(after / (HOUR / 4)) * (HOUR / 4);
    offset = (ms) => (ms < change ? first : last);
}

/** The moment as a `Date` whose UTC fields (`getUTCHours`…) read the local time. @param {number} ms */
const date = (ms) => new Date(ms + offset(ms));

/** The moment of a local time; the month counts from 0, and a day past its month's end runs on. @param {number} year @param {number} month @param {number} day @param {number} [hour] @param {number} [minute] */
function moment(year, month, day, hour = 0, minute = 0) {
    const wall = Date.UTC(year, month, day, hour, minute);
    return wall - offset(wall - offset(wall));
}

/** ISO 8601 with the local offset, as form fields take it. @param {number} ms */
function iso(ms) {
    const m = Math.round(offset(ms) / 60e3);
    const two = (/** @type {number} */ n) => String(Math.floor(n)).padStart(2, "0");
    return `${date(ms).toISOString().slice(0, 19)}${m < 0 ? "-" : "+"}${two(Math.abs(m) / 60)}:${two(Math.abs(m) % 60)}`;
}

module.exports = { load, date, moment, iso };
