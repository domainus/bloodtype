// The units' names and definitions, as data. Definitions are the exact legal ones (NIST Handbook 44,
// Appendix C): 1 in = 2.54 cm, 1 lb = 0.45359237 kg, 1 gal = 231 in^3, standard gravity 9.80665 m/s^2.
// Volumes are US customary, not imperial.

/**
 * A unit name with its spellings.
 * @param {string} name
 * @param {string} value
 * @param {string[]} [aliases]
 * @param {"Si" | "Binary"} [prefixes]
 * @returns {CalcName}
 */
function unit(name, value, aliases, prefixes) {
    /** @type {CalcName} */
    const n = { name, kind: "Unit", value };
    if (aliases) n.aliases = aliases;
    if (prefixes) n.prefixes = prefixes;
    return n;
}

/**
 * @param {string} name
 * @param {string} value
 * @returns {CalcName}
 */
function value(name, value) {
    return { name, kind: "Value", value };
}

// US customary length, mass and volume, and area.
const CUSTOMARY = [
    unit("in", "2.54 cm", ["inch", "inches"]),
    unit("ft", "12 in", ["foot", "feet"]),
    unit("yd", "3 ft", ["yard", "yards"]),
    unit("mi", "5280 ft", ["mile", "miles"]),
    unit("nmi", "1852 m", ["nautical_mile", "nautical_miles"]),

    unit("lb", "453.59237 g", ["lbs", "pound", "pounds"]),
    unit("oz", "lb / 16", ["ounce", "ounces"]),
    unit("st", "14 lb", ["stone", "stones"]),
    unit("ton", "2000 lb", ["tons"]),
    unit("tonne", "1000 kg", ["tonnes", "t"]),

    unit("gal", "231 in^3", ["gallon", "gallons"]),
    unit("qt", "gal / 4", ["quart", "quarts"]),
    unit("pt", "qt / 2", ["pint", "pints"]),
    unit("cup", "pt / 2", ["cups"]),
    unit("floz", "cup / 8", ["fl_oz"]),
    unit("tbsp", "floz / 2", ["tbsps", "tablespoon", "tablespoons"]),
    unit("tsp", "tbsp / 3", ["tsps", "teaspoon", "teaspoons"]),

    unit("sqft", "ft^2"),
    unit("sqmi", "mi^2"),
    unit("acre", "43560 ft^2", ["acres"]),
    unit("ha", "10000 m^2", ["hectare", "hectares"]),
];

// Rates, energy, pressure, time and constants.
const EXTRA = [
    unit("mph", "mi / h"),
    unit("kn", "nmi / h", ["knot", "knots"]),
    unit("bps", "bit / s", [], "Si"),

    unit("cal", "4.184 J", ["calorie", "calories"], "Si"),
    unit("Wh", "W h", [], "Si"),
    unit("lbf", "lb * 9.80665 m / s^2"),
    unit("psi", "lbf / in^2"),
    unit("bar", "100000 Pa", ["bars"], "Si"),
    unit("atm", "101325 Pa"),
    unit("hp", "550 ft * lbf / s", ["horsepower"]),

    unit("fortnight", "period(0, 14)", ["fortnights"]),

    value("speed_of_light", "299792458 m / s"),
    value("flour_density", "0.507 g / ml"),
];

// Surveying, astronomy, plumbing and other trades.
const SPECIALIZED = [
    unit("chain", "66 ft", ["chains"]),
    unit("rod", "16.5 ft", ["rods"]),
    unit("furlong", "660 ft", ["furlongs"]),
    unit("fathom", "6 ft", ["fathoms"]),
    unit("league", "3 mi", ["leagues"]),
    unit("thou", "in / 1000", ["mil", "mils"]),
    unit("au", "149597870700 m"),
    unit("lightyear", "9460730472580800 m", ["lightyears", "ly"]),
    unit("parsec", "au * 648000 / pi", ["parsecs"]),
    { name: "rankine", aliases: ["°R", "degR"], kind: /** @type {const} */ ("Unit"), value: "5 K / 9", zero: "0 K" },
    // The cup on US food labels.
    unit("legal_cup", "240 ml"),
    unit("gpm", "gal / min"),
    unit("lpm", "l / min"),
    unit("cfm", "ft^3 / min"),
    unit("nibble", "4 bit", ["nibbles"]),
    unit("carat", "200 mg", ["carats"]),
    unit("grain", "lb / 7000", ["grains"]),
    unit("btu", "1055.05585262 J", ["btus"]),
    unit("eV", "1.602176634e-19 J", ["electronvolt", "electronvolts"], "Si"),
    unit("kgf", "9.80665 N"),
    unit("torr", "atm / 760", ["mmHg"]),
    unit("kph", "km / h"),
];

// `kilometers`, `milliliters`: the core makes prefixes only for a unit's symbol. Each row is the words,
// the symbol, and the prefixes people say with it.
const PREFIXES = { nano: "n", micro: "µ", milli: "m", centi: "c", deci: "d", hecto: "h", kilo: "k", mega: "M", giga: "G", tera: "T", kibi: "Ki", mebi: "Mi", gibi: "Gi", tebi: "Ti" };
/** @type {[string, string, string][]} */
const SPOKEN = [
    ["meter meters metre metres", "m", "nano micro milli centi deci kilo"],
    ["gram grams", "g", "micro milli kilo"],
    ["liter liters litre litres", "l", "micro milli centi deci"],
    ["second seconds", "s", "nano micro milli"],
    ["watt watts", "W", "milli kilo mega giga"],
    ["joule joules", "J", "kilo mega"],
    ["pascal pascals", "Pa", "hecto kilo mega"],
    ["volt volts", "V", "milli kilo"],
    ["amp amps", "A", "milli"],
    ["hertz", "Hz", "kilo mega giga"],
    ["calorie calories", "cal", "kilo"],
    ["bit bits", "bit", "kilo mega giga tera"],
    ["byte bytes", "B", "kilo mega giga tera kibi mebi gibi tebi"],
];
const LONG = SPOKEN.flatMap(([words, symbol, prefixes]) =>
    prefixes.split(" ").map((p) => {
        const [name, ...aliases] = words.split(" ").map((w) => p + w);
        return unit(name, PREFIXES[p] + symbol, aliases);
    }),
).concat(unit("kilo", "kg", ["kilos"]));

// Notes in equal temperament, A4 = 440 Hz: `c4`, `c#4`, `db4`.
const SEMITONES = { c: 0, "c#": 1, db: 1, d: 2, "d#": 3, eb: 3, e: 4, f: 5, "f#": 6, gb: 6, g: 7, "g#": 8, ab: 8, a: 9, "a#": 10, bb: 10, b: 11 };
const NOTES = Object.keys(SEMITONES).flatMap((n) => Array.from({ length: 9 }, (_, octave) => value(n + octave, `440 Hz * 2 ^ (${SEMITONES[n] - 9 + (octave - 4) * 12} / 12)`)));

/** Pixels, and the font sizes that count in them. @param {number} rem pixels to 1 rem or em @returns {CalcSetSpec} */
const screen = (rem) => ({
    id: "screen",
    names: [
        { name: "px", aliases: ["pixel", "pixels"], kind: "BaseUnit", dimension: "pixels" },
        unit("rem", `${rem} px`, ["rems"]),
        unit("em", `${rem} px`, ["ems"]),
        unit("ppi", "px / in", ["dpi"]),
    ],
    phrases: [
        { pattern: "{x:Quantity} in px at {r:Quantity}", body: "x * r to px" },
        { pattern: "{x:Quantity} to px at {r:Quantity}", body: "x * r to px" },
        { pattern: "{x:Quantity} in {u:Quantity} at {r:Quantity}", body: "x / r to u" },
    ],
});

module.exports = { CUSTOMARY, EXTRA, SPECIALIZED, LONG, NOTES, screen };
