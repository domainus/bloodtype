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

/** @param {string} id an IANA zone id */
const zone = (id) => `zone("${id}")`;

// Short names for zones. Every IANA city (`tokyo`, `new_york`, `UTC`) is already a core name, so
// these are only the words people type that aren't one. A zone abbreviation names the place's zone,
// not a fixed offset: `pst` in July is Pacific Daylight Time, which is what someone typing it means.
// Ambiguous abbreviations pick the most common reading: `cst` is US Central, `ist` is India.
// Not here, because other units own them or they read as words: `pt` (pint), `et`, `ct`, `at`.
/** @type {Array<[string, string, string[]]>} */
const ZONES = [
    // United States and Canada
    ["nyc", "America/New_York", ["ny", "boston", "washington", "miami", "atlanta", "philadelphia"]],
    ["est", "America/New_York", ["edt", "eastern"]],
    ["cst", "America/Chicago", ["cdt", "central", "dallas", "houston", "austin"]],
    ["mst", "America/Denver", ["mdt", "mountain"]],
    ["pst", "America/Los_Angeles", ["pdt", "pacific", "sf", "la", "seattle", "portland"]],
    ["akst", "America/Anchorage", ["akdt"]],
    ["hst", "Pacific/Honolulu", ["hawaii"]],
    ["montreal", "America/Toronto", ["ottawa"]],
    // Europe
    ["ldn", "Europe/London", ["uk", "bst", "manchester", "edinburgh"]],
    ["gmt", "Etc/GMT", []],
    ["cet", "Europe/Paris", ["cest"]],
    ["eet", "Europe/Athens", ["eest"]],
    ["wet", "Europe/Lisbon", ["west"]],
    ["munich", "Europe/Berlin", ["frankfurt", "hamburg"]],
    ["barcelona", "Europe/Madrid", []],
    ["milan", "Europe/Rome", []],
    ["geneva", "Europe/Zurich", []],
    // Asia and Oceania
    ["ist", "Asia/Kolkata", ["india", "mumbai", "delhi", "bangalore", "bengaluru"]],
    ["jst", "Asia/Tokyo", ["japan", "osaka", "kyoto"]],
    ["kst", "Asia/Seoul", ["korea"]],
    ["beijing", "Asia/Shanghai", ["china", "shenzhen"]],
    ["hkt", "Asia/Hong_Kong", ["hk"]],
    ["sgt", "Asia/Singapore", []],
    ["aest", "Australia/Sydney", ["aedt", "canberra"]],
    ["awst", "Australia/Perth", []],
    ["nzst", "Pacific/Auckland", ["nzdt", "wellington", "nz"]],
];

// Places whose name is two words: core city names spell them with `_` (`new_york`), so a phrase
// with no holes lets `5pm new york in tokyo` read naturally.
/** @type {Array<[string, string]>} */
const TWO_WORD_PLACES = [
    ["new york", "America/New_York"],
    ["los angeles", "America/Los_Angeles"],
    ["san francisco", "America/Los_Angeles"],
    ["las vegas", "America/Los_Angeles"],
    ["salt lake city", "America/Denver"],
    ["mexico city", "America/Mexico_City"],
    ["sao paulo", "America/Sao_Paulo"],
    ["buenos aires", "America/Argentina/Buenos_Aires"],
    ["hong kong", "Asia/Hong_Kong"],
    ["kuala lumpur", "Asia/Kuala_Lumpur"],
    ["new delhi", "Asia/Kolkata"],
    ["tel aviv", "Asia/Jerusalem"],
    ["cape town", "Africa/Johannesburg"],
];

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
            {
                name: "weekday_name",
                kind: "Function",
                params: [{ name: "m", type: "Moment" }],
                body: `item(["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"], weekday(m) - 1)`,
            },
            // The span between two moments: hours when it's under a day, else days.
            {
                name: "span",
                kind: "Function",
                params: [{ name: "d", type: "Quantity" }],
                body: "if abs(d) < 1 day then d to h else d to days",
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

            ...weekdayPhrases(),
            { pattern: "weekday of {m:Moment}", body: "weekday_name(m)" },
            { pattern: "what day is {m:Moment}", body: "weekday_name(m)" },

            // `10pm to 2am` runs forward past midnight; `dec 1 to dec 25` is 24 days.
            { pattern: "{a:Moment} to {b:Moment}", body: "if b < a and a - b < 1 day then span(b + 1 day - a) else span(b - a)" },
            { pattern: "from {a:Moment} to {b:Moment}", body: "if b < a and a - b < 1 day then span(b + 1 day - a) else span(b - a)" },

            // Zones: `at` keeps the instant, `wall` reads a clock time in a zone.
            { pattern: "time in {z:Zone}", body: "at(now, z)" },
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
            { pattern: "{n:Number} unix", body: "unix_epoch + n * s" },
            { pattern: "{m:Moment} to unix", body: "floor((m - unix_epoch) / s)" },
        ],
    });
});
