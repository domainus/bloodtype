// The pages Travel opens.

const MODES = [
    { title: "Best Way", value: "" },
    { title: "Car", value: "driving" },
    { title: "Public Transport", value: "transit" },
    { title: "Walking", value: "walking" },
    { title: "Bicycle", value: "bicycling" },
];

/** An airline's two- or three-character code and one to four digits, spaces allowed. @param {string} typed */
function flightUrl(typed) {
    const code = typed.toUpperCase().replace(/[\s-]+/g, "");
    const ok = /^([A-Z]{3}|[A-Z]\d|\d[A-Z]|[A-Z]{2})\d{1,4}[A-Z]?$/.test(code);
    return ok ? `https://www.flightaware.com/live/flight/${code}` : undefined;
}

/** Google's documented Maps URL; without `from` Maps starts where the user is. @param {string} to @param {string} [from] @param {string} [mode] */
function directionsUrl(to, from, mode) {
    const parts = ["api=1", `destination=${encodeURIComponent(to.trim())}`];
    if (from && from.trim()) parts.push(`origin=${encodeURIComponent(from.trim())}`);
    if (mode) parts.push(`travelmode=${encodeURIComponent(mode)}`);
    return `https://www.google.com/maps/dir/?${parts.join("&")}`;
}

module.exports = { MODES, flightUrl, directionsUrl };
