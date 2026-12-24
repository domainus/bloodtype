// The user's time of day, and how it reads. `Date` tells the local time here.

const MINUTE = 60e3;
const DAY = 24 * 60 * MINUTE;
const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** The moment of a local time; the month counts from 0, and a day past its month's end runs on. @param {number} year @param {number} month @param {number} day @param {number} [hour] */
const moment = (year, month, day, hour = 0) => new Date(year, month, day, hour).getTime();

/** Midnight at the start of the day `days` after `ms`'s. @param {number} ms @param {number} [days] */
function midnight(ms, days = 0) {
    const d = new Date(ms);
    return moment(d.getFullYear(), d.getMonth(), d.getDate() + days);
}

/** ISO 8601 with the local offset, as form fields take it. @param {number} ms */
function iso(ms) {
    const d = new Date(ms);
    const two = (/** @type {number} */ n) => String(Math.floor(n)).padStart(2, "0");
    const m = -d.getTimezoneOffset();
    return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}T${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}${m < 0 ? "-" : "+"}${two(Math.abs(m) / 60)}:${two(Math.abs(m) % 60)}`;
}

/** "2:00 PM" (with `ampm`) or "2:00". @param {number} ms */
function clock(ms, ampm = true) {
    const d = new Date(ms);
    const h = d.getHours();
    const t = `${((h + 11) % 12) + 1}:${String(d.getMinutes()).padStart(2, "0")}`;
    return ampm ? `${t} ${h < 12 ? "AM" : "PM"}` : t;
}

/** "Monday, December 14" @param {number} ms */
function longDay(ms) {
    const d = new Date(ms);
    return `${DAYS[d.getDay()]}, ${MONTHS[d.getMonth()]} ${d.getDate()}`;
}

/** "Tue, Dec 15" @param {number} ms */
function shortDay(ms) {
    const d = new Date(ms);
    return `${DAYS[d.getDay()].slice(0, 3)}, ${MONTHS[d.getMonth()].slice(0, 3)} ${d.getDate()}`;
}

/** Minutes until `ms`, rounded up: "in 1 min" at 20 seconds out (Tinycast's countdown). @param {number} ms @param {number} now */
const minutesUntil = (ms, now) => Math.max(1, Math.ceil((ms - now) / MINUTE));

/** @param {number} m */
function duration(m) {
    if (m < 60) return `${m} min`;
    const h = Math.floor(m / 60);
    return m % 60 ? `${h} hr ${m % 60} min` : `${h} hr`;
}

module.exports = { MINUTE, DAY, moment, midnight, iso, clock, longDay, shortDay, minutesUntil, duration };
