// Open-Meteo's requests and answers. Times come as local text ("2026-12-24T16:00") in the place's own
// zone, and stay text: no clock of this computer's is mixed in.

/** WMO weather codes: words, a Lucide icon by day and by night. @type {[number[], string, string, string][]} */
const CODES = [
    [[0], "Clear", "sun", "moon"],
    [[1], "Mostly Clear", "sun", "moon"],
    [[2], "Partly Cloudy", "cloud-sun", "cloud-moon"],
    [[3], "Overcast", "cloudy", "cloudy"],
    [[45, 48], "Fog", "cloud-fog", "cloud-fog"],
    [[51, 53, 55], "Drizzle", "cloud-drizzle", "cloud-drizzle"],
    [[56, 57], "Freezing Drizzle", "cloud-hail", "cloud-hail"],
    [[61], "Light Rain", "cloud-drizzle", "cloud-drizzle"],
    [[63], "Rain", "cloud-rain", "cloud-rain"],
    [[65], "Heavy Rain", "cloud-rain-wind", "cloud-rain-wind"],
    [[66, 67], "Freezing Rain", "cloud-hail", "cloud-hail"],
    [[71], "Light Snow", "cloud-snow", "cloud-snow"],
    [[73, 77], "Snow", "cloud-snow", "cloud-snow"],
    [[75], "Heavy Snow", "snowflake", "snowflake"],
    [[80, 81], "Showers", "cloud-sun-rain", "cloud-moon-rain"],
    [[82], "Heavy Showers", "cloud-rain-wind", "cloud-rain-wind"],
    [[85, 86], "Snow Showers", "cloud-snow", "cloud-snow"],
    [[95], "Thunderstorm", "cloud-lightning", "cloud-lightning"],
    [[96, 99], "Thunderstorm with Hail", "cloud-lightning", "cloud-lightning"],
];

/** @param {number} code @param {boolean} [day] */
function sky(code, day = true) {
    const c = CODES.find(([codes]) => codes.includes(code));
    return c ? { text: c[1], icon: day ? c[2] : c[3] } : { text: "Unknown", icon: "cloud" };
}

/** The colour of a sky's icon. @param {string} icon @returns {ColorName} */
const skyTint = (icon) => (/sun|lightning/.test(icon) ? "yellow" : /rain|drizzle|hail/.test(icon) ? "blue" : /moon/.test(icon) ? "purple" : "secondaryText");

/** @typedef {{ name: string, where: string, latitude: number, longitude: number }} Place */

/** @param {string} name */
const searchUrl = (name) => `https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(name.trim())}&count=10&language=en&format=json`;

/** @param {any} reply @returns {Place[]} */
function places(reply) {
    return (Array.isArray(reply && reply.results) ? reply.results : []).map((r) => ({
        name: r.name,
        where: [...new Set([r.admin1, r.country])].filter((x) => x && x !== r.name).join(", "),
        latitude: r.latitude,
        longitude: r.longitude,
    }));
}

/** @param {Place} p @param {boolean} imperial */
function forecastUrl(p, imperial) {
    const units = imperial ? "&temperature_unit=fahrenheit&wind_speed_unit=mph&precipitation_unit=inch" : "";
    return `https://api.open-meteo.com/v1/forecast?latitude=${p.latitude}&longitude=${p.longitude}&timezone=auto&forecast_days=7&forecast_hours=12${units}`
        + "&current=temperature_2m,apparent_temperature,relative_humidity_2m,precipitation,wind_speed_10m,weather_code,is_day"
        + "&hourly=temperature_2m,precipitation_probability,weather_code,is_day"
        + "&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_sum,precipitation_probability_max,sunrise,sunset";
}

const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
/** @param {number} n */
const degrees = (n) => `${Math.round(n) + 0}°`;
/** @param {string} time "2026-12-24T16:00" */
const clock = (time) => time.slice(11, 16);

/** @param {any} j */
function read(j) {
    if (!j || !j.current || !j.hourly || !j.daily) throw new Error(j && j.reason ? String(j.reason) : "Open-Meteo gave no forecast.");
    const c = j.current;
    const u = j.current_units || {};
    const now = sky(c.weather_code, c.is_day !== 0);
    return {
        temperature: degrees(c.temperature_2m),
        feels: degrees(c.apparent_temperature),
        text: now.text,
        icon: now.icon,
        time: clock(c.time),
        humidity: `${Math.round(c.relative_humidity_2m)}%`,
        wind: `${Math.round(c.wind_speed_10m)} ${u.wind_speed_10m === "mp/h" ? "mph" : u.wind_speed_10m || "km/h"}`,
        /** For sums, in the units asked for. */
        values: {
            temperature: c.temperature_2m,
            high: j.daily.temperature_2m_max[0],
            low: j.daily.temperature_2m_min[0],
            humidity: Math.round(c.relative_humidity_2m),
            wind: c.wind_speed_10m,
            rain: j.daily.precipitation_sum[0] || 0,
            degree: u.temperature_2m || "°C",
            speed: u.wind_speed_10m === "mp/h" ? "mph" : "km/h",
            depth: (j.daily_units && j.daily_units.precipitation_sum) === "inch" ? "inch" : "mm",
        },
        hours: j.hourly.time.map((t, i) => ({
            time: clock(t),
            temperature: degrees(j.hourly.temperature_2m[i]),
            rain: j.hourly.precipitation_probability[i] || 0,
            ...sky(j.hourly.weather_code[i], j.hourly.is_day[i] !== 0),
        })),
        days: j.daily.time.map((t, i) => ({
            // Noon UTC of the date: its day of the week, whatever this computer's zone.
            day: i === 0 ? "Today" : DAYS[new Date(`${t}T12:00:00Z`).getUTCDay()],
            high: degrees(j.daily.temperature_2m_max[i]),
            low: degrees(j.daily.temperature_2m_min[i]),
            rain: j.daily.precipitation_probability_max[i] || 0,
            amount: j.daily.precipitation_sum[i] ? `${j.daily.precipitation_sum[i]} ${(j.daily_units && j.daily_units.precipitation_sum) === "inch" ? "in" : "mm"}` : "",
            sunrise: clock(j.daily.sunrise[i] || ""),
            sunset: clock(j.daily.sunset[i] || ""),
            ...sky(j.daily.weather_code[i]),
        })),
    };
}

module.exports = { sky, skyTint, searchUrl, places, forecastUrl, read };
