// Dates: the calculator's date, duration and time zone phrases, plus short zone names.
//
// Moments, periods and zones are core values (docs/calculator.md, "dates"); this plugin only hands
// the calculator data: words for zones that aren't IANA city names, and phrases over the core's
// date functions. No JavaScript runs while the user types.
//
// Behaviour follows Raycast's calculator ("days until", "time in", "5pm ldn in sf") and Tinycast's
// time zone conversions (Tinycast/Features/Calculator/). Test phrases:
// design/calculator-test-phrases.md, "Dates and time zones".

const plugin = require("@bloodtype/plugin");
const { ZONES, TWO_WORD_PLACES, CODES, WORDY_AIRPORTS } = require("./places");

/** @param {string} id an IANA zone id */
const zone = (id) => `zone("${id}")`;

// `march` alone is its first day this year, for `days since march` and `days until december`. `oct` is
// the core's octal.
const MONTHS = [["january", "jan"], ["february", "feb"], ["march", "mar"], ["april", "apr"], ["may"], ["june", "jun"], ["july", "jul"], ["august", "aug"], ["september", "sep", "sept"], ["october"], ["november", "nov"], ["december", "dec"]];

// The first day after what is left of this week, month, quarter or year.
const ENDS = {
    week: "today + (8 - weekday(today)) * day",
    month: "date(year_of(today), month_of(today), 1) + 1 month",
    quarter: "date(year_of(today), floor((month_of(today) - 1) / 3) * 3 + 1, 1) + 3 months",
    year: "date(year_of(today) + 1, 1, 1)",
};

// Monday is 1, as `weekday` counts.
const WEEKDAYS = [
    ["monday", "mon"],
    ["tuesday", "tue"],
    ["wednesday", "wed"],
    ["thursday", "thu"],
    ["friday", "fri"],
    ["saturday", "sat"],
    ["sunday", "sun"],
];

/** @returns {CalcPhrase[]} the weekday phrases, for every spelling of every day */
function weekdayPhrases() {
    /** @type {CalcPhrase[]} */
    const out = [];
    WEEKDAYS.forEach((spellings, i) => {
        const n = i + 1;
        for (const w of spellings) {
            // `monday in 3 weeks`: that day in the week the period lands in (Raycast's reading).
            out.push({ pattern: `${w} in {p:Period}`, body: `let d = today + p; d + (${n} - weekday(d)) * day` });
            out.push({ pattern: `next ${w}`, body: `today + ((${n} - weekday(today) + 6) mod 7 + 1) * day` });
            out.push({ pattern: `last ${w}`, body: `today - ((weekday(today) - ${n} + 6) mod 7 + 1) * day` });
        }
    });
    return out;
}

module.exports = plugin.defineLauncher((ctx) => {
    ctx.AddCalc({
        id: "dates",
        names: [
            ...ZONES.map(([name, id, aliases]) => ({ name, aliases, kind: /** @type {const} */ ("Value"), value: zone(id) })),
            ...CODES.map(([name, id]) => ({ name, kind: /** @type {const} */ ("Value"), value: zone(id) })),
            ...MONTHS.map(([name, ...aliases], i) => ({ name, aliases, kind: /** @type {const} */ ("Value"), value: `date(year_of(today), ${i + 1}, 1)` })),
            {
                name: "weekday_name",
                kind: "Function",
                params: [{ name: "m", type: "Moment" }],
                body: `item(["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"], weekday(m) - 1)`,
            },
            // An eight-hour day, for `55h in workdays`.
            { name: "workday", aliases: ["workdays"], kind: "Unit", value: "8 h" },
            // Mondays to Fridays from `a` up to but not including `b`. Holidays count as workdays.
            {
                name: "weekdays",
                kind: "Function",
                params: [{ name: "a", type: "Moment" }, { name: "b", type: "Moment" }],
                body: "let n = round((b - a) / day); let w = weekday(a); floor(n / 7) * 5 + len(filter(range(w, w + n mod 7), i => (i - 1) mod 7 < 5))",
            },
            // Monday to Sunday of an ISO week: the first is the one with 4 January in it.
            {
                name: "week_of",
                kind: "Function",
                params: [{ name: "n", type: "Number" }, { name: "y", type: "Number" }],
                body: "let a = date(y, 1, 4); let m = a + ((n - 1) * 7 + 1 - weekday(a)) * day; if n < 1 or year_of(m + 3 days) != y then fail(\"that year has no such week\") else text(m) + \" – \" + text(m + 6 days)",
            },
            // How far a zone's clocks are from home's.
            {
                name: "clock_difference",
                kind: "Function",
                params: [{ name: "z", type: "Zone" }],
                body: "let d = wall(at(now, z), local_zone) - now; if d == 0 s then \"same time\" else if d > 0 s then text(timespan(d)) + \" ahead\" else text(timespan(-d)) + \" behind\"",
            },
            // The span between two moments: hours and minutes when it's under a day, else days.
            {
                name: "span",
                kind: "Function",
                params: [{ name: "d", type: "Quantity" }],
                body: "if abs(d) < 1 day then timespan(d) else d to days",
            },
            // "until" and "since" mean the next and the last time a date or clock time comes round:
            // a clock time already past today is tomorrow's, a date already past this year is next
            // year's. Raycast reads `days until jul 1` the same way.
            { name: "ahead_date", kind: "Function", params: [{ name: "m", type: "Moment" }], body: "if m < today then m + 1 year else m" },
            { name: "behind_date", kind: "Function", params: [{ name: "m", type: "Moment" }], body: "if m > today then m - 1 year else m" },
            { name: "ahead", kind: "Function", params: [{ name: "m", type: "Moment" }], body: "if m >= now then m else if now - m < 1 day then m + 1 day else m + 1 year" },
            { name: "behind", kind: "Function", params: [{ name: "m", type: "Moment" }], body: "if m <= now then m else if m - now < 1 day then m - 1 day else m - 1 year" },
            // Names, not phrases, so a lone `noon` stays a name and gets no answer row. A Value is
            // evaluated on every query, so `today` is never stale. `midnight` is the next one.
            { name: "noon", aliases: ["midday"], kind: "Value", value: "today + 12 h" },
            { name: "midnight", kind: "Value", value: "tomorrow" },
            { name: "unix_epoch", kind: "Value", value: `wall(date(1970, 1, 1), ${zone("UTC")})` },
        ],
        phrases: [
            ...TWO_WORD_PLACES.map(([pattern, id]) => ({ pattern, body: zone(id) })),
            ...Object.keys(WORDY_AIRPORTS).map((code) => ({ pattern: `time in ${code}`, body: `at(now, ${zone(WORDY_AIRPORTS[code])})` })),

            // Alone, as Raycast answers them.
            ...["now", "today", "tomorrow", "yesterday"].map((w) => ({ pattern: w, body: w })),
            { pattern: "time", body: "now" },

            // A date without a year is the nearest one, so `days until jul 1` in December would be
            // last July's: "until" (or "to") looks ahead and "since" looks back (see `ahead_date`).
            // Whole days are rounded, because a span across a daylight saving change is an hour off a day.
            ...["until", "to"].flatMap((w) => [
                { pattern: `days ${w} {m:Moment}`, body: "round(ahead_date(m) - today, 1 day) to days" },
                { pattern: `weeks ${w} {m:Moment}`, body: "round(ahead_date(m) - today, 1 day) to weeks" },
                { pattern: `months ${w} {m:Moment}`, body: "round(ahead_date(m) - today, 1 day) to months" },
                { pattern: `years ${w} {m:Moment}`, body: "round(ahead_date(m) - today, 1 day) to years" },
                { pattern: `hours ${w} {m:Moment}`, body: "(ahead(m) - now) to h" },
                { pattern: `time ${w} {m:Moment}`, body: "timespan(ahead(m) - now)" },
                // Any other time unit, a plugin's included (`seconds until jan 1`, `heartbeats to
                // jan 1`), in whole units: dividing and multiplying by the unit keeps it as the unit
                // the answer is shown in. The named units above win a tie because they come first.
                { pattern: `{u:Quantity} ${w} {m:Moment}`, body: "round((ahead(m) - now) / u, 1) * u" },
            ]),
            { pattern: "days since {m:Moment}", body: "round(today - behind_date(m), 1 day) to days" },
            { pattern: "weeks since {m:Moment}", body: "round(today - behind_date(m), 1 day) to weeks" },
            { pattern: "months since {m:Moment}", body: "round(today - behind_date(m), 1 day) to months" },
            { pattern: "years since {m:Moment}", body: "round(today - behind_date(m), 1 day) to years" },
            { pattern: "hours since {m:Moment}", body: "(now - behind(m)) to h" },
            { pattern: "time since {m:Moment}", body: "timespan(now - behind(m))" },
            { pattern: "{u:Quantity} since {m:Moment}", body: "round((now - behind(m)) / u, 1) * u" },

            // Calendar periods land on a date; exact times land on a moment.
            { pattern: "{d:Period} ago", body: "today - d" },
            { pattern: "{d:Period} from now", body: "today + d" },
            { pattern: "in {d:Period}", body: "today + d" },
            { pattern: "{d:Quantity} ago", body: "now - d" },
            { pattern: "{d:Quantity} from now", body: "now + d" },
            { pattern: "in {d:Quantity}", body: "now + d" },
            { pattern: "{d:Period} after {m:Moment}", body: "m + d" },
            { pattern: "{d:Period} before {m:Moment}", body: "m - d" },
            { pattern: "{d:Quantity} after {m:Moment}", body: "m + d" },
            { pattern: "{d:Quantity} before {m:Moment}", body: "m - d" },

            ...Object.keys(ENDS).flatMap((what) => [
                { pattern: `days left in this ${what}`, body: `(round((${ENDS[what]} - today) / day) - 1) * day to days` },
                { pattern: `workdays left in this ${what}`, body: `weekdays(tomorrow, ${ENDS[what]}) * workday to workdays` },
            ]),
            { pattern: "workdays in {y:Number}", body: "weekdays(date(y, 1, 1), date(y + 1, 1, 1)) * workday to workdays" },
            { pattern: "workhours in {y:Number}", body: "weekdays(date(y, 1, 1), date(y + 1, 1, 1)) * workday to hours" },
            { pattern: "week {n:Number} {y:Number}", body: "week_of(n, y)" },
            { pattern: "{d:Quantity} in years and months", body: "let k = floor(d / month); period(k, round((d - k * month) / day))" },

            ...weekdayPhrases(),
            { pattern: "weekday of {m:Moment}", body: "weekday_name(m)" },
            { pattern: "what day is {m:Moment}", body: "weekday_name(m)" },

            // `10pm to 2am` runs forward past midnight; `dec 1 to dec 25` is 24 days.
            { pattern: "{a:Moment} to {b:Moment}", body: "if b < a and a - b < 1 day then span(b + 1 day - a) else span(b - a)" },
            { pattern: "from {a:Moment} to {b:Moment}", body: "if b < a and a - b < 1 day then span(b + 1 day - a) else span(b - a)" },

            // Zones: `at` keeps the instant, `wall` reads a clock time in a zone.
            { pattern: "time in {z:Zone}", body: "at(now, z)" },
            { pattern: "time in {d:Quantity}", body: "now + d" },
            { pattern: "time in {d:Quantity} in {z:Zone}", body: "at(now + d, z)" },
            // The answer stays on that city's clock, also across a daylight saving change.
            { pattern: "time in {z:Zone} + {d:Quantity}", body: "at(now, z) + d" },
            { pattern: "time in {z:Zone} - {d:Quantity}", body: "at(now, z) - d" },
            ...["time diff", "time difference", "diff"].map((w) => ({ pattern: `${w} {z:Zone}`, body: "clock_difference(z)" })),
            { pattern: "now in {z:Zone}", body: "at(now, z)" },
            { pattern: "{z:Zone} time", body: "at(now, z)" },
            { pattern: "{t:Moment} in {z:Zone}", body: "at(t, z)" },
            { pattern: "{t:Moment} to {z:Zone}", body: "at(t, z)" },
            { pattern: "{t:Moment} {z:Zone} in {y:Zone}", body: "at(wall(t, z), y)" },
            { pattern: "{t:Moment} {z:Zone} to {y:Zone}", body: "at(wall(t, z), y)" },
            // `5pm tokyo time`: that clock time in Tokyo, shown at home.
            { pattern: "{t:Moment} {z:Zone} time", body: "at(wall(t, z), local_zone)" },

            // Unix timestamps, in seconds.
            { pattern: "unix time", body: "floor((now - unix_epoch) / s)" },
            {
                pattern: "from {a:Number} to {b:Number}",
                body: "if a < 100000000 or b < 100000000 then fail(\"those are not timestamps\") else timespan((b - a) * s)",
            },
            { pattern: "{n:Number} unix", body: "unix_epoch + n * s" },
            { pattern: "{m:Moment} to unix", body: "floor((m - unix_epoch) / s)" },
        ],
    });
});
